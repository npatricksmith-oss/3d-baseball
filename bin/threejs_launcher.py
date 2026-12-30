#!/usr/bin/python3
"""App-menu launcher for the Three.js replay viewer ("3D Baseball (Three.js)").

One click opens a brand-new game (or a seed, or a saved game) in the default browser.
It checks for updates the way bin/launcher.py does, plays the game with the exporter
(`npm run export -- <seed>` in threejs/), builds the viewer with Vite, serves it on
localhost and stops the server when the window closes.

Without arguments it opens the GTK window. For terminals and tests:
  threejs_launcher.py --serve [SEED] [--inning N [--half top|bottom|both] | --whole-game]
                      [--save NOTE] [--no-update] [--open]
  threejs_launcher.py --list-saved
  threejs_launcher.py --open-saved NAME [--resimulate]
  threejs_launcher.py --list-saved-plays
  threejs_launcher.py --open-saved-play NAME [--resimulate]
  threejs_launcher.py --send-reports
"""
import base64
from contextlib import nullcontext, suppress
import hashlib
import http.server
import io
import json
import math
import os
from pathlib import Path
import random
import re
import secrets
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
from threading import Event, Lock, Thread
import time

from threejs_files import Workspace, create, directory, publish, read_file
import threejs_flags
import threejs_highlights
import threejs_league
import threejs_reports
import threejs_saved_plays
import launcher as base  # Reuse the Unreal launcher's safe update check.

ROOT = Path(__file__).resolve().parents[1]
THREE = ROOT / "threejs"
STATE = Path(os.getenv("XDG_STATE_HOME", Path.home() / ".local/state")) / "3d-baseball"
SAVED = Path(os.getenv("BB_SAVED_GAMES", Path.home() / "3D Baseball Saved Games"))
HALVES = ("both", "top", "bottom")
MAX_INNING = 99
# Games use the same address each time. Then a page can still send its reports after the launcher was
# closed and opened again, and the next game finds the reports that an earlier page had to keep.
# A terminal has its own, so that a game from another laptop (threejs_remote.sh) does not need the address
# of a game here. A saved page can hold its own scripts, so it never shares an address with the league.
WINDOW_PORT, TERMINAL_PORT, SAVED_PORT = 23170, 23171, 23172
PLACES = {WINDOW_PORT: "window", TERMINAL_PORT: "terminal", SAVED_PORT: "saved"}  # What must be opened again.
SAVE_VERSION = 1
REEL, INNING, WHOLE = range(3)


class LaunchError(Exception):
    """Carries a plain-words explanation for the window. `lines` are the tool's last output lines."""

    def __init__(self, message, lines=()):
        super().__init__(message)
        self.lines = list(lines)


class Cancelled(Exception):
    pass


# ---------------------------------------------------------------- choices

def parse_seed(text):
    """Blank means a new random game. Otherwise a whole number the exporter accepts (u64)."""
    if text is None:
        text = ""
    elif not isinstance(text, str):
        raise ValueError("Use a whole number for the seed, or leave it blank for a new random game.")
    text = text.strip()
    if not text:
        return str(random.randrange(1, 100000))
    if not re.fullmatch("[0-9]{1,20}", text) or int(text) >= 2**64:
        raise ValueError("Use a whole number for the seed, or leave it blank for a new random game.")
    return str(int(text))  # The exporter parses a u64, so "007" and "7" are the same game.


def parse_inning(value):
    try:
        number = int(str(value).strip())
    except ValueError:
        raise ValueError("Use a whole number for the inning, such as 1 or 9.") from None
    if not 1 <= number <= MAX_INNING:
        raise ValueError(f"Choose an inning from 1 to {MAX_INNING}.")
    return number


def parse_half(value):
    value = (value or "both").strip().lower()
    if value not in HALVES:
        raise ValueError("Choose the top half, the bottom half or both.")
    return value


def parse_team(value):
    """Club id from 0 to 29 matching bb_league::teams::default_teams()."""
    if isinstance(value, bool) or not isinstance(value, int) or not 0 <= value < 30:
        raise ValueError("Choose a club from 0 to 29.")
    return value


def export_args(seed, inning=None, half="both", away=None, home=None):
    """The arguments after `npm run export --`. The reel is just the seed."""
    args = [parse_seed(seed)]
    if away is not None or home is not None:
        if away is None or home is None:
            raise ValueError("Choose both an away and a home team.")
        away_id = parse_team(away)
        home_id = parse_team(home)
        if away_id == home_id:
            raise ValueError("Choose two different clubs for away and home.")
        args += ["--teams", str(away_id), str(home_id)]
    if inning is not None:
        args += ["--inning", str(parse_inning(inning)), parse_half(half)]
    return args


def exhibition_command(root, args):
    return ["cargo", "run", "--quiet", "--manifest-path", str(Path(root) / "sim/Cargo.toml"),
            "--release", "--locked", "-p", "bb_game", "--example", "three_replay", "--", *args]


def inning_supported(root=None):
    """True once the exporter and the viewer both know about innings (PR 72)."""
    root = Path(root or ROOT)
    try:
        exporter = (root / "sim/crates/bb_game/examples/three_replay.rs").read_text(errors="replace")
    except OSError:
        return False
    return "--inning" in exporter and (root / "threejs/inning.js").is_file()


def describe(meta):
    """Short plain words for a game: 'Seed 42, inning 3 (top)'."""
    seed = f"Seed {meta['seed']}"
    codes = meta.get("codes")
    prefix = f"{codes[0]} @ {codes[1]}, " if (
        isinstance(codes, list) and len(codes) == 2 and all(isinstance(c, str) and c for c in codes)
    ) else ""
    if meta.get("whole_game") or meta.get("mode") == "whole":
        return prefix + seed + ", whole game"
    if meta.get("inning"):
        half = meta.get("half", "both")
        return f"{prefix}{seed}, inning {meta['inning']}" + ("" if half == "both" else f" ({half})")
    return prefix + seed + ", play reel"


# ---------------------------------------------------------------- update

# base.update returns this only after its guarded fast-forward succeeds.
UPDATED = "Updated to the latest version."
RESTARTED = "_BB_THREEJS_RESTARTED"


def update():
    """Keep the shared updater's safeguards and fetch once per launch."""
    if os.environ.pop(RESTARTED, None) == str(os.getpid()):
        return "The updated launcher is ready."
    return base.update()


def restart_launcher(argv):
    # Replace this process before opening any game. Keep the user's CLI
    # options and stdin. Only the replacement with the same PID skips Git.
    script = str(ROOT / "bin/threejs_launcher.py")
    env = {**os.environ, RESTARTED: str(os.getpid())}
    try:
        os.execve(sys.executable, [sys.executable, script, *argv], env)
    except OSError as error:
        raise LaunchError("The update finished. Close and reopen the Three.js launcher.") from error


# ---------------------------------------------------------------- saved games

def _hash_stream(source, output=None):
    digest = hashlib.sha256()
    while chunk := source.read(1 << 20):
        digest.update(chunk)
        if output is not None:
            output.write(chunk)
    return digest.hexdigest()


def _sha256(path):
    with open(path, "rb") as file:
        return _hash_stream(file)


def _game_commit():
    try:
        return subprocess.run(["git", "-C", ROOT, "rev-parse", "--short=10", "HEAD"], check=True,
                              capture_output=True, text=True, timeout=10).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return ""


def _slug(text, limit=40):
    return re.sub(r"[^A-Za-z0-9]+", "-", text).strip("-")[:limit].strip("-")


def _public_name(name):
    # Workspace journals flat files. Preserve nested asset URLs and MIME suffixes.
    if "/" not in name:
        return name
    return "asset-" + hashlib.sha256(os.fsencode(name)).hexdigest() + Path(name).suffix


def _viewer_files(source, destination=None, *, workspace=None, prefix="", replay_dir=None):
    """Hash the bytes copied into a save or a private session."""
    files = {}
    names = os.listdir(source)
    if replay_dir is not None and "replay.json" not in names:
        names.append("replay.json")  # The launcher can now serve a private recording.
    for name in names:
        origin = replay_dir if name == "replay.json" and replay_dir is not None else source
        if stat.S_ISDIR(os.stat(name, dir_fd=origin, follow_symlinks=False).st_mode):
            with directory(name, source) as child:
                if destination is None:
                    nested = _viewer_files(child, workspace=workspace, prefix=prefix + name + "/")
                else:
                    os.mkdir(name, dir_fd=destination)
                    with directory(name, destination) as target:
                        nested = _viewer_files(child, target)
                files.update({f"{name}/{key}": value for key, value in nested.items()})
        else:
            data = read_file(origin, name)
            if workspace is not None:
                with workspace.output(_public_name(prefix + name)) as file:
                    file.write(data)
            if destination is not None:
                with create(destination, name) as file:
                    file.write(data)
            files[name] = hashlib.sha256(data).hexdigest()
    return files


def _viewer_ready(game, workspace):
    try:
        with directory(game["path"]) as entry, directory("viewer", entry) as source:
            files = _viewer_files(source, workspace=workspace)
            workspace.verify()
            if "index.html" not in files or files.get("replay.json") != game["replay_sha256"]:
                return False
            if "viewer_files" in game and files != game["viewer_files"]:
                return False
            # Older saves predate the file list. Check Vite's script and stylesheet links.
            page = read_file(workspace.public, "index.html").decode()
            links = re.findall(r"""(?:src|href)=["']([^"']+)["']""", page)
            return all(link.lstrip("./") in files for link in links if not link.startswith("data:"))
    except (OSError, ValueError, RecursionError):
        return False


