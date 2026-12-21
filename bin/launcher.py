#!/usr/bin/python3
"""App-menu launcher. Command-line games still use bin/play.sh directly."""
from contextlib import closing
import os
from pathlib import Path
import random
import re
import sqlite3
import subprocess
import sys
from threading import Thread

ROOT = Path(__file__).resolve().parents[1]
MAIN = Path.home() / "Projects/3D Baseball"
LOG = Path(os.getenv("XDG_STATE_HOME", Path.home() / ".local/state")) / "3d-baseball/launch.log"
UE = Path(os.getenv("UE_ROOT", Path.home() / "UnrealEngine/5.8.4"))
LEAGUE = Path(os.getenv("BB_LEAGUE_FILE", ROOT / "client/Saved/Leagues/b9-sample.bbl"))
# Before league.sh creates its ten-club sample, use small_teams(10) in teams.rs order.
SAMPLE = ["Boston Lanterns", "New York Skyliners", "Toronto Northmen", "Baltimore Stevedores",
          "Tampa Pelicans", "Chicago Smokestacks", "Cleveland Ironmen", "Detroit Foundry",
          "Kansas City Cattlemen", "Minneapolis Loons"]
HUB, EXHIBITION, REPLAY, RERUN = range(4)


def clubs():
    if LEAGUE.is_file():
        try:
            with closing(sqlite3.connect(LEAGUE.absolute().as_uri() + "?mode=ro", uri=True)) as db:
                rows = db.execute("SELECT id, city || ' ' || nickname FROM team ORDER BY id").fetchall()
                if rows:
                    return rows
        except sqlite3.Error:
            pass  # Let the Hub explain a damaged or incompatible save.
    return list(enumerate(SAMPLE))


def game_blocker():
    """Match terminal launches too, as bin/play.sh does."""
    try:
        result = subprocess.run(
            ["pgrep", "-f", r"UnrealEditor.*BaseballClient\.uproject"],
            stdout=subprocess.DEVNULL,
        )
    except OSError as error:
        print(error, file=sys.stderr)
    else:
        if result.returncode == 1:
            return None
        if result.returncode == 0:
            return "A game is already open. Close it (Esc or Q) before starting another."
    return "Couldn't check for a running game. Check that pgrep is installed and try again."


def update():
    """Only the installed primary checkout may move: back to main when clean, then forward."""
    if ROOT != MAIN or not (ROOT / ".git").is_dir() or (ROOT / ".git").is_symlink():
        return "Outside the main game folder. Using this copy without updating."

    # Don't let an inherited GIT_DIR or GIT_WORK_TREE redirect an update.
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env["GIT_TERMINAL_PROMPT"] = "0"

    def git(*args, timeout=30):
        return subprocess.run(
            ["git", "-C", ROOT, *args], env=env, check=True, capture_output=True,
            text=True, errors="replace", timeout=timeout,
        ).stdout.strip()

    def blocked():
        reason = game_blocker()
        if reason:
            return reason
        if git("rev-parse", "--show-toplevel") != str(ROOT):
            return "This folder is not on main."
        # AGENTS.md rule 2: nobody works in this folder, so a clean one can go back to main.
        # Unsaved work, or commits that no branch would keep, stay exactly where they are.
        branch = git("branch", "--show-current")
        if git("status", "--porcelain", "--untracked-files=normal"):
            return "You have local changes." if branch == "main" else \
                "This folder is not on main and has local changes."
        if any((ROOT / ".git" / name).exists() for name in
               ("MERGE_HEAD", "rebase-merge", "rebase-apply", "CHERRY_PICK_HEAD", "REVERT_HEAD")):
            return "A Git operation is still in progress."
        if not branch and git("rev-list", "-n1", "HEAD", "--not", "--branches", "--remotes"):
            return "This folder is not on main and has commits that are on no branch."

    kept = "Couldn't update the game. You'll play the version on this laptop."
    try:
        reason = blocked()
        if reason:
            return reason + " Skipped the update and kept your copy."
        start = git("rev-parse", "HEAD")
        current = "Your game is up to date."
        try:
            git("fetch", "--no-tags", "--no-recurse-submodules", "--no-auto-maintenance",
                "origin", "refs/heads/main:refs/remotes/origin/main")
        except (OSError, subprocess.SubprocessError) as error:
            # Offline still puts the folder back on main, with the main this laptop last saw.
            print(error, getattr(error, "stderr", ""), file=sys.stderr)
            current = kept
        target = git("rev-parse", "refs/remotes/origin/main")
        branch = git("branch", "--show-current")
        if start == target and branch == "main":
            return current
        reason = blocked()
        if reason:
            return reason + " Skipped the update and kept your copy."
        # Decide before moving anything, so a refusal leaves the folder as it was found.
        if git("rev-list", "--count", f"{target}..refs/heads/main") != "0":
            return "Your copy has its own commits. It can't fast-forward, so you'll play this version."
        # Let Git finish writing the worktree, index and HEAD even for large updates.
        if branch != "main":
            git("switch", "main", timeout=None)
            print(f"This folder was on {branch or 'no branch'}. Put it back on main.", file=sys.stderr)
        git("merge", "--ff-only", "--no-autostash", target, timeout=None)
        # The same files as before need no restart, whichever branch name they were under.
        return current if start == target else "Updated to the latest version."
    except (OSError, subprocess.SubprocessError) as error:
        print(error, getattr(error, "stderr", ""), file=sys.stderr)
        return kept


