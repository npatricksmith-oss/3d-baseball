"""Highlights of finished games, kept on this computer (#207).

The viewer picks the key plays and posts their recordings (`POST /highlights`). Each game is two
files in `<saved games>/Highlights/`: `<name>.json` with what the list shows, and
`<name>.replay.json.gz` with the recorded plays. They are recordings and not seeds, so they stay
the same after the game code changes (PLAN.md D9). The newest KEEP_GAMES games stay. A game that
Nathan marks **Keep** stays until he takes the mark off.
"""
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
from threading import Lock
import time

from threejs_files import create, directory, read_file
from threejs_flags import FlagError, _check_play

FOLDER = "Highlights"
KEEP_GAMES = 30
MAX_REQUEST = 24 * 1024 * 1024
MAX_PLAYS = 60
NAME = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{6} [0-9a-f]{12}")
FIELDS = ("seed", "day", "park", "kits", "batting", "inSeason", "codes", "names", "title", "plays", "highlights")
_lock = Lock()  # Two pages of one launcher can write at the same time.


def _pair(value, name):
    if value is None:
        return None
    if not isinstance(value, list) or len(value) != 2 or not all(isinstance(v, str) and 0 < len(v) <= 60 for v in value):
        raise FlagError(f"The {name} are not in the expected form.")
    return value


def clean(recording):
    """The recording with only the fields the viewer reads, or a plain-words refusal."""
    if not isinstance(recording, dict):
        raise FlagError("The highlights are not in the expected form.")
    plays, picks = recording.get("plays"), recording.get("highlights")
    if not isinstance(plays, list) or not 0 < len(plays) <= MAX_PLAYS:
        raise FlagError("The highlights have no plays.")
    for play in plays:
        _check_play(play, allow_unnumbered_pickoff=True)
    if not isinstance(picks, list) or not picks:
        raise FlagError("The highlights do not say which plays to show.")
    for pick in picks:
        score = pick.get("score") if isinstance(pick, dict) else None
        if (not isinstance(score, list) or len(score) != 2 or any(type(runs) is not int for runs in score)
                or type(pick.get("at")) is not int or not 0 <= pick["at"] < len(plays)):
            raise FlagError("The highlights do not say which plays to show.")
    if not isinstance(recording.get("park"), dict):
        raise FlagError("The highlights are missing their ballpark.")
    _pair(recording.get("codes"), "club codes")
    _pair(recording.get("names"), "club names")
    title = recording.get("title")
    if title is not None and (not isinstance(title, str) or len(title) > 120):
        raise FlagError("The game title is not in the expected form.")
    return {key: recording[key] for key in FIELDS if recording.get(key) is not None}


def _describe(recording):
    away, home = recording.get("names") or recording.get("codes") or ("Away", "Home")
    score = recording["highlights"][-1]["score"]
    about = recording.get("title") or ""
    if not recording.get("codes") and recording.get("seed") is not None:
        about = f"{about}, seed {recording['seed']}".strip(", ")
    return f"{away} {score[0]}, {home} {score[1]}", about


def _record(parent, name):
    """One game's list entry, or None if its files are damaged or not ours."""
    try:
        record = json.loads(read_file(parent, name + ".json"))
        replay = os.stat(name + ".replay.json.gz", dir_fd=parent, follow_symlinks=False)
        if (not isinstance(record, dict) or record.get("sha256", "")[:12] != name[-12:]
                or type(record.get("kept")) is not bool or type(record.get("count")) is not int
                or replay.st_size != record.get("size")
                or not all(isinstance(record.get(key), str) for key in ("title", "about", "saved_at"))):
            return None
    except (OSError, ValueError, TypeError, AttributeError, RecursionError):
        return None
    return dict(record, name=name)


def _records(parent):
    names = (name.removesuffix(".json") for name in os.listdir(parent) if name.endswith(".json"))
    found = (_record(parent, name) for name in names if NAME.fullmatch(name))
    return sorted((record for record in found if record), key=lambda record: record["name"], reverse=True)