def save_game(meta, replay, viewer, note, folder=None):
    """Publish a complete save in one no-replace rename. Never roll back by deleting files."""
    folder = Path(folder or SAVED)
    note = (note or "").strip()[:500]
    now = time.localtime()
    stamp = time.strftime("%Y-%m-%d %H%M%S", now)
    name = f"{stamp} seed {parse_seed(meta['seed'])}" + (f" - {_slug(note)}" if _slug(note) else "")
    folder.mkdir(parents=True, exist_ok=True)
    with directory(folder) as parent:
        temporary = Path(tempfile.mkdtemp(prefix=".saving-", dir=folder)).name
        with directory(temporary, parent) as work:
            with create(work, "replay.json") as output, open(replay, "rb") as source:
                replay_hash = _hash_stream(source, output)
                replay_size = output.tell()
            files = {}
            if viewer and (Path(viewer) / "index.html").is_file():
                os.mkdir("viewer", dir_fd=work)
                with directory(viewer) as source, directory("viewer", work) as target:
                    files = _viewer_files(source, target, replay_dir=work)
            record = dict(meta, version=SAVE_VERSION, note=note, saved_at=time.strftime("%Y-%m-%dT%H:%M:%S%z", now),
                          replay_size=replay_size, replay_sha256=replay_hash, game_commit=_game_commit(),
                          has_viewer=bool(files), viewer_files=files)
            with create(work, "game.json") as file:
                file.write((json.dumps(record, indent=2) + "\n").encode())
            count = 1
            while True:
                final = name if count == 1 else f"{name} ({count})"
                if not os.path.samestat(os.fstat(work), os.stat(temporary, dir_fd=parent, follow_symlinks=False)):
                    raise OSError("The temporary save folder was replaced.")
                try:
                    publish(parent, temporary, final)
                    return folder / final
                except FileExistsError:
                    count += 1


def _valid_metadata(meta):
    types = {"saved_at": str, "seed": str, "note": str, "whole_game": bool, "has_viewer": bool,
             "version": int, "replay_sha256": str, "game_commit": str, "viewer_files": dict}
    if any(type(meta[key]) is not kind for key, kind in types.items() if key in meta):
        return False
    if not meta.get("seed") or parse_seed(meta["seed"]) != meta["seed"] or not meta.get("saved_at"):
        return False
    time.strptime(meta["saved_at"], "%Y-%m-%dT%H:%M:%S%z")
    meta.get("note", "").encode("utf-8")  # Reject unpaired surrogates before GTK sees them.
    if meta.get("mode", "reel") not in ("reel", "inning", "whole"):
        return False
    if meta.get("inning") is not None:
        if type(meta["inning"]) is not int or meta.get("half", "both") not in HALVES:
            return False
        parse_inning(meta["inning"])
    elif meta.get("half") is not None and meta["half"] not in HALVES:
        return False
    return threejs_flags.valid_teams(meta)


def _check_replay(entry, game, output=None):
    # Viewer assets can always be rebuilt from the standalone replay. Never
    # trust malformed manifest entries or follow links to check a replay.
    files = game.get("viewer_files", {})
    if not isinstance(files, dict) or any(
            any(part in ("", ".", "..") for part in name.split("/")) or "\0" in name
            or not isinstance(value, str) or not re.fullmatch("[0-9a-f]{64}", value)
            for name, value in files.items()):
        raise LaunchError("This saved game's list of viewer files is damaged.")
    if "replay.json" in files and files["replay.json"] != game.get("replay_sha256"):
        raise LaunchError("The saved viewer and replay file don't match.")
    try:
        flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
        with os.fdopen(os.open("replay.json", flags, dir_fd=entry), "rb") as source:
            info = os.fstat(source.fileno())
            size = game.get("replay_size", info.st_size)
            if (not stat.S_ISREG(info.st_mode) or not info.st_size or type(size) is not int
                    or size != info.st_size):
                raise LaunchError("This saved game's replay file has changed or is damaged.")
            # Hash exactly the bytes passed to the builder, even if the save
            # was replaced or edited during dependency preparation.
            if _hash_stream(source, output) != game.get("replay_sha256"):
                raise LaunchError("This saved game's replay file has changed or is damaged.")
    except FileNotFoundError as error:
        raise LaunchError("This saved game has lost its replay file, so it can't be opened.") from error
    except (ValueError, OSError) as error:
        raise LaunchError("This saved game's replay file can't be read.") from error


def list_saved(folder=None):
    """Newest first. Folders that can't be read are skipped, never fatal."""
    folder = Path(folder or SAVED)
    games = []
    try:
        paths = list(folder.iterdir())
    except OSError:
        return games
    for path in paths:
        try:
            if path.name.startswith("."):
                continue
            with directory(path) as entry:
                meta = json.loads(read_file(entry, "game.json"))
                if not isinstance(meta, dict) or not _valid_metadata(meta):
                    continue
                _check_replay(entry, meta)
        except (LaunchError, OSError, ValueError, TypeError, RecursionError, OverflowError):
            continue
        games.append(dict(meta, path=path))
    games.sort(key=lambda g: (g["saved_at"], g["path"].name), reverse=True)
    return games


def saved_title(game):
    """Date and note, as shown in the list."""
    try:
        when = time.strptime(game["saved_at"][:19], "%Y-%m-%dT%H:%M:%S")
        label = time.strftime("%b %-d, %Y, %-I:%M %p", when)
    except ValueError:
        label = game["saved_at"]
    return f"{label} · {game['note']}" if game.get("note") else label


def check_saved(game, output=None):
    """The saved replay must be there and unchanged; otherwise say so in plain words."""
    replay = Path(game["path"]) / "replay.json"
    try:
        with directory(game["path"]) as entry:
            _check_replay(entry, game, output)
    except OSError as error:
        raise LaunchError("This saved game's folder can't be read.") from error
    return replay


# ---------------------------------------------------------------- saved plays

PLAY_REPORTS_DIR = "Play reports"
PLAY_ARCHIVES_DIR = "Play archives"
MAX_SAVED_PLAY_BYTES = 1 << 20  # Individual play records are small JSON files (normally a few KB).


def _safe_entry_name(name):
    return (isinstance(name, str) and bool(name) and not name.startswith(".")
            and name not in (".", "..") and "/" not in name and "\\" not in name and "\0" not in name)


def _saved_play_link(record):
    return threejs_flags.hash_link({
        "play": record["play"],
        "time": round(float(record["time"]), 3),
        "camera": record.get("camera", ""),
    })


def _archive_link(record):
    return threejs_flags.hash_link({
        "play": 0,
        "time": round(float(record["time"]), 3),
        "camera": record.get("camera", ""),
    })


def _valid_common_play_fields(record):
    types = {"seed": str, "note": str, "play_label": str, "camera": str, "speed": str,
             "game_commit": str, "matchup": str, "walk_back": bool}
    if any(type(record[key]) is not kind for key, kind in types.items() if key in record):
        return False
    if not record.get("seed") or parse_seed(record["seed"]) != record["seed"]:
        return False
    note = record.get("note", "")
    if not note.strip():
        return False
    for key in ("note", "play_label", "game_commit", "matchup"):
        record.get(key, "").encode("utf-8")
    play = record.get("play")
    moment = record.get("time")
    if type(play) is not int or not 0 <= play < 100000:
        return False
    if type(moment) not in (int, float) or not math.isfinite(moment):
        return False
    if record.get("camera", "") not in ("", *threejs_flags.CAMERAS):
        return False
    if record.get("speed", "") not in ("", *threejs_flags.SPEEDS):
        return False
    day = record.get("day")
    if day is not None and (type(day) is not int or day < 0):
        return False
    players = record.get("players")
    if players is not None and not isinstance(players, (list, dict)):
        return False
    substitutions = record.get("substitutions")
    if substitutions is not None and not isinstance(substitutions, list):
        return False
    league = record.get("league")
    if league is not None:
        if not isinstance(league, dict):
            return False
        league_day = league.get("day")
        if league_day is not None and type(league_day) is not int:
            return False
        teams = league.get("teams", "")
        if type(teams) is not str:
            return False
        teams.encode("utf-8")
    return threejs_flags.valid_teams(record)


def _valid_saved_play(record):
    types = {"flagged_at": str, "viewer_link": str, "archive_link": str, "issue_title": str, "issue_body": str}
    if any(type(record[key]) is not kind for key, kind in types.items() if key in record):
        return False
    if not _valid_common_play_fields(record) or not record.get("flagged_at"):
        return False
    time.strptime(record["flagged_at"], "%Y-%m-%dT%H:%M:%S%z")
    if record.get("mode") is not None and record["mode"] not in ("reel", "inning", "whole"):
        return False
    if record.get("inning") is not None:
        if type(record["inning"]) is not int or (record.get("half") is not None and record["half"] not in HALVES):
            return False
        parse_inning(record["inning"])
    elif record.get("half") is not None and record["half"] not in HALVES:
        return False
    saved_game = record.get("saved_game")
    if saved_game is not None and not _safe_entry_name(saved_game):
        return False
    play_archive = record.get("play_archive")
    if play_archive is not None and not _safe_entry_name(play_archive):
        return False
    if "viewer_link" in record and record["viewer_link"] != _saved_play_link(record):
        return False
    if "archive_link" in record and record["archive_link"] != _archive_link(record):
        return False
    return True


def _valid_play_archive_meta(meta):
    types = {"saved_at": str, "version": int, "replay_sha256": str, "has_viewer": bool,
             "viewer_files": dict, "single_play": bool, "archive_link": str}
    if any(type(meta[key]) is not kind for key, kind in types.items() if key in meta):
        return False
    if meta.get("single_play") is not True or not _valid_common_play_fields(meta) or not meta.get("saved_at"):
        return False
    time.strptime(meta["saved_at"], "%Y-%m-%dT%H:%M:%S%z")
    if "archive_link" in meta and meta["archive_link"] != _archive_link(meta):
        return False
    return True


