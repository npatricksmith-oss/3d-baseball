"""Play reports: Nathan flags a moment in the Three.js viewer with a note.

The viewer posts the play and moment to the launcher (`POST /flag`). The launcher
keeps a copy of the game's replay (once per game), writes a small record under
`<saved games>/Play reports/` and files a GitHub issue labelled `play-report` for
the agents. If GitHub can't be reached the local record still stands and says so.
"""
import json
import math
import subprocess
import time
from pathlib import Path

LABEL = "play-report"
LABEL_COLOR = "1d76db"
LABEL_TEXT = "A moment Nathan flagged while watching a game"
CAMERAS = {
    "broadcast": "Broadcast", "game": "Game view", "duel": "Center field", "side": "Batter",
    "portrait": "Batter close-up", "runner": "Lead runner", "pitcher": "Pitcher", "catcher": "Catcher",
    "fielder": "Fielder", "receiver": "Receiver", "plate": "Home plate", "follow": "Follow ball",
    "field": "Infield",
}
MAX_BODY = 8192


class FlagError(Exception):
    """A plain-words reason the report was refused."""


def _text(value, limit, name, required=False):
    if value is None:
        value = ""
    if not isinstance(value, str):
        raise FlagError(f"The {name} must be text.")
    value = value.replace("\r", "").strip()[:limit]
    if required and not value:
        raise FlagError(f"Write a note about the {name} first.")
    return value


def clean(report):
    """Keep only the fields the viewer is expected to send, checked and trimmed."""
    if not isinstance(report, dict):
        raise FlagError("The report is not in the expected form.")
    play = report.get("play")
    moment = report.get("time")
    if not isinstance(play, int) or isinstance(play, bool) or not 0 <= play < 100000:
        raise FlagError("The report does not say which play.")
    if not isinstance(moment, (int, float)) or isinstance(moment, bool) or not math.isfinite(moment):
        raise FlagError("The report does not say which moment.")
    camera = report.get("camera")
    speed = report.get("speed")
    league = report.get("league")
    out = {
        "note": _text(report.get("note"), 4000, "play", required=True),
        "play": play,
        "play_label": _text(report.get("label"), 200, "play label"),
        "time": round(float(moment), 3),
        "camera": camera if camera in CAMERAS else "",
        "speed": speed if speed in (".25", ".5", "1", "2") else "",
    }
    if league is not None:
        if not isinstance(league, dict):
            raise FlagError("The league details are not in the expected form.")
        day = league.get("day")
        out["league"] = {
            "day": day if isinstance(day, int) and not isinstance(day, bool) else None,
            "teams": _text(league.get("teams"), 40, "teams"),
        }
    return out


def _quote(note):
    return "\n".join("> " + line if line else ">" for line in note.splitlines())


def _what(meta):
    mode = meta.get("mode")
    if mode == "whole":
        return "Whole game", "--whole-game"
    if mode == "inning":
        half = meta.get("half") or "both"
        words = f"Inning {meta.get('inning')}" + ("" if half == "both" else f", {half} half")
        return words, f"--inning {meta.get('inning')} --half {half}"
    return "Six-play reel", ""


def title(report, meta):
    first = report["note"].splitlines()[0]
    first = first if len(first) <= 70 else first[:67].rstrip() + "…"
    return f"Play report: {first} (seed {meta.get('seed')}, play {report['play'] + 1})"


