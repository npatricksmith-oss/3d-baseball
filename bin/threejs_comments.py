"""Saved single-play review comments for the Three.js viewer."""
import base64
import fcntl
import hashlib
import json
import math
import os
from pathlib import Path
import re
import stat
import tempfile
import time

from threejs_files import create, directory, publish, read_file

COMMENT_VERSION = 1
MAX_BODY_BYTES = 8 * 1024 * 1024
MAX_SNAPSHOT_BYTES = 4 * 1024 * 1024
MAX_COMMENT_CHARS = 2000
MAX_PLAY_DURATION = 180.0
PNG_HEADER = b"\x89PNG\r\n\x1a\n"
HEX64 = re.compile(r"[0-9a-f]{64}")
DIGITS = re.compile(r"[0-9]{1,20}")

# Matches <select id="view"> options in threejs/index.html.
CAMERAS = (
    "broadcast",
    "game",
    "duel",
    "side",
    "portrait",
    "runner",
    "pitcher",
    "catcher",
    "fielder",
    "receiver",
    "plate",
    "follow",
    "field",
)
SPEEDS = (".25", ".5", "0.25", "0.5", "1", "2", "3", "4", "5", "10")


class CommentError(Exception):
    """Plain-words validation or storage error."""


def default_folder():
    override = os.getenv("BB_PLAY_COMMENTS")
    if override:
        return Path(override)
    saved = Path(os.getenv("BB_SAVED_GAMES", Path.home() / "3D Baseball Saved Games"))
    return saved / "comments"


def _reject_constant(token):
    raise ValueError(f"Non-finite JSON value: {token}")


def _parse_json(raw):
    return json.loads(raw, parse_constant=_reject_constant)


def _is_int(value):
    return type(value) is int


def _is_finite_number(value):
    return type(value) in (int, float) and math.isfinite(value)


def _clean_text(text, *, required=True, label="Comment"):
    if type(text) is not str:
        raise CommentError(f"{label} must be text.")
    try:
        text.encode("utf-8")
    except UnicodeEncodeError as error:
        raise CommentError(f"{label} contains invalid text.") from error
    cleaned = text.strip()
    if required and not cleaned:
        raise CommentError(f"Write a short {label.lower()} before saving.")
    if len(cleaned) > MAX_COMMENT_CHARS:
        raise CommentError(f"{label} is too long (maximum {MAX_COMMENT_CHARS} characters).")
    return cleaned


def _slug(text, limit=40):
    return re.sub(r"[^A-Za-z0-9]+", "-", text).strip("-")[:limit].strip("-")


def _valid_id(comment_id):
    return (
        isinstance(comment_id, str)
        and bool(comment_id)
        and not comment_id.startswith(".")
        and "/" not in comment_id
        and "\\" not in comment_id
        and "\0" not in comment_id
        and comment_id not in (".", "..")
    )


def _decode_snapshot(data_url):
    if data_url is None or data_url == "":
        return None
    if type(data_url) is not str or not data_url.startswith("data:image/png;base64,"):
        raise CommentError("The screenshot attachment must be a PNG image.")
    encoded = data_url.removeprefix("data:image/png;base64,")
    try:
        raw = base64.b64decode(encoded, validate=True)
    except ValueError as error:
        raise CommentError("The screenshot attachment could not be read.") from error
    if not raw.startswith(PNG_HEADER) or len(raw) > MAX_SNAPSHOT_BYTES:
        raise CommentError("The screenshot attachment is invalid or too large.")
    return raw


def _validate_seed(seed):
    if seed is None:
        return None
    if type(seed) is not str or not DIGITS.fullmatch(seed) or int(seed) >= 2**64:
        raise CommentError("The replay has an invalid seed.")
    return str(int(seed))


def _validate_codes(codes):
    if codes is None:
        return None
    if (
        type(codes) is not list
        or len(codes) != 2
        or any(type(code) is not str or not code.strip() or len(code) > 16 for code in codes)
    ):
        raise CommentError("The replay has invalid team codes.")
    return [code.strip() for code in codes]


