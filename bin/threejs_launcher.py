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
"""
import atexit
import hashlib
import http.server
import json
import os
from pathlib import Path
import random
import re
import shutil
import signal
import subprocess
import sys
import tempfile
from threading import Event, Thread
import time

import launcher as base  # Reuse the Unreal launcher's safe update check.

ROOT = Path(__file__).resolve().parents[1]
THREE = ROOT / "threejs"
STATE = Path(os.getenv("XDG_STATE_HOME", Path.home() / ".local/state")) / "3d-baseball"
LOG = STATE / "threejs-launch.log"
SAVED = Path(os.getenv("BB_SAVED_GAMES", Path.home() / "3D Baseball Saved Games"))
HALVES = ("both", "top", "bottom")
MAX_INNING = 99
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
    text = (text or "").strip()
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


def export_args(seed, inning=None, half="both"):
    """The arguments after `npm run export --`. The reel is just the seed."""
    args = [parse_seed(seed)]
    if inning is not None:
        args += ["--inning", str(parse_inning(inning)), parse_half(half)]
    return args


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
    if meta.get("whole_game"):
        return seed + ", whole game"
    if meta.get("inning"):
        half = meta.get("half", "both")
        return f"{seed}, inning {meta['inning']}" + ("" if half == "both" else f" ({half})")
    return seed + ", play reel"


# ---------------------------------------------------------------- update

def update():
    """Same safe check as PR 49: only a clean main moves, and only forward."""
    return base.update()


# ---------------------------------------------------------------- saved games

def _sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        for chunk in iter(lambda: file.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _game_commit():
    try:
        return subprocess.run(["git", "-C", ROOT, "rev-parse", "--short=10", "HEAD"], check=True,
                              capture_output=True, text=True, timeout=10).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return ""


def _slug(text, limit=40):
    return re.sub(r"[^A-Za-z0-9]+", "-", text).strip("-")[:limit].strip("-")


def _remove_owned_folder(path, created):
    """Leave a moved or replaced directory alone, even at the original path."""
    try:
        if os.path.samestat(created, path.lstat()):
            shutil.rmtree(path, ignore_errors=True)
    except OSError:
        pass


def save_game(meta, replay, viewer, note, folder=None):
    """Store seed, date, note, the replay file and the viewer it ran in.

    Reserve a unique directory atomically. Only publish game.json after the files are ready."""
    folder = Path(folder or SAVED)
    note = (note or "").strip()[:500]
    now = time.localtime()
    stamp = time.strftime("%Y-%m-%d %H%M%S", now)
    name = f"{stamp} seed {meta['seed']}" + (f" - {_slug(note)}" if _slug(note) else "")
    folder.mkdir(parents=True, exist_ok=True)
    count = 1
    while True:
        work = folder / (name if count == 1 else f"{name} ({count})")
        try:
            work.mkdir()
            break
        except FileExistsError:
            count += 1
    created = work.stat()
    try:
        shutil.copy2(replay, work / "replay.json")
        if viewer and (Path(viewer) / "index.html").is_file():
            shutil.copytree(viewer, work / "viewer")
        record = dict(meta, version=SAVE_VERSION, note=note, saved_at=time.strftime("%Y-%m-%dT%H:%M:%S%z", now),
                      replay_sha256=_sha256(work / "replay.json"), game_commit=_game_commit(),
                      has_viewer=(work / "viewer").is_dir())
        with (work / "game.json").open("x") as file:
            file.write(json.dumps(record, indent=2) + "\n")
    except BaseException:
        _remove_owned_folder(work, created)
        raise
    return work


def list_saved(folder=None):
    """Newest first. Folders that can't be read are skipped, never fatal."""
    folder = Path(folder or SAVED)
    games = []
    if not folder.is_dir():
        return games
    for path in folder.iterdir():
        if path.name.startswith(".") or not (path / "game.json").is_file():
            continue
        try:
            meta = json.loads((path / "game.json").read_text())
            if not isinstance(meta, dict) or not isinstance(meta.get("saved_at"), str):
                continue
            time.strptime(meta["saved_at"], "%Y-%m-%dT%H:%M:%S%z")
            if not isinstance(meta.get("seed"), str) or not meta["seed"] or parse_seed(meta["seed"]) != meta["seed"]:
                continue
            if not isinstance(meta.get("note", ""), str) or not isinstance(meta.get("whole_game", False), bool):
                continue
            meta.get("note", "").encode("utf-8")  # Reject unpaired surrogates before GTK sees them.
            if meta.get("mode", "reel") not in ("reel", "inning", "whole"):
                continue
            if meta.get("inning") is not None:
                if type(meta["inning"]) is not int or meta.get("half", "both") not in HALVES:
                    continue
                parse_inning(meta["inning"])
        except (OSError, ValueError, RecursionError, OverflowError):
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


