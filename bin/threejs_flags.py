"""Play reports: Nathan flags a moment in the Three.js viewer with a note.

The viewer posts the play and moment to the launcher (`POST /flag`). The launcher
keeps a copy of the game's replay (once per game), writes a small record under
`<saved games>/Play reports/` and files a GitHub issue labelled `play-report` for
the agents. If GitHub can't be reached the local record still stands and says so.
"""
import contextlib
import fcntl
import json
import math
import re
import subprocess
import time
from pathlib import Path

LABEL = "play-report"
LABEL_COLOR = "1d76db"
LABEL_TEXT = "A moment Nathan flagged while watching a game"
CAMERAS = {
    "broadcast": "Broadcast",
    "broadcast-panels": "Broadcast · 3 Panel",
    "action": "Action cam",
    "stands-lf": "Stands · Left field side",
    "stands-home": "Stands · Behind home",
    "stands-rf": "Stands · Right field side",
    "birds-eye": "Birds-eye view",
    "overhead": "Birds-eye · Straight down",
    "close-1": "Close play again · Best angle",
    "close-2": "Close play again · Second angle",
    "fielder": "Fielder close-up",
    **{f"fielder-{number}": f"Fielder close-up · {name}" for number, name in enumerate(
        ("Pitcher", "Catcher", "First baseman", "Second baseman", "Third baseman",
         "Shortstop", "Left fielder", "Center fielder", "Right fielder"), 1)},
}
# The viewer's menu, and every quarter that the minus and equals keys can reach.
SPEEDS = (".0625", ".25", ".5", *(f"{n / 4:g}" for n in range(3, 41)))
MAX_BODY = 8192
MAX_PLAY_ARCHIVE_BYTES = 2 * 1024 * 1024


class FlagError(Exception):
    """A plain-words reason the report was refused."""


def _is_finite(value):
    return type(value) in (int, float) and math.isfinite(value)


def _is_vec3(value):
    return isinstance(value, list) and len(value) >= 3 and all(_is_finite(v) for v in value[:3])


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
        "speed": speed if speed in SPEEDS else "",
    }
    if report.get("walkBack") is True:
        out["walk_back"] = True
    if league is not None:
        if not isinstance(league, dict):
            raise FlagError("The league details are not in the expected form.")
        day = league.get("day")
        out["league"] = {
            "day": day if isinstance(day, int) and not isinstance(day, bool) else None,
            "teams": _text(league.get("teams"), 40, "teams"),
        }
        if league.get("practice") is True:
            out["league"].update(day=None, practice=True)  # It is on no day of the league.
    return out


# Until #734 the viewer wrote these words after the clubs of a practice game.
_PRACTICE_WORDS = re.compile(r" practice(, seed \d+)?$")


def league_game(league):
    """What kind of game a league report comes from: (is it a practice game, its day or None, its clubs)."""
    teams = league.get("teams") or ""
    clubs = _PRACTICE_WORDS.sub("", teams)
    practice = league.get("practice") is True or clubs != teams
    return practice, None if practice else league.get("day"), clubs