def _validate_replay(replay):
    if type(replay) is not dict:
        raise CommentError("Missing replay recording for this play.")
    plays = replay.get("plays")
    if type(plays) is not list or len(plays) != 1 or type(plays[0]) is not dict:
        raise CommentError("A play comment must contain exactly one recorded play.")
    play = plays[0]
    index = play.get("index")
    summary = play.get("summary")
    duration = play.get("duration")
    if not _is_int(index) or index < 0:
        raise CommentError("The recorded play is missing a valid play number.")
    if type(summary) is not str or not summary.strip():
        raise CommentError("The recorded play is missing its summary.")
    try:
        summary.encode("utf-8")
    except UnicodeEncodeError as error:
        raise CommentError("The recorded play summary contains invalid text.") from error
    if not _is_finite_number(duration) or not (0.0 < float(duration) <= MAX_PLAY_DURATION):
        raise CommentError("The recorded play has an invalid duration.")
    if type(play.get("actors")) is not list or type(play.get("ball")) is not list:
        raise CommentError("The recorded play is missing player or ball motion.")
    delivery_start = play.get("deliveryStart")
    if delivery_start is not None and not _is_finite_number(delivery_start):
        raise CommentError("The recorded play has an invalid start time.")
    seed = _validate_seed(replay.get("seed"))
    day = replay.get("day")
    if day is not None and (not _is_int(day) or day < 0):
        raise CommentError("The replay has an invalid league day.")
    _validate_codes(replay.get("codes"))
    return play, seed, day


def _validate_league(league):
    if league is None:
        return None
    if type(league) is not dict:
        raise CommentError("League details must be an object.")
    cleaned = {}
    if league.get("day") is not None:
        if not _is_int(league["day"]) or league["day"] < 0:
            raise CommentError("League day must be a whole number.")
        cleaned["day"] = league["day"]
    if league.get("game") is not None:
        if not _is_int(league["game"]) or league["game"] < 0:
            raise CommentError("League game id must be a whole number.")
        cleaned["game"] = league["game"]
    if league.get("away") is not None:
        if not _is_int(league["away"]) or league["away"] < 0:
            raise CommentError("League away club id must be a whole number.")
        cleaned["away"] = league["away"]
    if league.get("home") is not None:
        if not _is_int(league["home"]) or league["home"] < 0:
            raise CommentError("League home club id must be a whole number.")
        cleaned["home"] = league["home"]
    if league.get("codes") is not None:
        cleaned["codes"] = _validate_codes(league["codes"])
    if league.get("name") is not None:
        name = _clean_text(league["name"], required=False, label="League name")
        if name:
            cleaned["name"] = name[:80]
    return cleaned or None


def _folder_label(seed, day, play_index, comment):
    parts = []
    if day is not None:
        parts.append(f"day {day}")
    if seed is not None:
        parts.append(f"seed {seed}")
    parts.append(f"play {play_index}")
    slug = _slug(comment)
    suffix = f" - {slug}" if slug else ""
    return " ".join(parts) + suffix


def _verify_file(entry, filename, expected_size, expected_sha256):
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    with os.fdopen(os.open(filename, flags, dir_fd=entry), "rb") as handle:
        info = os.fstat(handle.fileno())
        if not stat.S_ISREG(info.st_mode) or info.st_size != expected_size:
            raise CommentError(f"{filename} has changed or is damaged.")
        data = handle.read()
    if hashlib.sha256(data).hexdigest() != expected_sha256:
        raise CommentError(f"{filename} failed its integrity check.")
    return data


def _valid_meta(meta):
    if type(meta) is not dict:
        return False
    types = {
        "version": int,
        "id": str,
        "status": str,
        "comment": str,
        "camera": str,
        "created_at": str,
        "game_commit": str,
        "play_index": int,
        "summary": str,
        "replay_size": int,
        "replay_sha256": str,
        "has_snapshot": bool,
    }
    if any(key not in meta or type(meta[key]) is not kind for key, kind in types.items()):
        return False
    if meta["version"] != COMMENT_VERSION or meta["status"] not in ("open", "resolved"):
        return False
    if meta["camera"] not in CAMERAS or not _is_finite_number(meta.get("time")):
        return False
    if not _is_finite_number(meta.get("duration")) or float(meta["duration"]) <= 0.0:
        return False
    if meta["replay_size"] <= 0 or not HEX64.fullmatch(meta["replay_sha256"]):
        return False
    if meta["has_snapshot"]:
        if (
            not _is_int(meta.get("snapshot_size"))
            or meta["snapshot_size"] <= 0
            or type(meta.get("snapshot_sha256")) is not str
            or not HEX64.fullmatch(meta["snapshot_sha256"])
        ):
            return False
    try:
        time.strptime(meta["created_at"], "%Y-%m-%dT%H:%M:%S%z")
        meta["comment"].encode("utf-8")
        meta["summary"].encode("utf-8")
    except (ValueError, UnicodeEncodeError):
        return False
    return True