def check_saved(game):
    """The saved replay must be there and unchanged; otherwise say so in plain words."""
    replay = Path(game["path"]) / "replay.json"
    if not replay.is_file():
        raise LaunchError("This saved game has lost its replay file, so it can't be opened.")
    if game.get("replay_sha256") and _sha256(replay) != game["replay_sha256"]:
        raise LaunchError("This saved game's replay file has changed since it was saved, "
                          "so it can't be shown exactly as it was.")
    return replay


# ---------------------------------------------------------------- tools

def tool_env():
    env = dict(os.environ)
    home = Path.home()
    env["PATH"] = os.pathsep.join([str(home / ".local/opt/node/bin"), str(home / ".cargo/bin"),
                                   str(home / ".local/bin"), env.get("PATH", "")])
    env.pop("npm_config_prefix", None)
    return env


class Quiet(http.server.SimpleHTTPRequestHandler):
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
        self.meta = None
        self.url = None
        self.server = None
        self.thread = None
        self.work = None
        self.work_stat = None
        self.viewer = None
        self.replay = None
        self.saved_path = None
        self.cancelled = Event()
        self.process = None

    # -- running tools
    def run(self, args, *, cwd, on_line=None, failure_hint="Something went wrong."):
        if self.cancelled.is_set():
            raise Cancelled()
        LOG.parent.mkdir(parents=True, exist_ok=True)
        tail = []
        try:
            with LOG.open("a", buffering=1) as log, subprocess.Popen(
                    args, cwd=cwd, env=tool_env(), stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                    stderr=subprocess.STDOUT, text=True, errors="replace", start_new_session=True) as process:
                self.process = process
                if self.cancelled.is_set():
                    self.cancel()
                log.write(f"\n$ {' '.join(map(str, args))}\n")
                for line in process.stdout:
                    log.write(line)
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
            raise LaunchError(f"{failure_hint} {detail}\nDetails: {LOG}", tail)

    def cancel(self):
        self.cancelled.set()
        process = self.process
        if process and process.poll() is None:
            try:
                os.killpg(process.pid, signal.SIGTERM)
            except OSError:
                pass

    # -- steps
    def prepare(self):
        env = tool_env()
        for name, hint in (("npm", "Node.js is missing. Install Node 22 or newer."),
                           ("cargo", "Rust is missing. Install it with rustup.")):
            if not shutil.which(name, path=env["PATH"]):
                raise LaunchError(hint)
        if not (THREE / "package.json").is_file():
            raise LaunchError("The Three.js viewer folder is missing from this copy of the game.")
        # Vite copies public/ wholesale. Give it only this game's replay and viewer sources.
        for pattern in ("*.js", "*.css", "index.html", "package.json", "package-lock.json"):
            for source in THREE.glob(pattern):
                if not source.name.endswith(".test.js"):
                    shutil.copyfile(source, self.work / source.name)
        modules = THREE / "node_modules"
        if (modules / ".bin/vite").is_file() and subprocess.run(
                ["npm", "ls", "--depth=0"], cwd=THREE, env=env, stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0:
            (self.work / "node_modules").symlink_to(modules, target_is_directory=True)
        else:
            self.progress("Installing the viewer's files for this game…")
            self.run(["npm", "ci", "--no-audit", "--no-fund"], cwd=self.work,
                     failure_hint="Couldn't install the viewer's files. Check the internet connection.")

    def export(self, seed, inning=None, half="both", whole=False):
        # npm run changes the working directory to the package root. Run the
        # same Cargo command directly so public/replay.json stays private.
        args = ["cargo", "run", "--manifest-path", ROOT / "sim/Cargo.toml", "--release", "--locked",
                "-p", "bb_game", "--example", "three_replay", "--", *export_args(seed, inning, half)]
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
        self.run(args, cwd=self.work, on_line=line, failure_hint="The game couldn't be played.")
        out = self.work / "public/replay.json"
        try:
            data = json.loads(out.read_text())
        except (OSError, ValueError) as error:
            raise LaunchError("The game was played but its replay file is missing or damaged.") from error
        if not isinstance(data, dict) or data.get("seed") != seed or not data.get("plays"):
            raise LaunchError("The replay is empty or belongs to a different game.")

    def build(self):
        self.progress("Building the viewer…")
        self.viewer = self.work / "viewer"
        self.viewer.mkdir()
        self.run([str(self.work / "node_modules/.bin/vite"), "build", "--outDir", str(self.viewer),
                  "--no-emptyOutDir"], cwd=self.work, failure_hint="The viewer couldn't be built.")
        if not (self.viewer / "replay.json").is_file():
            raise LaunchError("The viewer was built without its replay.")
        if not (self.viewer / "index.html").is_file():
            raise LaunchError("The viewer was built without a page to open.")
        self.replay = self.viewer / "replay.json"

    def serve(self, directory):
        if self.cancelled.is_set():
            raise Cancelled()
        handler = lambda *a, **k: Quiet(*a, directory=str(directory), **k)  # noqa: E731
        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
        self.server.daemon_threads = True
        self.thread = Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}/"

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
    def new_game(self, seed, mode=REEL, inning=1, half="both"):
        """Export, build, serve, open. `seed` may be blank for a random game."""
        seed = parse_seed(seed)
        if mode == INNING:
            inning, half = parse_inning(inning), parse_half(half)
        self.start_work()
        if self.cancelled.is_set():
            raise Cancelled()
        self.meta = {"seed": seed, "mode": ["reel", "inning", "whole"][mode],
                     "inning": inning if mode == INNING else None,
                     "half": half if mode == INNING else None, "whole_game": mode == WHOLE}
        self.prepare()
        self.export(seed, inning if mode == INNING else None, half, whole=mode == WHOLE)
        self.build()
        self.serve(self.viewer)
        self.progress("Opening your browser…")
        self.open()
        return self.url

    def open_saved(self, game, resimulate=False):
        if resimulate:
            return self.new_game(game["seed"], WHOLE if game.get("whole_game") else INNING if game.get("inning")
                                 else REEL, game.get("inning") or 1, game.get("half") or "both")
        replay = check_saved(game)
        self.meta = {k: game.get(k) for k in ("seed", "mode", "inning", "half", "whole_game")}
        self.saved_path = Path(game["path"])
        viewer = self.saved_path / "viewer"
        if (viewer / "index.html").is_file() and (viewer / "replay.json").is_file() and \
                _sha256(viewer / "replay.json") == _sha256(replay):
            self.serve(viewer)  # Exactly the page and replay that were saved.
        else:
            # No saved page: use today's viewer with the saved replay file.
            self.progress("This save has no page of its own, so it opens in today's viewer with the saved replay…")
            self.start_work()
            self.prepare()
            (self.work / "public").mkdir()
            shutil.copy2(replay, self.work / "public/replay.json")
            self.build()
            self.serve(self.viewer)
        self.progress("Opening your browser…")
        self.open()
        return self.url

    def save(self, note):
        if self.saved_path:
            raise LaunchError("This game is already saved.")
        if not self.replay or not self.replay.is_file():
            raise LaunchError("There is no game to save yet.")
        self.saved_path = save_game(self.meta, self.replay, self.viewer, note)
        return self.saved_path

    def start_work(self):
        self.work = Path(tempfile.mkdtemp(prefix="threejs-", dir=self._state())).resolve()
        self.work_stat = self.work.stat()

    @staticmethod
    def _state():
        folder = STATE / "threejs-sessions"
        folder.mkdir(parents=True, exist_ok=True)
        return folder

    def stop(self):
        self.cancel()
        server, self.server = self.server, None
        if server:
            server.shutdown()
            server.server_close()
        if self.work and self.work_stat:
            _remove_owned_folder(self.work, self.work_stat)
            self.work = None