def _check_play(play_data, *, allow_unnumbered_pickoff=False):
    """Refuse one play's recording unless the viewer can show it."""
    if not isinstance(play_data, dict):
        raise FlagError("The saved play data is not in the expected form.")
    index = play_data.get("index")
    # As in threejs/validate.js, a throw between pitches takes no pitch number.
    # Standalone play reports still need a number to identify the play.
    pitch = play_data.get("pitch")
    unnumbered_pickoff = (allow_unnumbered_pickoff and index is None
                          and isinstance(pitch, dict) and pitch.get("call") == "Pickoff")
    if not unnumbered_pickoff and (type(index) is not int or index < 0):
        raise FlagError("The saved play is missing its play number.")
    duration = play_data.get("duration")
    if not _is_finite(duration) or not 0 < duration <= 600:
        raise FlagError("The saved play has an invalid duration.")
    actors = play_data.get("actors")
    if not isinstance(actors, list) or not actors:
        raise FlagError("The saved play has no player tracks.")
    for actor in actors:
        if not isinstance(actor, dict) or not _is_finite(actor.get("id")):
            raise FlagError("The saved play has an invalid player entry.")
        track = actor.get("track")
        if not isinstance(track, list) or not track:
            raise FlagError("The saved play is missing a player track.")
        for sample in track:
            if not isinstance(sample, list) or len(sample) < 2 or not _is_finite(sample[0]) or not _is_vec3(sample[1]):
                raise FlagError("The saved play has a corrupted player position.")
    ball = play_data.get("ball")
    # The viewer needs the ball track to play a throw. Keep accepting older numbered archives.
    if ball is not None or unnumbered_pickoff:
        if not isinstance(ball, list) or not ball:
            raise FlagError("The saved play has an invalid ball track.")
        for sample in ball:
            if not isinstance(sample, list) or len(sample) < 2 or not _is_finite(sample[0]) or not _is_vec3(sample[1]):
                raise FlagError("The saved play has a corrupted ball position.")
    return duration


def valid_teams(meta):
    """Return True if optional away/home/codes fields on meta are valid."""
    if not isinstance(meta, dict):
        return False
    if "away" in meta or "home" in meta:
        away, home = meta.get("away"), meta.get("home")
        if away is not None or home is not None:
            if (isinstance(away, bool) or not isinstance(away, int) or not 0 <= away < 30
                    or isinstance(home, bool) or not isinstance(home, int) or not 0 <= home < 30
                    or away == home):
                return False
    codes = meta.get("codes")
    if codes is not None:
        if not isinstance(codes, list) or len(codes) != 2:
            return False
        for code in codes:
            if not isinstance(code, str) or not code or len(code) > 20:
                return False
            try:
                code.encode("utf-8")
            except UnicodeEncodeError:
                return False
    return True


def _custom_teams(meta):
    away, home = meta.get("away"), meta.get("home")
    if (isinstance(away, int) and not isinstance(away, bool) and 0 <= away < 30
            and isinstance(home, int) and not isinstance(home, bool) and 0 <= home < 30
            and away != home):
        codes = meta.get("codes")
        clean_codes = (list(codes) if isinstance(codes, list) and len(codes) == 2
                       and all(isinstance(c, str) and 0 < len(c) <= 20 for c in codes) else None)
        return away, home, clean_codes
    return None