def save_comment(payload, folder=None, game_commit=""):
    """Save one play, clock time, camera, comment, and optional frame PNG atomically."""
    if type(payload) is not dict:
        raise CommentError("Invalid comment request.")
    comment = _clean_text(payload.get("comment"))
    camera = payload.get("camera")
    if type(camera) is not str or camera not in CAMERAS:
        raise CommentError("Choose a valid camera angle.")
    play, seed, day = _validate_replay(payload.get("replay"))
    clock_time = payload.get("time")
    duration = float(play["duration"])
    if not _is_finite_number(clock_time):
        raise CommentError("Missing clock time for this play.")
    clock_time = float(clock_time)
    if clock_time < -10.0 or clock_time > duration + 1.0:
        raise CommentError("The clock time is outside this play.")
    speed = payload.get("speed")
    if speed is not None:
        speed = str(speed)
        if speed not in SPEEDS:
            raise CommentError("Invalid playback speed.")
    league = _validate_league(payload.get("league"))
    snapshot = _decode_snapshot(payload.get("snapshot"))
    replay_bytes = json.dumps(payload["replay"], ensure_ascii=False, allow_nan=False).encode("utf-8")
    replay_hash = hashlib.sha256(replay_bytes).hexdigest()

    now = time.localtime()
    stamp = time.strftime("%Y-%m-%d %H%M%S", now)
    base_name = f"{stamp} {_folder_label(seed, day, play['index'], comment)}"
    root = Path(folder or default_folder())
    root.mkdir(parents=True, exist_ok=True)
    with directory(root) as parent:
        temporary = Path(tempfile.mkdtemp(prefix=".saving-", dir=root)).name
        with directory(temporary, parent) as work:
            with create(work, "replay.json") as output:
                output.write(replay_bytes)
            snapshot_meta = {}
            if snapshot is not None:
                with create(work, "snapshot.png") as output:
                    output.write(snapshot)
                snapshot_meta = {
                    "snapshot_size": len(snapshot),
                    "snapshot_sha256": hashlib.sha256(snapshot).hexdigest(),
                }
            count = 1
            while True:
                final = base_name if count == 1 else f"{base_name} ({count})"
                record = {
                    "version": COMMENT_VERSION,
                    "id": final,
                    "status": "open",
                    "comment": comment,
                    "time": clock_time,
                    "camera": camera,
                    "speed": speed,
                    "created_at": time.strftime("%Y-%m-%dT%H:%M:%S%z", now),
                    "game_commit": str(game_commit or ""),
                    "play_index": play["index"],
                    "summary": play["summary"],
                    "duration": duration,
                    "seed": seed,
                    "league": league,
                    "replay_size": len(replay_bytes),
                    "replay_sha256": replay_hash,
                    "has_snapshot": snapshot is not None,
                    **snapshot_meta,
                }
                if not os.path.samestat(
                    os.fstat(work), os.stat(temporary, dir_fd=parent, follow_symlinks=False)
                ):
                    raise OSError("The temporary comment folder was replaced.")
                meta_bytes = (json.dumps(record, indent=2, ensure_ascii=False, allow_nan=False) + "\n").encode("utf-8")
                temp_meta = f".comment-{count}.json"
                with create(work, temp_meta) as output:
                    output.write(meta_bytes)
                os.replace(temp_meta, "comment.json", src_dir_fd=work, dst_dir_fd=work)
                try:
                    publish(parent, temporary, final)
                    return dict(record, path=root / final)
                except FileExistsError:
                    count += 1


def load_comment(comment_id, folder=None):
    """Read and verify one saved play comment by folder name."""
    if not _valid_id(comment_id):
        raise CommentError(f"Invalid comment id: {comment_id!r}")
    root = Path(folder or default_folder())
    try:
        with directory(root) as parent, directory(comment_id, parent) as entry:
            meta = _parse_json(read_file(entry, "comment.json"))
            if not _valid_meta(meta):
                raise CommentError(f"Comment {comment_id!r} has damaged metadata.")
            _verify_file(entry, "replay.json", meta["replay_size"], meta["replay_sha256"])
            if meta["has_snapshot"]:
                _verify_file(entry, "snapshot.png", meta["snapshot_size"], meta["snapshot_sha256"])
    except FileNotFoundError as error:
        raise CommentError(f"Comment {comment_id!r} was not found.") from error
    except (OSError, ValueError, TypeError, RecursionError, OverflowError) as error:
        raise CommentError(f"Comment {comment_id!r} could not be read.") from error
    path = root / comment_id
    result = dict(meta, id=comment_id, path=path, replay_path=path / "replay.json")
    if meta["has_snapshot"]:
        result["snapshot_path"] = path / "snapshot.png"
    return result