def save_play_archive(archive, viewer, folder=None):
    """Publish a self-contained single-play archive with one no-replace rename."""
    folder = Path(folder or SAVED) / PLAY_ARCHIVES_DIR
    meta = dict(archive["meta"])
    raw_bytes = archive["bytes"]
    if len(raw_bytes) > threejs_flags.MAX_PLAY_ARCHIVE_BYTES:
        raise LaunchError("The saved play data is too large to save.")
    note = (meta.get("note") or "").strip()[:500]
    now = time.localtime()
    stamp = time.strftime("%Y-%m-%d %H%M%S", now)
    slug = _slug(note)
    name = f"{stamp} seed {parse_seed(meta['seed'])} play {meta['play'] + 1}" + (f" - {slug}" if slug else "")
    folder.mkdir(parents=True, exist_ok=True)
    with directory(folder) as parent:
        temporary = Path(tempfile.mkdtemp(prefix=".saving-", dir=folder)).name
        with directory(temporary, parent) as work:
            with create(work, "replay.json") as output:
                output.write(raw_bytes)
            replay_hash = hashlib.sha256(raw_bytes).hexdigest()
            replay_size = len(raw_bytes)
            files = {}
            if viewer and (Path(viewer) / "index.html").is_file():
                os.mkdir("viewer", dir_fd=work)
                with directory(viewer) as source, directory("viewer", work) as target:
                    files = _viewer_files(source, target, replay_dir=work)
            record = dict(meta, version=SAVE_VERSION, single_play=True, note=note,
                          saved_at=time.strftime("%Y-%m-%dT%H:%M:%S%z", now),
                          replay_size=replay_size, replay_sha256=replay_hash,
                          has_viewer=bool(files), viewer_files=files)
            with create(work, "play.json") as file:
                file.write((json.dumps(record, indent=2, allow_nan=False) + "\n").encode("utf-8"))
            count = 1
            while True:
                final = name if count == 1 else f"{name} ({count})"
                if not os.path.samestat(os.fstat(work), os.stat(temporary, dir_fd=parent, follow_symlinks=False)):
                    raise OSError("The temporary save folder was replaced.")
                try:
                    publish(parent, temporary, final)
                    return folder / final
                except FileExistsError:
                    count += 1


def _load_play_archive(folder, name):
    if not _safe_entry_name(name):
        raise LaunchError("The standalone saved play name is invalid.")
    try:
        with directory(folder) as root, directory(PLAY_ARCHIVES_DIR, root) as archives, \
                directory(name, archives) as entry:
            meta = json.loads(read_file(entry, "play.json"))
            if not isinstance(meta, dict) or not _valid_play_archive_meta(meta):
                raise LaunchError("The standalone saved play archive is damaged.")
            _check_replay(entry, meta)
            return dict(meta, path=Path(folder) / PLAY_ARCHIVES_DIR / name)
    except FileNotFoundError as error:
        raise LaunchError("The standalone saved play archive is missing.") from error
    except LaunchError:
        raise
    except (OSError, ValueError, TypeError, RecursionError, OverflowError) as error:
        raise LaunchError("The standalone saved play archive is unreadable or damaged.") from error


def _list_play_archives(folder):
    names = set()
    try:
        with directory(folder) as root, directory(PLAY_ARCHIVES_DIR, root) as archives:
            for name in os.listdir(archives):
                if name.startswith("."):
                    continue
                try:
                    with directory(name, archives) as entry:
                        meta = json.loads(read_file(entry, "play.json"))
                        if not isinstance(meta, dict) or not _valid_play_archive_meta(meta):
                            continue
                        _check_replay(entry, meta)
                except (LaunchError, OSError, ValueError, TypeError, RecursionError, OverflowError):
                    continue
                names.add(name)
    except OSError:
        return set()
    return names


def _read_play_record(reports_fd, name):
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    with os.fdopen(os.open(name, flags, dir_fd=reports_fd), "rb") as source:
        info = os.fstat(source.fileno())
        if not stat.S_ISREG(info.st_mode) or not 0 < info.st_size <= MAX_SAVED_PLAY_BYTES:
            raise LaunchError("This saved play file has changed or is damaged.")
        data = source.read(MAX_SAVED_PLAY_BYTES + 1)
    if len(data) != info.st_size:
        raise LaunchError("This saved play file has changed or is damaged.")
    record = json.loads(data.decode("utf-8"))
    if not isinstance(record, dict) or not _valid_saved_play(record):
        raise LaunchError("This saved play file is not in the expected form.")
    return dict(record, viewer_link=_saved_play_link(record))


def _load_saved_game(folder, name):
    if not _safe_entry_name(name):
        raise LaunchError("The saved game name for this play is invalid.")
    try:
        with directory(folder) as parent, directory(name, parent) as entry:
            meta = json.loads(read_file(entry, "game.json"))
            if not isinstance(meta, dict) or not _valid_metadata(meta):
                raise LaunchError("The saved game for this play is damaged.")
            _check_replay(entry, meta)
            return dict(meta, path=Path(folder) / name)
    except FileNotFoundError as error:
        raise LaunchError(
            "The saved game for this play is missing. Choose Re-simulate with today's code instead."
        ) from error
    except LaunchError:
        raise
    except (OSError, ValueError, TypeError, RecursionError, OverflowError) as error:
        raise LaunchError(
            "The saved game for this play is unreadable or damaged. Choose Re-simulate with today's code instead."
        ) from error


PRACTICE_IS_GONE = "A practice game is not saved, and this play has no good recording. It can't be shown again."


def _saved_play_status(record, saved_games, play_archives=()):
    archive_name = record.get("play_archive")
    if archive_name and archive_name in play_archives:
        return True, True, "", "archive"
    league = record.get("league")
    if isinstance(league, dict):
        if threejs_flags.league_game(league)[0]:
            return False, False, PRACTICE_IS_GONE, "league"
        if archive_name:
            return False, False, "The standalone saved play archive is missing or damaged. Open it from the League Hub for that day.", "league"
        return False, False, "League game — open it from the League Hub for that day.", "league"
    saved_name = record.get("saved_game")
    if saved_name and saved_name in saved_games:
        return False, True, "", "game"
    if archive_name:
        return False, False, "The standalone saved play archive is missing or damaged. You can re-simulate it with today's code.", "missing"
    if not saved_name:
        return False, False, "No saved game archive was kept for this play. You can re-simulate it with today's code.", "missing"
    return False, False, "The saved game for this play is missing or damaged. You can re-simulate it with today's code.", "missing"


def list_saved_plays(folder=None):
    """Newest first. Individual play records saved under Play reports/. Unreadable entries are skipped."""
    folder = Path(folder or SAVED)
    plays = []
    saved_games = {g["path"].name for g in list_saved(folder)}
    play_archives = _list_play_archives(folder)
    try:
        with directory(folder) as parent, directory(PLAY_REPORTS_DIR, parent) as reports_fd:
            names = os.listdir(reports_fd)
            for name in names:
                if name.startswith(".") or not name.endswith(".json"):
                    continue
                try:
                    record = _read_play_record(reports_fd, name)
                except (LaunchError, OSError, ValueError, TypeError, RecursionError, OverflowError):
                    continue
                has_play_archive, has_saved_game, saved_game_error, open_source = _saved_play_status(
                    record, saved_games, play_archives
                )
                plays.append(dict(record, name=name, path=folder / PLAY_REPORTS_DIR / name,
                                  has_play_archive=has_play_archive, has_saved_game=has_saved_game,
                                  saved_game_error=saved_game_error, open_source=open_source))
    except OSError:
        return []
    plays.sort(key=lambda p: (p["flagged_at"], p["name"]), reverse=True)
    return plays


def check_saved_play(play, folder=None):
    """Re-read and validate an individual saved play record without following symlinks."""
    folder = Path(folder or SAVED)
    name = play.get("name") if isinstance(play, dict) else None
    if not _safe_entry_name(name) or not name.endswith(".json"):
        raise LaunchError("This saved play is missing, unreadable or damaged.")
    try:
        with directory(folder) as parent, directory(PLAY_REPORTS_DIR, parent) as reports_fd:
            record = _read_play_record(reports_fd, name)
    except FileNotFoundError as error:
        raise LaunchError(f"Saved play {name!r} is missing, unreadable or damaged.") from error
    except LaunchError:
        raise
    except (OSError, ValueError, TypeError, RecursionError, OverflowError) as error:
        raise LaunchError(f"Saved play {name!r} can't be read or is damaged.") from error
    return dict(record, name=name, path=folder / PLAY_REPORTS_DIR / name)


def _kept_recording(record, folder):
    """The recording kept with a flagged play: (the file's bytes, the play's place in it)."""
    name = record.get("play_archive")
    if name:
        kept, at = _load_play_archive(folder, name), 0
    elif record.get("league") is None and record.get("saved_game"):
        kept, at = _load_saved_game(folder, record["saved_game"]), record["play"]
    else:
        raise LaunchError("No recording was kept for this play.")
    output = io.BytesIO()
    check_saved(kept, output)
    return output.getvalue(), at


def list_flagged_plays(folder=None):
    """The flagged plays that kept a recording, for the viewer. The recordings are checked when one is opened."""
    folder = Path(folder or SAVED)
    plays = []
    for path in sorted((folder / PLAY_REPORTS_DIR).glob("*.json")):
        try:
            record = check_saved_play({"name": path.name}, folder)
        except LaunchError:
            continue
        archive, game = record.get("play_archive"), record.get("saved_game")
        kept = (folder / PLAY_ARCHIVES_DIR / archive if archive
                else folder / game if game and record.get("league") is None else None)
        if kept and (kept / "replay.json").is_file():
            plays.append({"name": path.name, "note": record["note"], "when": record["flagged_at"],
                          "about": describe_saved_play(record)})
    return plays


def open_flagged_play(name, folder=None):
    """One flagged play as it was recorded, with the plays beside it, and the moment of the flag."""
    folder = Path(folder or SAVED)
    record = check_saved_play({"name": name}, folder)
    raw, at = _kept_recording(record, folder)
    try:
        recording = json.loads(raw)
        plays = recording["plays"]
        plays[at]
    except (ValueError, KeyError, IndexError, TypeError, RecursionError) as error:
        raise LaunchError("The recording of this play is damaged.") from error
    # How a play ends depends on the next one. A whole game is too much to send for one play.
    first = max(0, at - 1)
    return {"recording": dict(recording, plays=plays[first:at + 2]), "at": at - first,
            "commit": record.get("game_commit") or "", "moment": {"t": record["time"], "camera": record.get("camera") or None}}


def saved_play_title(play):
    """Date and first line of the note, as shown in the saved-plays list."""
    try:
        when = time.strptime(play["flagged_at"][:19], "%Y-%m-%dT%H:%M:%S")
        label = time.strftime("%b %-d, %Y, %-I:%M %p", when)
    except (KeyError, ValueError):
        label = play.get("flagged_at", "")
    lines = (play.get("note") or "").splitlines()
    first = lines[0].strip() if lines else ""
    if len(first) > 80:
        first = first[:77].rstrip() + "…"
    return f"{label} · {first}" if first else label


