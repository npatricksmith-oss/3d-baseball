"""The viewer's Reports window: list, read and change play-report issues on GitHub.

The viewer posts `{"action": ...}` to the launcher (`POST /reports`); every change
goes through the `gh` command as Nathan. Pictures are stored on the repository's
`play-report-pictures` branch (never on main) and shown in the issue's Pictures
section, so `gh issue view` gives agents the note, the moment and the pictures.
"""
import base64
import json
import re
import secrets
import subprocess
import time

from threejs_flags import CAMERAS, LABEL, FlagError

PICTURES_BRANCH = "play-report-pictures"
NOTE_HEAD = "**Nathan's note**"
PICTURES_HEAD = "**Pictures**"
FOOTER = "_Filed from the Three.js viewer's **Flag play** button._"
MAX_PICTURE = 5 * 1024 * 1024
MAX_REQUEST = 8 * 1024 * 1024
KINDS = {b"\xff\xd8\xff": "jpg", b"\x89PNG": "png"}


class ReportError(FlagError):
    """GitHub refused or could not be reached. The message is in plain words."""


def gh(args, *, root, env, stdin=None, timeout=60):
    """Run gh and return its output, or raise ReportError with its last line."""
    try:
        done = subprocess.run(["gh", *args], cwd=root, env=env, input=stdin, capture_output=True,
                              text=True, timeout=timeout)
    except FileNotFoundError:
        raise ReportError("The GitHub command (gh) is not installed.") from None
    except subprocess.TimeoutExpired:
        raise ReportError("GitHub did not answer in time.") from None
    except OSError as error:
        raise ReportError(f"Could not run the GitHub command: {error}") from None
    if done.returncode:
        last = (done.stderr or done.stdout or "").strip().splitlines()
        raise ReportError("GitHub refused" + (f": {last[-1]}" if last else "."))
    return done.stdout


_repos = {}


def repo(root, env):
    key = str(root)
    if key not in _repos:
        _repos[key] = gh(["repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner"],
                         root=root, env=env).strip()
    return _repos[key]


# ---------------------------------------------------------------- reading the issue text

def note_of(body):
    """Nathan's note, without the quote marks."""
    match = re.search(re.escape(NOTE_HEAD) + r"\n\n((?:>.*(?:\n|$))+)", body or "")
    if not match:
        return ""
    return "\n".join(re.sub(r"^> ?", "", line) for line in match.group(1).rstrip("\n").splitlines())


def details_of(body):
    """The table rows as {name: text}, with code marks removed."""
    rows = {}
    for name, value in re.findall(r"^\| ([^|]+?) \| (.+?) \|$", body or "", re.M):
        if name.strip() and set(name.strip()) != {"-"}:
            rows[name.strip()] = value.replace("`", "").strip()
    return rows


def link_of(body):
    match = re.search(r"`(#play=\d+&t=-?[\d.]+(?:&view=[\w-]+)?)`", body or "")
    return match.group(1) if match else ""


def pictures_of(body):
    return [{"caption": caption, "url": url}
            for caption, url in re.findall(r"!\[([^\]]*)\]\((https://[^)\s]+)\)", body or "")]


def team_ids(details):
    match = re.search(r"\baway (\d{1,2}), home (\d{1,2})\b", details.get("Teams", ""))
    return {"away": int(match[1]), "home": int(match[2])} if match else {}


def summary(issue):
    body = issue.get("body") or ""
    details = details_of(body)
    return {
        "number": issue["number"], "title": issue.get("title", ""), "url": issue.get("url", ""),
        "state": (issue.get("state") or "OPEN").lower(), "created": issue.get("createdAt", ""),
        "updated": issue.get("updatedAt", ""), "note": note_of(body), "seed": details.get("Seed", ""),
        "game": details.get("Game", ""), "play": details.get("Play", ""), "moment": details.get("Moment", ""),
        **team_ids(details), "link": link_of(body), "pictures": pictures_of(body),
        "comments": len(issue["comments"]) if isinstance(issue.get("comments"), list) else 0,
    }


# ---------------------------------------------------------------- changing the issue text

def _quote(note):
    return "\n".join("> " + line if line else ">" for line in note.splitlines())


def with_note(body, note):
    match = re.search(re.escape(NOTE_HEAD) + r"\n\n((?:>.*(?:\n|$))+)", body)
    if not match:
        return f"{NOTE_HEAD}\n\n{_quote(note)}\n\n{body}"
    tail = "\n" if match.group(1).endswith("\n") else ""
    return body[:match.start(1)] + _quote(note) + tail + body[match.end(1):]


def with_picture(body, url, caption):
    line = f"![{caption or 'Picture'}]({url})" + (f"\n_{caption}_" if caption else "")
    if PICTURES_HEAD in body:
        start = body.index(PICTURES_HEAD) + len(PICTURES_HEAD)
        end = body.find(FOOTER, start)
        end = len(body) if end < 0 else end
        section = body[start:end].rstrip("\n")
        return body[:start] + section + "\n\n" + line + "\n\n" + body[end:]
    block = f"{PICTURES_HEAD}\n\n{line}\n\n"
    if FOOTER in body:
        at = body.index(FOOTER)
        return body[:at] + block + body[at:]
    return body.rstrip("\n") + "\n\n" + block


# ---------------------------------------------------------------- actions

def _number(value):
    if not isinstance(value, int) or isinstance(value, bool) or not 0 < value < 10_000_000:
        raise FlagError("The report number is missing.")
    return value


def _text(value, limit, name):
    if not isinstance(value, str):
        raise FlagError(f"The {name} must be text.")
    return value.replace("\r", "").strip()[:limit]