# ---------------------------------------------------------------- terminal mode

def main_cli(argv):
    import argparse
    parser = argparse.ArgumentParser(prog="threejs_launcher.py")
    parser.add_argument("--serve", nargs="?", const="", metavar="SEED")
    parser.add_argument("--inning", metavar="N")
    parser.add_argument("--half", default="both")
    parser.add_argument("--whole-game", action="store_true")
    parser.add_argument("--save", metavar="NOTE")
    parser.add_argument("--no-update", action="store_true")
    parser.add_argument("--open", action="store_true", help="open the default browser")
    parser.add_argument("--list-saved", action="store_true")
    parser.add_argument("--open-saved", metavar="NAME")
    parser.add_argument("--resimulate", action="store_true")
    args = parser.parse_args(argv)
    if args.list_saved:
        for game in list_saved():
            print(f"{game['path'].name}\t{saved_title(game)}\t{describe(game)}")
        return 0
    session = Session(progress=lambda m: print(m, flush=True), open_browser=args.open)
    atexit.register(session.stop)
    def terminate(*_):
        session.cancel()  # Don't wait for npm or cargo to finish.
        sys.exit(0)

    for sig in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, terminate)
    try:
        if args.serve is not None:
            if not args.no_update:
                print(update(), flush=True)
            mode = WHOLE if args.whole_game else INNING if args.inning else REEL
            if mode != REEL and not inning_supported():
                raise LaunchError("This version of the game can only show the play reel.")
            session.new_game(args.serve, mode, args.inning or 1, args.half)
        elif args.open_saved:
            match = [g for g in list_saved() if g["path"].name == args.open_saved]
            if not match:
                raise LaunchError(f"No saved game named {args.open_saved!r}.")
            session.open_saved(match[0], args.resimulate)
        else:
            parser.error("choose --serve, --list-saved or --open-saved")
        if args.save is not None:
            print(f"SAVED {session.save(args.save)}", flush=True)
    except (LaunchError, ValueError) as error:
        print(f"ERROR {error}", file=sys.stderr, flush=True)
        return 1
    print(f"URL {session.url}", flush=True)
    sys.stdin.read()  # Run until the terminal or the parent closes the pipe.
    return 0