def describe_saved_play(play):
    """Short plain words for a saved play: 'Seed 42, inning 3 (top) · Play 41 · 2.346 s · Action cam'."""
    league = play.get("league")
    if isinstance(league, dict):
        practice, day, clubs = threejs_flags.league_game(league)
        if practice:
            parts = ["Practice game" + (f" ({clubs})" if clubs else "")]
        else:
            day = f"day {day}" if day is not None else "league"
            parts = [f"League ({day}{', ' + clubs if clubs else ''})"]
    else:
        parts = [describe(play)]
    play_label = (play.get("play_label") or "").strip()
    parts.append(play_label or f"Play {play['play'] + 1}")
    moment = f"{float(play['time']):.3f} s" + (" (walk-back)" if play.get("walk_back") else "")
    parts.append(moment)
    camera = play.get("camera")
    if camera:
        parts.append(threejs_flags.CAMERAS.get(camera, camera))
    return " · ".join(parts)


# ---------------------------------------------------------------- tools

def tool_env():
    env = dict(os.environ)
    home = Path.home()
    env["PATH"] = os.pathsep.join([str(home / ".local/opt/node/bin"), str(home / ".cargo/bin"),
                                   str(home / ".local/bin"), env.get("PATH", "")])
    env.pop("npm_config_prefix", None)
    return env


# All new actions require control unless explicitly read-only.
READS = {"/reports": ("list", "view"), "/highlights": ("list", "open"),
         "/saved-plays": ("list", "open"),
         "/league": ("list", "open", "resume", "box", "replay", *threejs_league.QUESTIONS, *threejs_league.FRONT)}


LIMITS = {"/flag": threejs_reports.MAX_REQUEST, "/reports": threejs_reports.MAX_REQUEST,
          "/highlights": threejs_highlights.MAX_REQUEST, "/saved-plays": threejs_saved_plays.MAX_REQUEST,
          "/control": 1024, "/league": 1024, "/exhibition": threejs_reports.MAX_REQUEST}


def respond_json(handler, limit):
    """Read the whole same-origin request before checking who controls the game."""
    host = "127.0.0.1:%d" % handler.server.server_port
    headers = handler.headers
    if (headers.get("Host") != host or headers.get("Origin") != "http://" + host
            or headers.get_content_type() != "application/json" or "Transfer-Encoding" in headers):
        handler.send_error(403)
        return
    try:
        length = int(headers.get("Content-Length", "0"))
        if length > limit:
            # Read it all the same. The browser takes an answer in the middle of its request for a lost connection.
            while length > 0 and (part := handler.rfile.read(min(length, 1 << 20))):
                length -= len(part)
            raise threejs_flags.FlagError("The request is too large.")
        if length <= 0:
            raise ValueError()
        data = json.loads(handler.rfile.read(length))
        result = handler.server.session.request(handler.path, data, headers.get("X-Game-Window"))
        status = 200
    except threejs_league.LeagueError as error:
        result, status = {"error": str(error)}, 409
    except threejs_flags.FlagError as error:
        result, status = {"error": str(error)}, 400
    except (ValueError, RecursionError):
        result, status = {"error": "The request is not in the expected form."}, 400
    except (LaunchError, OSError) as error:
        message = "Could not open the league." if handler.path == "/league" else str(error)
        result, status = {"error": message}, 500
    except Exception as error:  # Without an answer the viewer would say that the launcher has stopped.
        print(f"{handler.path} failed. {type(error).__name__}: {error}", file=sys.stderr)
        result, status = {"error": f"Something unexpected went wrong in the launcher. {error}"}, 500
    payload = result if isinstance(result, bytes) else json.dumps(result).encode()
    handler.send_response(status)
    handler.send_header("Content-Type", "application/json")
    handler.send_header("Content-Length", str(len(payload)))
    handler.end_headers()
    try:
        handler.wfile.write(payload)
    except ConnectionError:
        pass  # Reload while the launcher was working. The next page reads current state.


class Quiet(http.server.SimpleHTTPRequestHandler):
    def do_GET(self):
        session = getattr(self.server, "session", None)
        if self.path == "/flag" and session:
            with session.save_lock:
                info = session.status()
            if not info["game"]:
                self.send_error(404)
                return
            data = json.dumps(info).encode()
        elif session and os.path.relpath(super().translate_path(self.path), self.directory) == "replay.json":
            # The bytes and their report identity are one snapshot, including during reload.
            with session.save_lock:
                if not session.replay:
                    return super().do_GET()
                try:
                    data = session.replay.read_bytes()
                except OSError:
                    self.send_error(404)
                    return
                info = session.status()
        else:
            return super().do_GET()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        if info["game"]:
            self.send_header("X-Baseball-Session", json.dumps(info))
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        # Archived scripts must never reach league files or start a game.
        if self.path not in LIMITS or (self.server.leagues is None and self.path in ("/league", "/exhibition")):
            return self.send_error(404)
        respond_json(self, LIMITS[self.path])

    def translate_path(self, path):
        translated = super().translate_path(path)
        name = os.path.relpath(translated, self.directory)
        if "/" in name:
            return os.path.join(self.directory, _public_name(name))
        return translated

    def log_message(self, *args):
        pass

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()


