#!/usr/bin/env python3
"""List the plays Nathan flagged and replay each one at its moment, with pictures.

  bin/play_reports.py                 list the open play reports
  bin/play_reports.py 704 702         replay these reports and take pictures
  bin/play_reports.py --all           replay every open report
  bin/play_reports.py 704 --today     also replay it with today's code, to check a fix

The first replay shows the game as Nathan saw it. It comes from his saved game if
this computer has it. Otherwise the game code of that day plays the same seed again,
which gives the same game. Each report gets a folder of pictures: his own picture,
then the same camera before, at and after the moment. See docs/threejs-launcher.md.
"""
import argparse
from collections import defaultdict
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.request

import threejs_launcher as launcher
import threejs_reports as reports
from threejs_flags import LABEL

ROOT = launcher.ROOT
CACHE = Path(os.getenv("XDG_CACHE_HOME", Path.home() / ".cache")) / "3d-baseball/play-reports"
CODE_FOLDERS = ("bin", "sim", "threejs")
PICTURE_HOST = "https://raw.githubusercontent.com/"


class ReplayError(Exception):
    """A plain-words reason one report can't be replayed."""


def say(message):
    print(message, file=sys.stderr, flush=True)


# ---------------------------------------------------------------- reading the reports

def api(path, *flags):
    # REST works for cloud agents too; `gh issue list` needs GraphQL, which they can't use.
    return json.loads(reports.gh(["api", "repos/{owner}/{repo}/" + path, *flags], root=ROOT, env=launcher.tool_env()))


def _report(issue):
    body = issue["body"] or ""
    summary = reports.summary({"number": issue["number"], "title": issue["title"], "url": issue["html_url"],
                               "state": issue["state"], "createdAt": issue["created_at"], "body": body})
    return dict(summary, details=reports.details_of(body))


def open_reports():
    found = []
    for page in range(1, 100):
        batch = api(f"issues?labels={LABEL}&state=open&per_page=100&page={page}")
        found += [_report(issue) for issue in batch if "pull_request" not in issue]
        if len(batch) < 100:
            return found


def one_report(number):
    issue = api(f"issues/{number}")
    if LABEL not in {label["name"] for label in issue["labels"]}:
        raise ReplayError(f"Issue {number} is not a play report.")
    return _report(issue)


def game_of(report):
    """The seed, launcher options and game code of a report. Everything is checked before it is used."""
    seed, game, commit = report["seed"], report["game"], report["details"].get("Game code", "")
    if game.startswith(("League game", "Practice game")):
        raise ReplayError("This is a league or practice game. Only the laptop that flagged it can have its recording.")
    try:
        seed = launcher.parse_seed(seed or "?")
    except ValueError:
        raise ReplayError("The report does not give a usable seed.") from None
    inning = re.fullmatch(r"Inning (\d{1,2})(?:, (top|bottom) half)?", game)
    if game == "Whole game":
        options = ("--whole-game",)
    elif inning:
        options = ("--inning", inning[1], "--half", inning[2] or "both")
    elif game == "Six-play reel":
        options = ()
    else:
        raise ReplayError("The report does not say which game was on screen.")
    teams_text = report["details"].get("Teams", "")
    team_match = re.search(r"\baway (\d{1,2}), home (\d{1,2})\b", teams_text)
    if teams_text and not team_match:
        raise ReplayError("The report does not give usable teams.")
    if team_match:
        try:
            away = launcher.parse_team(int(team_match[1]))
            home = launcher.parse_team(int(team_match[2]))
            if away == home:
                raise ValueError("Same team.")
        except ValueError:
            raise ReplayError("The report does not give usable teams.") from None
        options = ("--teams", str(away), str(home), *options)
    if not re.fullmatch(r"[0-9a-f]{7,40}", commit):
        commit = ""
    return seed, options, commit


def play_label(report):
    return re.sub(r" \(entry \d+ in the viewer's play list\)$", "", report["play"])


def without_total(label):
    return re.sub(r"(Pitch \d+)/\d+", r"\1", label)


# ---------------------------------------------------------------- the game as Nathan saw it

def git(*args, binary=False):
    done = subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, text=not binary)
    return done.stdout if done.returncode == 0 else None


