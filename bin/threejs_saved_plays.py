"""The Saved plays window of the viewer (#208): which plays there are, and one of them to watch.

Two kinds are listed. A **pair** is a play saved in `saved-plays/` by the Unreal client: `<name>.toml`
with the board, the players, the park and the note, and `<name>.timeline` with the recorded movements.
The viewer reads both files itself (threejs/saved-play.js). A **flagged** play is one that Nathan flagged
in the viewer, with the recording that the launcher kept (threejs_launcher.py). Nothing is written here.
"""
import base64
import os
from pathlib import Path

from threejs_files import directory, read_file
from threejs_flags import FlagError

MAX_REQUEST = 4096
MAX_TOML = 64 * 1024
MAX_TIMELINE = 4 * 1024 * 1024


def _text(parent, name):
    raw = read_file(parent, name)
    if len(raw) > MAX_TOML:
        raise ValueError("Not a saved play")
    return raw.decode("utf-8")


def pairs(folder):
    """Every .toml with its text. `recorded` says whether its .timeline is there."""
    found = []
    try:
        with directory(folder) as parent:
            names = set(os.listdir(parent))
            for name in sorted(name.removesuffix(".toml") for name in names if name.endswith(".toml")):
                try:
                    found.append({"name": name, "toml": _text(parent, name + ".toml"),
                                  "recorded": name + ".timeline" in names})
                except (OSError, ValueError):
                    continue
    except FileNotFoundError:
        pass
    return found


def open_pair(folder, name):
    if not isinstance(name, str) or not name or name.startswith(".") or "/" in name or "\0" in name:
        raise FlagError("This saved play is missing.")
    try:
        with directory(folder) as parent:
            timeline = read_file(parent, name + ".timeline")
            if len(timeline) > MAX_TIMELINE:
                raise ValueError("Not a recorded play")
            return {"toml": _text(parent, name + ".toml"), "timeline": base64.b64encode(timeline).decode("ascii")}
    except (OSError, ValueError) as error:
        raise FlagError("This saved play is missing or cannot be read.") from error


def respond(data, *, folder, flagged, open_flagged):
    """Answer one request of the window. `flagged` lists the flagged plays and `open_flagged` reads one."""
    action = data.get("action") if isinstance(data, dict) else None
    if action == "list":
        return {"pairs": pairs(Path(folder)), "flagged": flagged()}
    if action == "open" and data.get("kind") == "pair":
        return open_pair(Path(folder), data.get("name"))
    if action == "open" and data.get("kind") == "flagged":
        try:
            return open_flagged(data.get("name"))
        except FlagError:
            raise
        except Exception as error:  # The launcher's own refusals are already in plain words.
            raise FlagError(str(error)) from error
    raise FlagError("The request is not in the expected form.")