def list_comments(folder=None, *, include_closed=False):
    """Newest first. Unreadable or damaged comment folders are skipped."""
    root = Path(folder or default_folder())
    items = []
    try:
        entries = list(root.iterdir())
    except OSError:
        return items
    for path in entries:
        if not _valid_id(path.name):
            continue
        try:
            item = load_comment(path.name, folder=root)
        except CommentError:
            continue
        if include_closed or item["status"] == "open":
            items.append(item)
    items.sort(key=lambda item: (item["created_at"], item["id"]), reverse=True)
    return items


def resolve_comment(comment_id, note="", folder=None):
    """Mark a comment resolved without altering the saved play recording."""
    if not _valid_id(comment_id):
        raise CommentError(f"Invalid comment id: {comment_id!r}")
    resolution = _clean_text(note, required=False, label="Resolution note")
    root = Path(folder or default_folder())
    try:
        with directory(root) as parent, directory(comment_id, parent) as entry:
            fcntl.flock(entry, fcntl.LOCK_EX)
            meta = _parse_json(read_file(entry, "comment.json"))
            if not _valid_meta(meta):
                raise CommentError(f"Comment {comment_id!r} has damaged metadata.")
            _verify_file(entry, "replay.json", meta["replay_size"], meta["replay_sha256"])
            updated = dict(
                meta,
                id=comment_id,
                status="resolved",
                resolved_at=time.strftime("%Y-%m-%dT%H:%M:%S%z", time.localtime()),
                resolution=resolution,
            )
            raw = (json.dumps(updated, indent=2, ensure_ascii=False, allow_nan=False) + "\n").encode("utf-8")
            temp_name = f".resolve-{os.getpid()}-{time.monotonic_ns()}.json"
            with create(entry, temp_name) as output:
                output.write(raw)
                output.flush()
                os.fsync(output.fileno())
            os.replace(temp_name, "comment.json", src_dir_fd=entry, dst_dir_fd=entry)
    except FileNotFoundError as error:
        raise CommentError(f"Comment {comment_id!r} was not found.") from error
    except (OSError, ValueError, TypeError, RecursionError, OverflowError) as error:
        raise CommentError(f"Comment {comment_id!r} could not be updated.") from error
    return dict(updated, path=root / comment_id)


def respond(handler, folder=None, game_commit=""):
    """Handle local POST /comment requests from the launcher-served viewer."""
    host = "127.0.0.1:%d" % handler.server.server_port
    headers = handler.headers
    if (
        headers.get("Host") != host
        or headers.get("Origin") != "http://" + host
        or headers.get_content_type() != "application/json"
        or "Transfer-Encoding" in headers
    ):
        handler.send_error(403)
        return
    try:
        length = int(headers.get("Content-Length", "0"))
        if not 0 < length <= MAX_BODY_BYTES:
            raise ValueError("Request size out of range.")
        data = _parse_json(handler.rfile.read(length))
        if type(data) is not dict:
            raise CommentError("Invalid comment request.")
        action = data.get("action")
        if action == "status":
            result = {"ok": True, "open": len(list_comments(folder=folder))}
            status = 200
        elif action == "save":
            saved = save_comment(data, folder=folder, game_commit=game_commit)
            result = {
                "ok": True,
                "id": saved["id"],
                "path": str(saved["path"]),
                "open": len(list_comments(folder=folder)),
            }
            status = 201
        else:
            raise CommentError("Unknown comment action.")
    except CommentError as error:
        result, status = {"error": str(error)}, 400
    except (ValueError, RecursionError):
        result, status = {"error": "Invalid comment data."}, 400
    except OSError:
        result, status = {"error": "Could not save the play comment locally."}, 500
    payload = json.dumps(result).encode("utf-8")
    handler.send_response(status)
    handler.send_header("Content-Type", "application/json")
    handler.send_header("Content-Length", str(len(payload)))
    handler.end_headers()
    handler.wfile.write(payload)