class Session:
    """One game in the browser. Owns the temporary folder and the localhost server."""

    def __init__(self, progress=lambda message: None, open_browser=True):
        self.progress = progress
        self.open_browser = open_browser
        self.id = secrets.token_hex(8)
        self.port = 0  # The address to use if it is free. 0 takes any.
        self.meta = None
        self.url = None
        self.server = None
        self.thread = None
        self.work = None
        self.workspace = None
        self.command = 0
        self.dependencies = THREE
        self.viewer = None
        self.replay = None
        self.saved_path = None
        self.source_play = None
        self.saved_by_flag = False
        self.fragment = ""
        self.commit = ""
        self.save_lock = Lock()
        self.starting = False
        self.window_id = self.id
        self.controller = None
        self.legacy = False
        self.live_lock = Lock()
        self.ticket = secrets.token_hex(16)
        self.league_requests = 0
        self.on_game_change = None
        self._exhibition_teams = None
        self.cancelled = Event()
        self.league_jobs = threejs_league.Jobs()
        self.process = None

    def status(self):
        """Called under save_lock. Only the current ticket can replace this game."""
        return {"game": dict(self.meta, id=self.id, commit=self.commit) if self.meta else None,
                "again": PLACES.get(self.server.server_port) if self.server else None,
                "window": self.window_id, "starting": self.starting,
                "archived": bool(self.server and self.server.leagues is None),
                "ticket": self.ticket if self.server and not self.legacy else None}

    def notify_window(self):
        if self.on_game_change:
            try:
                self.on_game_change()
            except Exception as error:
                print(f"on_game_change failed. {error}", file=sys.stderr)

    # -- running tools
    def run(self, args, *, cwd, output=None, on_line=None, failure_hint="Something went wrong."):
        if self.cancelled.is_set():
            raise Cancelled()
        self.command += 1
        log_name = f"command-{self.command}.log"
        tail = []
        try:
            with self.workspace.output(log_name, public=False) as log, subprocess.Popen(
                    args, cwd=cwd, env=tool_env(), stdin=subprocess.DEVNULL, stdout=output or subprocess.PIPE,
                    stderr=subprocess.PIPE if output else subprocess.STDOUT, text=True, errors="replace",
                    start_new_session=True) as process:
                self.process = process
                if self.cancelled.is_set():
                    self.cancel()
                log.write(f"$ {' '.join(map(str, args))}\n".encode())
                for line in process.stderr if output else process.stdout:
                    log.write(line.encode())
                    line = line.rstrip()
                    if line:
                        tail.append(line)
                        del tail[:-12]
                        if on_line:
                            on_line(line)
                code = process.wait()
        except OSError as error:
            raise LaunchError(f"{failure_hint} {error}") from error
        finally:
            self.process = None
        if self.cancelled.is_set():
            raise Cancelled()
        if code:
            errors = [l for l in tail if re.search(r"error|panicked|expected|not played|failed", l, re.I)]
            detail = (errors or tail or ["no details"])[-1][:200]
            raise LaunchError(f"{failure_hint} {detail}\nDetails: {self.work / log_name}", tail)

    def cancel(self):
        self.cancelled.set()
        self.league_jobs.cancel()
        process = self.process
        if process:
            try:
                # A grandchild can still hold the pipe after its parent exits.
                os.killpg(process.pid, signal.SIGKILL)
            except OSError:
                pass

    # -- steps
    def verify_dependencies(self, folder):
        if folder.is_symlink() or not (folder / "node_modules/.bin/vite").is_file():
            raise LaunchError("The viewer installation is incomplete.")
        if folder != THREE:
            with directory(folder) as source:
                for name in ("package.json", "package-lock.json"):
                    if read_file(source, name) != (THREE / name).read_bytes():
                        raise LaunchError("The installed viewer files don't match this game.")
        self.run(["npm", "ls", "--depth=0"], cwd=folder)
        # npm ls checks versions but misses missing code and native bindings.
        # Match the Vite aliases in build_threejs.mjs and the viewer's Three.js addons.
        probe = """
            import { createRequire } from 'node:module';
            import { pathToFileURL } from 'node:url';
            const require = createRequire(import.meta.url);
            const { build } = await import(pathToFileURL(require.resolve('vite')));
            if (typeof build !== 'function') throw new Error('Missing Vite build function');
            import './node_modules/three/build/three.module.js';
            import { GLTFLoader } from './node_modules/three/examples/jsm/loaders/GLTFLoader.js';
            import { mergeGeometries } from './node_modules/three/examples/jsm/utils/BufferGeometryUtils.js';
        """
        self.run(["node", "--input-type=module", "-e", probe], cwd=folder,
                 failure_hint="The viewer's installed files couldn't be loaded.")

    def prepare(self):
        env = tool_env()
        for name, hint in (("npm", "Node.js is missing. Install Node 22 or newer."),
                           ("cargo", "Rust is missing. Install it with rustup.")):
            if not shutil.which(name, path=env["PATH"]):
                raise LaunchError(hint)
        if not (THREE / "package.json").is_file():
            raise LaunchError("The Three.js viewer folder is missing from this copy of the game.")
        # Keep package manager writes out of both the checkout and the session.
        # A fresh installation becomes a reusable cache for this exact lockfile.
        cache = STATE / ("threejs-deps-" + _sha256(THREE / "package-lock.json"))
        repairs = sorted((p for p in STATE.glob(cache.name + "-*") if p.name.removeprefix(cache.name + "-").isdigit()),
                         key=lambda p: (len(p.name), p.name), reverse=True)
        for folder in (THREE, *repairs, cache):
            try:
                self.verify_dependencies(folder)
            except (LaunchError, OSError, ValueError):
                continue
            self.dependencies = folder
            return
        self.progress("Installing the viewer's files for this game…")
        staging = Path(tempfile.mkdtemp(prefix=".deps-", dir=STATE))
        with directory(staging) as target:
            for name in ("package.json", "package-lock.json"):
                with create(target, name) as file:
                    file.write((THREE / name).read_bytes())
        self.run(["npm", "ci", "--include=dev", "--ignore-scripts", "--no-audit", "--no-fund"], cwd=staging,
                 failure_hint="Couldn't install the viewer's files. Check the internet connection.")
        self.verify_dependencies(staging)
        # Never replace a broken cache or a concurrent installation. Future
        # launches check these numbered repairs before the original folder.
        with directory(STATE) as parent:
            candidate = cache
            number = 0
            while True:
                try:
                    publish(parent, staging.name, candidate.name)
                    self.dependencies = candidate
                    return
                except FileExistsError:
                    number += 1
                    candidate = STATE / f"{cache.name}-{number}"

    def export(self, seed, inning=None, half="both", whole=False, away=None, home=None):
        # Cargo inherits a new file descriptor, never an output path.
        args = ["cargo", "run", "--manifest-path", ROOT / "sim/Cargo.toml", "--release", "--locked",
                "-p", "bb_game", "--example", "three_replay", "--", "--stdout",
                *export_args(seed, inning, half, away=away, home=home)]
        if whole:
            args.append("--whole-game")
        crates = 0

        def line(text):
            nonlocal crates
            if text.lstrip().startswith("Compiling"):
                crates += 1
                self.progress(f"Building the simulator… step {crates} (the first time takes a few minutes)")
            elif "Running" in text:
                self.progress("Playing the game…")

        self.progress("Playing the game…")
        with self.workspace.output("replay.json") as output:
            self.run(args, cwd=self.work, output=output, on_line=line, failure_hint="The game couldn't be played.")
        self.workspace.verify()
        try:
            data = json.loads(read_file(self.workspace.public, "replay.json"))
        except (OSError, ValueError) as error:
            raise LaunchError("The game was played but its replay file is missing or damaged.") from error
        if not isinstance(data, dict) or data.get("seed") != seed or not data.get("plays"):
            raise LaunchError("The replay is empty or belongs to a different game.")
        codes = data.get("codes")
        if (away is not None and isinstance(self.meta, dict) and isinstance(codes, list)
                and len(codes) == 2 and all(isinstance(c, str) and c for c in codes)):
            self.meta["codes"] = list(codes)

    def build(self):
        self.progress("Building the viewer…")
        self.viewer = self.work / "public"
        with tempfile.TemporaryFile() as bundle:
            self.run(["node", ROOT / "bin/build_threejs.mjs", THREE], cwd=self.dependencies, output=bundle,
                     failure_hint="The viewer couldn't be built.")
            bundle.seek(0)
            for line in bundle:
                name, content = json.loads(line)
                with self.workspace.output(_public_name(name)) as file:
                    file.write(base64.b64decode(content, validate=True))
        self.workspace.verify()
        if not (self.viewer / "replay.json").is_file():
            raise LaunchError("The viewer was built without its replay.")
        if not (self.viewer / "index.html").is_file():
            raise LaunchError("The viewer was built without a page to open.")
        self.replay = self.viewer / "replay.json"

    def serve(self, directory):
        if self.cancelled.is_set():
            raise Cancelled()
        handler = lambda *a, **k: Quiet(*a, directory=str(directory), **k)  # noqa: E731
        port = self.port if self.saved_path is None else self.port and SAVED_PORT
        try:
            self.server = http.server.ThreadingHTTPServer(("127.0.0.1", port), handler)
        except OSError:
            if not port:
                raise
            self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)  # Another game has it.
        self.server.leagues = self.league_jobs if self.saved_path is None else None
        if self.saved_path:
            # Older saves run their own scripts, on a separate port with no game controls.
            page = Path(directory) / "index.html"
            self.legacy = not page.is_file() or b'window-choice' not in page.read_bytes()
        self.server.session = self
        self.server.daemon_threads = True
        self.thread = Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}/{self.fragment}"

    def open(self):
        if not self.open_browser:
            return
        command = os.getenv("BB_BROWSER", "xdg-open")
        try:
            subprocess.Popen([command, self.url], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL, start_new_session=True)
        except OSError:
            raise LaunchError(f"The game is ready but no browser opened. Open {self.url} yourself.") from None

    # -- whole flows
    def new_game(self, seed, mode=REEL, inning=1, half="both", away=None, home=None):
        """Export, build, serve, open. `seed` may be blank for a random game."""
        seed = parse_seed(seed)
        if mode == INNING:
            inning, half = parse_inning(inning), parse_half(half)
        if away is not None or home is not None:
            export_args(seed, away=away, home=home)
        self.start_work()
        if self.cancelled.is_set():
            raise Cancelled()
        self.meta = {"seed": seed, "mode": ["reel", "inning", "whole"][mode],
                     "inning": inning if mode == INNING else None,
                     "half": half if mode == INNING else None, "whole_game": mode == WHOLE}
        if away is not None:
            self.meta["away"] = away
            self.meta["home"] = home
        self.commit = _game_commit()
        self.prepare()
        if away is not None:
            self.export(seed, inning if mode == INNING else None, half, whole=mode == WHOLE, away=away, home=home)
        else:
            self.export(seed, inning if mode == INNING else None, half, whole=mode == WHOLE)
        self.build()
        self.serve(self.viewer)
        self.progress("Opening your browser…")
        self.open()
        return self.url

    def open_saved(self, game, resimulate=False):
        check_saved(game)
        if resimulate:
            mode = WHOLE if game.get("whole_game") else INNING if game.get("inning") else REEL
            inning, half = game.get("inning") or 1, game.get("half") or "both"
            if game.get("away") is not None and game.get("home") is not None:
                return self.new_game(game["seed"], mode, inning, half, away=game["away"], home=game["home"])
            return self.new_game(game["seed"], mode, inning, half)
        self.meta = {k: game.get(k) for k in ("seed", "mode", "inning", "half", "whole_game")}
        for key in ("away", "home", "codes"):
            if game.get(key) is not None:
                self.meta[key] = game[key]
        if self.source_play:
            # The archived viewer counts from zero. Keep the original position
            # and game mode in its session, including for reports sent later.
            for key in ("mode", "inning", "half"):
                self.meta[key] = self.source_play.get(key)
            self.meta["whole_game"] = self.meta["mode"] == "whole"
            self.meta["play_offset"] = self.source_play["play"]
            self.meta["source_label"] = self.source_play["play_label"]
        self.saved_path = Path(game["path"])
        self.commit = game.get("game_commit") or ""
        self.start_work()
        if _viewer_ready(game, self.workspace):
            self.viewer = self.work / "public"
            self.replay = self.viewer / "replay.json"
        else:
            # Leave any partial copy for manifest cleanup and build in a fresh session.
            self.workspace.close()
            self.progress("Opening the saved replay in today's viewer because the saved page is incomplete…")
            self.start_work()
            self.prepare()
            with self.workspace.output("replay.json") as output:
                check_saved(game, output)
            self.build()
        self.serve(self.viewer)
        self.progress("Opening your browser…")
        self.open()
        return self.url

    def open_saved_play(self, play, resimulate=False, folder=None):
        """Reopen a saved play at its recorded play, moment, and camera."""
        folder = Path(folder or SAVED)
        record = check_saved_play(play, folder)
        archive_name = record.get("play_archive")
        if not resimulate and archive_name:
            self.progress("Opening saved play…")
            archive = _load_play_archive(folder, archive_name)
            self.source_play = record
            self.fragment = archive.get("archive_link") or _archive_link(record)
            try:
                return self.open_saved(archive, resimulate=False)
            except BaseException:
                self.fragment = ""
                raise
        league = record.get("league")
        if league is not None:
            practice, day, clubs = threejs_flags.league_game(league)
            if practice:
                raise LaunchError("A practice game can't be played again with today's code." if resimulate
                                  else PRACTICE_IS_GONE)
            where = ", ".join(filter(None, [f"day {day}" if day is not None else "", clubs]))
            where = f" ({where})" if where else ""
            raise LaunchError(
                f"This saved play came from a league game{where}. "
                "Open a game, go to the League Hub, and replay that day."
            )
        link = record["viewer_link"]
        self.progress("Opening saved play…")
        if resimulate:
            mode = WHOLE if record.get("mode") == "whole" else INNING if record.get("inning") is not None else REEL
            if mode != REEL and not inning_supported():
                raise LaunchError("This version of the game can only show the play reel.")
            self.fragment = link
            try:
                if record.get("away") is not None and record.get("home") is not None:
                    return self.new_game(
                        record["seed"], mode, record.get("inning") or 1, record.get("half") or "both",
                        away=record["away"], home=record["home"],
                    )
                return self.new_game(record["seed"], mode, record.get("inning") or 1, record.get("half") or "both")
            except BaseException:
                self.fragment = ""
                raise
        saved_name = record.get("saved_game")
        if not saved_name:
            raise LaunchError(
                "This saved play doesn't have a saved game archive. Choose Re-simulate with today's code instead."
            )
        game = _load_saved_game(folder, saved_name)
        self.fragment = link
        try:
            return self.open_saved(game, resimulate=False)
        except BaseException:
            self.fragment = ""
            raise

    def save(self, note, game_id=None):
        with self.save_lock:
            if self.starting or (game_id is not None and game_id != self.id):
                raise LaunchError("The game is changing. Wait for it to open before saving.")
            if self.saved_path:
                if self.saved_by_flag:
                    raise LaunchError(f"This game was already saved when you flagged a play: {self.saved_path.name}")
                raise LaunchError("This game is already saved.")
            if not self.replay or not self.replay.is_file():
                raise LaunchError("There is no game to save yet.")
            self.saved_path = save_game(self.meta, self.replay, self.viewer, note)
            return self.saved_path

    def request(self, path, data, key):
        action = data.get("action") if isinstance(data, dict) else None
        if path == "/control":
            return self.control(data, key)
        if path == "/league":
            return self.league(data, key)
        if path == "/exhibition":
            return self.exhibition(data, key)
        # Accept work once. Taking over never interrupts a save or delivery.
        with self.save_lock:
            if action not in READS.get(path, ()):
                self.require_control(key)
            commit = self.commit
        if path == "/flag":
            return self.flag(data)
        if path == "/reports":
            return threejs_reports.respond(data, root=ROOT, env=tool_env())
        if path == "/highlights":
            return threejs_highlights.respond(data, folder=SAVED, commit=commit)
        if path == "/saved-plays":
            return threejs_saved_plays.respond(data, folder=ROOT / "saved-plays",
                                               flagged=list_flagged_plays, open_flagged=open_flagged_play)
        raise ValueError()

    def control(self, data, key):
        """A key belongs to one document. Never publish it in the URL or status."""
        if not isinstance(data, dict) or not key or not re.fullmatch(r"[a-f0-9-]{32,36}", key):
            raise ValueError()
        with self.save_lock:
            if data.get("window") == self.window_id:
                action = data.get("action")
                if action == "take" or (action == "join" and not self.controller):
                    self.controller = key
                elif action == "leave" and key == self.controller:
                    self.controller = None
            game = self.league_jobs.practice
            snapshot = getattr(game, "snapshot", None)
            return dict(self.status(), owner=self.controller == key,
                        pitch=snapshot and snapshot["pitch"])

    def require_control(self, key):
        if self.legacy and key is None:
            return
        if not key or key != self.controller:
            raise threejs_league.LeagueError("Another window has control. Take over to make changes.")

    def league(self, data, key):
        action = data.get("action") if isinstance(data, dict) else None
        # A handoff that overlaps an order must see its result, even if the
        # reply to the old page never arrives. Don't serialize unrelated reads.
        live = action in (*threejs_league.ORDERS, "practice", "manage", "finish", "abandon", "resume", "list")
        with self.live_lock if live else nullcontext():
            with self.save_lock:
                if action not in READS["/league"]:
                    self.require_control(key)
                if self.starting:
                    raise threejs_league.LeagueError("A game is starting.")
                self.league_requests += 1
            try:
                return self.league_jobs.request(STATE / "threejs-leagues", ROOT, tool_env(), data)
            finally:
                with self.save_lock:
                    self.league_requests -= 1

    def exhibition(self, data, key):
        if not isinstance(data, dict):
            raise threejs_flags.FlagError("The request is not in the expected form.")
        action = data.get("action")
        if action == "teams":
            if self._exhibition_teams is None:
                done = self.league_jobs.run(exhibition_command(ROOT, ["--teams-json"]), ROOT, tool_env())
                if done.returncode != 0:
                    raise LaunchError("Could not read the club list from the simulator.")
                try:
                    teams = json.loads(done.stdout)
                except ValueError as error:
                    raise LaunchError("The club list from the simulator is damaged.") from error
                if not isinstance(teams, list) or not teams:
                    raise LaunchError("The simulator returned an empty club list.")
                self._exhibition_teams = teams
            return {"teams": self._exhibition_teams}
        ticket = data.get("ticket")
        if action == "cancel":
            # A cancellation can beat even the start request to the launcher.
            with self.save_lock:
                self.require_control(key)
                canceled = ticket == self.ticket
                if canceled:
                    self.starting = False
                    self.ticket = secrets.token_hex(16)
                answer = dict(self.status(), canceled=canceled)
            if canceled:
                self.notify_window()
            return answer
        if action != "start":
            raise threejs_flags.FlagError("Unknown exhibition action.")
        with self.save_lock:
            self.require_control(key)
            try:
                away, home = parse_team(data.get("away")), parse_team(data.get("home"))
                seed = parse_seed(data.get("seed"))
                args = ["--stdout", *export_args(seed, away=away, home=home), "--whole-game"]
            except ValueError as error:
                raise threejs_flags.FlagError(str(error)) from None
            if self.starting:
                raise threejs_flags.FlagError("A new game is already starting.")
            if ticket != self.ticket:
                raise threejs_flags.FlagError("This start is no longer current.")
            if self.league_requests or self.league_jobs.practice:
                raise threejs_flags.FlagError("Finish the league action or leave your live game first.")
            self.starting = True
        self.notify_window()
        try:
            done = self.league_jobs.run(exhibition_command(ROOT, args), ROOT, tool_env())
            if done.returncode:
                raise LaunchError("The game couldn't be played.")
            checked = subprocess.run(["node", ROOT / "bin/check_threejs_replay.mjs"], input=done.stdout,
                                     capture_output=True, env=tool_env())
            if checked.returncode:
                raise LaunchError("The replay from the simulator is damaged.")
            meta = json.loads(checked.stdout)
            if (not threejs_flags.valid_teams(meta) or not meta.get("codes")
                    or (meta.get("seed"), meta.get("away"), meta.get("home")) != (seed, away, home)):
                raise LaunchError("The replay belongs to a different game.")
            meta.update(mode="whole", inning=None, half=None, whole_game=True)
            commit = _game_commit()
            # Nothing is staged on disk or sent to the page. Cancel and publication
            # take the same lock, so only one can win.
            with self.save_lock:
                if ticket != self.ticket or self.cancelled.is_set():
                    return self.status()
                name = f"exhibition-{ticket}.json"
                recording = self.work / name
                try:
                    with self.workspace.output(name, public=False) as output:
                        output.write(done.stdout)
                    self.workspace.verify()
                except OSError:
                    with suppress(OSError, ValueError):
                        self.workspace.discard(recording)
                    raise
                previous, self.replay = self.replay, recording
                self.id, self.meta, self.commit = ticket, meta, commit
                self.saved_path, self.saved_by_flag = None, False
                self.starting, self.ticket = False, secrets.token_hex(16)
                self.fragment = ""
                if self.url:
                    self.url = self.url.split("#")[0]
                try:
                    self.workspace.discard(previous)
                except (OSError, ValueError) as error:
                    print(f"Could not retire the previous recording. {error}", file=sys.stderr)
                return self.status()
        finally:
            with self.save_lock:
                if self.ticket == ticket:
                    self.starting, self.ticket = False, secrets.token_hex(16)
            self.notify_window()

    def flag(self, report):
        """Keep a flagged moment: save the game or standalone play, write a record, file a GitHub issue."""
        raw_report = report
        report = threejs_flags.clean(raw_report)
        picture = raw_report.get("picture")
        if picture is not None:
            picture = threejs_reports.picture_bytes(picture)
        report_id = raw_report.get("id")
        if report_id is not None and not (isinstance(report_id, str) and re.fullmatch(r"[0-9a-f-]{8,64}", report_id)):
            raise threejs_flags.FlagError("The report is not in the expected form.")
        game = raw_report.get("game")
        folder = SAVED / PLAY_REPORTS_DIR
        with threejs_flags.sending(folder):
            path, record = threejs_flags.find_record(folder, report_id) if report_id else (None, None)
            if not record:
                with self.save_lock:
                    if not self.meta:
                        raise LaunchError("There is no game to flag yet.")
                    if self.starting:
                        raise LaunchError("Wait for the new game before flagging a play.")
                    here = game is None or isinstance(game, dict) and game.get("id") == self.id
                    meta, commit = (self.meta, self.commit) if here else threejs_flags.clean_game(game)
                    if not report["play"] and meta.get("source_label"):
                        report["play_label"] = meta["source_label"]
                    report["play"] += meta.get("play_offset", 0)
                    if report["play"] >= 100000:
                        raise threejs_flags.FlagError("The saved play position is invalid.")
                    # Seed-only games normally keep the whole save. An offline report
                    # that outlived the game carries its own copy of the moment.
                    source = raw_report if here and not self.source_play else raw_report.get("fallback", raw_report)
                    archive = threejs_flags.clean_play_archive(source, report, meta, commit=commit)
                    path, record = self.keep_report(report, picture, archive, meta, commit, here, report_id)
            threejs_flags.send_record(path, record, root=ROOT, env=tool_env(), add_picture=add_picture)
        result = {"issue": record["issue"], "problem": record["issue_problem"], "record": str(path),
                  "saved": record["saved_game"], "picture": record["picture_url"]}
        if record.get("play_archive"):
            result["play_archive"] = record["play_archive"]
        return result

    def keep_report(self, report, picture, archive, meta, commit, here, report_id):
        """Keep the report under save_lock. Sending it to GitHub needs no game lock."""
        whole = here and "league" not in report
        if whole and not self.saved_path and self.replay and self.replay.is_file():
            self.saved_path = save_game(meta, self.replay, self.viewer, "Flagged: " + report["note"])
            self.saved_by_flag = True
        saved = self.saved_path.name if whole and self.saved_path else None
        if whole and self.source_play:
            saved = self.source_play.get("saved_game")
        play_archive = save_play_archive(archive, self.viewer).name if archive else None
        link = threejs_flags.hash_link(report)
        issue_meta = dict(meta, seed=archive["meta"]["seed"]) if archive else meta
        commit = archive["meta"]["game_commit"] if archive else commit
        record = dict(report, seed=issue_meta.get("seed"), mode=meta.get("mode"), inning=meta.get("inning"),
                      half=meta.get("half"), game_commit=commit, saved_game=saved, viewer_link=link,
                      flagged_at=time.strftime("%Y-%m-%dT%H:%M:%S%z"), issue=None, issue_problem=None,
                      issue_title=threejs_flags.title(report, issue_meta),
                      issue_body=threejs_flags.body(report, issue_meta, commit=commit, saved=saved, hash_link=link,
                                                    archive=play_archive),
                      picture_url=None)
        if "league" not in report:
            for key in ("away", "home", "codes"):
                if issue_meta.get(key) is not None:
                    record[key] = issue_meta[key]
        if report_id:
            record["report_id"] = report_id
        if archive is not None:
            record["play_archive"] = play_archive
            record["archive_link"] = archive["meta"]["archive_link"]
            if archive["meta"].get("walk_back"):
                record["walk_back"] = True
            for key in ("matchup", "day", "players", "substitutions"):
                if key in archive["meta"]:
                    record[key] = archive["meta"][key]
        path = threejs_flags.write_record(SAVED / PLAY_REPORTS_DIR, record)
        if picture:
            # Keep the picture beside the record, so that it can be sent later too.
            picture_path = path.with_suffix("." + picture[1])
            picture_path.write_bytes(picture[0])
            record["picture_file"] = picture_path.name
            threejs_flags.update_record(path, record)
        return path, record

    def start_work(self):
        self.workspace = Workspace(STATE / "threejs-sessions")
        self.work = self.workspace.path

    def stop(self):
        self.cancel()
        self.fragment = ""
        server, self.server = self.server, None
        if server:
            server.shutdown()
            server.server_close()
        self.league_jobs.wait()
        with self.save_lock:
            if self.workspace:
                self.workspace.close()  # A later launch can clean up once this process is gone.
                self.workspace = None