def clean_play_archive(raw_report, report, meta, *, commit=""):
    """Validate optional standalone single-play archive payload. Returns None if playData is absent."""
    if not isinstance(raw_report, dict) or raw_report.get("playData") is None:
        return None
    play_data = raw_report["playData"]
    duration = _check_play(play_data, allow_unnumbered_pickoff=True)
    plays = [play_data]
    # The viewer needs the next play to show the end of this one, such as the change of sides.
    if raw_report.get("nextPlay") is not None:
        _check_play(raw_report["nextPlay"], allow_unnumbered_pickoff=True)
        plays.append(raw_report["nextPlay"])

    park = raw_report.get("park")
    if not isinstance(park, dict):
        raise FlagError("The saved play is missing its ballpark details.")
    kits = raw_report.get("kits")
    if kits is not None and not isinstance(kits, list):
        raise FlagError("The saved play uniforms are not in the expected form.")
    seed_raw = raw_report.get("seed")
    if seed_raw is None:
        seed = str(meta.get("seed") or "")
    elif isinstance(seed_raw, str):
        seed = seed_raw.strip()
    else:
        raise FlagError("The saved play seed must be text.")
    if not seed or not seed.isascii() or not seed.isdigit() or len(seed) > 20 or int(seed) >= 2**64:
        raise FlagError("The saved play seed is invalid.")
    seed = str(int(seed))

    game_commit = _text(raw_report.get("gameCommit") if raw_report.get("gameCommit") is not None else commit,
                        64, "game version")
    league = report.get("league")
    matchup_raw = raw_report.get("matchup")
    matchup = _text(matchup_raw if matchup_raw is not None else (league["teams"] if league else ""),
                    120, "matchup")
    day_raw = raw_report.get("day") if raw_report.get("day") is not None else (league["day"] if league else None)
    if day_raw is not None and (type(day_raw) is not int or day_raw < 0):
        raise FlagError("The saved play day must be a whole number.")
    practice, day_raw, matchup = league_game(
        {"teams": matchup, "day": day_raw, "practice": bool(league and league.get("practice"))})
    players = raw_report.get("players")
    if players is not None and not isinstance(players, (list, dict)):
        raise FlagError("The saved play players are not in the expected form.")
    substitutions = raw_report.get("substitutions")
    if substitutions is not None and not isinstance(substitutions, list):
        raise FlagError("The saved play substitutions are not in the expected form.")

    names = raw_report.get("names")
    if names is not None and not (isinstance(names, list) and len(names) == 2 and all(isinstance(n, str) for n in names)):
        raise FlagError("The saved play club names are not in the expected form.")
    batting = raw_report.get("batting")
    if batting is not None and not isinstance(batting, dict):
        raise FlagError("The saved play batting figures are not in the expected form.")
    thrown = raw_report.get("thrown")
    if thrown is not None and not (isinstance(thrown, list) and len(thrown) == len(plays)
                                   and all(type(n) is int and 0 <= n < 1000 for n in thrown)):
        raise FlagError("The saved play pitch counts are not in the expected form.")

    walk_back = bool(report.get("walk_back") or raw_report.get("walkBack") is True or report["time"] > float(duration))
    archive_link = hash_link({"play": 0, "time": report["time"], "camera": report["camera"]})

    replay = {"seed": seed, "park": park, "plays": plays}
    if kits is not None:
        replay["kits"] = kits
    if day_raw is not None:
        replay["day"] = day_raw
    if matchup:
        replay["matchup"] = matchup
    if players is not None:
        replay["players"] = players
    if substitutions is not None:
        replay["substitutions"] = substitutions
    if game_commit:
        replay["game_commit"] = game_commit
    if names is not None:
        replay["names"] = names
    if batting is not None:
        replay["batting"] = batting
    if thrown is not None:
        replay["thrown"] = thrown
    if practice:
        replay["practice"] = True
    if raw_report.get("inSeason") is True:
        replay["inSeason"] = True
    custom = None if league else _custom_teams(meta)
    if custom:
        replay["away"], replay["home"], clean_codes = custom
        if clean_codes and not matchup:
            replay["codes"] = clean_codes
    codes = matchup.split(" @ ")
    if len(codes) == 2 and all(codes):
        replay["codes"] = codes
    # The recording says by itself which play it is, so it needs no other file.
    game = matchup + (f", day {day_raw}" if day_raw is not None else "") if matchup else f"Seed {seed}"
    if practice:
        game = f"Practice game, {game}"
    replay["saved"] = {"about": " · ".join(filter(None, [game, report["play_label"]])), "note": report["note"],
                       "when": time.strftime("%Y-%m-%dT%H:%M:%S%z"), "commit": game_commit}
    try:
        raw_bytes = (json.dumps(replay, allow_nan=False) + "\n").encode("utf-8")
    except (TypeError, ValueError) as error:
        raise FlagError("The saved play data contains invalid values.") from error
    if len(raw_bytes) > MAX_PLAY_ARCHIVE_BYTES:
        raise FlagError("The saved play data is too large to save.")

    archive_meta = {
        "single_play": True,
        "seed": seed,
        "game_commit": game_commit,
        "play": report["play"],
        "play_label": report["play_label"],
        "time": report["time"],
        "camera": report["camera"],
        "speed": report["speed"],
        "walk_back": walk_back,
        "note": report["note"],
        "archive_link": archive_link,
    }
    if custom:
        archive_meta["away"], archive_meta["home"], clean_codes = custom
        if clean_codes:
            archive_meta["codes"] = clean_codes
    if matchup:
        archive_meta["matchup"] = matchup
    if day_raw is not None:
        archive_meta["day"] = day_raw
    if league is not None:
        archive_meta["league"] = league
    if players is not None:
        archive_meta["players"] = players
    if substitutions is not None:
        archive_meta["substitutions"] = substitutions
    return {"replay": replay, "bytes": raw_bytes, "meta": archive_meta}