def _write(parent, name, data):
    """Write the whole file under another name first, so a stop in between leaves no half file."""
    temporary = ".saving-" + secrets.token_hex(8)
    with create(parent, temporary) as file:
        file.write(data)
    os.replace(temporary, name, src_dir_fd=parent, dst_dir_fd=parent)


def _save_record(parent, record):
    data = {key: value for key, value in record.items() if key != "name"}
    _write(parent, record["name"] + ".json", (json.dumps(data, indent=2) + "\n").encode())


def keep(folder, recording, commit=""):
    """Keep one game's highlights, once, and let go of the oldest games that are not marked."""
    recording = clean(recording)
    try:
        raw = json.dumps(recording, allow_nan=False, sort_keys=True, separators=(",", ":")).encode()
    except ValueError as error:
        raise FlagError("The highlights contain invalid values.") from error
    digest = hashlib.sha256(raw).hexdigest()
    folder = Path(folder) / FOLDER
    folder.mkdir(parents=True, exist_ok=True)
    with _lock, directory(folder) as parent:
        records = _records(parent)
        for record in records:
            if record["sha256"] == digest:
                return record
        packed = gzip.compress(raw, 6, mtime=0)
        now = time.localtime()
        title, about = _describe(recording)
        record = {"name": f"{time.strftime('%Y-%m-%d %H%M%S', now)} {digest[:12]}", "title": title, "about": about,
                  "saved_at": time.strftime("%Y-%m-%dT%H:%M:%S%z", now), "count": len(recording["highlights"]),
                  "kept": False, "sha256": digest, "size": len(packed), "game_commit": commit}
        # The record goes last: a recording without one is not listed.
        _write(parent, record["name"] + ".replay.json.gz", packed)
        _save_record(parent, record)
        for old in [r for r in _records(parent) if not r["kept"]][KEEP_GAMES:]:
            for suffix in (".json", ".replay.json.gz"):
                os.unlink(old["name"] + suffix, dir_fd=parent)
        return record


def _find(parent, name):
    record = _record(parent, name) if isinstance(name, str) and NAME.fullmatch(name) else None
    if record is None:
        raise FlagError("These highlights are missing or damaged.")
    return record


def listing(folder):
    try:
        with directory(Path(folder) / FOLDER) as parent:
            records = _records(parent)
    except FileNotFoundError:
        records = []
    return [{key: r[key] for key in ("name", "title", "about", "saved_at", "count", "kept")} for r in records]


def load(folder, name):
    with directory(Path(folder) / FOLDER) as parent:
        record = _find(parent, name)
        try:
            raw = gzip.decompress(read_file(parent, name + ".replay.json.gz"))
            if hashlib.sha256(raw).hexdigest() != record["sha256"]:
                raise ValueError()
            return json.loads(raw)
        except (OSError, EOFError, ValueError) as error:
            raise FlagError("These highlights are missing or damaged.") from error


def mark(folder, name, kept):
    with _lock, directory(Path(folder) / FOLDER) as parent:
        record = dict(_find(parent, name), kept=kept is True)
        _save_record(parent, record)
        return {"kept": record["kept"]}


def respond(data, *, folder, commit=""):
    """Answer one request of the viewer's Highlights window."""
    action = data.get("action") if isinstance(data, dict) else None
    try:
        if action == "keep":
            return {"name": keep(folder, data.get("recording"), commit)["name"]}
        if action == "list":
            return {"games": listing(folder), "limit": KEEP_GAMES}
        if action == "open":
            return load(folder, data.get("name"))
        if action == "mark":
            return mark(folder, data.get("name"), data.get("kept"))
    except OSError as error:
        raise FlagError(f"The Highlights folder can't be used. {error}") from error
    raise FlagError("The request is not in the expected form.")