def add_picture(number, raw):
    return threejs_reports.add_picture(number, base64.b64encode(raw).decode(), "", root=ROOT, env=tool_env())


def send_waiting_reports():
    """Send the reports that are still on this laptop only. Stops when GitHub does not take one."""
    try:
        for _, url, _ in threejs_flags.send_waiting(SAVED / PLAY_REPORTS_DIR, root=ROOT, env=tool_env(),
                                                    add_picture=add_picture):
            if not url:
                return
    except Exception as error:  # The game goes on. They wait for the next one.
        print(f"The waiting play reports were not sent. {error}", file=sys.stderr)


# ---------------------------------------------------------------- terminal mode

def main_cli(argv):
    import argparse
    parser = argparse.ArgumentParser(prog="threejs_launcher.py")
    parser.add_argument("--serve", nargs="?", const="", metavar="SEED")
    parser.add_argument("--inning", metavar="N")
    parser.add_argument("--half", default="both")
    parser.add_argument("--whole-game", action="store_true")
    parser.add_argument("--teams", nargs=2, type=int, metavar=("AWAY", "HOME"))
    parser.add_argument("--save", metavar="NOTE")
    parser.add_argument("--no-update", action="store_true")
    parser.add_argument("--open", action="store_true", help="open the default browser")
    parser.add_argument("--list-saved", action="store_true")
    parser.add_argument("--open-saved", metavar="NAME")
    parser.add_argument("--list-saved-plays", action="store_true")
    parser.add_argument("--open-saved-play", metavar="NAME")
    parser.add_argument("--resimulate", action="store_true")
    parser.add_argument("--send-reports", action="store_true",
                        help="send flagged plays that could not reach GitHub at the time")
    args = parser.parse_args(argv)
    if args.teams and args.serve is None:
        parser.error("--teams can only be used with --serve")
    if args.send_reports:
        failed = 0
        for path, url, problem in threejs_flags.send_waiting(SAVED / PLAY_REPORTS_DIR, root=ROOT, env=tool_env(),
                                                             add_picture=add_picture):
            print(f"{path.name}\t{problem or url}", flush=True)
            failed += bool(problem or not url)
        return 1 if failed else 0
    if args.list_saved:
        for game in list_saved():
            print(f"{game['path'].name}\t{saved_title(game)}\t{describe(game)}")
        return 0
    if args.list_saved_plays:
        for play in list_saved_plays():
            print(f"{play['name']}\t{saved_play_title(play)}\t{describe_saved_play(play)}")
        return 0
    session = Session(progress=lambda m: print(m, flush=True), open_browser=args.open)
    session.port = TERMINAL_PORT
    waiting = False

    def terminate(*_):
        # During startup let run() reap the group, even if interrupted inside Popen.
        session.cancel()
        if waiting:
            raise Cancelled()

    for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
        signal.signal(sig, terminate)
    try:
        if args.serve is not None:
            if not args.no_update:
                message = update()
                if session.cancelled.is_set():
                    raise Cancelled()
                if message == UPDATED:
                    restart_launcher(argv)
                print(message, flush=True)
            mode = WHOLE if args.whole_game else INNING if args.inning else REEL
            if mode != REEL and not inning_supported():
                raise LaunchError("This version of the game can only show the play reel.")
            if args.teams:
                session.new_game(args.serve, mode, args.inning or 1, args.half, away=args.teams[0], home=args.teams[1])
            else:
                session.new_game(args.serve, mode, args.inning or 1, args.half)
        elif args.open_saved:
            match = [g for g in list_saved() if g["path"].name == args.open_saved]
            if not match:
                raise LaunchError(f"Saved game {args.open_saved!r} is missing, unreadable or damaged.")
            session.open_saved(match[0], args.resimulate)
        elif args.open_saved_play is not None:
            match = [p for p in list_saved_plays() if p["name"] == args.open_saved_play]
            if not match:
                raise LaunchError(f"Saved play {args.open_saved_play!r} is missing, unreadable or damaged.")
            session.open_saved_play(match[0], args.resimulate)
        else:
            parser.error("choose --serve, --list-saved, --open-saved, --list-saved-plays or --open-saved-play")
        if args.save is not None:
            print(f"SAVED {session.save(args.save)}", flush=True)
        waiting = True
        if not session.cancelled.is_set():
            print(f"URL {session.url}", flush=True)
            Thread(target=send_waiting_reports, daemon=True).start()
            sys.stdin.read()  # Run until the terminal or the parent closes the pipe.
    except Cancelled:
        pass
    except (LaunchError, ValueError, OSError) as error:
        print(f"ERROR {error}", file=sys.stderr, flush=True)
        return 1
    finally:
        waiting = False
        session.stop()
    return 0


