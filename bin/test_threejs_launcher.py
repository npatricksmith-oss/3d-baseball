"""Run with python3 bin/test_threejs_launcher.py. No desktop or network needed.

The determinism check also needs Rust: it is skipped without cargo, and set BB_SKIP_SLOW=1 to skip it."""
import base64
import http.client
import io
import json
import os
import re
import shutil
import signal
import socket
import sys
import subprocess
import tempfile
import time
import unittest
import urllib.error
import urllib.request
from contextlib import contextmanager
from pathlib import Path
from queue import Queue
from threading import Event, Thread
from unittest.mock import MagicMock, patch

import launcher as unreal
import threejs_files as files
import threejs_launcher as app
from test_launcher import git


class Choices(unittest.TestCase):
    def test_blank_seed_is_a_new_random_game(self):
        seeds = {app.parse_seed("") for _ in range(30)} | {app.parse_seed("   "), app.parse_seed(None)}
        self.assertGreater(len(seeds), 5)
        for seed in seeds:
            self.assertTrue(seed.isdigit() and 0 < int(seed) < 100000)

    def test_typed_seed(self):
        self.assertEqual(app.parse_seed(" 42 "), "42")
        self.assertEqual(app.parse_seed("007"), "7")
        self.assertEqual(app.parse_seed(str(2**64 - 1)), str(2**64 - 1))
        for bad in ["-1", "-ExecCmds", "4.2", "1e3", "abc", str(2**64), "1" * 21, "४२"]:
            with self.assertRaises(ValueError, msg=bad):
                app.parse_seed(bad)

    def test_inning_and_half(self):
        self.assertEqual(app.parse_inning(" 3 "), 3)
        self.assertEqual(app.parse_inning("99"), 99)
        for bad in ["0", "100", "x", "", "2.5", "-1"]:
            with self.assertRaises(ValueError, msg=bad):
                app.parse_inning(bad)
        self.assertEqual(app.parse_half(None), "both")
        self.assertEqual(app.parse_half("TOP"), "top")
        with self.assertRaises(ValueError):
            app.parse_half("middle")

    def test_exporter_arguments(self):
        self.assertEqual(app.export_args("42"), ["42"])
        self.assertEqual(app.export_args("42", 3, "top"), ["42", "--inning", "3", "top"])
        self.assertEqual(app.export_args("7", 1), ["7", "--inning", "1", "both"])
        with self.assertRaises(ValueError):
            app.export_args("--inning")
        with self.assertRaises(ValueError):
            app.export_args("1", 0)

    def test_inning_mode_is_detected_not_assumed(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            self.assertFalse(app.inning_supported(root))
            exporter = root / "sim/crates/bb_game/examples/three_replay.rs"
            exporter.parent.mkdir(parents=True)
            exporter.write_text('fn main() { let seed = args.next(); }')
            (root / "threejs").mkdir()
            self.assertFalse(app.inning_supported(root))
            exporter.write_text('Some("--inning") => inning::export(),')
            self.assertFalse(app.inning_supported(root))  # The viewer must know innings too.
            (root / "threejs/inning.js").touch()
            self.assertTrue(app.inning_supported(root))

    def test_descriptions(self):
        self.assertEqual(app.describe({"seed": "9"}), "Seed 9, play reel")
        self.assertEqual(app.describe({"seed": "9", "inning": 2, "half": "top"}), "Seed 9, inning 2 (top)")
        self.assertEqual(app.describe({"seed": "9", "inning": 2, "half": "both"}), "Seed 9, inning 2")
        self.assertEqual(app.describe({"seed": "9", "whole_game": True}), "Seed 9, whole game")

    def test_terminal_command_is_executable(self):
        subprocess.run([app.ROOT / "bin/threejs_launcher.py", "--help"], check=True, capture_output=True)


class Update(unittest.TestCase):
    """The Three.js launcher uses the same check as PR 49, on the same main folder."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.origin = Path(folder.name)
        self.root = self.origin / "3D Baseball"
        git(self.origin, "init", "-q", "-b", "main")
        (self.origin / "game").write_text("original")
        git(self.origin, "add", "game")
        git(self.origin, "commit", "-qm", "First version")
        git(self.origin, "clone", "-q", ".", self.root)
        (self.origin / "game").write_text("updated")
        git(self.origin, "commit", "-qam", "New version")
        self.enterContext(patch.multiple(unreal, ROOT=self.root, MAIN=self.root))
        self.enterContext(patch.object(unreal, "game_blocker", return_value=None))

    def test_clean_main_fast_forwards(self):
        self.assertIn("Updated", app.update())
        self.assertEqual((self.root / "game").read_text(), "updated")
        self.assertIn("up to date", app.update())

    def test_local_work_is_kept_and_explained(self):
        (self.root / "game").write_text("my edit")
        self.assertIn("local changes", app.update())
        self.assertEqual((self.root / "game").read_text(), "my edit")

    def test_diverged_copy_is_kept_and_explained(self):
        (self.root / "mine").write_text("x")
        git(self.root, "add", "mine")
        git(self.root, "commit", "-qm", "Local commit")
        self.assertIn("fast-forward", app.update())
        self.assertFalse((self.root / "game").read_text() == "updated")

    def test_other_branch_goes_back_to_main_and_other_folder_does_not_update(self):
        git(self.root, "switch", "-qc", "feature")
        (self.root / "game").write_text("unsaved")
        self.assertIn("not on main", app.update())
        self.assertEqual((self.root / "game").read_text(), "unsaved")
        git(self.root, "commit", "-qam", "Agent's job")
        # Exactly the text that makes the launcher restart on main's code.
        self.assertEqual(app.update(), app.UPDATED)
        self.assertEqual(git(self.root, "branch", "--show-current"), "main")
        self.assertEqual((self.root / "game").read_text(), "updated")
        with patch.object(unreal, "ROOT", self.origin):
            self.assertIn("without updating", app.update())

    def test_offline_is_explained(self):
        git(self.root, "remote", "set-url", "origin", str(self.root / "offline"))
        self.assertIn("Couldn't update", app.update())
        self.assertEqual((self.root / "game").read_text(), "original")

    def test_open_unreal_game_blocks_update(self):
        with patch.object(unreal, "game_blocker", return_value="A game is already open."):
            self.assertIn("already open", app.update())
        self.assertEqual((self.root / "game").read_text(), "original")

    def test_cli_restarts_once_with_the_original_options_after_updating(self):
        # Install a probe in the next revision. It can only run if the old
        # process actually re-execs the script that arrived in this update.
        (self.origin / "bin").mkdir()
        probe = self.origin / "bin/threejs_launcher.py"
        probe.write_text(f"""
import json, os, sys
sys.path.insert(0, {str(app.ROOT / "bin")!r})
import threejs_launcher as launcher
def second_fetch():
    raise AssertionError('Tried another update after restarting')
launcher.base.update = second_fetch
launcher.update()
assert launcher.RESTARTED not in os.environ
print(json.dumps([os.getpid(), sys.argv[1:]]))
""")
        git(self.origin, "add", "bin")
        git(self.origin, "commit", "-qm", "Update the launcher")
        script = """
import os, sys
from pathlib import Path
import threejs_launcher as launcher
launcher.ROOT = launcher.base.ROOT = launcher.base.MAIN = Path(sys.argv[1])
launcher.base.game_blocker = lambda: None
print(os.getpid(), flush=True)
raise SystemExit(launcher.main_cli(sys.argv[2:]))
"""
        args = ["--serve", "42", "--inning", "3", "--half", "top", "--save", "My note", "--open"]
        result = subprocess.run([sys.executable, "-c", script, self.root, *args], cwd=app.ROOT / "bin",
                                stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=15)
        self.assertEqual(result.returncode, 0, result.stderr)
        pid, restarted = result.stdout.splitlines()
        self.assertEqual(json.loads(restarted), [int(pid), args])

    def test_gui_restarts_after_the_update_worker_and_application_exit(self):
        # Exercise the real GTK callbacks without requiring a desktop.
        callbacks = {}
        posted = Queue()
        repo = MagicMock()
        gui = repo.Adw.Application.return_value
        gui.connect.side_effect = callbacks.__setitem__
        gui.get_windows.return_value = []
        repo.GLib.idle_add.side_effect = posted.put
        restarted = self.enterContext(patch.object(app, "restart_launcher"))

        def run(argv):
            callbacks["activate"](gui)
            posted.get(timeout=5)()
            gui.quit.assert_called_once()
            callbacks["shutdown"](gui)
            restarted.assert_not_called()
            return 0

        gui.run.side_effect = run
        gi = MagicMock(repository=repo)
        with patch.dict(sys.modules, {"gi": gi, "gi.repository": repo}):
            self.assertEqual(app.main_gui(), 0)
        restarted.assert_called_once_with([])

    def test_no_update_option_never_restarts(self):
        with (patch.object(app.signal, "signal"), patch.object(app, "update") as check,
              patch.object(app, "restart_launcher") as restart,
              patch.object(app.Session, "new_game", side_effect=app.Cancelled)):
            self.assertEqual(app.main_cli(["--serve", "--no-update"]), 0)
        check.assert_not_called()
        restart.assert_not_called()


def make_replay(folder, text='{"seed":"42","park":{},"plays":[{"index":1,"summary":"Single"}]}'):
    folder.mkdir(parents=True, exist_ok=True)
    replay = folder / "replay.json"
    replay.write_text(text)
    return replay


def make_viewer(folder, replay):
    viewer = folder / "viewer"
    (viewer / "assets").mkdir(parents=True)
    (viewer / "index.html").write_text("<!doctype html><title>old viewer</title><script src=\"/assets/app.js\"></script>")
    (viewer / "assets/app.js").write_text("// old code")
    shutil.copy2(replay, viewer / "replay.json")
    return viewer


class Saved(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.tmp = Path(folder.name)
        self.saves = self.tmp / "3D Baseball Saved Games"
        self.meta = {"seed": "42", "mode": "inning", "inning": 3, "half": "top", "whole_game": False}
        self.replay = make_replay(self.tmp / "session")
        self.viewer = make_viewer(self.tmp / "session", self.replay)

    def save(self, note="Watch the throw to first"):
        return app.save_game(self.meta, self.replay, self.viewer, note, self.saves)

    def test_save_keeps_seed_date_note_replay_and_viewer(self):
        path = self.save()
        self.assertEqual(path.parent, self.saves)
        record = json.loads((path / "game.json").read_text())
        self.assertEqual((record["seed"], record["inning"], record["half"]), ("42", 3, "top"))
        self.assertEqual(record["note"], "Watch the throw to first")
        self.assertRegex(record["saved_at"], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d[+-]\d{4}$")
        self.assertEqual((path / "replay.json").read_bytes(), self.replay.read_bytes())
        self.assertTrue((path / "viewer/index.html").is_file())
        self.assertTrue(record["has_viewer"])
        self.assertEqual([p.name for p in self.saves.iterdir()], [path.name])  # No temporary folder left.

    def test_save_hashes_the_bytes_copied_before_the_source_changes(self):
        replay = self.viewer / "replay.json"
        original = replay.read_bytes()
        copy_replay = app._hash_stream

        def change_source(source, output):
            digest = copy_replay(source, output)
            replay.write_bytes(b"changed")
            return digest

        with patch.object(app, "_hash_stream", side_effect=change_source):
            path = app.save_game(self.meta, replay, self.viewer, "", self.saves)
        game, = app.list_saved(self.saves)
        self.assertEqual(game["replay_size"], len(original))
        self.assertEqual((path / "replay.json").read_bytes(), original)
        self.assertEqual((path / "viewer/replay.json").read_bytes(), original)

    def test_two_saves_in_one_second_do_not_overwrite(self):
        with patch.object(time, "localtime", return_value=time.localtime(1_700_000_000)):
            first, second = self.save("same"), self.save("same")
        self.assertNotEqual(first, second)
        self.assertEqual(len(app.list_saved(self.saves)), 2)

    def test_existing_empty_folder_and_dangling_link_are_reserved(self):
        with patch.object(time, "localtime", return_value=time.localtime(1_700_000_000)):
            first = self.save("same")
            first.rename(self.saves / "original")
            first.mkdir()
            link = first.with_name(first.name + " (2)")
            link.symlink_to(self.tmp / "missing")
            self.assertEqual(self.save("same").name, first.name + " (3)")
            self.assertFalse(list(first.iterdir()))
            self.assertTrue(link.is_symlink())

    def test_failed_save_does_not_delete_a_replacement(self):
        def replace_folder(*args):
            staging = next(self.saves.iterdir())
            staging.rename(self.tmp / "moved")
            staging.mkdir()
            (staging / "replay.json").write_text("mine")

        with patch.object(app, "_hash_stream", side_effect=replace_folder), self.assertRaises(OSError):
            self.save()
        self.assertEqual(next(self.saves.glob("*/replay.json")).read_text(), "mine")

    def test_collisions_after_reservation_leave_other_files_untouched(self):
        real_create = app.create
        for victim in ("replay.json", "game.json", "app.js"):
            def collide(parent, name):
                if name == victim:
                    with real_create(parent, name) as file:
                        file.write(b"mine")
                return real_create(parent, name)

            with self.subTest(victim=victim), patch.object(app, "create", side_effect=collide):
                with self.assertRaises(FileExistsError):
                    self.save()
                self.assertIn(b"mine", [p.read_bytes() for p in self.saves.rglob(victim)])
                self.assertEqual(app.list_saved(self.saves), [])

    def test_symlink_inserted_during_save_is_never_followed(self):
        target = self.tmp / "mine"
        target.write_text("my file")
        real_create = app.create

        def collide(parent, name):
            if name == "game.json":
                os.symlink(target, name, dir_fd=parent)
            return real_create(parent, name)

        with patch.object(app, "create", side_effect=collide), self.assertRaises(FileExistsError):
            self.save()
        self.assertEqual(target.read_text(), "my file")
        self.assertTrue(next(self.saves.glob("*/game.json")).is_symlink())

    def test_note_cannot_escape_the_folder(self):
        path = self.save("../../etc/passwd \n then more")
        self.assertEqual(path.parent, self.saves)

    def test_list_shows_newest_first_with_date_and_note(self):
        with patch.object(time, "localtime", return_value=time.localtime(1_700_000_000)):
            old = self.save("older")
        new = self.save("newer")
        games = app.list_saved(self.saves)
        self.assertEqual([g["path"] for g in games], [new, old])
        self.assertTrue(app.saved_title(games[0]).endswith("· newer"))
        self.assertRegex(app.saved_title(games[0]), r"^[A-Z][a-z]{2} \d{1,2}, \d{4}, \d{1,2}:\d\d [AP]M · ")

    def test_list_ignores_damaged_and_half_written_saves(self):
        self.save()
        (self.saves / "broken").mkdir()
        (self.saves / "broken/game.json").write_text("{not json")
        (self.saves / ".saving-x").mkdir()
        (self.saves / ".saving-x/game.json").write_text("{}")
        self.assertEqual(len(app.list_saved(self.saves)), 1)
        self.assertEqual(app.list_saved(self.tmp / "nothing"), [])

    def test_inaccessible_directory_does_not_hide_other_saves(self):
        good = self.save()
        locked = self.save()
        real_open = os.open

        def deny(path, *args, **kwargs):
            if path == locked:
                raise PermissionError("unreadable")
            return real_open(path, *args, **kwargs)

        with patch.object(os, "open", side_effect=deny):
            self.assertEqual([g["path"] for g in app.list_saved(self.saves)], [good])

    def test_bad_metadata_does_not_hide_good_saves(self):
        good = self.save()
        record = json.loads((good / "game.json").read_text())
        for index, bad in enumerate([dict(saved_at=None), dict(saved_at=[]), dict(seed=42),
                                     dict(has_viewer=1), dict(viewer_files=[]), dict(replay_sha256=[]),
                                     dict(note={}), dict(mode=[]), dict(inning=True), dict(half=[]), dict(whole_game="false")]):
            path = self.saves / str(index)
            path.mkdir()
            (path / "replay.json").write_bytes((good / "replay.json").read_bytes())  # Only the metadata is bad.
            (path / "game.json").write_text(json.dumps(record | bad))
        self.assertEqual([g["path"] for g in app.list_saved(self.saves)], [good])

    def test_damaged_replays_are_hidden_and_refused_even_after_listing(self):
        good = self.save()
        for problem in ("missing", "truncated", "same size", "wrong size field", "link", "manifest"):
            with self.subTest(problem=problem):
                path = self.save()
                replay = path / "replay.json"
                game = self.read(path)
                if problem == "missing":
                    replay.unlink()
                elif problem == "truncated":
                    replay.write_bytes(b"{}")
                elif problem == "same size":
                    replay.write_bytes(replay.read_bytes().replace(b"42", b"43"))
                elif problem == "link":
                    replay.unlink()
                    replay.symlink_to(self.replay)
                else:
                    record = json.loads((path / "game.json").read_text())
                    if problem == "manifest":
                        record["viewer_files"]["../outside"] = "bad"
                    else:
                        record["replay_size"] += 1
                    (path / "game.json").write_text(json.dumps(record))
                    game = self.read(path)
                self.assertEqual([g["path"] for g in app.list_saved(self.saves)], [good])
                with self.assertRaises(app.LaunchError):
                    app.Session().open_saved(game)

    def test_conflicting_replay_hashes_hide_save_and_prevent_opening(self):
        path = self.save()
        record = json.loads((path / "game.json").read_text())
        record["viewer_files"]["replay.json"] = "0" * 64
        (path / "game.json").write_text(json.dumps(record))
        self.assertEqual(app.list_saved(self.saves), [])
        with self.assertRaisesRegex(app.LaunchError, "viewer and replay file don't match"):
            app.Session().open_saved(self.read(path))

    def test_unreadable_replay_does_not_hide_other_games(self):
        good = self.save()
        game = self.read(self.save())
        real_open = os.open

        def deny(name, *args, **kwargs):
            if name == "replay.json" and os.path.samestat(os.fstat(kwargs["dir_fd"]), game["path"].stat()):
                raise PermissionError()
            return real_open(name, *args, **kwargs)

        with patch.object(os, "open", side_effect=deny):
            self.assertEqual([g["path"] for g in app.list_saved(self.saves)], [good])
            with self.assertRaisesRegex(app.LaunchError, "can't be read"):
                app.Session().open_saved(game)

    def test_saved_replay_must_be_unchanged(self):
        game = self.read(self.save())
        self.assertEqual(app.check_saved(game), game["path"] / "replay.json")
        (game["path"] / "replay.json").write_text("{}")
        with self.assertRaisesRegex(app.LaunchError, "changed"):
            app.check_saved(game)
        (game["path"] / "replay.json").unlink()
        with self.assertRaisesRegex(app.LaunchError, "lost its replay"):
            app.check_saved(game)

    @staticmethod
    def read(path):
        return dict(json.loads((path / "game.json").read_text()), path=path)

    def serve_saved(self, session, game, **kw):
        with patch.object(session, "open"):
            session.open_saved(game, **kw)
        return session.url

    def test_open_saved_serves_the_saved_page_and_replay_even_after_the_game_changed(self):
        game = self.read(self.save())
        # Today's viewer and replay are different from what was saved.
        today = make_replay(self.tmp / "today", '{"seed":"42","plays":[{"index":99}]}')
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        with patch.multiple(app, STATE=self.tmp, THREE=self.tmp / "today"):
            url = self.serve_saved(session, game)
        self.assertEqual(urllib.request.urlopen(url + "replay.json").read(), self.replay.read_bytes())
        self.assertIn(b"old viewer", urllib.request.urlopen(url).read())
        self.assertEqual(urllib.request.urlopen(url + "assets/app.js").read(), b"// old code")
        self.assertNotEqual(today.read_bytes(), self.replay.read_bytes())
        self.assertEqual(session.saved_path, game["path"])
        with self.assertRaisesRegex(app.LaunchError, "already saved"):
            session.save("again")

    def test_saved_viewer_swap_before_serve_cannot_expose_outside_files(self):
        game = self.read(self.save())
        outside = self.tmp / "private"
        outside.write_bytes(b"private data")
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        serve = session.serve

        def swap_then_serve(folder):
            for name in ("replay.json", "assets/app.js"):
                asset = game["path"] / "viewer" / name
                asset.unlink()
                asset.symlink_to(outside)
            serve(folder)

        with patch.object(app, "STATE", self.tmp), patch.object(session, "serve", side_effect=swap_then_serve):
            url = session.open_saved(game)
        self.assertEqual(urllib.request.urlopen(url + "replay.json").read(), self.replay.read_bytes())
        self.assertEqual(urllib.request.urlopen(url + "assets/app.js").read(), b"// old code")
        session.stop()
        with patch.object(files, "_start_time", return_value=0):
            files.cleanup_sessions(session.work.parent)
        self.assertFalse(session.work.exists())

    def test_resimulate_is_a_separate_choice_that_runs_the_exporter_again(self):
        game = self.read(self.save())
        session = app.Session(open_browser=False)
        with patch.object(app.Session, "new_game", return_value="http://x/") as new_game:
            session.open_saved(game, resimulate=True)
        new_game.assert_called_once_with("42", app.INNING, 3, "top")
        self.assertIsNone(session.saved_path)
        game.update(mode="reel", inning=None, half=None)
        with patch.object(app.Session, "new_game", return_value="http://x/") as new_game:
            session.open_saved(game, resimulate=True)
        new_game.assert_called_once_with("42", app.REEL, 1, "both")
        game.update(whole_game=True)
        with patch.object(app.Session, "new_game", return_value="http://x/") as new_game:
            session.open_saved(game, resimulate=True)
        new_game.assert_called_once_with("42", app.WHOLE, 1, "both")

    def test_missing_bundle_rebuilds_with_the_original_replay(self):
        for legacy in (False, True):
            game = self.read(self.save())
            if legacy:
                game.pop("viewer_files")
            (game["path"] / "viewer/assets/app.js").unlink()
            self.assertIn(game["path"], [g["path"] for g in app.list_saved(self.saves)])
            session = app.Session(open_browser=False)
            self.addCleanup(session.stop)
            with patch.object(app, "STATE", self.tmp), patch.object(session, "prepare"), \
                    patch.object(session, "run", side_effect=fake_build), patch.object(session, "serve") as serve:
                session.open_saved(game)
                serve.assert_called_once_with(session.work / "public")
                self.assertEqual(session.replay.read_bytes(), self.replay.read_bytes())

    def test_rebuild_refuses_replay_swapped_during_prepare(self):
        path = app.save_game(self.meta, self.replay, None, "", self.saves)
        game, = app.list_saved(self.saves)
        unrelated = make_replay(self.tmp / "private", "private data")
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)

        def swap():
            replay = path / "replay.json"
            replay.unlink()
            replay.symlink_to(unrelated)

        with patch.object(app, "STATE", self.tmp), patch.object(session, "prepare", side_effect=swap), \
                patch.object(session, "build") as build, patch.object(session, "serve") as serve:
            with self.assertRaisesRegex(app.LaunchError, "can't be read"):
                session.open_saved(game)
            build.assert_not_called()
            serve.assert_not_called()
            self.assertEqual((session.work / "public/replay.json").read_bytes(), b"")

    def test_changed_viewer_is_rebuildable_and_older_saves_need_no_size_field(self):
        path = self.save()
        record = json.loads((path / "game.json").read_text())
        record.pop("replay_size")
        (path / "game.json").write_text(json.dumps(record))
        (path / "viewer/assets/app.js").write_text("changed")
        game, = app.list_saved(self.saves)
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        with patch.object(app, "STATE", self.tmp), patch.object(session, "prepare") as prepare, \
                patch.object(session, "run", side_effect=fake_build), patch.object(session, "serve"):
            session.open_saved(game)
            prepare.assert_called_once()
            self.assertEqual(session.replay.read_bytes(), self.replay.read_bytes())

    def test_a_save_without_a_page_is_rebuilt_with_the_saved_replay(self):
        path = app.save_game(self.meta, self.replay, None, "", self.saves)
        game = self.read(path)
        self.assertFalse(game["has_viewer"])
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        three = self.tmp / "three"
        three.mkdir()
        with patch.multiple(app, STATE=self.tmp, THREE=three), patch.object(session, "prepare"), \
                patch.object(session, "run", side_effect=fake_build):
            session.open_saved(game)
            self.assertFalse((three / "public").exists())
            self.assertEqual(urllib.request.urlopen(session.url + "replay.json").read(), self.replay.read_bytes())
            preserved = make_replay(three / "public", "my own replay")
            second = app.Session(open_browser=False)
            self.addCleanup(second.stop)
            with patch.object(second, "prepare"), patch.object(second, "run", side_effect=fake_build):
                second.open_saved(game)
            self.assertEqual(preserved.read_text(), "my own replay")


def fake_build(args, *, output, **kwargs):
    output.write(json.dumps(["index.html", base64.b64encode(b"viewer").decode()]).encode())


def fake_export(args, *, output, **kwargs):
    seed = args[args.index("--stdout") + 1]
    output.write(json.dumps({"seed": seed, "plays": [1]}).encode())


class Installer(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.apps = self.root / "applications"
        self.apps.mkdir()
        self.desktop = self.apps / "3d-baseball-threejs.desktop"
        # The desktop itself isn't needed to test the real install and uninstall commands.
        (self.root / "gi").mkdir()
        (self.root / "gi/__init__.py").write_text("def require_version(*args): pass")
        (self.root / "gi/repository.py").write_text("class Adw: SwitchRow = True")

    def install(self, *args):
        env = dict(os.environ, XDG_DATA_HOME=str(self.root), PYTHONPATH=str(self.root))
        return subprocess.run([app.ROOT / "bin/install_launcher.sh", *args],
                              env=env, capture_output=True, text=True)

    def test_reinstall_and_disable_only_our_shortcuts(self):
        result = self.install()
        self.assertEqual(result.returncode, 0, result.stderr)
        original = self.desktop.stat()
        self.assertEqual(self.install().returncode, 0)
        self.assertTrue(os.path.samestat(original, self.desktop.stat()))
        backup = self.desktop.with_suffix(".desktop.disabled")
        backup.write_text("mine")
        self.assertEqual(self.install("--uninstall").returncode, 0)
        self.assertFalse(self.desktop.exists())
        self.assertEqual(backup.read_text(), "mine")

    def test_refuses_custom_desktop_entries_and_links(self):
        target = self.root / "other"
        target.write_text("unrelated")
        for entry in (self.desktop, self.apps / "3d-baseball.desktop"):
            for symlink in (False, True):
                if symlink:
                    entry.symlink_to(target)
                else:
                    entry.write_text("[Desktop Entry]\nName=3D Baseball\nExec=mine")
                before = entry.read_bytes()
                for args in ((), ("--uninstall",)):
                    result = self.install(*args)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn("Leaving", result.stderr)
                    self.assertEqual(entry.is_symlink(), symlink)
                    self.assertEqual(entry.read_bytes(), before)
                    self.assertEqual(target.read_text(), "unrelated")
                    self.assertEqual(list(self.apps.iterdir()), [entry])
                entry.unlink()


class Running(unittest.TestCase):
    @unittest.skipUnless((app.THREE / "node_modules/.bin/vite").is_file(), "needs npm ci in threejs/")
    def test_player_assets_survive_build_save_and_reopen(self):
        with tempfile.TemporaryDirectory() as folder, patch.multiple(
                app, STATE=Path(folder), SAVED=Path(folder) / "saves"):
            session = app.Session(open_browser=False)
            self.addCleanup(session.stop)
            session.start_work()
            session.meta = {"seed": "42", "mode": "reel"}
            with session.workspace.output("replay.json") as replay:
                fake_export(["--stdout", "42"], output=replay)
            session.build()
            session.serve(session.viewer)
            session.save("players")
            reopened = app.Session(open_browser=False)
            self.addCleanup(reopened.stop)
            with patch.object(reopened, "build", side_effect=AssertionError("unexpected rebuild")):
                reopened.open_saved(app.list_saved()[0])
            for url in (session.url, reopened.url):
                self.assertEqual(json.load(urllib.request.urlopen(url + "replay.json"))["seed"], "42")
                for asset in (app.THREE / "public/models").iterdir():
                    with urllib.request.urlopen(url + "models/" + asset.name) as response:
                        self.assertEqual(response.read(), asset.read_bytes())

    def test_overlapping_launches_serve_and_save_their_own_exports(self):
        with tempfile.TemporaryDirectory() as folder, patch.multiple(
                app, STATE=Path(folder), THREE=Path(folder), SAVED=Path(folder) / "saves"):
            preserved = make_replay(app.THREE / "public", "my own replay")
            first, second = app.Session(open_browser=False), app.Session(open_browser=False)
            self.addCleanup(first.stop)
            self.addCleanup(second.stop)

            def run(session, args, **kw):
                if args[0] == "cargo":
                    fake_export(args, **kw)
                else:
                    if session == first:
                        # Export the other game before the first build reads its input.
                        second.new_game("43", app.INNING, 3, "top")
                    fake_build(args, **kw)

            with patch.object(app.Session, "prepare"), patch.object(app.Session, "run", autospec=True, side_effect=run):
                first.new_game("42", app.WHOLE)
            for session, seed in [(first, "42"), (second, "43")]:
                self.assertEqual(json.load(urllib.request.urlopen(session.url + "replay.json"))["seed"], seed)
                saved = session.save("overlap")
                for name in ("game.json", "replay.json", "viewer/replay.json"):
                    self.assertEqual(json.loads((saved / name).read_text())["seed"], seed)
            self.assertEqual(preserved.read_text(), "my own replay")
            first.stop()
            second.stop()

    def test_server_is_local_only_and_stops_with_the_session(self):
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "index.html").write_text("hello")
            session = app.Session(open_browser=False)
            session.serve(folder)
            self.assertTrue(session.url.startswith("http://127.0.0.1:"))
            self.assertEqual(urllib.request.urlopen(session.url).read(), b"hello")
            self.assertEqual(session.server.server_address[0], "127.0.0.1")
            session.stop()
            with self.assertRaises(urllib.error.URLError):
                urllib.request.urlopen(session.url, timeout=2)

    def test_cleanup_waits_for_pid_and_start_time_even_after_a_day(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "STATE", Path(folder)):
            active = app.Session()
            active.start_work()
            owned = active.work
            with active.workspace.output("replay.json") as out:
                out.write(b"replay")
            active.stop()
            unrelated = owned.parent / "threejs-unrelated"
            unrelated.mkdir()
            os.utime(owned, (1, 1))
            files.cleanup_sessions(owned.parent)
            self.assertTrue(owned.exists())  # This launcher process is still alive.
            with patch.object(files, "_start_time", return_value=0):
                files.cleanup_sessions(owned.parent)  # PID reused by another process.
            self.assertFalse(owned.exists())
            self.assertTrue(unrelated.exists())

    def test_cleanup_leaves_the_whole_folder_if_anything_is_unexpected(self):
        for change in ("extra", "replaced", "symlink", "public", "root", "missing", "bad lock"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as folder:
                parent = Path(folder)
                workspace = files.Workspace(parent)
                path = workspace.path
                with workspace.output("mine") as file:
                    file.write(b"original")
                with workspace.output("keep") as file:
                    file.write(b"keep")
                workspace.close()
                public = path / "public"
                mine = public / "mine"
                if change == "extra":
                    (public / "extra").write_text("unexpected")
                elif change == "replaced":
                    mine.unlink()
                    mine.write_text("replaced")
                elif change == "symlink":
                    mine.unlink()
                    mine.symlink_to(public / "keep")
                elif change == "missing":
                    mine.unlink()
                elif change == "bad lock":
                    (path / files.MANIFEST).write_text("not json")
                else:
                    swap = path if change == "root" else public
                    swap.rename(parent / "moved")
                    swap.symlink_to(parent / "moved")
                with patch.object(files, "_start_time", return_value=None):
                    files.cleanup_sessions(parent)
                self.assertEqual((public / "keep").read_text(), "keep")
                self.assertTrue((path / files.MANIFEST).exists())
                if change == "extra":
                    self.assertEqual((public / "extra").read_text(), "unexpected")

    def test_cleanup_leaves_a_directory_swapped_during_inspection_alone(self):
        with tempfile.TemporaryDirectory() as folder:
            parent = Path(folder)
            workspace = files.Workspace(parent)
            path = workspace.path
            with workspace.output("replay.json") as file:
                file.write(b"owned")
            workspace.close()

            def swap(pid):
                path.rename(parent / "moved")
                path.mkdir()
                return None

            with patch.object(files, "_start_time", side_effect=swap):
                files.cleanup_sessions(parent)
            self.assertTrue(path.is_dir())
            self.assertEqual((parent / "moved/public/replay.json").read_bytes(), b"owned")

    def test_reused_directory_inode_without_the_manifest_is_not_ownership(self):
        with tempfile.TemporaryDirectory() as folder:
            parent = Path(folder)
            workspace = files.Workspace(parent)
            path = workspace.path
            workspace.close()
            (path / files.MANIFEST).unlink()
            (path / "public").rmdir()
            path.rmdir()
            path.mkdir()
            replay = make_replay(path)
            files.cleanup_sessions(parent)
            self.assertTrue(replay.exists())

    def test_export_refuses_redirected_session_public_and_existing_replays(self):
        for change in ("root", "public", "file", "link"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as folder, \
                    patch.object(app, "STATE", Path(folder)):
                session = app.Session()
                session.start_work()
                public = session.work / "public"
                other = make_replay(Path(folder) / "other", "mine")
                if change == "root":
                    session.work.rename(Path(folder) / "moved")
                    session.work.symlink_to(Path(folder) / "moved")
                elif change == "public":
                    public.rmdir()
                    public.symlink_to(other.parent)
                elif change == "link":
                    (public / "replay.json").symlink_to(other)
                else:
                    other = make_replay(public, "mine")
                with patch.object(session, "run") as run, self.assertRaises(OSError):
                    session.export("42")
                run.assert_not_called()
                self.assertEqual(other.read_text(), "mine")
                session.stop()

    def test_viewer_build_never_overwrites_an_existing_page(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "STATE", Path(folder)):
            session = app.Session()
            session.start_work()
            self.addCleanup(session.stop)
            page = session.work / "public/index.html"
            page.write_text("mine")
            with patch.object(session, "run", side_effect=fake_build), self.assertRaises(FileExistsError):
                session.build()
            self.assertEqual(page.read_text(), "mine")

    def test_failed_tool_gives_plain_words_and_the_log_path(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "STATE", Path(folder)):
            session = app.Session()
            session.start_work()
            self.addCleanup(session.stop)
            with self.assertRaises(app.LaunchError) as caught:
                session.run(["sh", "-c", "echo 'Error: that inning or half was not played'; exit 1"],
                            cwd=folder, failure_hint="The game couldn't be played.")
            self.assertIn("The game couldn't be played. Error: that inning or half was not played", str(caught.exception))
            self.assertIn(str(session.work / "command-1.log"), str(caught.exception))
            with self.assertRaises(app.LaunchError) as caught:
                session.run(["definitely-not-a-program"], cwd=folder, failure_hint="Couldn't start.")
            self.assertIn("Couldn't start.", str(caught.exception))

    def test_an_existing_install_is_kept_not_wiped(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "THREE", Path(folder)):
            (Path(folder) / "package.json").write_text("{}")
            (Path(folder) / "package-lock.json").write_text("{}")
            (Path(folder) / "node_modules/.bin").mkdir(parents=True)
            (Path(folder) / "node_modules/.bin/vite").touch()
            stamp = Path(folder) / "node_modules/.launcher-lock"
            stamp.write_text("mine")
            for result in (0, 1):
                session = app.Session()
                with patch.object(app, "STATE", Path(folder)), patch.object(app.shutil, "which", return_value="/bin/x"), \
                        patch.object(session, "run") as npm:
                    session.start_work()
                    def run(args, *, cwd, **kwargs):
                        if result and cwd == app.THREE:
                            raise app.LaunchError("broken install")
                        if args[:2] == ["npm", "ci"]:
                            (cwd / "node_modules/.bin").mkdir(parents=True)
                            (cwd / "node_modules/.bin/vite").touch()

                    npm.side_effect = run
                    session.prepare()
                    self.assertEqual(session.dependencies == app.THREE, not result)
                    self.assertEqual(sum(c.args[0][:2] == ["npm", "ci"] for c in npm.call_args_list), result)
                    session.stop()
                    self.assertEqual(stamp.read_text(), "mine")

    @unittest.skipUnless(shutil.which("node", path=app.tool_env()["PATH"]), "needs Node.js")
    def test_missing_three_addon_is_repaired_once(self):
        self.check_module_repair(empty_vite=False)

    @unittest.skipUnless(shutil.which("node", path=app.tool_env()["PATH"]), "needs Node.js")
    def test_empty_vite_is_repaired_once(self):
        self.check_module_repair(empty_vite=True)

    def check_module_repair(self, empty_vite):
        with tempfile.TemporaryDirectory() as folder, patch.object(app.shutil, "which", return_value="/bin/x"), \
                patch.multiple(app, STATE=Path(folder), THREE=Path(folder) / "three"):
            app.THREE.mkdir()
            for name in ("package.json", "package-lock.json"):
                (app.THREE / name).write_text("{}")
            cache = app.STATE / ("threejs-deps-" + app._sha256(app.THREE / "package-lock.json"))
            shutil.copytree(app.THREE, cache)
            modules = cache / "node_modules"
            for name in (".bin/vite", "vite/index.js", "three/build/three.module.js"):
                (modules / name).parent.mkdir(parents=True)
                (modules / name).touch()
            (modules / "three/package.json").write_text('{"type":"module"}')
            loader = modules / "three/examples/jsm/loaders/GLTFLoader.js"
            loader.parent.mkdir(parents=True)
            loader.write_text("export class GLTFLoader {}")
            addon = Path("three/examples/jsm/utils/BufferGeometryUtils.js")
            vite = Path("vite/index.js")
            if empty_vite:
                (modules / addon).parent.mkdir(parents=True)
                (modules / addon).write_text("export function mergeGeometries() {}")
            else:
                (modules / vite).write_text("exports.build = function () {}")
            installs = []

            def run(args, *, cwd, **kwargs):
                if args[:2] == ["npm", "ci"]:
                    installs.append(cwd)
                    installed = shutil.copytree(modules, cwd / "node_modules")
                    target = installed / addon
                    (installed / vite).write_text("exports.build = function () {}")
                    target.parent.mkdir(parents=True, exist_ok=True)
                    target.write_text("export function mergeGeometries() {}")
                elif args[0] == "node":
                    result = subprocess.run(args, cwd=cwd, env=app.tool_env(), capture_output=True, text=True)
                    if result.returncode:
                        self.assertIn("Missing Vite build" if empty_vite else addon.name, result.stderr)
                        raise app.LaunchError(result.stderr)

            for _ in range(2):
                session = app.Session()
                with patch.object(session, "run", side_effect=run):
                    session.prepare()
                self.assertEqual(session.dependencies, cache.with_name(cache.name + "-1"))
            self.assertEqual(len(installs), 1)
            if empty_vite:
                self.assertEqual((modules / vite).read_bytes(), b"")
            else:
                self.assertFalse((modules / addon).exists())

    def test_broken_cache_is_repaired_once_and_verified_before_reuse(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app.shutil, "which", return_value="/bin/x"), \
                patch.multiple(app, STATE=Path(folder), THREE=Path(folder) / "three"):
            app.THREE.mkdir()
            for name in ("package.json", "package-lock.json"):
                (app.THREE / name).write_text("{}")
            cache = app.STATE / ("threejs-deps-" + app._sha256(app.THREE / "package-lock.json"))
            shutil.copytree(app.THREE, cache)
            (cache / "node_modules/.bin").mkdir(parents=True)
            (cache / "node_modules/.bin/vite").write_text("broken")
            installs = []
            verified = []

            def run(args, *, cwd, **kwargs):
                if args[:2] == ["npm", "ci"]:
                    installs.append(cwd)
                    (cwd / "node_modules/.bin").mkdir(parents=True)
                    (cwd / "node_modules/.bin/vite").touch()
                elif args[0] == "node":
                    if cwd == cache or len(installs) == 1:
                        raise app.LaunchError("missing native binding")
                    verified.append(cwd)

            def prepare():
                session = app.Session()
                with patch.object(session, "run", side_effect=run):
                    session.prepare()
                return session.dependencies

            with self.assertRaisesRegex(app.LaunchError, "missing native"):
                prepare()
            repaired = prepare()
            self.assertEqual(prepare(), repaired)
            self.assertEqual(len(installs), 2)  # One failed verification, one successful repair.
            self.assertEqual(verified, [installs[1], repaired])
            self.assertEqual((cache / "node_modules/.bin/vite").read_text(), "broken")
            (repaired / "node_modules/.bin/vite").unlink()
            replacement = prepare()
            self.assertEqual(prepare(), replacement)
            self.assertEqual(len(installs), 3)

    def test_ctrl_c_stops_the_tool_and_its_child_before_cleanup(self):
        # Both processes ignore TERM and keep the pipe open. A surviving descendant
        # would keep the launcher blocked, or keep writing after its exit.
        script = """
import threejs_launcher as launcher
def prepare(session):
    session.run(["sh", "-c", "trap '' TERM; sleep 30 & echo $! > child; wait"], cwd=session.work)
launcher.Session.prepare = prepare
launcher.main_cli(["--serve", "42", "--no-update"])
"""
        with tempfile.TemporaryDirectory() as folder:
            parent = Path(folder) / "3d-baseball/threejs-sessions"
            with subprocess.Popen([sys.executable, "-c", script], cwd=app.ROOT / "bin",
                                  env=dict(os.environ, XDG_STATE_HOME=folder)) as process:
                try:
                    for _ in range(200):
                        child = next(parent.glob("*/child"), None)
                        if child and child.read_text().strip():
                            break
                        time.sleep(0.025)
                    self.assertIsNotNone(child)
                    pid = int(child.read_text())
                    process.send_signal(signal.SIGINT)
                    self.assertEqual(process.wait(timeout=5), 0)
                    state = Path(f"/proc/{pid}/stat")
                    if state.exists():
                        self.assertEqual(state.read_text().split()[2], "Z")
                    self.assertTrue(child.exists())
                    child.unlink()  # Test marker is foreign to the launcher.
                    files.cleanup_sessions(parent)
                    self.assertFalse(child.parent.exists())
                finally:
                    if process.poll() is None:
                        process.kill()

    def test_cancel_stops_a_running_tool(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "STATE", Path(folder)):
            session = app.Session()
            session.start_work()
            self.addCleanup(session.stop)
            started = time.time()
            from threading import Timer
            Timer(0.5, session.cancel).start()
            with self.assertRaises(app.Cancelled):
                session.run(["sleep", "30"], cwd=folder)
            self.assertLess(time.time() - started, 10)

    def test_export_modes_use_private_working_directory(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "STATE", Path(folder)):
            for mode, expected in [(app.REEL, ["42"]), (app.INNING, ["42", "--inning", "31", "bottom"]),
                                   (app.WHOLE, ["42", "--whole-game"])]:
                session = app.Session()
                with patch.object(session, "prepare"), patch.object(session, "build"), \
                        patch.object(session, "serve"), patch.object(session, "open"), \
                        patch.object(session, "run", side_effect=fake_export) as run:
                    session.new_game("42", mode, 31, "bottom")
                    args = run.call_args.args[0]
                    self.assertEqual(args[args.index("--") + 1:], ["--stdout", *expected])
                    self.assertEqual(run.call_args.kwargs["cwd"], session.work)
                session.stop()


@unittest.skipIf(os.getenv("BB_SKIP_SLOW") or not shutil.which("cargo", path=app.tool_env()["PATH"]),
                 "needs Rust (cargo)")
class Determinism(unittest.TestCase):
    def test_real_exporter_cannot_follow_a_late_public_symlink(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "STATE", Path(folder)):
            session = app.Session()
            session.start_work()
            self.addCleanup(session.stop)
            unrelated = make_replay(Path(folder) / "other", "mine")
            original = session.work / "original"
            popen = subprocess.Popen

            def swap_public(*args, **kwargs):
                public = session.work / "public"
                public.rename(original)
                public.symlink_to(unrelated.parent)
                return popen(*args, **kwargs)

            with patch.object(subprocess, "Popen", side_effect=swap_public), self.assertRaises(OSError):
                session.export("42")
            self.assertEqual(unrelated.read_text(), "mine")
            self.assertEqual(json.loads((original / "replay.json").read_bytes())["seed"], "42")

    def export(self, folder, *args):
        script = json.loads((app.ROOT / "threejs/package.json").read_text())["scripts"]["export"]
        self.assertTrue(script.startswith("cargo run --manifest-path ../sim/Cargo.toml"))
        subprocess.run(["cargo", "run", "--manifest-path", str(app.ROOT / "sim/Cargo.toml"), "--release", "--locked",
                        "-p", "bb_game", "--example", "three_replay", "--", *args],
                       cwd=folder, env=app.tool_env(), check=True, capture_output=True)
        return (Path(folder) / "public/replay.json").read_bytes()

    def test_same_seed_exports_an_identical_replay_twice(self):
        for args in (["42"], *([["42", "--inning", "1", "both"]] if app.inning_supported() else [])):
            with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as two, \
                    tempfile.TemporaryDirectory() as three:
                first, second = self.export(one, *args), self.export(two, *args)
                other = self.export(three, "43", *args[1:])
            self.assertGreater(len(first), 10000)
            self.assertEqual(first, second, args)
            self.assertNotEqual(first, other)


class Flags(unittest.TestCase):
    """The viewer's Flag play button: keep the game once, write a record, file a GitHub issue."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.tmp = Path(folder.name)
        patcher = patch.multiple(app, STATE=self.tmp / "state", SAVED=self.tmp / "saves")
        patcher.start()
        self.addCleanup(patcher.stop)
        self.session = app.Session(open_browser=False)
        self.addCleanup(self.session.stop)
        self.session.controller = "a" * 32
        self.session.meta = {"seed": "42", "mode": "inning", "inning": 3, "half": "top", "whole_game": False}
        self.session.commit = "abc1234567"
        self.session.replay = make_replay(self.tmp / "session")
        self.session.viewer = make_viewer(self.tmp / "session", self.session.replay)
        self.calls = []

    def gh(self, answers):
        real = subprocess.run

        def run(args, *, input=None, **kwargs):
            if args[0] != "gh":
                return real(args, input=input, **kwargs)
            self.assertTrue(answers, f"unexpected GitHub call {args[:3]}")  # Never reach the real GitHub.
            self.calls.append((args, input))
            code, out, err = answers.pop(0)
            return subprocess.CompletedProcess(args, code, out, err)
        return patch.object(app.threejs_flags.subprocess, "run", side_effect=run)

    report = {"note": "Shortstop should have thrown to second.\nPlenty of time.", "play": 40,
              "label": "Inning 3 · Pitch 41/62 · Mendoza", "time": 2.3456, "camera": "action", "speed": ".5"}

    def test_flag_saves_the_game_once_and_files_an_issue_with_how_to_watch_it(self):
        url = "https://github.com/o/r/issues/7"
        with self.gh([(0, url + "\n", ""), (0, url + "\n", "")]):
            first = self.session.flag(dict(self.report))
            second = self.session.flag(dict(self.report, note="Again"))
        self.assertEqual(first["issue"], url)
        self.assertEqual(first["saved"], second["saved"])
        self.assertEqual(len(app.list_saved()), 1)
        args, body = self.calls[0]
        self.assertEqual(args[:3], ["gh", "issue", "create"])
        self.assertIn("play-report", args)
        self.assertIn("seed 42, play 41", args[args.index("--title") + 1])
        for text in ("> Shortstop should have thrown to second.", "> Plenty of time.", "`42`",
                     "Inning 3, top half", "2.346 s", "Action cam, .5× speed", "`abc1234567`",
                     f'--open-saved "{first["saved"]}"', "--serve 42 --inning 3 --half top",
                     "#play=41&t=2.346&view=action"):
            self.assertIn(text, body)
        record = json.loads(Path(first["record"]).read_text())
        self.assertEqual((record["issue"], record["seed"], record["play"]), (url, "42", 40))
        with self.assertRaisesRegex(app.LaunchError, "already saved when you flagged"):
            self.session.save("later")

    def test_missing_label_is_created_then_the_issue_is_filed(self):
        with self.gh([(1, "", "could not add label: 'play-report' not found"), (0, "", ""),
                      (0, "https://github.com/o/r/issues/8\n", "")]):
            result = self.session.flag(dict(self.report))
        self.assertEqual(result["issue"], "https://github.com/o/r/issues/8")
        self.assertEqual(self.calls[1][0][:3], ["gh", "label", "create"])

    def test_offline_report_is_kept_and_sent_later(self):
        with self.gh([(1, "", "error connecting to api.github.com")]):
            result = self.session.flag(dict(self.report))
        self.assertIsNone(result["issue"])
        self.assertIn("api.github.com", result["problem"])
        self.assertTrue(Path(result["record"]).is_file())
        with self.gh([(0, "https://github.com/o/r/issues/9\n", "")]):
            sent = list(app.threejs_flags.send_waiting(app.SAVED / "Play reports", root=app.ROOT, env={}))
        self.assertEqual([url for _, url, _ in sent], ["https://github.com/o/r/issues/9"])
        self.assertEqual(json.loads(Path(result["record"]).read_text())["issue"], "https://github.com/o/r/issues/9")
        with self.gh([]):
            self.assertEqual(list(app.threejs_flags.send_waiting(app.SAVED / "Play reports", root=app.ROOT, env={})), [])

    def test_a_report_is_on_the_laptop_before_github_is_asked(self):
        seen = []

        def stops(*_, **__):
            seen.extend((self.tmp / "saves/Play reports").glob("*.json"))
            raise KeyboardInterrupt  # The launcher is closed while GitHub answers.
        with patch.object(app.threejs_flags, "file_issue", stops), self.assertRaises(KeyboardInterrupt):
            self.session.flag(dict(self.report, id="0123abcd-1"))
        self.assertEqual(len(seen), 1)
        url = "https://github.com/o/r/issues/9"
        with self.gh([(0, url + "\n", "")]):  # The browser sends it once more. One record, one issue.
            results = [self.session.flag(dict(self.report, id="0123abcd-1")) for _ in range(2)]
        self.assertEqual([(r["issue"], r["record"]) for r in results], [(url, str(seen[0]))] * 2)
        self.assertEqual(len(list((app.SAVED / "Play reports").glob("*.json"))), 1)

    def test_a_kept_report_names_the_game_it_was_flagged_in(self):
        earlier = {"id": "another", "seed": "77", "mode": "whole", "inning": None, "half": None, "commit": "feed123"}
        with self.gh([(0, "https://github.com/o/r/issues/9\n", "")] * 2):
            late = self.session.flag(dict(self.report, id="0123abcd-1", game=earlier))
            self.assertIsNone(late["saved"])  # The game that is open now is not the one of the report.
            self.assertEqual(app.list_saved(), [])
            now = self.session.flag(dict(self.report, id="0123abcd-2", game=dict(earlier, id=self.session.id)))
        self.assertIsNotNone(now["saved"])
        body = self.calls[0][1]
        for text in ("`77`", "Whole game", "`feed123`", "--serve 77 --whole-game"):
            self.assertIn(text, body)
        record = json.loads(Path(late["record"]).read_text())
        self.assertEqual((record["seed"], record["mode"], record["game_commit"]), ("77", "whole", "feed123"))
        self.assertIn("`42`", self.calls[1][1])
        self.assertEqual(app.threejs_flags.clean_game(dict(earlier, commit="$(x)"))[1], "")
        for bad in ({}, "x", dict(earlier, seed="7; rm"), dict(earlier, mode="other"),
                    dict(earlier, mode="inning", inning=0, half="top"), dict(earlier, mode="inning", inning=1, half="x")):
            with self.assertRaisesRegex(app.threejs_flags.FlagError, "which game"):
                self.session.flag(dict(self.report, game=bad))

    def test_waiting_reports_and_pictures_go_out_with_the_next_game(self):
        picture = "data:image/jpeg;base64," + base64.b64encode(b"\xff\xd8\xff picture").decode()
        with self.gh([(1, "", "error connecting to api.github.com")]):
            record = Path(self.session.flag(dict(self.report, picture=picture))["record"])
        added = []
        with patch.object(app.threejs_reports, "add_picture", lambda number, *_, **__: added.append(number) or "https://p"), \
                self.gh([(0, "https://github.com/o/r/issues/9\n", "")]):
            app.send_waiting_reports()
            app.send_waiting_reports()
        self.assertEqual(added, [9])
        kept = json.loads(record.read_text())
        self.assertEqual((kept["issue"], kept["picture_url"]), ("https://github.com/o/r/issues/9", "https://p"))

    def test_games_use_the_same_address_and_saved_ones_another(self):
        with socket.socket() as one, socket.socket() as two:
            for free in (one, two):
                free.bind(("127.0.0.1", 0))
            port, saved = one.getsockname()[1], two.getsockname()[1]
        with patch.object(app, "SAVED_PORT", saved), patch.object(app, "PLACES", {port: "window"}):
            self.session.port = port
            self.session.serve(self.session.viewer)
            self.assertEqual(self.session.server.server_port, port)
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/flag") as answer:
                told = json.load(answer)
            self.assertEqual((told["again"], told["game"]["id"], told["game"]["seed"]), ("window", self.session.id, "42"))
            second = app.Session(open_browser=False)
            self.addCleanup(second.stop)
            second.port = port
            second.serve(self.session.viewer)
            self.assertNotEqual(second.server.server_port, port)
            old = app.Session(open_browser=False)
            self.addCleanup(old.stop)
            old.port, old.saved_path = port, self.tmp
            old.serve(self.session.viewer)
            self.assertEqual(old.server.server_port, saved)
            self.assertIsNone(old.server.leagues)

    def test_the_viewer_gets_an_answer_whatever_goes_wrong(self):
        self.session.serve(self.session.viewer)
        origin = f"http://127.0.0.1:{self.session.server.server_port}"

        def send(data):
            request = urllib.request.Request(origin + "/flag", data=data,
                                             headers={"X-Game-Window": "a" * 32, "Origin": origin, "Content-Type": "application/json"})
            with self.assertRaises(urllib.error.HTTPError) as refused:
                urllib.request.urlopen(request)
            with refused.exception as answer:
                return answer.code, json.load(answer)["error"]
        code, words = send(b" " * (app.threejs_reports.MAX_REQUEST + 1))
        self.assertEqual((code, words), (400, "The request is too large."))
        with patch.object(self.session, "flag", side_effect=KeyError("lost")), patch("sys.stderr", io.StringIO()):
            code, words = send(json.dumps(self.report).encode())
        self.assertEqual(code, 500)
        self.assertIn("went wrong in the launcher", words)

    def test_bad_reports_are_refused_in_plain_words(self):
        for bad, words in [({**self.report, "note": "  "}, "Write a note"), ({**self.report, "play": "x"}, "which play"),
                           ({**self.report, "time": float("nan")}, "which moment"), ([], "expected form")]:
            with self.assertRaisesRegex(app.threejs_flags.FlagError, words):
                self.session.flag(bad)
        self.assertFalse((app.SAVED / "Play reports").exists())

    def test_league_game_is_not_archived_as_the_exhibition(self):
        with self.gh([(0, "https://github.com/o/r/issues/10\n", "")]):
            result = self.session.flag(dict(self.report, league={"day": 12, "teams": "BOS @ NYC"}))
        self.assertIsNone(result["saved"])
        self.assertEqual(app.list_saved(), [])
        self.assertIn("League game, day 12, BOS @ NYC", self.calls[0][1])
        self.assertIn("go to day 12 and choose **Replay in 3D**", self.calls[0][1])

    def test_a_report_from_a_practice_game_never_sends_anyone_to_the_league(self):
        """#734: the league has no such game, and its next day is not the day of this one."""
        now = {"teams": "NYS @ BOS", "practice": True}
        for league in (now, dict(now, day=5), {"day": 5, "teams": "NYS @ BOS practice, seed 18"}):
            for archive in (None, "2026 seed 18 play 7"):
                with self.subTest(league=league, archive=archive):
                    report = app.threejs_flags.clean(dict(self.report, league=league))
                    link = app.threejs_flags.hash_link(report)
                    text = app.threejs_flags.body(report, {"seed": "18"}, commit="abc1234", saved=None, hash_link=link,
                                                  archive=archive)
                    self.assertIn("| Game | Practice game, NYS @ BOS |", text)
                    self.assertIn(f"`{link}`", text)
                    self.assertNotIn("day 5", text)
                    self.assertNotIn("Replay in 3D", text)
                    self.assertEqual("bin/play_reports.py" in text and f"Play archives/{archive}`" in text, bool(archive))
                    self.assertEqual(app.describe_saved_play(dict(report, seed="18")).split(" · ")[0],
                                     "Practice game (NYS @ BOS)")

    def test_endpoint_checks_origin_and_answers_json(self):
        folder = self.tmp / "page"
        folder.mkdir()
        self.session.serve(folder)
        port = self.session.server.server_port

        def post(origin, data):
            request = urllib.request.Request(self.session.url + "flag", data=json.dumps(data).encode(), method="POST",
                                             headers={"X-Game-Window": "a" * 32, "Content-Type": "application/json", "Origin": origin})
            try:
                with urllib.request.urlopen(request) as response:
                    return response.status, json.load(response)
            except urllib.error.HTTPError as error:
                error.close()
                return error.code, None

        with self.gh([(0, "https://github.com/o/r/issues/11\n", "")]):
            self.assertEqual(post("http://evil.example", self.report)[0], 403)
            status, result = post(f"http://127.0.0.1:{port}", self.report)
        self.assertEqual((status, result["issue"]), (200, "https://github.com/o/r/issues/11"))
        status, _ = post(f"http://127.0.0.1:{port}", {**self.report, "note": ""})
        self.assertEqual(status, 400)


class FakeGitHub:
    """Stands in for gh: issues and the pictures branch in memory. Refuses anything else."""

    def __init__(self, test):
        self.test = test
        self.issues = {}
        self.branch = False
        self.files = {}
        self.calls = []
        self.real = subprocess.run

    def add(self, number, body, labels=("play-report",)):
        self.issues[number] = {"number": number, "title": f"Play report {number}", "state": "OPEN",
                               "url": f"https://github.com/o/r/issues/{number}", "body": body, "comments": [],
                               "labels": [{"name": n} for n in labels], "createdAt": "2026-12-20T12:00:00Z",
                               "updatedAt": "2026-12-20T12:00:00Z"}

    def run(self, args, *, input=None, **kwargs):
        if args[0] != "gh":
            return self.real(args, input=input, **kwargs)
        self.calls.append(args[1:])
        ok = lambda out="": subprocess.CompletedProcess(args, 0, out, "")  # noqa: E731
        fail = lambda err: subprocess.CompletedProcess(args, 1, "", err)  # noqa: E731
        a = args[1:]
        if a[:2] == ["repo", "view"]:
            return ok("o/r\n")
        if a[:2] == ["issue", "list"]:
            state = a[a.index("--state") + 1].upper()
            label = a[a.index("--label") + 1]
            return ok(json.dumps([i for i in self.issues.values() if i["state"] == state
                                  and label in {n["name"] for n in i["labels"]}]))
        if a[0] == "issue" and a[1] in ("view", "edit", "comment", "close", "reopen"):
            issue = self.issues.get(int(a[2]))
            if not issue:
                return fail("GraphQL: Could not resolve to an issue")
            if a[1] == "view":
                return ok(json.dumps(issue))
            if a[1] == "edit":
                issue["body"] = input
                if "--title" in a:
                    issue["title"] = a[a.index("--title") + 1]
            elif a[1] == "comment":
                issue["comments"].append({"author": {"login": "nathan"}, "body": input, "createdAt": "2026-12-20T13:00:00Z"})
            else:
                issue["state"] = "CLOSED" if a[1] == "close" else "OPEN"
            return ok()
        if a[0] == "api":
            if a[1].endswith("/git/ref/heads/play-report-pictures"):
                return ok("{}") if self.branch else fail("gh: Not Found (HTTP 404)")
            path = a[3]
            if path.endswith("/git/refs"):
                self.branch = True
            if "/contents/" in path:
                self.test.assertTrue(self.branch, "picture stored before the branch exists")
                data = json.loads(input)
                self.test.assertEqual(data["branch"], "play-report-pictures")
                self.files[path.split("/contents/", 1)[1]] = base64.b64decode(data["content"])
            return ok(json.dumps({"sha": "abc"}))
        self.test.fail(f"unexpected GitHub call {a}")


JPEG = base64.b64encode(b"\xff\xd8\xff\xe0" + b"0" * 100).decode()


class Reports(unittest.TestCase):
    """The viewer's Reports window: list, read and change play reports."""

    def setUp(self):
        self.github = FakeGitHub(self)
        patcher = patch.object(app.threejs_reports.subprocess, "run", side_effect=self.github.run)
        patcher.start()
        self.addCleanup(patcher.stop)
        app.threejs_reports._repos.clear()
        meta = {"seed": "42", "mode": "inning", "inning": 3, "half": "top"}
        report = app.threejs_flags.clean({"note": "Legs cross.\nBat vanishes.", "play": 6,
                                          "label": "Inning 3 · Pitch 7/62 · Logan", "time": 0.78, "camera": "action"})
        self.body = app.threejs_flags.body(report, meta, commit="abc", saved="2026 seed 42",
                                           hash_link=app.threejs_flags.hash_link(report))
        self.github.add(114, self.body)
        self.github.add(115, "not a report", labels=("bug",))

    def ask(self, **data):
        return app.threejs_reports.respond(data, root=app.ROOT, env={})

    def test_list_reads_note_seed_play_and_moment(self):
        [report] = self.ask(action="list")["reports"]
        self.assertEqual(report["number"], 114)
        self.assertEqual(report["note"], "Legs cross.\nBat vanishes.")
        self.assertEqual((report["seed"], report["game"]), ("42", "Inning 3, top half"))
        self.assertTrue(report["play"].startswith("Inning 3 · Pitch 7/62 · Logan"))
        self.assertEqual(report["link"], "#play=7&t=0.780&view=action")
        self.assertEqual(self.ask(action="list", state="closed")["reports"], [])

    def test_edit_note_and_title_keeps_the_rest(self):
        report = self.ask(action="update", number=114, title="Legs cross", note="Legs cross at 0.78 s.\n\nSee picture.")
        self.assertEqual(report["note"], "Legs cross at 0.78 s.\n\nSee picture.")
        self.assertEqual(report["title"], "Legs cross")
        body = self.github.issues[114]["body"]
        self.assertIn("> Legs cross at 0.78 s.\n>\n> See picture.\n\n| | |", body)
        self.assertEqual(body.split("| | |", 1)[1], self.body.split("| | |", 1)[1])

    def test_pictures_go_on_their_own_branch_and_into_the_issue(self):
        report = self.ask(action="picture", number=114, picture="data:image/jpeg;base64," + JPEG, caption="Legs [crossed]")
        report = self.ask(action="picture", number=114, picture=JPEG, caption="")
        self.assertEqual(len(report["pictures"]), 2)
        self.assertEqual(report["pictures"][0]["caption"], "Legs  crossed")
        self.assertTrue(all(p["url"].startswith("https://raw.githubusercontent.com/o/r/play-report-pictures/issue-114/")
                            for p in report["pictures"]))
        self.assertEqual(len(self.github.files), 2)
        body = self.github.issues[114]["body"]
        self.assertLess(body.index("**Pictures**"), body.index("_Filed from"))
        self.assertEqual(body.count("**Pictures**"), 1)
        self.assertEqual(sum("/git/refs" in " ".join(c) for c in self.github.calls), 1)  # Branch made once.

    def test_comments_close_and_reopen(self):
        report = self.ask(action="comment", number=114, text="Still happens on play 9.")
        self.assertEqual(report["comments"][0]["body"], "Still happens on play 9.")
        self.assertEqual(self.ask(action="close", number=114)["state"], "closed")
        self.assertEqual(self.ask(action="reopen", number=114)["state"], "open")

    def test_refusals_in_plain_words(self):
        FlagError = app.threejs_flags.FlagError
        for data, words in [({"action": "view", "number": 115}, "not a play report"),
                            ({"action": "update", "number": 114, "title": "x", "note": " "}, "can't be empty"),
                            ({"action": "comment", "number": 114, "text": ""}, "Write the comment"),
                            ({"action": "picture", "number": 114, "picture": base64.b64encode(b"GIF89a").decode()},
                             "JPEG, PNG and WebP"),
                            ({"action": "picture", "number": 114, "picture": "%%%"}, "could not be read"),
                            ({"action": "view"}, "number is missing"), ({"action": "drop", "number": 114}, "Unknown")]:
            with self.assertRaisesRegex(FlagError, words):
                self.ask(**data)
        self.assertEqual(self.github.issues[114]["body"], self.body)

    def test_flag_with_a_picture_adds_it_to_the_new_issue(self):
        with tempfile.TemporaryDirectory() as folder, patch.multiple(app, STATE=Path(folder) / "s", SAVED=Path(folder) / "saves"):
            session = app.Session(open_browser=False)
            self.addCleanup(session.stop)
            session.meta = {"seed": "42", "mode": "reel"}
            session.replay = make_replay(Path(folder) / "session")

            def flagged(title, body, **kwargs):
                self.github.add(200, body)
                return "https://github.com/o/r/issues/200", None

            with patch.object(app.threejs_flags, "file_issue", side_effect=flagged):
                result = session.flag({"note": "Look", "play": 0, "time": 1.0, "picture": JPEG})
            self.assertTrue(result["picture"].endswith(".jpg"))
            self.assertIn(result["picture"], self.github.issues[200]["body"])
            record = json.loads(Path(result["record"]).read_text())
            self.assertEqual((Path(result["record"]).parent / record["picture_file"]).read_bytes()[:3], b"\xff\xd8\xff")

    def test_endpoint_answers_the_page_only(self):
        with tempfile.TemporaryDirectory() as folder:
            session = app.Session(open_browser=False)
            self.addCleanup(session.stop)
            session.serve(folder)
            port = session.server.server_port
            for origin, code in [("http://evil.example", 403), (f"http://127.0.0.1:{port}", 200)]:
                request = urllib.request.Request(session.url + "reports", data=b'{"action":"list"}', method="POST",
                                                 headers={"Content-Type": "application/json", "Origin": origin})
                try:
                    with urllib.request.urlopen(request) as response:
                        status, data = response.status, json.load(response)
                except urllib.error.HTTPError as error:
                    error.close()
                    status, data = error.code, None
                self.assertEqual(status, code)
            self.assertEqual([r["number"] for r in data["reports"]], [114])


class SavedPlays(unittest.TestCase):
    """Individual saved plays from SAVED/Play reports/: list, validate, and reopen at the saved moment."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.tmp = Path(folder.name)
        self.saves = self.tmp / "saves"
        self.reports = self.saves / app.PLAY_REPORTS_DIR
        self.replay = make_replay(self.tmp / "session")
        self.viewer = make_viewer(self.tmp / "session", self.replay)
        self.meta = {"seed": "42", "mode": "inning", "inning": 3, "half": "top", "whole_game": False}
        self.saved_game = app.save_game(self.meta, self.replay, self.viewer, "Flagged: Shortstop play", self.saves)
        patcher = patch.multiple(app, STATE=self.tmp / "state", SAVED=self.saves)
        patcher.start()
        self.addCleanup(patcher.stop)

    def make_record(self, **overrides):
        base = {
            "note": "Shortstop should have thrown to second.\nPlenty of time.",
            "play": 40,
            "play_label": "Inning 3 · Pitch 41/62 · Mendoza",
            "time": 2.346,
            "camera": "action",
            "speed": ".5",
            "seed": "42",
            "mode": "inning",
            "inning": 3,
            "half": "top",
            "game_commit": "abc1234567",
            "saved_game": self.saved_game.name,
            "flagged_at": "2026-12-22T12:00:00-0500",
        }
        base.update(overrides)
        if "viewer_link" not in overrides and type(base.get("play")) is int and type(base.get("time")) in (int, float):
            try:
                base["viewer_link"] = app.threejs_flags.hash_link({
                    "play": base["play"],
                    "time": round(float(base["time"]), 3),
                    "camera": base.get("camera", "") if isinstance(base.get("camera"), str) else "",
                })
            except Exception:
                pass
        return base

    def write(self, name, record):
        self.reports.mkdir(parents=True, exist_ok=True)
        path = self.reports / name
        path.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
        return path

    def test_list_newest_first_with_title_and_description(self):
        long_note = "A" * 95 + "\nSecond line"
        self.write("old.json", self.make_record(flagged_at="2026-12-20T09:15:00-0500", note="Old note"))
        self.write("mid.json", self.make_record(
            flagged_at="2026-12-21T14:30:00-0500", note=long_note, mode="whole", inning=None, half=None,
            play_label="", time=-0.45, camera="", saved_game=None,
        ))
        self.write("new.json", self.make_record(
            flagged_at="2026-12-22T16:45:00-0500", note="League moment", saved_game=None,
            league={"day": 12, "teams": "BOS @ NYC"},
        ))
        plays = app.list_saved_plays(self.saves)
        self.assertEqual([p["name"] for p in plays], ["new.json", "mid.json", "old.json"])
        self.assertIn("League moment", app.saved_play_title(plays[0]))
        self.assertEqual(
            app.describe_saved_play(plays[0]),
            "League (day 12, BOS @ NYC) · Inning 3 · Pitch 41/62 · Mendoza · 2.346 s · Action cam",
        )
        self.assertFalse(plays[0]["has_saved_game"])
        self.assertIn("League Hub", plays[0]["saved_game_error"])

        # Long first line is truncated cleanly; negative pre-contact time and empty play_label format properly.
        mid_title = app.saved_play_title(plays[1])
        self.assertTrue(mid_title.endswith("…"))
        self.assertNotIn("Second line", mid_title)
        self.assertEqual(app.describe_saved_play(plays[1]), "Seed 42, whole game · Play 41 · -0.450 s")
        self.assertFalse(plays[1]["has_saved_game"])
        self.assertIn("No saved game archive", plays[1]["saved_game_error"])

        self.assertTrue(plays[2]["has_saved_game"])
        self.assertEqual(plays[2]["saved_game_error"], "")
        self.assertEqual(
            app.describe_saved_play(plays[2]),
            "Seed 42, inning 3 (top) · Inning 3 · Pitch 41/62 · Mendoza · 2.346 s · Action cam",
        )

    def test_spin_closeup_speed_survives_flag_and_saved_play_checks(self):
        fields = app.threejs_flags.clean(self.make_record(speed=".0625"))
        self.assertEqual(fields["speed"], ".0625")
        self.write("spin.json", self.make_record(speed=fields["speed"]))
        self.assertEqual([p["name"] for p in app.list_saved_plays(self.saves)], ["spin.json"])

    def test_every_camera_in_the_view_menu_is_kept_with_a_report(self):
        page = (app.ROOT / "threejs/index.html").read_text(encoding="utf-8")
        menu = re.findall(r'value="([^"]+)"', page.split('<select id="view"', 1)[1].split("</select>", 1)[0])
        self.assertTrue(menu)
        for camera in menu:
            self.assertEqual(app.threejs_flags.clean(self.make_record(camera=camera))["camera"], camera)

    def test_every_speed_of_the_viewer_is_kept_with_a_report(self):
        page = (app.ROOT / "threejs/index.html").read_text(encoding="utf-8")
        menu = re.findall(r'value="([^"]+)"', page.split('<select id="speed"', 1)[1].split("</select>", 1)[0])
        self.assertGreaterEqual(len(menu), 8)
        for speed in [*menu, "0.75", "1.25", "3.5", "9.75"]:
            self.assertEqual(app.threejs_flags.clean(self.make_record(speed=speed))["speed"], speed)

    def test_list_skips_bad_records_and_symlinks(self):
        good = self.write("good.json", self.make_record())
        bad_cases = [
            {"seed": 42},
            {"seed": "bad"},
            {"play": True},
            {"play": -1},
            {"play": 100000},
            {"time": "2.0"},
            {"time": float("nan")},
            {"time": float("inf")},
            {"camera": "orbit"},
            {"speed": "12"},
            {"note": "   "},
            {"note": 123},
            {"play_label": []},
            {"mode": "demo"},
            {"inning": 0},
            {"inning": True},
            {"half": "middle"},
            {"saved_game": "../escape"},
            {"saved_game": ".hidden"},
            {"saved_game": "a/b"},
            {"saved_game": "a\\b"},
            {"flagged_at": "not-a-date"},
            {"viewer_link": "#play=1&t=0&evil=1"},
            {"league": "bad"},
            {"league": {"day": True, "teams": "BOS"}},
            {"league": {"day": 1, "teams": 9}},
        ]
        for idx, patch_data in enumerate(bad_cases):
            self.write(f"bad-{idx}.json", self.make_record(**patch_data))
        (self.reports / "broken.json").write_text("{not json", encoding="utf-8")
        (self.reports / "empty.json").write_text("", encoding="utf-8")
        (self.reports / "huge.json").write_bytes(b" " * (app.MAX_SAVED_PLAY_BYTES + 1))
        (self.reports / ".hidden.json").write_text(json.dumps(self.make_record()), encoding="utf-8")
        (self.reports / "notes.txt").write_text(json.dumps(self.make_record()), encoding="utf-8")
        (self.reports / "surrogate.json").write_text(
            json.dumps(self.make_record(note="bad \ud800 note"), ensure_ascii=False).encode("utf-8", "surrogatepass").decode("latin1"),
            encoding="latin1",
        )
        outside = self.tmp / "outside.json"
        outside.write_text(json.dumps(self.make_record()), encoding="utf-8")
        (self.reports / "link.json").symlink_to(outside)

        real_open = os.open

        def deny_one(name, *args, **kwargs):
            if name == "locked.json":
                raise PermissionError("denied")
            return real_open(name, *args, **kwargs)

        self.write("locked.json", self.make_record())
        with patch.object(os, "open", side_effect=deny_one):
            plays = app.list_saved_plays(self.saves)
        self.assertEqual([p["path"] for p in plays], [good])

        # Symlinked Play reports directory is ignored completely.
        other_saves = self.tmp / "other-saves"
        other_saves.mkdir()
        (other_saves / app.PLAY_REPORTS_DIR).symlink_to(self.reports)
        self.assertEqual(app.list_saved_plays(other_saves), [])
        self.assertEqual(app.list_saved_plays(self.tmp / "missing"), [])

    def test_check_saved_play_refuses_tampering_and_swaps(self):
        path = self.write("play.json", self.make_record())
        record = app.check_saved_play({"name": "play.json"}, self.saves)
        self.assertEqual(record["viewer_link"], "#play=41&t=2.346&view=action")
        for bad in ({"name": "../play.json"}, {"name": ".hidden.json"}, {"name": "play.txt"}, {"name": "missing.json"}, {}):
            with self.assertRaises(app.LaunchError):
                app.check_saved_play(bad, self.saves)
        path.write_text(json.dumps(self.make_record(viewer_link="#play=99&t=0.000")), encoding="utf-8")
        with self.assertRaises(app.LaunchError):
            app.check_saved_play({"name": "play.json"}, self.saves)
        outside = self.tmp / "outside.json"
        outside.write_text(json.dumps(self.make_record()), encoding="utf-8")
        path.unlink()
        path.symlink_to(outside)
        with self.assertRaises(app.LaunchError):
            app.check_saved_play({"name": "play.json"}, self.saves)

    def test_open_saved_play_serves_exact_archived_viewer_with_fragment(self):
        self.write("play.json", self.make_record())
        play, = app.list_saved_plays(self.saves)
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        url = session.open_saved_play(play, resimulate=False, folder=self.saves)
        self.assertTrue(url.endswith("/#play=41&t=2.346&view=action"), url)
        self.assertEqual(session.url, url)
        self.assertEqual(urllib.request.urlopen(url.split("#", 1)[0] + "replay.json").read(), self.replay.read_bytes())
        self.assertIn(b"old viewer", urllib.request.urlopen(url.split("#", 1)[0]).read())
        self.assertEqual(session.saved_path, self.saved_game)
        self.assertIsNone(session.server.leagues)
        with self.assertRaisesRegex(app.LaunchError, "already saved"):
            session.save("again")
        session.stop()
        self.assertEqual(session.fragment, "")

    def test_open_saved_play_resimulate_runs_exporter_and_keeps_fragment(self):
        cases = [
            ("reel.json", {"mode": "reel", "inning": None, "half": None}, (app.REEL, 1, "both")),
            ("inning.json", {"mode": "inning", "inning": 5, "half": "bottom"}, (app.INNING, 5, "bottom")),
            ("whole.json", {"mode": "whole", "inning": None, "half": None}, (app.WHOLE, 1, "both")),
        ]
        for filename, overrides, (mode, inning, half) in cases:
            with self.subTest(filename=filename):
                self.write(filename, self.make_record(saved_game=None, **overrides))
                session = app.Session(open_browser=False)
                self.addCleanup(session.stop)
                with patch.object(session, "prepare"), patch.object(session, "build", side_effect=lambda: (
                        setattr(session, "viewer", session.work / "public")
                        or (session.work / "public/index.html").write_text("rebuilt"))), \
                        patch.object(session, "run", side_effect=fake_export) as run, \
                        patch.object(app, "inning_supported", return_value=True):
                    url = session.open_saved_play({"name": filename}, resimulate=True, folder=self.saves)
                self.assertTrue(url.endswith("/#play=41&t=2.346&view=action"), url)
                self.assertIsNone(session.saved_path)
                args = run.call_args.args[0]
                expected = ["42"] if mode == app.REEL else ["42", "--whole-game"] if mode == app.WHOLE else \
                    ["42", "--inning", str(inning), half]
                self.assertEqual(args[args.index("--") + 1:], ["--stdout", *expected])
                session.stop()

        # Fragment is cleared if new_game fails.
        session = app.Session(open_browser=False)
        with patch.object(session, "new_game", side_effect=app.LaunchError("boom")):
            with self.assertRaisesRegex(app.LaunchError, "boom"):
                session.open_saved_play({"name": "reel.json"}, resimulate=True, folder=self.saves)
        self.assertEqual(session.fragment, "")

        # Inning/whole re-simulate checks inning_supported().
        with patch.object(app, "inning_supported", return_value=False):
            with self.assertRaisesRegex(app.LaunchError, "only show the play reel"):
                session.open_saved_play({"name": "inning.json"}, resimulate=True, folder=self.saves)
        self.assertEqual(session.fragment, "")

    def test_open_saved_play_refuses_league_and_missing_or_damaged_archive(self):
        self.write("league.json", self.make_record(saved_game=None, league={"day": 12, "teams": "BOS @ NYC"}))
        with self.assertRaisesRegex(app.LaunchError, r"league game \(day 12, BOS @ NYC\).*League Hub"):
            app.Session(open_browser=False).open_saved_play({"name": "league.json"}, folder=self.saves)
        self.write("practice.json", self.make_record(saved_game=None, league={"day": None, "teams": "BOS @ NYC", "practice": True}))
        listed, = [play for play in app.list_saved_plays(self.saves) if play["name"] == "practice.json"]
        self.assertNotIn("League Hub", listed["saved_game_error"])
        for resimulate in (False, True):
            with self.assertRaisesRegex(app.LaunchError, "practice game"):
                app.Session(open_browser=False).open_saved_play({"name": "practice.json"}, resimulate, folder=self.saves)

        self.write("no-save.json", self.make_record(saved_game=None))
        with self.assertRaisesRegex(app.LaunchError, "doesn't have a saved game archive"):
            app.Session(open_browser=False).open_saved_play({"name": "no-save.json"}, folder=self.saves)

        self.write("gone.json", self.make_record(saved_game="missing-folder"))
        with self.assertRaisesRegex(app.LaunchError, "saved game for this play is missing"):
            app.Session(open_browser=False).open_saved_play({"name": "gone.json"}, folder=self.saves)

        self.write("damaged.json", self.make_record())
        replay = self.saved_game / "replay.json"
        original = replay.read_bytes()
        replay.write_bytes(b"{}")
        with self.assertRaisesRegex(app.LaunchError, "changed or is damaged"):
            app.Session(open_browser=False).open_saved_play({"name": "damaged.json"}, folder=self.saves)
        replay.unlink()
        other = self.tmp / "other-replay.json"
        other.write_bytes(original)
        replay.symlink_to(other)
        with self.assertRaisesRegex(app.LaunchError, "can't be read"):
            app.Session(open_browser=False).open_saved_play({"name": "damaged.json"}, folder=self.saves)

    def test_cli_list_and_open_saved_plays(self):
        import io
        from contextlib import redirect_stderr, redirect_stdout

        self.write("first.json", self.make_record())
        out = io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(app.main_cli(["--list-saved-plays"]), 0)
        line = out.getvalue().strip()
        self.assertTrue(line.startswith("first.json\t"), line)
        self.assertIn("Shortstop should have thrown to second.", line)
        self.assertIn("Action cam", line)

        out = io.StringIO()
        with patch.object(app.signal, "signal"), patch.object(app.sys, "stdin", io.StringIO("")), redirect_stdout(out):
            self.assertEqual(app.main_cli(["--open-saved-play", "first.json"]), 0)
        self.assertRegex(out.getvalue(), r"URL http://127\.0\.0\.1:\d+/#play=41&t=2\.346&view=action")

        for bad in ("", "missing.json"):
            err = io.StringIO()
            with patch.object(app.signal, "signal"), redirect_stderr(err):
                self.assertEqual(app.main_cli(["--open-saved-play", bad]), 1)
            self.assertIn("ERROR Saved play", err.getvalue())

    def test_flag_end_to_end_appears_in_list_saved_plays(self):
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        session.meta = dict(self.meta)
        session.commit = "abc1234567"
        session.replay = self.replay
        session.viewer = self.viewer
        url = "https://github.com/o/r/issues/55"
        with patch.object(app.threejs_flags, "file_issue", return_value=(url, None)):
            flagged = session.flag({
                "note": "Runner paused before third", "play": 4, "label": "Inning 3 · Pitch 5 · Diaz",
                "time": 1.5, "camera": "broadcast", "speed": "1",
            })
        name = Path(flagged["record"]).name
        matches = [p for p in app.list_saved_plays(self.saves) if p["name"] == name]
        self.assertEqual(len(matches), 1)
        self.assertTrue(matches[0]["has_saved_game"])
        self.assertEqual(matches[0]["viewer_link"], "#play=5&t=1.500&view=broadcast")
        reopened = app.Session(open_browser=False)
        self.addCleanup(reopened.stop)
        self.assertTrue(reopened.open_saved_play(matches[0], folder=self.saves).endswith("/#play=5&t=1.500&view=broadcast"))

    def test_gui_saved_plays_button_and_callbacks(self):
        self.write("archive.json", self.make_record(flagged_at="2026-12-22T12:00:00-0500", note="Has archive"))
        self.write("nosave.json", self.make_record(flagged_at="2026-12-22T11:00:00-0500", note="No archive", saved_game=None))
        self.write("league.json", self.make_record(
            flagged_at="2026-12-22T10:00:00-0500", note="League play", saved_game=None,
            league={"day": 4, "teams": "BOS @ NYC"},
        ))

        buttons = {}
        action_rows = []
        app_callbacks = {}
        posted = Queue()
        repo = MagicMock()
        repo.GLib.markup_escape_text.side_effect = lambda s: s
        repo.GLib.idle_add.side_effect = posted.put

        def make_button(label="", **_kw):
            btn = MagicMock()
            btn.handlers = {}
            btn.connect.side_effect = lambda sig, fn: btn.handlers.__setitem__(sig, fn)
            buttons[label] = btn
            return btn

        def make_action_row(**kw):
            row = MagicMock()
            row.kwargs = kw
            row.handlers = {}
            row.connect.side_effect = lambda sig, fn: row.handlers.__setitem__(sig, fn)
            action_rows.append(row)
            return row

        repo.Gtk.Button.side_effect = make_button
        repo.Adw.ActionRow.side_effect = make_action_row
        gui = repo.Adw.Application.return_value
        gui.connect.side_effect = app_callbacks.__setitem__
        gui.get_windows.return_value = []

        opened = []

        def fake_open_saved_play(session, play, resimulate=False):
            opened.append((play["name"], resimulate))
            return "http://127.0.0.1:9999/" + play["viewer_link"]

        def run(_argv):
            app_callbacks["activate"](gui)
            posted.get(timeout=5)()  # update complete -> menu
            self.assertIn("Open a saved play…", buttons)
            buttons["Open a saved play…"].handlers["clicked"]()
            posted.get(timeout=5)()  # list_saved_plays complete -> display_saved_plays
            titles = [r.kwargs.get("title") for r in action_rows]
            self.assertIn("Open at this exact moment", titles)
            self.assertIn("Saved replay unavailable", titles)
            self.assertIn("Open from the League Hub", titles)
            self.assertEqual(titles.count("Re-simulate with today's code"), 2)
            exact = next(r for r in action_rows if r.kwargs.get("title") == "Open at this exact moment")
            exact.handlers["activated"](exact)
            posted.get(timeout=5)()
            resim = next(r for r in action_rows if r.kwargs.get("title") == "Re-simulate with today's code")
            resim.handlers["activated"](resim)
            posted.get(timeout=5)()
            app_callbacks["shutdown"](gui)
            return 0

        gui.run.side_effect = run
        gi = MagicMock(repository=repo)
        with patch.dict(sys.modules, {"gi": gi, "gi.repository": repo}), \
                patch.object(app, "update", return_value="Your game is up to date."), \
                patch.object(app.Session, "open_saved_play", autospec=True, side_effect=fake_open_saved_play):
            self.assertEqual(app.main_gui(), 0)
        self.assertEqual(opened, [("archive.json", False), ("archive.json", True)])


class StandalonePlayArchive(unittest.TestCase):
    """Standalone single-play archives: save with metadata/walk-back and reopen without the league file (#210)."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.tmp = Path(folder.name)
        self.saves = self.tmp / "saves"
        self.replay = make_replay(self.tmp / "session", '{"seed":"42","park":{},"plays":[{"index":1,"summary":"Old"}]}')
        self.viewer = make_viewer(self.tmp / "session", self.replay)
        patcher = patch.multiple(app, STATE=self.tmp / "state", SAVED=self.saves)
        patcher.start()
        self.addCleanup(patcher.stop)

    def single_play_report(self, **overrides):
        base = {
            "note": "Catcher froze during the walk back.",
            "play": 14,
            "label": "Inning 4 · Pitch 15 · Diaz",
            "time": 7.825,  # Past duration (4.2 s) -> walk-back moment.
            "camera": "broadcast",
            "speed": ".5",
            "league": {"day": 21, "teams": "BOS @ NYC"},
            "seed": "9001",
            "gameCommit": "feedface42",
            "matchup": "BOS @ NYC",
            "day": 21,
            "players": [{"id": 1, "name": "Diaz"}, {"id": 2, "name": "Smith"}],
            "substitutions": [{"play": 10, "out": 7, "in": 24, "position": 1}],
            "park": {"name": "Harbor Field", "base": 27.432},
            "kits": [{"cap": "#112233"}, {"cap": "#aa2222"}],
            "playData": {
                "index": 15,
                "summary": "Ground out",
                "duration": 4.2,
                "actors": [{"id": 1, "track": [[0, [0, 0, 0]], [4.2, [10, 10, 0]]]}],
                "ball": [[0, [0, 18.4, 1.8]], [4.2, [19.4, 19.4, 1.0]]],
            },
        }
        base.update(overrides)
        return base

    def test_a_report_kept_while_a_saved_play_was_open_is_taken_by_a_later_game(self):
        """The page gets its game from GET /flag. Whatever a saved game or play says there must be good enough later."""
        later = app.Session(open_browser=False)
        self.addCleanup(later.stop)
        later.meta, later.replay, later.viewer = {"seed": "42", "mode": "reel"}, self.replay, self.viewer
        report = {"note": "Look here.", "play": 0, "time": 1}
        with patch.object(app.threejs_flags, "file_issue", return_value=("https://github.com/o/r/issues/88", None)):
            name = later.flag(self.single_play_report())["play_archive"]
            single = app._load_play_archive(self.saves, name)
            old = app.save_game({"seed": "7", "inning": 3, "whole_game": False}, self.replay, self.viewer, "Old")
            whole = app.save_game({"seed": "8", "whole_game": True}, self.replay, self.viewer, "Old")
            for saved, seed, mode in ((single, "9001", "reel"), (dict(single, path=old, seed="7", inning=3), "7", "inning"),
                                      (dict(single, path=whole, seed="8", whole_game=True), "8", "whole")):
                with self.subTest(mode=mode):
                    session = app.Session(open_browser=False)
                    self.addCleanup(session.stop)
                    with patch.object(app, "check_saved"), patch.object(app, "_viewer_ready", return_value=True), \
                            patch.object(app.Session, "serve"):
                        session.open_saved(saved)
                    session.viewer = self.viewer
                    app.Session.serve(session, self.viewer)
                    with urllib.request.urlopen(f"http://127.0.0.1:{session.server.server_port}/flag") as answer:
                        game = json.load(answer)["game"]
                    record = json.loads(Path(later.flag(dict(report, game=game))["record"]).read_text())
                    self.assertEqual((record["seed"], record["mode"], record["saved_game"]), (seed, mode, None))

    def test_league_walkback_single_play_saves_and_reopens_without_league_file(self):
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        session.meta = {"seed": "42", "mode": "reel", "inning": None, "half": None, "whole_game": False}
        session.commit = "exhibit000"
        session.replay = self.replay
        session.viewer = self.viewer

        with patch.object(app.threejs_flags, "file_issue", return_value=("https://github.com/o/r/issues/88", None)):
            result = session.flag(self.single_play_report())

        self.assertIsNone(result["saved"])  # League game is never archived as an exhibition save.
        self.assertEqual(app.list_saved(self.saves), [])
        self.assertTrue(result["play_archive"])

        # Check standalone archive contents (no league file anywhere).
        archive_dir = self.saves / app.PLAY_ARCHIVES_DIR / result["play_archive"]
        play_meta = json.loads((archive_dir / "play.json").read_text(encoding="utf-8"))
        self.assertTrue(play_meta["single_play"])
        self.assertTrue(play_meta["walk_back"])
        self.assertEqual(play_meta["seed"], "9001")
        self.assertEqual(play_meta["game_commit"], "feedface42")
        self.assertEqual(play_meta["matchup"], "BOS @ NYC")
        self.assertEqual(play_meta["day"], 21)
        self.assertEqual(play_meta["players"], [{"id": 1, "name": "Diaz"}, {"id": 2, "name": "Smith"}])
        self.assertEqual(play_meta["substitutions"], [{"play": 10, "out": 7, "in": 24, "position": 1}])
        self.assertEqual(play_meta["archive_link"], "#play=1&t=7.825&view=broadcast")

        archived_replay = json.loads((archive_dir / "replay.json").read_text(encoding="utf-8"))
        self.assertEqual(archived_replay["seed"], "9001")
        self.assertEqual(len(archived_replay["plays"]), 1)
        self.assertEqual(archived_replay["plays"][0]["index"], 15)
        self.assertEqual(archived_replay["kits"], [{"cap": "#112233"}, {"cap": "#aa2222"}])
        self.assertEqual(archived_replay["substitutions"], [{"play": 10, "out": 7, "in": 24, "position": 1}])
        # Archived viewer's replay.json is replaced with the standalone single-play replay.
        self.assertEqual((archive_dir / "viewer/replay.json").read_bytes(), (archive_dir / "replay.json").read_bytes())

        # List and reopen cleanly without any league directory or full-game save.
        plays = app.list_saved_plays(self.saves)
        self.assertEqual(len(plays), 1)
        play = plays[0]
        self.assertTrue(play["has_play_archive"])
        self.assertTrue(play["has_saved_game"])
        self.assertEqual(play["open_source"], "archive")
        self.assertIn("(walk-back)", app.describe_saved_play(play))

        reopened = app.Session(open_browser=False)
        self.addCleanup(reopened.stop)
        url = reopened.open_saved_play(play, folder=self.saves)
        self.assertTrue(url.endswith("/#play=1&t=7.825&view=broadcast"), url)
        self.assertIsNone(reopened.server.leagues)
        served_replay = json.loads(urllib.request.urlopen(url.split("#", 1)[0] + "replay.json").read())
        self.assertEqual(served_replay["seed"], "9001")
        self.assertEqual(len(served_replay["plays"]), 1)
        self.assertIn(b"old viewer", urllib.request.urlopen(url.split("#", 1)[0]).read())
        with self.assertRaisesRegex(app.LaunchError, "already saved"):
            reopened.save("duplicate")

        # Re-simulating a league play is still refused even when a standalone archive exists.
        with self.assertRaisesRegex(app.LaunchError, "League Hub"):
            app.Session(open_browser=False).open_saved_play(play, resimulate=True, folder=self.saves)

    def test_the_next_play_is_kept_so_the_change_of_sides_can_be_shown(self):
        raw = self.single_play_report()
        raw["nextPlay"] = dict(raw["playData"], index=16)
        cleaned = app.threejs_flags.clean(raw)
        archive = app.threejs_flags.clean_play_archive(raw, cleaned, {"seed": "9001"})
        self.assertEqual([play["index"] for play in archive["replay"]["plays"]], [15, 16])
        raw["nextPlay"] = dict(raw["nextPlay"], actors=[])
        with self.assertRaisesRegex(app.threejs_flags.FlagError, "no player tracks"):
            app.threejs_flags.clean_play_archive(raw, cleaned, {"seed": "9001"})

    def test_clean_play_archive_rejects_bad_schema_and_oversized_payload(self):
        meta = {"seed": "42", "mode": "reel"}
        bad_cases = [
            ({"playData": "nope"}, "play data"),
            ({"playData": {"index": True, "duration": 2.0, "actors": [{"id": 1, "track": [[0, [0, 0, 0]]]}]}}, "play number"),
            ({"playData": {"index": 1, "duration": 0, "actors": [{"id": 1, "track": [[0, [0, 0, 0]]]}]}}, "duration"),
            ({"playData": {"index": 1, "duration": 999, "actors": [{"id": 1, "track": [[0, [0, 0, 0]]]}]}}, "duration"),
            ({"playData": {"index": 1, "duration": 2.0, "actors": []}}, "no player tracks"),
            ({"playData": {"index": 1, "duration": 2.0, "actors": [{"id": 1, "track": [[0, [0, 0]]]}]}}, "corrupted player"),
            ({"playData": {"index": 1, "duration": 2.0, "actors": [{"id": 1, "track": [[0, [0, 0, 0]]]}], "ball": []}}, "ball track"),
            ({"playData": {"index": 1, "duration": 2.0, "actors": [{"id": 1, "track": [[0, [0, float("nan"), 0]]]}]}}, "corrupted player"),
            ({"park": "bad"}, "ballpark"),
            ({"kits": {}}, "uniforms"),
            ({"seed": "abc"}, "seed"),
            ({"day": True}, "day"),
            ({"players": "bad"}, "players"),
            ({"substitutions": {}}, "substitutions"),
        ]
        for overrides, words in bad_cases:
            with self.subTest(overrides=overrides):
                raw = self.single_play_report(**overrides)
                cleaned = app.threejs_flags.clean(raw)
                with self.assertRaisesRegex(app.threejs_flags.FlagError, words):
                    app.threejs_flags.clean_play_archive(raw, cleaned, meta)

        # Oversized payload (> MAX_PLAY_ARCHIVE_BYTES).
        big_track = [[i * 0.01, [1.0, 2.0, 3.0]] for i in range(95000)]
        raw = self.single_play_report(playData={"index": 1, "duration": 2.0, "actors": [{"id": 1, "track": big_track}]})
        cleaned = app.threejs_flags.clean(raw)
        with self.assertRaisesRegex(app.threejs_flags.FlagError, "too large"):
            app.threejs_flags.clean_play_archive(raw, cleaned, meta)

    def test_standalone_archive_refuses_tampering_and_symlinks(self):
        raw = self.single_play_report()
        cleaned = app.threejs_flags.clean(raw)
        archive = app.threejs_flags.clean_play_archive(raw, cleaned, {"seed": "9001"}, commit="feedface42")
        saved_dir = app.save_play_archive(archive, None, self.saves)
        record = dict(cleaned, seed="9001", game_commit="feedface42", play_archive=saved_dir.name,
                      archive_link=archive["meta"]["archive_link"], viewer_link=app.threejs_flags.hash_link(cleaned),
                      flagged_at="2026-12-22T12:00:00-0500", walk_back=True)
        record_path = app.threejs_flags.write_record(self.saves / app.PLAY_REPORTS_DIR, record)
        play = {"name": record_path.name}

        # Valid archive without prebuilt viewer still rebuilds via Session.open_saved.
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        with patch.object(session, "prepare"), patch.object(session, "run", side_effect=fake_build):
            url = session.open_saved_play(play, folder=self.saves)
        self.assertTrue(url.endswith("/#play=1&t=7.825&view=broadcast"), url)

        # Tampered replay.json is hidden from list and refused on open.
        replay = saved_dir / "replay.json"
        orig = replay.read_bytes()
        replay.write_bytes(b"{}")
        listed, = app.list_saved_plays(self.saves)
        self.assertFalse(listed["has_play_archive"])
        self.assertEqual(listed["open_source"], "league")
        with self.assertRaisesRegex(app.LaunchError, "changed or is damaged"):
            app.Session(open_browser=False).open_saved_play(play, folder=self.saves)

        # Symlinked replay.json is refused.
        other = self.tmp / "other.json"
        other.write_bytes(orig)
        replay.unlink()
        replay.symlink_to(other)
        with self.assertRaisesRegex(app.LaunchError, "can't be read"):
            app.Session(open_browser=False).open_saved_play(play, folder=self.saves)

        # Symlinked archive directory is refused.
        replay.unlink()
        replay.write_bytes(orig)
        moved = self.tmp / "moved-archive"
        saved_dir.rename(moved)
        saved_dir.symlink_to(moved)
        with self.assertRaises(app.LaunchError):
            app.Session(open_browser=False).open_saved_play(play, folder=self.saves)

        # Invalid viewer_link / archive_link / play_archive name in report JSON is skipped.
        record_path.write_text(json.dumps(dict(record, archive_link="#play=2&t=0.000")), encoding="utf-8")
        self.assertEqual(app.list_saved_plays(self.saves), [])
        record_path.write_text(json.dumps(dict(record, play_archive="../escape")), encoding="utf-8")
        self.assertEqual(app.list_saved_plays(self.saves), [])

    def test_gui_shows_standalone_league_play_without_league_hub_block(self):
        raw = self.single_play_report()
        cleaned = app.threejs_flags.clean(raw)
        archive = app.threejs_flags.clean_play_archive(raw, cleaned, {"seed": "9001"}, commit="feedface42")
        saved_dir = app.save_play_archive(archive, self.viewer, self.saves)
        record = dict(cleaned, seed="9001", game_commit="feedface42", play_archive=saved_dir.name,
                      archive_link=archive["meta"]["archive_link"], viewer_link=app.threejs_flags.hash_link(cleaned),
                      flagged_at="2026-12-22T12:00:00-0500", walk_back=True)
        record_path = app.threejs_flags.write_record(self.saves / app.PLAY_REPORTS_DIR, record)

        buttons = {}
        action_rows = []
        app_callbacks = {}
        posted = Queue()
        repo = MagicMock()
        repo.GLib.markup_escape_text.side_effect = lambda s: s
        repo.GLib.idle_add.side_effect = posted.put

        def make_button(label="", **_kw):
            btn = MagicMock()
            btn.handlers = {}
            btn.connect.side_effect = lambda sig, fn: btn.handlers.__setitem__(sig, fn)
            buttons[label] = btn
            return btn

        def make_action_row(**kw):
            row = MagicMock()
            row.kwargs = kw
            row.handlers = {}
            row.connect.side_effect = lambda sig, fn: row.handlers.__setitem__(sig, fn)
            action_rows.append(row)
            return row

        repo.Gtk.Button.side_effect = make_button
        repo.Adw.ActionRow.side_effect = make_action_row
        gui = repo.Adw.Application.return_value
        gui.connect.side_effect = app_callbacks.__setitem__
        gui.get_windows.return_value = []
        opened = []

        def run(_argv):
            app_callbacks["activate"](gui)
            posted.get(timeout=5)()
            action_rows.clear()
            buttons["Open a saved play…"].handlers["clicked"]()
            posted.get(timeout=5)()
            titles = [r.kwargs.get("title") for r in action_rows]
            subtitles = [r.kwargs.get("subtitle", "") for r in action_rows]
            self.assertEqual(titles, ["Open at this exact moment"])
            self.assertIn("no league file needed", subtitles[0])
            action_rows[0].handlers["activated"](action_rows[0])
            posted.get(timeout=5)()
            app_callbacks["shutdown"](gui)
            return 0

        gui.run.side_effect = run
        gi = MagicMock(repository=repo)
        with patch.dict(sys.modules, {"gi": gi, "gi.repository": repo}), \
                patch.object(app, "update", return_value="Your game is up to date."), \
                patch.object(app.Session, "open_saved_play", autospec=True,
                             side_effect=lambda _s, p, r=False: opened.append((p["name"], r)) or "http://127.0.0.1:9/"):
            self.assertEqual(app.main_gui(), 0)
        self.assertEqual(opened, [(record_path.name, False)])


class CustomExhibitionTests(unittest.TestCase):
    def test_parse_team_and_export_args_with_teams(self):
        self.assertEqual(app.parse_team(0), 0)
        self.assertEqual(app.parse_team(29), 29)
        for bad in [-1, 30, "0", True, False, 1.5, None]:
            with self.assertRaises(ValueError, msg=repr(bad)):
                app.parse_team(bad)
        self.assertEqual(app.export_args("7", away=0, home=27), ["7", "--teams", "0", "27"])
        self.assertEqual(app.export_args("7", 2, "top", away=1, home=4), ["7", "--teams", "1", "4", "--inning", "2", "top"])
        with self.assertRaises(ValueError):
            app.export_args("7", away=0)
        with self.assertRaises(ValueError):
            app.export_args("7", home=2)
        with self.assertRaises(ValueError):
            app.export_args("7", away=3, home=3)

    def _serve(self, session, leagues_enabled=True, *, seed="42", meta=None):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name)
        state = root / "state"
        saves = root / "saves"
        env_patch = patch.multiple(app, STATE=state, SAVED=saves)
        env_patch.start()
        self.addCleanup(env_patch.stop)
        session.port = 0
        session.start_work()
        with session.workspace.output("index.html") as page:
            page.write(b"<!doctype html><title>viewer</title>")
        initial = {"seed": seed, "plays": [{"index": 0, "duration": 2.5,
                                            "actors": [{"id": 1, "track": [[0, [0, 0, 0]]]}],
                                            "ball": [[0, [0, 0, 1]]]}]}
        with session.workspace.output("replay.json") as replay:
            replay.write(json.dumps(initial).encode())
        session.viewer = session.work / "public"
        session.replay = session.viewer / "replay.json"
        session.meta = dict(meta or {"seed": seed, "mode": "whole", "inning": None, "half": None, "whole_game": True})
        session.commit = "1111111111"
        if not leagues_enabled:
            session.saved_path = root / "saved"
        session.serve(session.viewer)
        session.controller = "a" * 32
        self.addCleanup(session.stop)
        return session.url, saves

    def _get(self, url, path):
        with urllib.request.urlopen(url.rstrip("/") + path, timeout=5) as resp:
            return resp.status, resp.read(), dict(resp.headers)

    park = {"base": 27.432, "rubber": 18.44, "fence": [[0, 0], [1, 0], [0, 1]]}
    pitch = {"index": 0, "duration": 2.5, "actors": [{"id": 1, "track": [[0, [0, 0, 0]]]}],
             "ball": [[0, [0, 0, 1]]]}
    recording = {"seed": "777", "away": 0, "home": 27, "codes": ["BOS", "DEN"], "park": park, "plays": [pitch]}

    def _start(self, session, away=0, home=27, seed="777", **fields):
        body = dict(action="start", away=away, home=home, seed=seed, ticket=session.ticket)
        return self._post(session.url, "/exhibition", {**body, **fields})

    def _post(self, url, path, body, *, key="a" * 32, origin=None, content_type="application/json"):
        req = urllib.request.Request(
            url.rstrip("/") + path,
            data=json.dumps(body).encode(),
            method="POST",
            headers={
                "X-Game-Window": key,
                "Content-Type": content_type,
                "Origin": origin if origin is not None else url.rstrip("/"),
            },
        )
        try:
            with urllib.request.urlopen(req, timeout=5) as resp:
                return resp.status, json.loads(resp.read())
        except urllib.error.HTTPError as err:
            raw = err.read()
            try:
                return err.code, json.loads(raw)
            except ValueError:
                return err.code, {"raw": raw.decode(errors="replace")}

    def test_parse_seed_rejects_non_string_values(self):
        for bad in (False, True, 0, 42, 1.5, [], {}):
            with self.subTest(seed=bad), self.assertRaises(ValueError):
                app.parse_seed(bad)
        self.assertRegex(app.parse_seed(None), r"^\d+$")
        self.assertRegex(app.parse_seed(""), r"^\d+$")
        self.assertEqual(app.parse_seed("007"), "7")

    def test_disconnected_practice_never_expires_on_start(self):
        session = app.Session(open_browser=False)
        self._serve(session)
        jobs = session.league_jobs
        jobs.run = lambda *_: subprocess.CompletedProcess([], 0, json.dumps(self.recording).encode())
        game = app.threejs_league.Live(None, "")
        game.protected_until = 0  # Past the old reconnect deadline.
        with patch.object(jobs, "practice", game), patch.object(jobs, "end") as end:
            self.assertEqual(self._start(session)[0], 400)
            end.assert_not_called()

    def test_handoff_fences_changes_but_not_reads_and_late_leave(self):
        session = app.Session(open_browser=False)
        url, _ = self._serve(session)
        session.controller = None
        a, b = "a" * 32, "b" * 32

        def control(action, key, window=session.window_id):
            return self._post(url, "/control", dict(action=action, window=window), key=key)[1]["owner"]

        self.assertTrue(control("join", a))
        self.assertFalse(control("join", b))
        self.assertFalse(control("take", b, "old launcher"))
        self.assertTrue(control("take", b))
        self.assertFalse(control("leave", a))
        self.assertTrue(control("check", b))
        self.assertEqual(self._post(url, "/highlights", dict(action="list"))[0], 200)
        for path, action in (("exhibition", "start"), ("exhibition", "cancel"), ("league", "create"),
                             ("league", "next"), ("league", "resume"), ("league", "release"), ("league", "end"), ("highlights", "keep"),
                             ("highlights", "mark"), ("reports", "update"), ("flag", "list")):
            for key in (a, ""):
                status, result = self._post(url, "/" + path, dict(action=action, ticket=session.ticket), key=key)
                self.assertEqual(status, 409)
                self.assertIn("control", result["error"])
        self.assertFalse(control("leave", b))
        self.assertTrue(control("join", a))

    def test_exhibition_endpoint_teams_cache_start_and_guards(self):
        session = app.Session(open_browser=False)
        sample_teams = [
            {"id": 0, "name": "Boston Lanterns", "code": "BOS", "city": "Boston", "nickname": "Lanterns"},
            {"id": 27, "name": "Denver Summit", "code": "DEN", "city": "Denver", "nickname": "Summit"},
        ]
        sample_recording = self.recording
        calls = []

        def fake_run(command, _root, _env):
            calls.append(command)
            if "--teams-json" in command:
                return subprocess.CompletedProcess(command, 0, json.dumps(sample_teams).encode())
            return subprocess.CompletedProcess(command, 0, json.dumps(sample_recording).encode())

        session.league_jobs.run = fake_run
        url, _saves = self._serve(session, leagues_enabled=True)

        # Teams catalog lookup succeeds and caches.
        status, body = self._post(url, "/exhibition", {"action": "teams"})
        self.assertEqual(status, 200)
        self.assertEqual(body, {"teams": sample_teams})
        status, body2 = self._post(url, "/exhibition", {"action": "teams"})
        self.assertEqual(status, 200)
        self.assertEqual(body2, {"teams": sample_teams})
        self.assertEqual(len(calls), 1)

        ticket = session.ticket
        with patch.object(session.league_jobs, "practice", app.threejs_league.Live(None, "")):
            self.assertEqual(self._start(session)[0], 400)
            self.assertEqual(len(calls), 1)
        status, result = self._start(session)
        self.assertEqual(status, 200, result)
        self.assertEqual(result["game"]["id"], ticket)
        self.assertNotIn("recording", result)
        self.assertEqual(calls[1][-6:], ["--stdout", "777", "--teams", "0", "27", "--whole-game"])
        self.assertEqual(self._start(session, ticket=ticket)[0], 400)
        status, reply = self._post(url, "/exhibition", {"action": "cancel", "ticket": ticket})
        self.assertFalse(reply["canceled"])
        self.assertEqual(reply["game"]["id"], session.id)

        # Rejects bad origin / wrong content-type (403).
        status, _ = self._post(url, "/exhibition", {"action": "teams"}, origin="http://evil.example")
        self.assertEqual(status, 403)
        status, _ = self._post(url, "/exhibition", {"action": "teams"}, content_type="text/plain")
        self.assertEqual(status, 403)

        # Rejects invalid/same team IDs, non-string seeds, and unknown action (400).
        for payload in [
            {"action": "start", "away": 5, "home": 5},
            {"action": "start", "away": 30, "home": 1},
            {"action": "start", "away": "0", "home": 1},
            {"action": "start", "away": 0, "home": 27, "seed": False},
            {"action": "start", "away": 0, "home": 27, "seed": 7},
            {"action": "start", "away": 0, "home": 27, "seed": []},
            {"action": "commit", "id": "bad"},
            {"action": "bogus"},
        ]:
            status, _ = self._post(url, "/exhibition", dict(payload, ticket=session.ticket))
            self.assertEqual(status, 400, payload)

    def test_cancel_during_export_blocks_other_actions_and_prevents_late_publication(self):
        session = app.Session(open_browser=False)
        url, _ = self._serve(session)
        ticket, original = session.ticket, session.id
        entered, finish = Event(), Event()

        def export(*args):
            entered.set()
            finish.wait(5)
            return subprocess.CompletedProcess([], 0, json.dumps(self.recording).encode())

        session.league_jobs.run = export
        result = Queue()
        thread = Thread(target=lambda: result.put(self._start(session)))
        thread.start()
        self.addCleanup(finish.set)
        self.assertTrue(entered.wait(2))
        self.assertTrue(json.loads(self._get(url, "/flag")[1])["starting"])
        self.assertEqual(self._start(session)[0], 400)
        self.assertEqual(self._post(url, "/league", {"action": "practice"})[0], 409)
        with self.assertRaises(app.LaunchError):
            session.save("busy")
        self.assertEqual(self._post(url, "/flag", {"note": "late", "play": 0, "time": 0})[0], 500)
        self.assertTrue(self._post(url, "/exhibition", dict(action="cancel", ticket=ticket))[1]["canceled"])
        self.assertEqual(self._start(session, ticket=ticket)[0], 400)
        finish.set()
        thread.join(3)
        self.assertEqual(result.get_nowait()[1]["game"]["id"], original)
        self.assertEqual(session.id, original)
        self.assertEqual(list(session.work.glob("exhibition-*")), [])
        self.assertEqual(json.loads((session.save("after cancel") / "game.json").read_text())["seed"], "42")

    def test_exhibition_start_updates_replay_save_flag_highlights_reload_and_preserves_prior_save(self):
        session = app.Session(open_browser=False)
        url, saves = self._serve(session, leagues_enabled=True, seed="42")

        # Save Game 1 and snapshot its archived files.
        saved_one = session.save("initial game")
        saved_one_files = {name: (saved_one / name).read_bytes()
                           for name in ("game.json", "replay.json", "viewer/replay.json")}
        original_id = session.id

        play_two = self.pitch
        park_den = dict(self.park, name="Platte Terrace Field")
        recording_two = {"seed": "777", "away": 0, "home": 27, "codes": ["BOS", "DEN"],
                         "names": ["Lanterns", "Summit"], "park": park_den, "plays": [play_two]}
        park_bal = dict(self.park, name="Patapsco Yard")
        recording_three = {"seed": "888", "away": 1, "home": 3, "codes": ["NYS", "BAL"],
                           "names": ["Skyliners", "Stevedores"], "park": park_bal, "plays": [play_two]}

        def fake_run(command, _root, _env):
            rec = recording_two if "777" in command else recording_three
            return subprocess.CompletedProcess(command, 0, json.dumps(rec).encode())

        session.league_jobs.run = fake_run

        self.assertEqual(self._start(session)[0], 200)
        self.assertFalse((session.viewer / "replay.json").exists())
        with self.assertRaises(app.LaunchError):
            session.save("note from the old game", original_id)
        self.assertIsNone(session.saved_path)
        self.assertFalse(session.saved_by_flag)
        self.assertNotEqual(session.id, original_id)
        self.assertEqual(session.meta["codes"], ["BOS", "DEN"])
        self.assertEqual((session.meta["away"], session.meta["home"]), (0, 27))

        # Reloading /replay.json returns Game 2 with its session.
        status, raw_replay, replay_headers = self._get(url, "/replay.json")
        self.assertEqual(status, 200)
        self.assertEqual(json.loads(replay_headers["X-Baseball-Session"])["game"]["id"], session.id)
        self.assertEqual(json.loads(raw_replay)["seed"], "777")
        status, raw_flag, _ = self._get(url, "/flag")
        self.assertEqual(status, 200)
        flag_info = json.loads(raw_flag)
        self.assertEqual(flag_info["game"]["id"], session.id)
        self.assertEqual(flag_info["game"]["seed"], "777")
        self.assertEqual(flag_info["game"]["mode"], "whole")
        self.assertEqual((flag_info["game"]["away"], flag_info["game"]["home"]), (0, 27))
        self.assertEqual(flag_info["game"]["codes"], ["BOS", "DEN"])

        # Saving Game 2 creates a new save without modifying Game 1's archive.
        saved_two = session.save("custom matchup")
        self.assertNotEqual(saved_two, saved_one)
        for name, content in saved_one_files.items():
            self.assertEqual((saved_one / name).read_bytes(), content)
        saved_two_meta = json.loads((saved_two / "game.json").read_text())
        self.assertEqual(saved_two_meta["seed"], "777")
        self.assertEqual((saved_two_meta["away"], saved_two_meta["home"]), (0, 27))
        self.assertEqual(saved_two_meta["codes"], ["BOS", "DEN"])
        self.assertEqual(json.loads((saved_two / "replay.json").read_text())["seed"], "777")
        self.assertEqual(json.loads((saved_two / "viewer/replay.json").read_text())["seed"], "777")
        self.assertIn("BOS @ DEN", app.describe(saved_two_meta))

        # Reopening Game 2 serves it without rebuilding, and re-simulating passes --teams.
        listed = {g["path"]: g for g in app.list_saved(saves)}
        self.assertIn(saved_one, listed)
        self.assertIn(saved_two, listed)
        reopened = app.Session(open_browser=False)
        self.addCleanup(reopened.stop)
        with patch.object(reopened, "build", side_effect=AssertionError("unexpected rebuild")):
            reopened.open_saved(listed[saved_two])
        status, reopened_replay, headers = self._get(reopened.url, "/replay.json")
        identity = json.loads(headers["X-Baseball-Session"])
        self.assertEqual(identity["game"]["id"], reopened.id)
        self.assertIsNone(identity["ticket"])
        self.assertEqual(status, 200)
        self.assertEqual(json.loads(reopened_replay)["seed"], "777")
        reopened.stop()

        resim = app.Session(open_browser=False)
        self.addCleanup(resim.stop)
        with patch.object(resim, "prepare"), patch.object(resim, "export") as mock_export, \
                patch.object(resim, "build"), patch.object(resim, "serve"):
            resim.open_saved(listed[saved_two], resimulate=True)
        mock_export.assert_called_once_with("777", None, "both", whole=True, away=0, home=27)

        # Start Game 3, flag a play, and verify Game 3 (with team IDs) is saved and reproducible.
        self.assertEqual(self._start(session, 1, 3, "888")[0], 200)
        self.assertEqual(list(session.work.glob("exhibition-*")), [session.replay])
        _, raw_flag3, _ = self._get(url, "/flag")
        flag_info3 = json.loads(raw_flag3)
        report_payload = {
            "note": "Check custom game flag",
            "play": 0,
            "label": "Inning 1 · Pitch 1",
            "time": 1.25,
            "camera": "broadcast",
            "speed": "1",
            "game": flag_info3["game"],
            "playData": play_two,
            "park": park_bal,
            "seed": "888",
            "matchup": "NYS @ BAL",
        }
        with patch.object(app.threejs_flags, "send_record"):
            status, flagged = self._post(url, "/flag", report_payload)
        self.assertEqual(status, 200)
        self.assertIsNotNone(flagged["saved"])
        saved_three = saves / flagged["saved"]
        self.assertNotIn(saved_three, (saved_one, saved_two))
        record = json.loads(Path(flagged["record"]).read_text())
        self.assertEqual(record["seed"], "888")
        self.assertEqual(record["mode"], "whole")
        self.assertEqual(record["matchup"], "NYS @ BAL")
        self.assertEqual((record["away"], record["home"], record["codes"]), (1, 3, ["NYS", "BAL"]))
        self.assertIn("--teams 1 3", record["issue_body"])
        self.assertIn("NYS @ BAL (away 1, home 3)", record["issue_body"])
        self.assertEqual(json.loads((saved_three / "replay.json").read_text())["seed"], "888")
        self.assertEqual(json.loads((saved_three / "viewer/replay.json").read_text())["seed"], "888")
        for name, content in saved_one_files.items():
            self.assertEqual((saved_one / name).read_bytes(), content)
        self.assertEqual(json.loads((saved_two / "replay.json").read_text())["seed"], "777")

        # Re-simulating the flagged play preserves custom teams.
        resim_play = app.Session(open_browser=False)
        self.addCleanup(resim_play.stop)
        saved_play_entry = {"name": Path(flagged["record"]).name}
        with patch.object(resim_play, "new_game", return_value="http://127.0.0.1:9/") as mock_new:
            resim_play.open_saved_play(saved_play_entry, resimulate=True, folder=saves)
        mock_new.assert_called_once_with("888", app.WHOLE, 1, "both", away=1, home=3)

        # Saved highlights keep and return Game 3.
        highlight_rec = {
            "seed": "888",
            "park": park_bal,
            "codes": ["NYS", "BAL"],
            "names": ["Skyliners", "Stevedores"],
            "title": "Exhibition game",
            "plays": [play_two],
            "highlights": [{"at": 0, "score": [1, 0]}],
        }
        status, kept = self._post(url, "/highlights", {"action": "keep", "recording": highlight_rec})
        self.assertEqual(status, 200)
        status, hlist = self._post(url, "/highlights", {"action": "list"})
        self.assertEqual(status, 200)
        self.assertEqual([g["name"] for g in hlist["games"]], [kept["name"]])
        status, opened = self._post(url, "/highlights", {"action": "open", "name": kept["name"]})
        self.assertEqual(status, 200)
        self.assertEqual(opened["codes"], ["NYS", "BAL"])

        # Workspace manifest still matches every file on disk.
        session.workspace.verify()
        rows = app.read_file(session.workspace.root, files.MANIFEST).splitlines()
        recorded = {(d, n) for d, n, _stamp in map(json.loads, rows[1:])}
        on_disk = {
            (".", name) for name in os.listdir(session.work) if name not in (files.MANIFEST, "public")
        } | {("public", name) for name in os.listdir(session.viewer)}
        self.assertEqual(on_disk, recorded)
        session.stop()
        with patch.object(files, "_start_time", return_value=None):
            files.cleanup_sessions(session.work.parent)
        self.assertFalse(session.work.exists())

    def test_flagging_a_reopened_clip_keeps_the_original_game_and_position(self):
        session = app.Session(open_browser=False)
        _, saves = self._serve(session)
        plays = [dict(self.pitch, index=i) for i in range(4)]
        game = dict(self.recording, plays=plays)
        session.league_jobs.run = lambda *_: subprocess.CompletedProcess([], 0, json.dumps(game).encode())
        self.assertEqual(self._start(session)[0], 200)
        report = dict(note="first", label="Pitch in the original game", time=1, play=len(plays) - 2, playData=plays[-2], nextPlay=plays[-1],
                      park=self.park, matchup="BOS @ DEN")
        self.enterContext(patch.object(app.threejs_flags, "send_record"))
        first = session.flag(report)
        clip = app.Session(open_browser=False)
        self.addCleanup(clip.stop)
        clip.open_saved_play({"name": Path(first["record"]).name}, folder=saves)
        for local, pitch in enumerate(json.loads(clip.replay.read_bytes())["plays"]):
            again = clip.flag(dict(report, game=clip.status()["game"], label="Saved play", note="again", play=local,
                                   playData=pitch, nextPlay=None))
            record = json.loads(Path(again["record"]).read_text())
            self.assertEqual(record["play"], report["play"] + local)
            self.assertEqual(record["saved_game"], first["saved"])
            self.assertIn(f'--open-saved "{first["saved"]}"', record["issue_body"])
            self.assertIn("--teams 0 27 --whole-game", record["issue_body"])
            resim = app.Session(open_browser=False)
            with patch.object(resim, "new_game") as new:
                resim.open_saved_play({"name": Path(again["record"]).name}, resimulate=True, folder=saves)
            new.assert_called_once_with("777", app.WHOLE, 1, "both", away=0, home=27)
            self.assertEqual(resim.fragment, f'#play={record["play"] + 1}&t=1.000')
            # A different launcher can also deliver a queued flag from this clip.
            late = session.flag(dict(report, game=clip.status()["game"], label="Saved play", play=local, playData=pitch, nextPlay=None))
            queued = json.loads(Path(late["record"]).read_text())
            if not local:
                for sent in (record, queued):
                    self.assertEqual(sent["play_label"], report["label"])
                    self.assertIn(report["label"], sent["issue_body"])
            self.assertEqual(queued["viewer_link"], record["viewer_link"])
            self.assertEqual(queued["mode"], record["mode"])
            self.assertIsNone(queued["saved_game"])

    def test_replay_carries_its_own_game_and_offline_flags_keep_their_play(self):
        session = app.Session(open_browser=False)
        url, _ = self._serve(session)
        _, raw, headers = self._get(url, "/replay.json")
        game = json.loads(headers["X-Baseball-Session"])["game"]
        self.assertEqual(game["seed"], json.loads(raw)["seed"])
        self.assertEqual(game["id"], session.id)
        session.league_jobs.run = lambda *_: subprocess.CompletedProcess([], 0, json.dumps(self.recording).encode())
        session.on_game_change = MagicMock(side_effect=RuntimeError("ui callback failed"))
        with patch("sys.stderr", io.StringIO()):
            self.assertEqual(self._start(session)[1]["game"]["id"], session.id)
        self.assertNotEqual(json.loads(self._get(url, "/flag")[1])["game"]["id"], game["id"])
        with patch.object(app.threejs_flags, "send_record"):
            legacy = session.flag(dict(note="older viewer", game=game, play=0, time=1))
            self.assertIn("Only re-simulation", json.loads(Path(legacy["record"]).read_text())["issue_body"])
            result = session.flag(dict(note="offline", game=game, play=0, time=1,
                                       fallback=dict(playData=self.pitch, park=self.park)))
        self.assertIsNotNone(result["play_archive"])
        self.assertEqual(json.loads(Path(result["record"]).read_text())["seed"], "42")
        self.assertIsNone(session.saved_path)
        saved = session.save("after callback failure")
        self.assertEqual(json.loads((saved / "game.json").read_text())["seed"], "777")

    def test_discard_rejects_replaced_recording_or_journal(self):
        for change in ("symlink", "file", "journal"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as folder:
                workspace = files.Workspace(Path(folder))
                with workspace.output("replay.json") as file:
                    file.write(b"mine")
                path = workspace.path / "public/replay.json"
                other = workspace.path / "unrelated"
                other.write_bytes(b"other")
                if change == "journal":
                    (workspace.path / files.MANIFEST).write_bytes(b"[]")
                elif change == "file":
                    path.write_bytes(b"changed")
                else:
                    path.unlink()
                    path.symlink_to(other)
                with self.assertRaises((OSError, ValueError)):
                    workspace.discard(path)
                self.assertTrue(path.exists())
                self.assertEqual(other.read_bytes(), b"other")
                workspace.close()

    def test_clean_play_archive_allows_unnumbered_pickoff_as_play_or_next_play(self):
        throw = {"index": None, "duration": 2.0, "pitch": {"call": "Pickoff"},
                 "actors": [{"id": 1, "track": [[0, [0, 0, 0]]]}], "ball": [[0, [0, 0, 1]]]}
        throw_no_index = {k: v for k, v in throw.items() if k != "index"}
        pitch = {"index": 212, "duration": 2.0, "pitch": {"call": "Ball"},
                 "actors": [{"id": 1, "track": [[0, [0, 0, 0]]]}], "ball": [[0, [0, 0, 1]]]}
        report = app.threejs_flags.clean({"note": "Pickoff check", "play": 213, "time": 0.5})
        meta = {"seed": "777", "mode": "whole", "away": 0, "home": 27, "codes": ["BOS", "DEN"]}
        park = {"base": 27.432}

        for play_data, next_play in ((throw, pitch), (throw_no_index, pitch), (pitch, throw), (pitch, throw_no_index)):
            with self.subTest(play_data=play_data, next_play=next_play):
                archive = app.threejs_flags.clean_play_archive(
                    {"playData": play_data, "nextPlay": next_play, "park": park, "seed": "777"},
                    report, meta, commit="deadbeef00",
                )
                self.assertEqual(archive["meta"]["away"], 0)
                self.assertEqual(archive["meta"]["home"], 27)
                self.assertEqual(len(archive["replay"]["plays"]), 2)

        # Non-pickoff without index and pickoff without ball are still rejected.
        bad_pitch = dict(pitch, index=None)
        bad_throw = dict(throw, ball=[])
        for bad in (bad_pitch, bad_throw):
            with self.subTest(bad=bad), self.assertRaises(app.threejs_flags.FlagError):
                app.threejs_flags.clean_play_archive({"playData": bad, "park": park, "seed": "777"}, report, meta)

    def test_cli_teams_option_forwards_custom_teams_and_requires_serve(self):
        with patch.object(app.signal, "signal"), patch.object(app.sys, "stdin", io.StringIO("")), \
                patch.object(app.Session, "new_game", autospec=True,
                             side_effect=lambda s, *a, **kw: setattr(s, "url", "http://127.0.0.1:9/")) as mock_new, \
                patch("sys.stdout", io.StringIO()):
            self.assertEqual(app.main_cli(["--serve", "777", "--teams", "0", "27", "--whole-game", "--no-update"]), 0)
        self.assertEqual(mock_new.call_args.args[1:], ("777", app.WHOLE, 1, "both"))
        self.assertEqual(mock_new.call_args.kwargs, {"away": 0, "home": 27})

        with patch("sys.stderr", io.StringIO()), self.assertRaises(SystemExit) as ctx:
            app.main_cli(["--list-saved", "--teams", "0", "27"])
        self.assertEqual(ctx.exception.code, 2)

    def test_exhibition_start_failure_preserves_old_game_and_save_state(self):
        session = app.Session(open_browser=False)
        url, _saves = self._serve(session, leagues_enabled=True, seed="42")

        saved_one = session.save("keep me")
        saved_one_files = {name: (saved_one / name).read_bytes()
                           for name in ("game.json", "replay.json", "viewer/replay.json")}
        before = (session.replay, dict(session.meta), session.saved_path, session.saved_by_flag, session.id)
        _, initial_replay, _ = self._get(url, "/replay.json")

        failures = [
            subprocess.CompletedProcess(["cargo"], 1, b""),
            subprocess.CompletedProcess(["cargo"], 0, b"{not json"),
            subprocess.CompletedProcess(["cargo"], 0, json.dumps({"seed": "777", "plays": []}).encode()),
            subprocess.CompletedProcess([], 0, json.dumps(dict(self.recording, seed="999")).encode()),
            subprocess.CompletedProcess([], 0, json.dumps(dict(self.recording, away=1)).encode()),
            subprocess.CompletedProcess([], 0, json.dumps(dict(self.recording, plays=[dict(self.pitch, ball=[])])).encode()),
        ]
        for result in failures:
            session.league_jobs.run = lambda _cmd, _root, _env, r=result: r
            status, _ = self._start(session)
            self.assertEqual(status, 500)
            self.assertEqual(
                (session.replay, session.meta, session.saved_path, session.saved_by_flag, session.id), before
            )
            self.assertFalse(session.starting)

        # Failure while persisting the replay also leaves the old game untouched.
        good = subprocess.CompletedProcess([], 0, json.dumps(self.recording).encode())
        session.league_jobs.run = lambda _cmd, _root, _env: good
        output = session.workspace.output

        @contextmanager
        def partial(*args, **kwargs):
            with output(*args, **kwargs) as file:
                yield file
                raise OSError("disk full")

        with patch.object(session.workspace, "output", partial):
            status, _ = self._start(session)
        self.assertEqual(status, 500)
        self.assertEqual(list(session.work.glob("exhibition-*")), [])
        self.assertEqual((session.replay, session.meta, session.saved_path, session.saved_by_flag, session.id), before)
        self.assertFalse(session.starting)
        _, after_replay, _ = self._get(url, "/replay.json")
        self.assertEqual(after_replay, initial_replay)
        _, after_flag, _ = self._get(url, "/flag")
        self.assertEqual(json.loads(after_flag)["game"]["id"], before[4])
        self.assertEqual(json.loads(after_flag)["game"]["seed"], "42")
        with self.assertRaisesRegex(app.LaunchError, "already saved"):
            session.save("again")
        for name, content in saved_one_files.items():
            self.assertEqual((saved_one / name).read_bytes(), content)

    def test_exhibition_endpoint_is_disabled_for_saved_replays(self):
        session = app.Session(open_browser=False)
        url, _saves = self._serve(session, leagues_enabled=False)
        self.assertTrue(session.status()["archived"])
        self.assertIsNone(session.status()["ticket"])
        session.require_control(None)  # Standalone saves have no controlling page.
        status, _ = self._post(url, "/exhibition", {"action": "teams"})
        self.assertEqual(status, 404)


if __name__ == "__main__":
    unittest.main()
