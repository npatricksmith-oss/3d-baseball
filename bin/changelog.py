"""Check a PR's changelog sentence or rebuild the pending entries from GitHub."""

import json
import os
import re
import subprocess
import sys
from datetime import datetime
from pathlib import Path
from zoneinfo import ZoneInfo

EASTERN = ZoneInfo("America/New_York")
LOG = "CHANGELOG.md"
ENTRY = re.compile(r"^- (\d{4}-\d{2}-\d{2}) · #(\d+) · ", re.M)
INTRO = (
    "GitHub collects one line per merged pull request, newest first, with the US "
    "Eastern merge date and PR number. Changelog-only PRs are exempt (see "
    "[the workflow](docs/changelog.md))."
)


def sentence(body):
    """Take the first paragraph under the template heading, excluding signatures."""
    text = re.sub(r"<!--.*?(?:-->|\Z)", "", (body or "").replace("\r", ""), flags=re.S)
    heading = re.search(r"^##[ \t]+change-?log line[ \t]*$", text, re.I | re.M)
    if not heading:
        return ""
    lines = text[heading.end():].strip().splitlines()
    paragraph = []
    for line in lines:
        if not line.strip() or re.match(r"^\s*(?:#+\s|---|🤖|```)", line):
            break
        paragraph.append(line.strip())
    result = " ".join(paragraph)
    if result.lower().strip(" .-*[]") in {"none", "n/a", "na", "todo", "tbd", "no change"}:
        return ""
    return result if len(result.split()) >= 2 else ""


def check_pr(body, paths):
    if paths == [LOG]:
        return
    if LOG in paths:
        sys.exit("Leave CHANGELOG.md to the rolling changelog PR. Remove it from this change.")
    if not sentence(body):
        sys.exit("Add one plain-English sentence under '## Change-log line' in the PR description.")


def github(path):
    output = subprocess.check_output(["gh", "api", f"repos/{os.environ['GITHUB_REPOSITORY']}/{path}"])
    return json.loads(output)


def merged_since(start):
    # An old PR can merge today. Page by last update, never by PR number or creation.
    page = 1
    while True:
        batch = github(f"pulls?base=main&state=closed&sort=updated&direction=desc&per_page=100&page={page}")
        for pr in batch:
            if datetime.fromisoformat(pr["updated_at"]) < start:
                return
            if pr["merged_at"] and datetime.fromisoformat(pr["merged_at"]) >= start:
                yield pr
        if len(batch) < 100:
            return
        page += 1


def collect(current):
    # Rebuild from main so retries and coalesced push events cannot lose pending lines.
    # Re-read the entire newest Eastern day to catch ties and out-of-order merges.
    entries = list(ENTRY.finditer(current))
    if not entries:
        sys.exit("Missing dated PR entries in CHANGELOG.md. Check its format before collecting.")
    start = datetime.fromisoformat(entries[0][1]).replace(tzinfo=EASTERN)
    seen = {int(entry[2]) for entry in entries}
    pending = []
    for pr in merged_since(start):
        number = pr["number"]
        if number in seen:
            continue
        seen.add(number)
        files = github(f"pulls/{number}/files?per_page=2")
        if [file["filename"] for file in files] == [LOG]:
            continue
        line = sentence(pr["body"])
        if not line:
            sys.exit(f"PR #{number} needs a Change-log line. Edit its description and rerun the workflow.")
        merged = datetime.fromisoformat(pr["merged_at"])
        pending.append((merged, number, line))

    if not pending:
        return current

    rows = [
        f"- {merged.astimezone(EASTERN).date()} · #{number} · {line}\n"
        for merged, number, line in sorted(pending, reverse=True)
    ]
    return f"# Change log\n\n{INTRO}\n\n" + "".join(rows) + current[entries[0].start():]


if __name__ == "__main__":
    if sys.argv[1:] == ["check"]:
        event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
        paths = subprocess.check_output(
            ["git", "diff", "--no-renames", "--name-only", "-z", "HEAD^1", "HEAD"]
        ).decode(errors="replace").split("\0")[:-1]
        check_pr(event["pull_request"]["body"], paths)
    elif sys.argv[1:] == ["collect"]:
        path = Path(LOG)
        path.write_text(collect(path.read_text()))
    else:
        sys.exit("Usage: python3 bin/changelog.py check|collect")
