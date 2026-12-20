#!/usr/bin/python3
"""List, replay with screenshots, open, or resolve saved play comments.

Examples:
  python3 bin/play_comments.py
  python3 bin/play_comments.py replay --out /tmp/comment-shots
  python3 bin/play_comments.py open "<comment id>" --open
  python3 bin/play_comments.py resolve "<comment id>" --note "Fixed in PR #123"
"""
import argparse
import base64
import http.server
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
from threading import Thread

import threejs_comments as comments
import threejs_launcher as launcher

ROOT = Path(__file__).resolve().parents[1]
THREE = ROOT / "threejs"


def _describe_game(item):
    league = item.get("league")
    if league and league.get("codes"):
        codes = " @ ".join(league["codes"])
        day = league.get("day")
        prefix = f"Day {day} · {codes}" if day is not None else codes
        return f"{prefix} · Play #{item['play_index']}"
    seed = item.get("seed")
    if seed is not None:
        return f"Seed {seed} · Play #{item['play_index']}"
    return f"Play #{item['play_index']}"


def _public_record(item):
    out = {k: v for k, v in item.items() if not isinstance(v, Path)}
    out["path"] = str(item["path"])
    out["replay_path"] = str(item["replay_path"])
    if "snapshot_path" in item:
        out["snapshot_path"] = str(item["snapshot_path"])
    return out


def _build_viewer(target_dir):
    """Build the current Three.js viewer once into target_dir (without replay.json)."""
    deps = THREE
    if not (deps / "node_modules/.bin/vite").is_file():
        session = launcher.Session()
        session.start_work()
        try:
            session.prepare()
            deps = session.dependencies
        finally:
            session.stop()
    proc = subprocess.run(
        ["node", str(ROOT / "bin/build_threejs.mjs"), str(THREE)],
        cwd=deps,
        env=launcher.tool_env(),
        stdin=subprocess.DEVNULL,
        capture_output=True,
        check=False,
    )
    if proc.returncode:
        detail = proc.stderr.decode(errors="replace").strip() or "build failed"
        raise RuntimeError(f"Could not build the Three.js viewer: {detail}")
    target_dir = Path(target_dir)
    for line in proc.stdout.splitlines():
        name, content = json.loads(line)
        dest = target_dir / launcher._public_name(name)
        dest.write_bytes(base64.b64decode(content, validate=True))


class _QuietHandler(http.server.SimpleHTTPRequestHandler):
    def translate_path(self, path):
        translated = super().translate_path(path)
        name = os.path.relpath(translated, self.directory)
        if "/" in name:
            return os.path.join(self.directory, launcher._public_name(name))
        return translated

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def log_message(self, *args):
        pass


def _serve(directory):
    handler = lambda *a, **k: _QuietHandler(*a, directory=str(directory), **k)  # noqa: E731
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    server.daemon_threads = True
    thread = Thread(target=server.serve_forever, daemon=True)
    thread.start()
    url = f"http://127.0.0.1:{server.server_address[1]}/"
    return server, url


def _target_url(base_url, item):
    return f"{base_url}?t={item['time']}&view={item['camera']}"


def _select_comments(args):
    if args.ids:
        return [comments.load_comment(comment_id, folder=args.dir) for comment_id in args.ids]
    return comments.list_comments(folder=args.dir, include_closed=args.all)


def cmd_list(args):
    items = comments.list_comments(folder=args.dir, include_closed=args.all)
    if args.json:
        print(json.dumps([_public_record(item) for item in items], indent=2))
        return 0
    if not items:
        label = "comments" if args.all else "open comments"
        print(f"No {label} found in {Path(args.dir or comments.default_folder())}.")
        return 0
    for item in items:
        snap = f"\n  snapshot: {item['snapshot_path']}" if "snapshot_path" in item else ""
        commit = f" · commit {item['game_commit']}" if item.get("game_commit") else ""
        status = f" [{item['status']}]" if args.all else ""
        print(
            f"{item['id']}{status}\n"
            f"  {_describe_game(item)} · {item['summary']}\n"
            f"  at {item['time']:.3f} s · camera {item['camera']}{commit}\n"
            f"  comment: {item['comment']}\n"
            f"  replay: {item['replay_path']}{snap}"
        )
    return 0


def cmd_resolve(args):
    updated = comments.resolve_comment(args.id, note=args.note, folder=args.dir)
    if args.json:
        print(json.dumps({k: str(v) if isinstance(v, Path) else v for k, v in updated.items()}, indent=2))
    else:
        print(f"Resolved {updated['id']}")
    return 0


def cmd_open(args):
    item = comments.load_comment(args.id, folder=args.dir)
    with tempfile.TemporaryDirectory(prefix="bb-comment-open-") as temp:
        viewer_dir = Path(temp)
        _build_viewer(viewer_dir)
        shutil.copyfile(item["replay_path"], viewer_dir / "replay.json")
        server, base_url = _serve(viewer_dir)
        url = _target_url(base_url, item)
        def handle_signal(*_):
            raise KeyboardInterrupt

        for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
            signal.signal(sig, handle_signal)
        try:
            print(f"URL {url}", flush=True)
            print(f"COMMENT {item['comment']}", flush=True)
            if args.open:
                subprocess.Popen(
                    [os.getenv("BB_BROWSER", "xdg-open"), url],
                    stdin=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    start_new_session=True,
                )
            sys.stdin.read()
        except KeyboardInterrupt:
            pass
        finally:
            server.shutdown()
            server.server_close()
    return 0