# ---------------------------------------------------------------- window

def main_gui():
    try:
        return _run_gui()
    except LaunchError as error:
        print(error, file=sys.stderr)
        return 1
    except Exception as error:
        print(f"Couldn't open the baseball window. Check that GTK 4 and libadwaita are installed. {error}",
              file=sys.stderr)
        return 1


def _run_gui():
    import gi
    gi.require_version("Adw", "1")
    gi.require_version("Gtk", "4.0")
    gi.require_version("Gdk", "4.0")
    from gi.repository import Adw, Gdk, GLib, Gtk

    if not Gtk.init_check() or Gdk.Display.get_default() is None:
        print("Couldn't open the baseball window. Start it from a graphical desktop.", file=sys.stderr)
        return 1

    os.environ["PATH"] = tool_env()["PATH"]
    app = Adw.Application(application_id="org.baseball.ThreeJsLauncher")

    # Exceptions raised in GTK signals don't propagate through app.run().
    failed = False
    restart = False

    def guarded(callback):
        def invoke(*args):
            nonlocal failed
            try:
                return callback(*args)
            except Exception as error:
                failed = True
                print(f"Couldn't display the baseball window. {error}", file=sys.stderr)
                app.quit()
                return False
        return invoke

    def create_window(app):
        window = Adw.ApplicationWindow(application=app, title="3D Baseball (Three.js)", default_width=420,
                                       resizable=False)
        view = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        view.append(Adw.HeaderBar())
        window.set_content(view)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16, margin_top=8, margin_bottom=24,
                      margin_start=24, margin_end=24)
        view.append(box)
        box.append(Gtk.Image.new_from_file(str(ROOT / "bin/icon.svg")))
        box.get_last_child().set_pixel_size(64)
        status = Gtk.Label(wrap=True, max_width_chars=44, justify=Gtk.Justification.CENTER)
        spinner = Gtk.Spinner()
        box.append(spinner)
        box.append(status)

        def field(title, widget):
            row = Adw.ActionRow(title=title)
            widget.set_valign(Gtk.Align.CENTER)
            row.add_suffix(widget)
            row.set_activatable_widget(widget)
            return row

        # New game
        menu = Adw.PreferencesGroup()
        seed = Gtk.Entry(placeholder_text="Blank for a new random game")
        seed.set_input_purpose(Gtk.InputPurpose.DIGITS)
        seed.set_hexpand(True)
        watch = Adw.ComboRow(title="Watch", model=Gtk.StringList.new(
            ["Play reel (six plays)", "An inning", "Whole game"]))
        inning = Gtk.SpinButton.new_with_range(1, MAX_INNING, 1)
        inning_row = field("Inning", inning)
        half = Adw.ComboRow(title="Half", model=Gtk.StringList.new(["Both halves", "Top", "Bottom"]))
        for row in (field("Seed", seed), watch, inning_row, half):
            menu.add(row)
        box.append(menu)
        start_button = Gtk.Button(label="Watch a new game")
        start_button.add_css_class("suggested-action")
        start_button.add_css_class("pill")
        box.append(start_button)
        saved_button = Gtk.Button(label="Open a saved game…")
        saved_button.add_css_class("pill")
        box.append(saved_button)
        saved_plays_button = Gtk.Button(label="Open a saved play…")
        saved_plays_button.add_css_class("pill")
        box.append(saved_plays_button)

        # Saved games
        saved_scroll = Gtk.ScrolledWindow(min_content_height=220, max_content_height=320,
                                          propagate_natural_height=True)
        box.append(saved_scroll)
        back_button = Gtk.Button(label="Back")
        back_button.add_css_class("pill")
        box.append(back_button)

        # Game open
        playing = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        url_label = Gtk.Label(wrap=True, selectable=True)
        again_button = Gtk.Button(label="Open in the browser again")
        again_button.add_css_class("pill")
        save_group = Adw.PreferencesGroup()
        note = Gtk.Entry(placeholder_text="What to look for", hexpand=True)
        save_group.add(field("Note", note))
        save_button = Gtk.Button(label="Save exhibition")
        save_button.add_css_class("pill")
        confirm_save = Gtk.Button(label="Save")
        confirm_save.add_css_class("suggested-action")
        confirm_save.add_css_class("pill")
        stop_button = Gtk.Button(label="Stop and close")
        stop_button.add_css_class("destructive-action")
        stop_button.add_css_class("pill")
        for widget in (url_label, again_button, save_button, save_group, confirm_save, stop_button):
            playing.append(widget)
        box.append(playing)

        state = {"session": None, "notice": "", "inning": False}

        def show(name):
            is_menu, is_saved, is_busy, is_playing = (name == "menu", name == "saved", name == "busy", name == "playing")
            menu.set_visible(is_menu)
            start_button.set_visible(is_menu)
            saved_button.set_visible(is_menu)
            saved_plays_button.set_visible(is_menu)
            saved_scroll.set_visible(is_saved)
            back_button.set_visible(is_saved)
            playing.set_visible(is_playing)
            save_group.set_visible(False)
            confirm_save.set_visible(False)
            spinner.set_visible(is_busy)
            if is_busy:
                spinner.start()
            else:
                spinner.stop()

        def select(*_):
            has_inning = state["inning"]
            watch.set_visible(has_inning)
            index = watch.get_selected() if has_inning else 0
            inning_row.set_visible(index == 1)
            half.set_visible(index == 1)

        def post(callback, *args):
            def dispatch():
                if not state.get("closed"):
                    callback(*args)
                return False
            GLib.idle_add(guarded(dispatch))

        def say(message):
            post(status.set_text, message)

        def worker(task, done):
            def run():
                try:
                    result = task()
                except Cancelled:
                    return
                except (LaunchError, ValueError, OSError) as error:
                    post(done, None, str(error))
                except Exception as error:  # Never leave the window stuck on a spinner.
                    print(error, file=sys.stderr)
                    post(done, None, f"Something unexpected went wrong. {error}")
                else:
                    post(done, result, "")
            state["worker"] = Thread(target=run, daemon=True)
            state["worker"].start()

        def to_menu(message=""):
            state["session"] = None
            status.set_text(message or state["notice"])
            select()
            show("menu")
            window.present()

        def started(url, error):
            session = state["session"]
            if error:
                session.stop()
                to_menu(error)
                return
            status.set_text("Your game is open in the browser. Close this window to stop it.")
            url_label.set_text(url)
            show("playing")
            Thread(target=send_waiting_reports, daemon=True).start()
            state["game_id"] = session.id
            for widget in (save_button, save_group, confirm_save):
                widget.set_sensitive(not session.starting)
            save_button.set_visible(session.saved_path is None)  # A game opened from a save is already saved.

        def game_changed(session):
            if state["session"] is not session:
                return
            with session.save_lock:
                starting = session.starting
                unsaved = session.saved_path is None
                changed = state["game_id"] != session.id
                state["game_id"] = session.id
            for widget in (save_button, save_group, confirm_save):
                widget.set_sensitive(not starting)
            if not changed:
                return
            save_group.set_visible(False)
            confirm_save.set_visible(False)
            note.set_text("")
            save_button.set_visible(unsaved)
            url_label.set_text(session.url)
            status.set_text("Your game is open in the browser. Close this window to stop it.")

        def begin(session, task):
            state["session"] = session
            session.on_game_change = lambda: post(game_changed, session)
            show("busy")
            worker(task, started)

        def start(*_):
            try:
                text = parse_seed(seed.get_text())
                index = watch.get_selected() if state["inning"] else 0
                inning_value = int(inning.get_value())
                half_value = HALVES[half.get_selected()]
            except ValueError as error:
                status.set_text(str(error))
                return
            session = Session(progress=say)
            session.port = WINDOW_PORT
            begin(session, lambda: session.new_game(text, index, inning_value, half_value))

        def open_saved(game, resimulate):
            session = Session(progress=say)
            session.port = WINDOW_PORT
            begin(session, lambda: session.open_saved(game, resimulate))

        def show_saved(*_):
            show("busy")
            status.set_text("Checking saved games…")
            worker(list_saved, display_saved)

        def display_saved(games, error):
            if error:
                to_menu(error)
                return
            saved_group = Adw.PreferencesGroup(title="Saved games")
            saved_scroll.set_child(saved_group)
            status.set_text("" if games else "No saved games yet. Watch a game and choose Save exhibition.")
            for game in games:
                row = Adw.ExpanderRow(title=GLib.markup_escape_text(saved_title(game)),
                                      subtitle=GLib.markup_escape_text(describe(game)))
                for label, hint, redo in (
                        ("Open exactly as it was saved", "Uses the saved replay and the viewer it ran in", False),
                        ("Re-simulate with today's code", "Plays the same seed again; it may differ", True)):
                    choice = Adw.ActionRow(title=label, subtitle=hint, activatable=True)
                    choice.add_suffix(Gtk.Image(icon_name="go-next-symbolic"))
                    choice.connect("activated", guarded(lambda _r, g=game, r=redo: open_saved(g, r)))
                    row.add_row(choice)
                saved_group.add(row)
            show("saved")

        def open_saved_play(play, resimulate):
            session = Session(progress=say)
            session.port = WINDOW_PORT
            begin(session, lambda: session.open_saved_play(play, resimulate))

        def show_saved_plays(*_):
            show("busy")
            status.set_text("Checking saved plays…")
            worker(list_saved_plays, display_saved_plays)

        def display_saved_plays(plays, error):
            if error:
                to_menu(error)
                return
            plays_group = Adw.PreferencesGroup(title="Saved plays")
            saved_scroll.set_child(plays_group)
            status.set_text("" if plays else "No saved plays yet. Press Flag play while watching to save a moment.")
            for play in plays:
                row = Adw.ExpanderRow(title=GLib.markup_escape_text(saved_play_title(play)),
                                      subtitle=GLib.markup_escape_text(describe_saved_play(play)))
                if play.get("league") and not play.get("has_play_archive"):
                    info = Adw.ActionRow(
                        title="No recording" if threejs_flags.league_game(play["league"])[0]
                        else "Open from the League Hub",
                        subtitle=GLib.markup_escape_text(play["saved_game_error"]),
                        activatable=False,
                    )
                    row.add_row(info)
                else:
                    if play.get("has_play_archive") or play.get("has_saved_game"):
                        exact = Adw.ActionRow(
                            title="Open at this exact moment",
                            subtitle=(
                                "Uses the standalone saved play (no league file needed)"
                                if play.get("has_play_archive")
                                else "Uses the saved replay and the viewer it ran in"
                            ),
                            activatable=True,
                        )
                        exact.add_suffix(Gtk.Image(icon_name="go-next-symbolic"))
                        exact.connect("activated", guarded(lambda _r, p=play: open_saved_play(p, False)))
                        row.add_row(exact)
                    elif play.get("saved_game_error"):
                        row.add_row(Adw.ActionRow(
                            title="Saved replay unavailable",
                            subtitle=GLib.markup_escape_text(play["saved_game_error"]),
                            activatable=False,
                        ))
                    if not play.get("league"):
                        resim = Adw.ActionRow(
                            title="Re-simulate with today's code",
                            subtitle="Plays the same seed again and jumps to this play; it may differ",
                            activatable=True,
                        )
                        resim.add_suffix(Gtk.Image(icon_name="go-next-symbolic"))
                        resim.connect("activated", guarded(lambda _r, p=play: open_saved_play(p, True)))
                        row.add_row(resim)
                plays_group.add(row)
            show("saved")

        def again(*_):
            session = state["session"]
            try:
                session.open()
            except LaunchError as error:
                status.set_text(str(error))

        def ask_note(*_):
            state["save_for"] = state["game_id"]
            save_group.set_visible(True)
            confirm_save.set_visible(True)
            save_button.set_visible(False)
            note.grab_focus()

        def do_save(*_):
            session = state["session"]
            try:
                path = session.save(note.get_text(), state["save_for"])
            except (LaunchError, OSError) as error:
                status.set_text(f"Couldn't save the game. {error}")
                return
            save_group.set_visible(False)
            confirm_save.set_visible(False)
            status.set_text(f"Saved in {path.parent}. Close this window to stop the game.")

        def stop(*_):
            session = state["session"]
            if session:
                session.stop()
            to_menu()

        def closing(*_):
            if state.get("closed"):
                return False
            state["closed"] = True
            session = state["session"]
            if session:
                session.cancel()
                state["worker"].join()  # Never delete files underneath the build.
                session.stop()
            return False

        def ready(message, error):
            nonlocal restart
            if not error and message == UPDATED:
                # Run on the main thread and release the GTK application
                # registration before starting the updated window.
                restart = True
                app.quit()
                return False
            message = error or message
            state["notice"] = message
            state["inning"] = inning_supported()
            to_menu(message)
            return False

        start_button.connect("clicked", guarded(start))
        saved_button.connect("clicked", guarded(show_saved))
        saved_plays_button.connect("clicked", guarded(show_saved_plays))
        back_button.connect("clicked", guarded(lambda *_: to_menu()))
        again_button.connect("clicked", guarded(again))
        save_button.connect("clicked", guarded(ask_note))
        confirm_save.connect("clicked", guarded(do_save))
        stop_button.connect("clicked", guarded(stop))
        note.connect("activate", guarded(do_save))
        watch.connect("notify::selected", guarded(select))
        window.connect("close-request", guarded(closing))
        app.connect("shutdown", guarded(closing))
        select()
        show("busy")
        status.set_text("Checking for updates…")
        window.present()
        worker(update, ready)

    def activate(app):
        windows = app.get_windows()
        if windows:
            windows[0].present()
        else:
            create_window(app)

    def stop_all(*_):
        for window in app.get_windows():
            window.close()
        app.quit()

    app.connect("activate", guarded(activate))
    try:
        from gi.repository import GLibUnix
        add_signal = GLibUnix.signal_add
    except (ImportError, AttributeError, ValueError):  # Older PyGObject
        add_signal = getattr(GLib, "unix_signal_add", None)
    for number in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        if add_signal:
            try:
                add_signal(GLib.PRIORITY_DEFAULT, number, guarded(stop_all))
                continue
            except (TypeError, ValueError):
                pass
        signal.signal(number, lambda *_: GLib.idle_add(guarded(stop_all)))
    result = app.run([sys.argv[0]])
    if restart and not failed:
        restart_launcher([])
    return 1 if failed else result


if __name__ == "__main__":
    sys.exit(main_cli(sys.argv[1:]) if len(sys.argv) > 1 else main_gui())