def clean_game(raw):
    """The game a kept report was flagged in, when it is sent through a later launcher."""
    if not isinstance(raw, dict):
        raise FlagError("The report does not say which game it is from.")
    seed, mode, inning, half = (raw.get(key) for key in ("seed", "mode", "inning", "half"))
    # A saved play and the oldest saved games have no mode of their own.
    mode = mode or ("whole" if raw.get("whole_game") else "reel" if inning is None else "inning")
    half = half or "both"
    commit = raw.get("commit")
    if not isinstance(commit, str) or not re.fullmatch(r"[0-9a-f]{0,64}", commit):
        commit = ""  # Only a help for the agents. The report goes without it.
    if (not isinstance(seed, str) or not re.fullmatch(r"[0-9]{1,20}", seed) or mode not in ("reel", "inning", "whole")):
        raise FlagError("The report does not say which game it is from.")
    if mode != "inning":
        inning = half = None
    elif type(inning) is not int or not 1 <= inning <= 99 or half not in ("both", "top", "bottom"):
        raise FlagError("The report does not say which game it is from.")
    if not valid_teams(raw):
        raise FlagError("The report does not say which teams played.")
    game = {"seed": seed, "mode": mode, "inning": inning, "half": half, "whole_game": mode == "whole"}
    if "play_offset" in raw:
        offset = raw["play_offset"]
        if type(offset) is not int or not 0 <= offset < 100000:
            raise FlagError("The saved play position is invalid.")
        game["play_offset"] = offset
    custom = _custom_teams(raw)
    if custom:
        game["away"], game["home"], clean_codes = custom
        if clean_codes:
            game["codes"] = clean_codes
    return game, commit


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