# ---------------------------------------------------------------- window

def main_gui():
    import gi
    gi.require_version("Adw", "1")
    gi.require_version("Gtk", "4.0")
    from gi.repository import Adw, GLib, Gtk

    os.environ["PATH"] = tool_env()["PATH"]
    app = Adw.Application(application_id="org.baseball.ThreeJsLauncher")

    def create_window(app):
        window = Adw.ApplicationWindow(application=app, title="3D Baseball (Three.js)", default_width=420,
                                       resizable=False)
        view = Adw.ToolbarView()
        view.add_top_bar(Adw.HeaderBar())
        window.set_content(view)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16, margin_top=8, margin_bottom=24,
                      margin_start=24, margin_end=24)
        view.set_content(box)
        box.append(Gtk.Image.new_from_file(str(ROOT / "bin/icon.svg")))
        box.get_last_child().set_pixel_size(64)
        status = Gtk.Label(wrap=True, max_width_chars=44, justify=Gtk.Justification.CENTER)
        spinner = Gtk.Spinner()
        box.append(spinner)
        box.append(status)

        # New game
        menu = Adw.PreferencesGroup()
        seed = Adw.EntryRow(title="Seed (blank for a new random game)", input_purpose=Gtk.InputPurpose.DIGITS)
        watch = Adw.ComboRow(title="Watch", model=Gtk.StringList.new(
            ["Play reel (six plays)", "An inning", "Whole game"]))
        inning = Adw.SpinRow.new_with_range(1, MAX_INNING, 1)
        inning.set_title("Inning")
        half = Adw.ComboRow(title="Half", model=Gtk.StringList.new(["Both halves", "Top", "Bottom"]))
        for row in (seed, watch, inning, half):
            menu.add(row)
        box.append(menu)
        start_button = Gtk.Button(label="Watch a new game")
        start_button.add_css_class("suggested-action")
        start_button.add_css_class("pill")
        box.append(start_button)
        saved_button = Gtk.Button(label="Open a saved game…")
        saved_button.add_css_class("pill")
        box.append(saved_button)

        # Saved games
        saved_group = Adw.PreferencesGroup(title="Saved games")
        saved_scroll = Gtk.ScrolledWindow(min_content_height=220, max_content_height=320,
                                          propagate_natural_height=True)
        saved_scroll.set_child(saved_group)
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
        note = Adw.EntryRow(title="Note (what to look for)")
        save_group.add(note)
        save_button = Gtk.Button(label="Save this game")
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
            inning.set_visible(index == 1)
            half.set_visible(index == 1)

        def say(message):
            GLib.idle_add(status.set_text, message)

        def worker(task, done):
            def run():
                try:
                    result = task()
                except Cancelled:
                    return
                except (LaunchError, ValueError) as error:
                    GLib.idle_add(done, None, str(error))
                except Exception as error:  # Never leave the window stuck on a spinner.
                    print(error, file=sys.stderr)
                    GLib.idle_add(done, None, f"Something unexpected went wrong. Details: {LOG}")
                else:
                    GLib.idle_add(done, result, "")
            state["worker"] = Thread(target=run)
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
            save_button.set_visible(session.saved_path is None)  # A game opened from a save is already saved.

        def begin(session, task):
            state["session"] = session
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
            begin(session, lambda: session.new_game(text, index, inning_value, half_value))

        def open_saved(game, resimulate):
            session = Session(progress=say)
            begin(session, lambda: session.open_saved(game, resimulate))

        def show_saved(*_):
            for row in list(state.get("rows", [])):
                saved_group.remove(row)
            state["rows"] = []
            games = list_saved()
            status.set_text("" if games else "No saved games yet. Watch a game and choose Save this game.")
            for game in games:
                row = Adw.ExpanderRow(title=GLib.markup_escape_text(saved_title(game)),
                                      subtitle=GLib.markup_escape_text(describe(game)))
                for label, hint, redo in (
                        ("Open exactly as it was saved", "Uses the saved replay and the viewer it ran in", False),
                        ("Re-simulate with today's code", "Plays the same seed again; it may differ", True)):
                    choice = Adw.ActionRow(title=label, subtitle=hint, activatable=True)
                    choice.add_suffix(Gtk.Image(icon_name="go-next-symbolic"))
                    choice.connect("activated", lambda _r, g=game, r=redo: open_saved(g, r))
                    row.add_row(choice)
                saved_group.add(row)
                state["rows"].append(row)
            show("saved")

        def again(*_):
            session = state["session"]
            try:
                session.open()
            except LaunchError as error:
                status.set_text(str(error))

        def ask_note(*_):
            save_group.set_visible(True)
            confirm_save.set_visible(True)
            save_button.set_visible(False)
            note.grab_focus()

        def do_save(*_):
            session = state["session"]
            try:
                path = session.save(note.get_text())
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
            session = state["session"]
            if session:
                session.cancel()
                state["worker"].join()  # Never delete files underneath the build.
                session.stop()
            return False

        def ready(message):
            state["notice"] = message
            state["inning"] = inning_supported()
            to_menu(message)
            return False

        start_button.connect("clicked", start)
        saved_button.connect("clicked", show_saved)
        back_button.connect("clicked", lambda *_: to_menu())
        again_button.connect("clicked", again)
        save_button.connect("clicked", ask_note)
        confirm_save.connect("clicked", do_save)
        stop_button.connect("clicked", stop)
        note.connect("entry-activated", do_save)
        watch.connect("notify::selected", select)
        window.connect("close-request", closing)
        select()
        show("busy")
        status.set_text("Checking for updates…")
        window.present()
        Thread(target=lambda: GLib.idle_add(ready, update()), daemon=True).start()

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

    app.connect("activate", activate)
    try:
        from gi.repository import GLibUnix
        add_signal = GLibUnix.signal_add
    except ImportError:  # Older PyGObject
        add_signal = GLib.unix_signal_add
    for number in (signal.SIGTERM, signal.SIGINT):
        add_signal(GLib.PRIORITY_DEFAULT, number, stop_all)
    return app.run([sys.argv[0]])


if __name__ == "__main__":
    sys.exit(main_cli(sys.argv[1:]) if len(sys.argv) > 1 else main_gui())