def _capture_screenshots(items, out_dir):
    from playwright.sync_api import sync_playwright

    out_dir.mkdir(parents=True, exist_ok=True)
    results = []
    failed = False
    with tempfile.TemporaryDirectory(prefix="bb-comment-replay-") as temp:
        viewer_dir = Path(temp)
        _build_viewer(viewer_dir)
        server, base_url = _serve(viewer_dir)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(
                    headless=True,
                    args=[
                        "--use-gl=angle",
                        "--use-angle=swiftshader-webgl",
                        "--enable-webgl",
                        "--enable-unsafe-swiftshader",
                        "--ignore-gpu-blocklist",
                    ],
                )
                try:
                    page = browser.new_page(viewport={"width": 1280, "height": 720})
                    page.set_default_timeout(60000)
                    for item in items:
                        errors = []
                        on_error = lambda error, bucket=errors: bucket.append(str(error))  # noqa: E731
                        page.on("pageerror", on_error)
                        shutil.copyfile(item["replay_path"], viewer_dir / "replay.json")
                        url = _target_url(base_url, item)
                        shot_path = out_dir / f"{item['id']}.png"
                        try:
                            page.goto(url, wait_until="domcontentloaded")
                            page.locator("[role=alert]").wait_for(state="hidden", timeout=60000)
                            # Allow camera placement, resize, and the WebGL draw to settle.
                            page.evaluate(
                                """() => new Promise((done) =>
                                    requestAnimationFrame(() => requestAnimationFrame(done)))"""
                            )
                            clock_text = page.locator("#clock").inner_text()
                            camera_used = page.input_value("#view")
                            page.screenshot(path=str(shot_path))
                            status = "ok" if not errors else "error"
                            if errors:
                                failed = True
                            results.append({
                                **_public_record(item),
                                "status_replay": status,
                                "rendered_clock": clock_text,
                                "rendered_camera": camera_used,
                                "screenshot_path": str(shot_path),
                                "errors": errors,
                            })
                        except Exception as error:
                            failed = True
                            results.append({
                                **_public_record(item),
                                "status_replay": "error",
                                "errors": [*errors, str(error)],
                            })
                        finally:
                            page.remove_listener("pageerror", on_error)
                finally:
                    browser.close()
        finally:
            server.shutdown()
            server.server_close()
    return results, failed


def cmd_replay(args):
    items = _select_comments(args)
    if not items:
        if args.json:
            print("[]")
        else:
            label = "comments" if args.all else "open comments"
            print(f"No {label} found in {Path(args.dir or comments.default_folder())}.")
        return 0
    out_dir = Path(args.out) if args.out else Path(tempfile.mkdtemp(prefix="bb-comment-shots-"))
    results, failed = _capture_screenshots(items, out_dir)
    if args.json:
        print(json.dumps(results, indent=2))
    else:
        for entry in results:
            print(
                f"{entry['id']}\n"
                f"  {_describe_game(entry)} · {entry['summary']}\n"
                f"  requested {entry['time']:.3f} s ({entry['camera']})"
                + (
                    f" · rendered {entry['rendered_clock']} ({entry['rendered_camera']})"
                    if "rendered_clock" in entry
                    else ""
                )
                + f"\n  comment: {entry['comment']}"
            )
            if "snapshot_path" in entry:
                print(f"  saved snapshot: {entry['snapshot_path']}")
            if "screenshot_path" in entry:
                print(f"  replayed image: {entry['screenshot_path']}")
            if entry["errors"]:
                print(f"  errors: {'; '.join(entry['errors'])}")
    return 1 if failed else 0


def build_parser():
    parser = argparse.ArgumentParser(prog="play_comments.py")
    parser.add_argument("--dir", help="folder holding saved play comments")
    sub = parser.add_subparsers(dest="command")

    listing = sub.add_parser("list", help="list saved play comments")
    listing.add_argument("--dir", dest="dir", default=argparse.SUPPRESS)
    listing.add_argument("--all", action="store_true", help="include resolved comments")
    listing.add_argument("--json", action="store_true")

    replay = sub.add_parser("replay", help="replay open comments at their saved time and camera")
    replay.add_argument("ids", nargs="*", help="specific comment ids (default: all open)")
    replay.add_argument("--dir", dest="dir", default=argparse.SUPPRESS)
    replay.add_argument("--out", help="folder where screenshots are saved")
    replay.add_argument("--all", action="store_true", help="include resolved comments")
    replay.add_argument("--json", action="store_true")

    opener = sub.add_parser("open", help="serve one saved comment in the browser")
    opener.add_argument("id")
    opener.add_argument("--dir", dest="dir", default=argparse.SUPPRESS)
    opener.add_argument("--open", action="store_true", help="open the default browser")

    resolver = sub.add_parser("resolve", help="mark a comment as resolved")
    resolver.add_argument("id")
    resolver.add_argument("--dir", dest="dir", default=argparse.SUPPRESS)
    resolver.add_argument("--note", default="")
    resolver.add_argument("--json", action="store_true")
    return parser


def main(argv=None):
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.command is None:
        args.command = "list"
        args.all = False
        args.json = False
    try:
        if args.command == "list":
            return cmd_list(args)
        if args.command == "replay":
            return cmd_replay(args)
        if args.command == "open":
            return cmd_open(args)
        if args.command == "resolve":
            return cmd_resolve(args)
        parser.error("unknown command")
    except (comments.CommentError, RuntimeError, OSError) as error:
        print(f"ERROR {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