def body(report, meta, *, commit, saved, hash_link, archive=None):
    """Markdown for the issue. Written for an agent reproducing the moment."""
    lines = ["**Nathan's note**", "", _quote(report["note"]), ""]
    rows = [("Seed", f"`{meta.get('seed')}`")]
    league = report.get("league")
    custom = None if league else _custom_teams(meta)
    if league:
        practice, day, clubs = league_game(league)
        rows.append(("Game", ", ".join(filter(None, [
            "Practice game" if practice else "League game", f"day {day}" if day is not None else "", clubs]))))
    else:
        rows.append(("Game", _what(meta)[0]))
        if custom:
            away, home, clean_codes = custom
            label = f"{clean_codes[0]} @ {clean_codes[1]} (away {away}, home {home})" if clean_codes else f"away {away}, home {home}"
            rows.append(("Teams", label))
    rows += [
        ("Play", f"{report['play_label'] or '?'} (entry {report['play'] + 1} in the viewer's play list)"),
        ("Moment", f"{report['time']:.3f} s on the replay clock"),
    ]
    if report["camera"]:
        rows.append(("Camera", CAMERAS.get(report["camera"], report["camera"])
                     + (f", {report['speed']}× speed" if report["speed"] else "")))
    rows.append(("Game code", f"`{commit}`" if commit else "unknown"))
    if saved:
        rows.append(("Saved replay", f"`~/3D Baseball Saved Games/{saved}`"))
    if archive:
        rows.append(("Saved play", f"`~/3D Baseball Saved Games/Play archives/{archive}`"))
    lines += ["| | |", "|---|---|"] + [f"| {k} | {v} |" for k, v in rows] + [""]
    lines += ["**Watch it again**", ""]
    if league:
        if practice:
            lines.append("- This was a practice game. It is not saved in the league, so the League Hub can't show it"
                         " again." + ("" if archive else " No recording of the play was kept."))
        if archive:
            lines.append("- The laptop that flagged it kept this play. There, `bin/play_reports.py` with the number of "
                         "this issue shows the moment and takes pictures. Or press **Saved plays** in the viewer and "
                         "find the play by its note.")
        if practice:
            lines.append(f"- In the play list of the whole game the moment was `{hash_link}`.")
        else:
            lines.append((f"- To see the whole game, open the league in the launcher, go to day {day}" if day is not None
                          else "- To see the whole game, open the league in the launcher, find the game")
                         + f" and choose **Replay in 3D**. Then pick the play and add `{hash_link}` to the address.")
    else:
        if saved:
            lines.append(f"- Exactly as Nathan saw it: `bin/threejs_launcher.py --open-saved \"{saved}\" --open`")
        elif not archive:
            lines.append("- No recording was kept with this report. Only re-simulation is available.")
        team_flags = f" --teams {custom[0]} {custom[1]}" if custom else ""
        flags = _what(meta)[1]
        lines.append(f"- With today's code: `bin/threejs_launcher.py --serve {meta.get('seed')}"
                     f"{team_flags}{' ' + flags if flags else ''} --no-update --open`"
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


def update_record(path, record):
    """Replace a record in one step, so a stop in the middle leaves the old one whole."""
    path = Path(path)
    new = path.with_suffix(".new")
    new.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    new.replace(path)


def find_record(folder, report_id):
    """The record of a report that arrived before, as (path, record), or (None, None)."""
    for path in sorted(Path(folder).glob("*.json"), reverse=True):
        try:
            record = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        if isinstance(record, dict) and record.get("report_id") == report_id:
            return path, record
    return None, None


@contextlib.contextmanager
def sending(folder):
    """Only one report goes to GitHub at a time, from all launchers together. So none is filed twice."""
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    with open(folder / ".sending", "w", encoding="utf-8") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        yield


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


def send_waiting(folder, *, root, env, run=None, add_picture=None):
    """File every saved report that never reached GitHub, and add the pictures that are missing.
    Yields (path, url, problem)."""
    folder = Path(folder)
    try:
        paths = sorted(folder.glob("*.json"))
    except OSError:
        return
    for path in paths:
        try:
            if not _waits(json.loads(path.read_text(encoding="utf-8")), add_picture):
                continue
            with sending(folder):
                record = json.loads(path.read_text(encoding="utf-8"))  # Another launcher may have sent it meanwhile.
                if not _waits(record, add_picture):
                    continue
                send_record(path, record, root=root, env=env, run=run, add_picture=add_picture)
        except (OSError, ValueError):
            continue
        yield path, record.get("issue"), record.get("issue_problem")


def _waits(record, add_picture):
    if not isinstance(record, dict) or not record.get("issue_body"):
        return False
    return not record.get("issue") or bool(add_picture and record.get("picture_file") and not record.get("picture_url"))


def send_record(path, record, *, root, env, run=None, add_picture=None):
    """Send one saved report, or the part of it that is still missing, and write down how it went."""
    if not record.get("issue"):
        url, problem = file_issue(record["issue_title"], record["issue_body"], root=root, env=env, run=run)
        record.update(issue=url, issue_problem=problem)
        update_record(path, record)  # Before the picture: a stop now must not file it twice.
    if add_picture and record["issue"] and record.get("picture_file") and not record.get("picture_url"):
        try:
            picture = (Path(path).parent / Path(record["picture_file"]).name).read_bytes()
            record["picture_url"] = add_picture(int(record["issue"].rstrip("/").rsplit("/", 1)[-1]), picture)
            record["issue_problem"] = None
        except (FlagError, OSError, ValueError) as error:
            record["issue_problem"] = f"The report was sent but its picture was not. {error}"
        update_record(path, record)