def game_command(mode, models, club, seed, play):
    options = ["-BbBaseLineup"] if models else []
    if mode == HUB:
        if club is not None:
            options.append(f"-BbClub={club}")
        return [ROOT / "client/league.sh", "hub", *options]
    if mode in (EXHIBITION, RERUN):
        seed = seed.strip() or str(random.randrange(100000))
        if not re.fullmatch("[0-9]{1,20}", seed) or int(seed) >= 2**64:
            raise ValueError("Use a whole number for the seed, or leave it blank for a random game.")
        if mode == RERUN:
            return [ROOT / "bin/play.sh", "--rerun", seed]
        if not (UE / "Engine/Binaries/Linux/UnrealEditor").is_file():
            return [ROOT / "bin/play.sh", seed]  # Existing Rerun fallback asks first.
        return [ROOT / "client/run.sh", seed, *options]
    if not play or not play.is_file() or play.suffix != ".toml":
        raise ValueError("Choose a saved play (.toml) first.")
    return [ROOT / "client/run.sh", f"-BbSavedPlay={play}", *options]


def launch(command, progress, finished):
    """Keep GTK responsive through the first build and report failures even after startup."""
    reason = game_blocker()
    if reason:
        finished(reason)
        return
    try:
        if command[0] == ROOT / "bin/play.sh":
            # The original viewer shortcut handles its own notifications and launch.log.
            progress("viewer")
            result = subprocess.run(command, cwd=ROOT).returncode
            finished(f"Couldn't open the viewer. See {LOG}" if result else "")
            return
        LOG.parent.mkdir(parents=True, exist_ok=True)
        failure = ""
        starting = False
        with LOG.open("w", buffering=1) as log, subprocess.Popen(
            command, cwd=ROOT, env=dict(os.environ, BB_LAUNCHER="1"),
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            text=True, errors="replace",
        ) as process:
            for line in process.stdout:
                log.write(line)
                if line.startswith("BB_LAUNCH "):
                    stage = line.removeprefix("BB_LAUNCH ").strip()
                    failure = ""
                    starting = stage == "starting"
                    progress("Opening the game…" if starting else stage)
                elif starting and "LogInit: Display: Engine is initialized." in line:
                    starting = False
                    progress("playing")
                elif not failure and re.search(r"error:|failed:|not found|no such file", line, re.I):
                    failure = line.strip()[:180]
                elif line.startswith("Creating the ten-club sample"):
                    progress(line.strip())
                elif match := re.match(r"\[(\d+)/(\d+)\]", line):
                    progress(f"Building the game… {match[1]} of {match[2]} steps")
            result = process.wait()
        if result:
            detail = failure or "The game stopped unexpectedly."
            finished(f"{detail}\nSee {LOG}")
        else:
            finished("")
    except OSError as error:
        finished(f"Couldn't start the game. {error}")


def activate(app, create_window, requested=None):
    windows = app.get_windows()
    if windows:
        window = windows[0]
        # The choices are hidden during updates, builds and play.
        if requested is not None and window.mode.is_visible():
            window.mode.set_selected(requested)
        window.present()
        return
    create_window(app, HUB if requested is None else requested)


def command_line(app, command, create_window):
    # Gio delivers each desktop invocation to the primary process.
    args = command.get_arguments()[1:]
    requested = RERUN if "--rerun" in args else EXHIBITION if "--ask" in args else None
    activate(app, create_window, requested)
    return 0