def full_commit(short):
    """The full name of a commit that is on main. Code from anywhere else is never run."""
    git("fetch", "--quiet", "origin", "main")
    main = (git("rev-parse", "origin/main") or "").strip()
    local = (git("rev-parse", "--verify", "--quiet", short + "^{commit}") or "").strip()
    if local and main and git("merge-base", "--is-ancestor", local, main) is not None:
        return local
    # A shallow clone does not hold the old commits. Ask GitHub.
    try:
        found = api(f"compare/main...{short}?per_page=1")
        if found["status"] not in ("behind", "identical"):
            raise ReplayError(f"The game code {short} is not on main, so it is not run.")
        sha = found["merge_base_commit"]["sha"]  # A commit behind main is its own merge base.
    except reports.ReportError as error:
        raise ReplayError(f"The game code {short} can't be found. {error}") from None
    if not local and git("fetch", "--quiet", "--depth", "1", "origin", sha) is None:
        raise ReplayError(f"The game code {short} can't be downloaded.")
    return sha


def old_code(short):
    """A copy of the game code Nathan was playing, kept for the next report."""
    sha = full_commit(short)
    folder = CACHE / "code" / sha
    if folder.is_dir():
        return folder
    say(f"Getting the game code {sha[:10]}…")
    archive = git("archive", "--format=tar", sha, *CODE_FOLDERS, binary=True)
    if archive is None:
        raise ReplayError(f"The game code {short} can't be read.")
    folder.parent.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix=".unpacking-", dir=folder.parent))
    subprocess.run(["tar", "-x", "-C", str(work)], input=archive, check=True)
    try:
        work.rename(folder)
    except OSError:
        shutil.rmtree(work)  # Another run unpacked the same code first.
        if not folder.is_dir():
            raise
    return folder


class Viewer:
    """One game served by a launcher, today's or an older one, until the block ends."""

    def __init__(self, root, args):
        self.args = [sys.executable, str(root / "bin/threejs_launcher.py"), *args]
        self.env = dict(os.environ)
        if root != ROOT:
            # Cargo can't tell two copies of the code apart in one build folder and would run the wrong game.
            self.env.pop("CARGO_TARGET_DIR", None)

    def __enter__(self):
        self.process = subprocess.Popen(self.args, env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.STDOUT, text=True, errors="replace")
        last = ""
        for line in self.process.stdout:
            line = line.rstrip()
            if line.startswith("URL "):
                self.url = line[4:]
                return self
            last = line or last
            if "step" not in line or line.count("step 1 "):
                say("  " + line)
        self.__exit__()
        raise ReplayError(last.removeprefix("ERROR ") or "The game could not be opened.")

    def __exit__(self, *_):
        self.process.stdin.close()
        self.process.stdout.close()
        try:
            self.process.wait(timeout=60)
        except subprocess.TimeoutExpired:
            self.process.terminate()
            self.process.wait()


def saved_here(report):
    """Launcher options that open the saved recording on this computer, or None."""
    for play in launcher.list_saved_plays():
        if play.get("issue") == report["url"] and play["has_play_archive"]:
            return ("--open-saved-play", play["name"])
    name = Path(report["details"].get("Saved replay", "")).name
    if name and any(game["path"].name == name for game in launcher.list_saved()):
        return ("--open-saved", name)
    return None


def as_seen(report):
    """(code folder or None for this copy, launcher options) for the game as it was flagged."""
    saved = saved_here(report)
    if saved:
        return None, saved
    seed, options, commit = game_of(report)
    if not commit:
        raise ReplayError("The report does not name its game code, so the same game can't be played again. Try --today.")
    return commit, ("--serve", seed, *options, "--no-update")


def with_todays_code(report):
    seed, options, _ = game_of(report)
    return None, ("--serve", seed, *options, "--no-update")


# ---------------------------------------------------------------- pictures

def nathans_pictures(report, folder):
    kept = []
    for number, picture in enumerate(report["pictures"], 1):
        if not picture["url"].startswith(PICTURE_HOST):
            continue
        path = folder / f"nathan-{number}{Path(picture['url']).suffix or '.jpg'}"
        try:
            with urllib.request.urlopen(picture["url"], timeout=60) as answer:
                path.write_bytes(answer.read(reports.MAX_PICTURE + 1))
            kept.append(path)
        except OSError as error:
            say(f"  #{report['number']}: his picture could not be downloaded. {error}")
    return kept


def moments(folder, name, around):
    steps = [(0, "at")] if around <= 0 else [(-around, "before"), (0, "at"), (around, "after")]
    return [{"offset": offset, "file": str(folder / f"{name}-{number}-{word}.png")}
            for number, (offset, word) in enumerate(steps, 1)]