def _issue(number, root, env):
    data = json.loads(gh(["issue", "view", str(number), "--json",
                          "number,title,state,url,body,comments,labels,createdAt,updatedAt"], root=root, env=env))
    if LABEL not in {label.get("name") for label in data.get("labels") or []}:
        raise FlagError(f"Issue {number} is not a play report.")
    return data


def _view(number, root, env):
    data = _issue(number, root, env)
    result = summary(data)
    result["comments"] = [{"author": (c.get("author") or {}).get("login", ""), "body": c.get("body", ""),
                           "created": c.get("createdAt", "")} for c in data.get("comments") or []]
    return result


def _edit_body(number, body, root, env, title=None):
    args = ["issue", "edit", str(number), "--body-file", "-"] + (["--title", title] if title else [])
    gh(args, root=root, env=env, stdin=body)


def picture_bytes(data):
    """Decode a picture sent by the viewer (base64, optionally a data: URL). Returns (bytes, extension)."""
    if not isinstance(data, str) or not data:
        raise FlagError("The picture is missing.")
    if data.startswith("data:"):
        data = data.split(",", 1)[-1]
    try:
        raw = base64.b64decode(data, validate=True)
    except ValueError:
        raise FlagError("The picture could not be read.") from None
    if len(raw) > MAX_PICTURE:
        raise FlagError("The picture is larger than 5 MB.")
    if raw[:4] == b"RIFF" and raw[8:12] == b"WEBP":
        return raw, "webp"
    for magic, kind in KINDS.items():
        if raw.startswith(magic):
            return raw, kind
    raise FlagError("Only JPEG, PNG and WebP pictures can be added.")


def _ensure_branch(name, root, env):
    try:
        gh(["api", f"repos/{name}/git/ref/heads/{PICTURES_BRANCH}"], root=root, env=env)
        return
    except ReportError as error:
        if "404" not in str(error) and "Not Found" not in str(error):
            raise
    # An empty history of its own, so the pictures never mix with the game code.
    readme = "Pictures attached to play reports from the Three.js viewer. Not game code.\n"
    blob = json.loads(gh(["api", "-X", "POST", f"repos/{name}/git/blobs", "--input", "-"], root=root, env=env,
                         stdin=json.dumps({"content": readme, "encoding": "utf-8"})))["sha"]
    tree = json.loads(gh(["api", "-X", "POST", f"repos/{name}/git/trees", "--input", "-"], root=root, env=env,
                         stdin=json.dumps({"tree": [{"path": "README.md", "mode": "100644", "type": "blob",
                                                     "sha": blob}]})))["sha"]
    commit = json.loads(gh(["api", "-X", "POST", f"repos/{name}/git/commits", "--input", "-"], root=root, env=env,
                           stdin=json.dumps({"message": "Start the play-report pictures branch",
                                             "tree": tree, "parents": []})))["sha"]
    gh(["api", "-X", "POST", f"repos/{name}/git/refs", "--input", "-"], root=root, env=env,
       stdin=json.dumps({"ref": f"refs/heads/{PICTURES_BRANCH}", "sha": commit}))


def add_picture(number, data, caption, *, root, env):
    """Store the picture on the pictures branch and show it in the issue. Returns its URL."""
    raw, kind = picture_bytes(data)
    caption = re.sub(r"[\[\]\n]", " ", caption or "").strip()[:200]
    issue = _issue(number, root, env)
    name = repo(root, env)
    _ensure_branch(name, root, env)
    path = f"issue-{number}/{time.strftime('%Y-%m-%d-%H%M%S')}-{secrets.token_hex(3)}.{kind}"
    gh(["api", "-X", "PUT", f"repos/{name}/contents/{path}", "--input", "-"], root=root, env=env,
       stdin=json.dumps({"message": f"Picture for play report #{number}", "branch": PICTURES_BRANCH,
                         "content": base64.b64encode(raw).decode()}), timeout=120)
    url = f"https://raw.githubusercontent.com/{name}/{PICTURES_BRANCH}/{path}"
    _edit_body(number, with_picture(issue.get("body") or "", url, caption), root, env)
    return url


def respond(data, *, root, env):
    """One request from the Reports window. Returns JSON-ready data."""
    if not isinstance(data, dict):
        raise FlagError("The request is not in the expected form.")
    action = data.get("action")
    if action == "list":
        state = data.get("state") if data.get("state") in ("open", "closed") else "open"
        issues = json.loads(gh(["issue", "list", "--label", LABEL, "--state", state, "--limit", "200", "--json",
                                "number,title,state,url,body,comments,createdAt,updatedAt"], root=root, env=env))
        return {"reports": [summary(issue) for issue in issues]}
    number = _number(data.get("number"))
    if action == "view":
        return _view(number, root, env)
    if action == "update":
        note = _text(data.get("note"), 4000, "note")
        title = _text(data.get("title"), 200, "title")
        if not note or not title:
            raise FlagError("The title and the note can't be empty.")
        issue = _issue(number, root, env)
        _edit_body(number, with_note(issue.get("body") or "", note), root, env, title=title)
    elif action == "comment":
        text = _text(data.get("text"), 8000, "comment")
        if not text:
            raise FlagError("Write the comment first.")
        _issue(number, root, env)
        gh(["issue", "comment", str(number), "--body-file", "-"], root=root, env=env, stdin=text)
    elif action == "picture":
        add_picture(number, data.get("picture"), data.get("caption"), root=root, env=env)
    elif action in ("close", "reopen"):
        _issue(number, root, env)
        gh(["issue", action, str(number)], root=root, env=env)
    else:
        raise FlagError("Unknown request.")
    return _view(number, root, env)


__all__ = ["respond", "add_picture", "summary", "with_note", "with_picture", "CAMERAS", "MAX_REQUEST"]