if __name__ == "__main__":
    import gi
    gi.require_version("Adw", "1")
    gi.require_version("Gtk", "4.0")
    from gi.repository import Adw, Gio, GLib, Gtk

    os.environ["PATH"] = f"{Path.home()}/.cargo/bin:{Path.home()}/.local/bin:{os.environ['PATH']}"
    app = Adw.Application(application_id="org.baseball.Launcher",
                          flags=Gio.ApplicationFlags.HANDLES_COMMAND_LINE)

    def create_window(app, initial):
        window = Adw.ApplicationWindow(application=app, title="3D Baseball", default_width=400,
                                       resizable=False)
        view = Adw.ToolbarView()
        view.add_top_bar(Adw.HeaderBar())
        window.set_content(view)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16, margin_top=8,
                      margin_bottom=24, margin_start=24, margin_end=24)
        view.set_content(box)
        box.append(Gtk.Image.new_from_file(str(ROOT / "bin/icon.svg")))
        box.get_last_child().set_pixel_size(64)
        status = Gtk.Label(wrap=True, max_width_chars=40, justify=Gtk.Justification.CENTER)
        spinner = Gtk.Spinner()
        box.append(spinner)
        box.append(status)
        group = Adw.PreferencesGroup()
        box.append(group)
        mode = Adw.ComboRow(title="Play", model=Gtk.StringList.new(
            ["League Hub", "Exhibition game", "Saved play", "Rerun viewer"]), selected=initial)
        window.mode = mode
        # Leave the saved club alone unless the user explicitly picks a team.
        teams = [(None, "Use the league’s saved club"), *clubs()]
        club = Adw.ComboRow(title="My club", model=Gtk.StringList.new([name for _, name in teams]))
        seed = Adw.EntryRow(title="Seed (blank for a random game)", input_purpose=Gtk.InputPurpose.DIGITS)
        saved = Adw.ActionRow(title="Choose a saved play…", activatable=True, title_lines=1, use_markup=False)
        saved.add_suffix(Gtk.Image(icon_name="folder-open-symbolic"))
        models = Adw.SwitchRow(title="New player models", active=True)
        for row in (mode, club, seed, saved, models):
            group.add(row)
        button = Gtk.Button()
        button.add_css_class("suggested-action")
        button.add_css_class("pill")
        box.append(button)
        play = None
        notice = ""

        def select(*_):
            index = mode.get_selected()
            status.set_text(notice)
            club.set_visible(index == HUB)
            seed.set_visible(index in (EXHIBITION, RERUN))
            saved.set_visible(index == REPLAY)
            models.set_visible(index != RERUN)
            button.set_label(["Open League Hub", "Watch game", "Watch saved play", "Open Rerun"][index])

        def choose(*_):
            def selected(dialog, result):
                nonlocal play
                try:
                    file = dialog.open_finish(result)
                except GLib.Error:
                    return
                if file.get_path():
                    play = Path(file.get_path())
                    saved.set_title(play.name)
                    status.set_text(notice)

            files = Gio.ListStore.new(Gtk.FileFilter)
            toml = Gtk.FileFilter(name="Saved plays")
            toml.add_pattern("*.toml")
            files.append(toml)
            dialog = Gtk.FileDialog(title="Open a saved play", filters=files,
                                    initial_folder=Gio.File.new_for_path(str(ROOT / "saved-plays")))
            dialog.open(window, None, selected)

        def busy(message):
            status.set_text(message)
            spinner.set_visible(True)
            spinner.start()
            group.set_visible(False)
            button.set_visible(False)
            window.set_deletable(False)

        def ready(message, *, error=False):
            nonlocal notice
            if not error:
                notice = message
            status.set_text(message)
            spinner.stop()
            spinner.set_visible(False)
            group.set_visible(True)
            button.set_visible(True)
            window.set_hide_on_close(False)
            window.set_deletable(True)
            window.present()

        def progress(message):
            if message in ("playing", "viewer"):
                status.set_text("Close the game or viewer before starting another.")
                spinner.stop()
                spinner.set_visible(False)
                window.set_hide_on_close(True)
                window.set_deletable(True)
                window.set_visible(False)
            else:
                status.set_text(message)

        def finished(error):
            if error:
                ready(error, error=True)
            else:
                app.quit()

        def start(*_):
            try:
                command = game_command(mode.get_selected(), models.get_active(),
                                       teams[club.get_selected()][0], seed.get_text(), play)
            except ValueError as error:
                status.set_text(str(error))
                return
            busy("Preparing the game…")
            Thread(target=launch, args=(command, lambda msg: GLib.idle_add(progress, msg),
                                        lambda err: GLib.idle_add(finished, err))).start()

        select()
        mode.connect("notify::selected", select)
        saved.connect("activated", choose)
        button.connect("clicked", start)
        busy("Checking for updates…")
        window.present()
        Thread(target=lambda: GLib.idle_add(ready, update())).start()

    app.connect("activate", activate, create_window)
    app.connect("command-line", command_line, create_window)
    sys.exit(app.run(sys.argv))