def photograph(url, shots):
    env = launcher.tool_env()
    npm = shutil.which("npm", path=env["PATH"])
    if npm:
        packages = subprocess.run([npm, "root", "-g"], env=env, capture_output=True, text=True).stdout.strip()
        env["NODE_PATH"] = os.pathsep.join(filter(None, [env.get("NODE_PATH"), packages]))
    done = subprocess.run(["node", str(ROOT / "bin/play_pictures.mjs")], env=env, text=True, stdout=subprocess.PIPE,
                          input=json.dumps({"url": url, "shots": shots}))
    results = [json.loads(line) for line in done.stdout.splitlines()]
    if done.returncode or len(results) != len(shots):
        raise ReplayError("The pictures could not be taken. See the message above.")
    return results


def replay(items, name, source, around):
    """Replay every report once, opening each game only once. `items` holds (report, folder, picture)."""
    problems = 0
    games = defaultdict(list)
    for item in items:
        try:
            games[source(item[0])].append(item)
        except ReplayError as error:
            print(f"#{item[0]['number']} {name}: NOT REPLAYED. {error}", flush=True)
            problems += 1
    for (commit, args), group in games.items():
        numbers = ", ".join(f"#{item[0]['number']}" for item in group)
        say(f"Opening the game of {numbers} ({name})…")
        alone = args[0] == "--open-saved-play"
        try:
            with Viewer(old_code(commit) if commit else ROOT, args) as viewer:
                page, _, own_link = viewer.url.partition("#")
                results = photograph(page, [{
                    "link": "#" + own_link if alone else report["link"],
                    "picture": str(picture) if picture else None,
                    "times": moments(folder, name, around),
                } for report, folder, picture in group])
        except (ReplayError, OSError, subprocess.SubprocessError) as error:
            print(f"{numbers} {name}: NOT REPLAYED. {error}", flush=True)
            problems += len(group)
            continue
        for (report, *_), result in zip(group, results):
            head = f"#{report['number']} {name}:"
            if result.get("error"):
                print(f"{head} NOT REPLAYED. {result['error']}", flush=True)
                problems += 1
                continue
            for moment in result["moments"]:
                print(f"{head} {moment['t']:.3f} s  {moment['file']}", flush=True)
            flagged = float(re.search(r"&t=([-\d.]+)", report["link"])[1])
            if min(abs(moment["t"] - flagged) for moment in result["moments"]) > 0.01:
                print(f"{head} NOT HIS MOMENT. The replay does not reach {flagged:.3f} s.", flush=True)
                problems += name == "as-seen"
            if alone or result["label"] == play_label(report):
                continue
            if without_total(result["label"]) != without_total(play_label(report)):
                print(f"{head} A DIFFERENT PLAY is at this place: {result['label']}. "
                      f"Nathan flagged: {play_label(report)}.", flush=True)
            else:
                print(f"{head} The game has a different number of pitches. Check that this is still the same play.",
                      flush=True)
            problems += name == "as-seen"  # Today's code is allowed to play the game another way.
    return problems


# ---------------------------------------------------------------- command line

def show_list(found):
    for report in found:
        note = " ".join(report["note"].split())
        print(f"#{report['number']}  {report['created'][:10]}  seed {report['seed']}, {play_label(report)}, "
              f"{report['moment'].removesuffix(' on the replay clock')}\n    {note}")
    print(f"{len(found)} open play reports. Replay one with: bin/play_reports.py {found[0]['number'] if found else 'N'}")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("numbers", nargs="*", type=int, metavar="N", help="issue numbers to replay")
    parser.add_argument("--all", action="store_true", help="replay every open report")
    parser.add_argument("--today", action="store_true", help="also replay with today's code")
    parser.add_argument("--around", type=float, default=0.5, metavar="SECONDS",
                        help="how far before and after the moment to take the other pictures; 0 for the moment only")
    parser.add_argument("--out", type=Path, default=ROOT / "out/play-reports", help="folder for the pictures")
    args = parser.parse_args(argv)
    try:
        found = [one_report(number) for number in dict.fromkeys(args.numbers)] if args.numbers else open_reports()
    except (ReplayError, reports.ReportError) as error:
        print(error, file=sys.stderr)
        return 1
    if not args.numbers and not args.all:
        show_list(found)
        return 0
    items = []
    problems = 0
    for report in found:
        if not report["link"]:
            print(f"#{report['number']}: NOT REPLAYED. The report has no link to its moment.")
            problems += 1
            continue
        folder = args.out.resolve() / f"issue-{report['number']}"
        folder.mkdir(parents=True, exist_ok=True)
        pictures = nathans_pictures(report, folder)
        print(f"#{report['number']} note: {report['note']}")
        for path in pictures:
            print(f"#{report['number']} his picture: {path}")
        items.append((report, folder, pictures[0] if pictures else None))
    problems += replay(items, "as-seen", as_seen, args.around)
    if args.today:
        problems += replay(items, "today", with_todays_code, args.around)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