def body(report, meta, *, commit, saved, hash_link):
    """Markdown for the issue. Written for an agent reproducing the moment."""
    lines = ["**Nathan's note**", "", _quote(report["note"]), ""]
    rows = [("Seed", f"`{meta.get('seed')}`")]
    league = report.get("league")
    if league:
        rows.append(("Game", f"League game, day {league['day']}, {league['teams']}".strip(", ")))
    else:
        rows.append(("Game", _what(meta)[0]))
    rows += [
        ("Play", f"{report['play_label'] or '?'} (entry {report['play'] + 1} in the viewer's play list)"),
        ("Moment", f"{report['time']:.3f} s on the replay clock"),
    ]
    if report["camera"]:
        rows.append(("Camera", CAMERAS[report["camera"]]
                     + (f", {report['speed']}× speed" if report["speed"] else "")))
    rows.append(("Game code", f"`{commit}`" if commit else "unknown"))
    if saved:
        rows.append(("Saved replay", f"`~/3D Baseball Saved Games/{saved}`"))
    lines += ["| | |", "|---|---|"] + [f"| {k} | {v} |" for k, v in rows] + [""]
    lines += ["**Watch it again**", ""]
    if league:
        lines.append(f"Open the league in the launcher, go to day {league['day']} and choose **Replay in 3D**, "
                     f"then pick the play and add `{hash_link}` to the address.")
    else:
        if saved:
            lines.append(f"- Exactly as Nathan saw it: `bin/threejs_launcher.py --open-saved \"{saved}\" --open`")
        flags = _what(meta)[1]
        lines.append(f"- With today's code: `bin/threejs_launcher.py --serve {meta.get('seed')}"
                     f"{' ' + flags if flags else ''} --no-update --open`"
                     + (f" (the code it was played on is `{commit}`)" if commit else ""))
        lines.append(f"- Then add `{hash_link}` to the viewer's address to jump straight to the moment.")
    lines += ["", "_Filed from the Three.js viewer's **Flag play** button._"]
    text = "\n".join(lines) + "\n"
    return text[:MAX_BODY]


def hash_link(report):
    link = f"#play={report['play'] + 1}&t={report['time']:.3f}"
    return link + (f"&view={report['camera']}" if report["camera"] else "")


def write_record(folder, record):
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    stamp = time.strftime("%Y-%m-%d %H%M%S")
    base = f"{stamp} seed {record['seed']} play {record['play'] + 1}"
    for count in range(1, 1000):
        path = folder / (base + (f" ({count})" if count > 1 else "") + ".json")
        try:
            with open(path, "x", encoding="utf-8") as file:
                file.write(json.dumps(record, indent=2) + "\n")
            return path
        except FileExistsError:
            continue
    raise OSError("Too many play reports in one second.")


def file_issue(issue_title, issue_body, *, root, env, run=None):
    """Return (url, None) or (None, plain-words reason)."""
    run = run or subprocess.run  # Looked up now so tests can stand in for gh.
    def gh(*args, stdin=None):
        return run(["gh", *args], cwd=root, env=env, input=stdin, capture_output=True, text=True, timeout=60)

    try:
        made = gh("issue", "create", "--title", issue_title, "--body-file", "-", "--label", LABEL, stdin=issue_body)
        if made.returncode and "not found" in (made.stderr or "").lower():
            gh("label", "create", LABEL, "--color", LABEL_COLOR, "--description", LABEL_TEXT)
            made = gh("issue", "create", "--title", issue_title, "--body-file", "-", "--label", LABEL,
                      stdin=issue_body)
    except FileNotFoundError:
        return None, "The GitHub command (gh) is not installed."
    except subprocess.TimeoutExpired:
        return None, "GitHub did not answer in time."
    except OSError as error:
        return None, f"Could not run the GitHub command: {error}"
    if made.returncode:
        last = (made.stderr or made.stdout or "").strip().splitlines()
        return None, "GitHub refused the report" + (f": {last[-1]}" if last else ".")
    url = made.stdout.strip().splitlines()[-1] if made.stdout.strip() else ""
    return (url or None), (None if url else "GitHub did not return a link.")


def send_waiting(folder, *, root, env, run=None):
    """File every saved report that never reached GitHub. Yields (path, url, problem)."""
    try:
        paths = sorted(Path(folder).glob("*.json"))
    except OSError:
        return
    for path in paths:
        try:
            record = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        if not isinstance(record, dict) or record.get("issue") or not record.get("issue_body"):
            continue
        url, problem = file_issue(record["issue_title"], record["issue_body"], root=root, env=env, run=run)
        if url:
            record.update(issue=url, issue_problem=None)
            path.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
        yield path, url, problem
