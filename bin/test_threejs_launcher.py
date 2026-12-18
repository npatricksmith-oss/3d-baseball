"""Run with python3 bin/test_threejs_launcher.py. No desktop or network needed.

The determinism check also needs Rust: it is skipped without cargo, and set BB_SKIP_SLOW=1 to skip it."""
import json
import os
import shutil
import subprocess
import tempfile
import time
import unittest
import urllib.error
import urllib.request
from pathlib import Path
from unittest.mock import patch

import launcher as unreal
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

    def test_other_branch_and_other_folder_do_not_update(self):
        git(self.root, "switch", "-qc", "feature")
        self.assertIn("not on main", app.update())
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


def make_replay(folder, text='{"seed":"42","park":{},"plays":[{"index":1,"summary":"Single"}]}'):
    folder.mkdir(parents=True, exist_ok=True)
    replay = folder / "replay.json"
    replay.write_text(text)
    return replay


def make_viewer(folder, replay):
    viewer = folder / "viewer"
    (viewer / "assets").mkdir(parents=True)
    (viewer / "index.html").write_text("<!doctype html><title>old viewer</title>")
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
        def replace_folder(source, destination):
            destination.parent.rename(self.tmp / "moved")
            destination.parent.mkdir()
            destination.write_text("mine")
            raise OSError("interrupted")

        with patch.object(shutil, "copy2", side_effect=replace_folder), self.assertRaises(OSError):
            self.save()
        self.assertEqual(next(self.saves.glob("*/replay.json")).read_text(), "mine")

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

    def test_bad_metadata_does_not_hide_good_saves(self):
        good = self.save()
        record = json.loads((good / "game.json").read_text())
        for index, bad in enumerate([dict(saved_at=None), dict(saved_at=[]), dict(seed=42),
                                     dict(note={}), dict(mode=[]), dict(inning=True), dict(half=[]), dict(whole_game="false")]):
            path = self.saves / str(index)
            path.mkdir()
            (path / "game.json").write_text(json.dumps(record | bad))
        self.assertEqual([g["path"] for g in app.list_saved(self.saves)], [good])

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
        with patch.object(app, "THREE", self.tmp / "today"):
            url = self.serve_saved(session, game)
        self.assertEqual(urllib.request.urlopen(url + "replay.json").read(), self.replay.read_bytes())
        self.assertIn(b"old viewer", urllib.request.urlopen(url).read())
        self.assertEqual(urllib.request.urlopen(url + "assets/app.js").read(), b"// old code")
        self.assertNotEqual(today.read_bytes(), self.replay.read_bytes())
        self.assertEqual(session.saved_path, game["path"])
        with self.assertRaisesRegex(app.LaunchError, "already saved"):
            session.save("again")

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


def fake_build(args, *, cwd, **kwargs):
    (cwd / "viewer/index.html").write_text("viewer")
    shutil.copy2(cwd / "public/replay.json", cwd / "viewer/replay.json")


class Running(unittest.TestCase):
    def test_overlapping_launches_serve_and_save_their_own_exports(self):
        with tempfile.TemporaryDirectory() as folder, patch.multiple(
                app, STATE=Path(folder), THREE=Path(folder), SAVED=Path(folder) / "saves"):
            preserved = make_replay(app.THREE / "public", "my own replay")
            first, second = app.Session(open_browser=False), app.Session(open_browser=False)
            self.addCleanup(first.stop)
            self.addCleanup(second.stop)

            def run(args, *, cwd, **kw):
                if args[0] == "cargo":
                    seed = args[args.index("--") + 1]
                    make_replay(cwd / "public", json.dumps({"seed": seed, "plays": [1]}))
                else:
                    if cwd == first.work:
                        # Export the other game before the first build reads its input.
                        second.new_game("43", app.INNING, 3, "top")
                    fake_build(args, cwd=cwd)

            with patch.object(app.Session, "prepare"), patch.object(app.Session, "run", side_effect=run):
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

    def test_only_the_current_session_is_cleaned_up_even_after_a_day(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "STATE", Path(folder)):
            active = app.Session()
            active.start_work()
            replay = make_replay(active.work)
            active.serve(active.work)
            self.addCleanup(active.stop)
            unrelated = active.work.parent / "threejs-unrelated"
            unrelated.mkdir()
            for path in (unrelated, active.work):
                os.utime(path, (1, 1))
            other = app.Session()
            other.start_work()
            owned = other.work
            other.stop()
            self.assertFalse(owned.exists())
            self.assertTrue(unrelated.exists())
            self.assertEqual(urllib.request.urlopen(active.url + "replay.json").read(), replay.read_bytes())
            active.stop()

    def test_stop_leaves_a_replacement_directory_alone(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "STATE", Path(folder)):
            session = app.Session()
            session.start_work()
            path = session.work
            path.rename(path.with_name("moved"))
            replay = make_replay(path)
            session.stop()
            self.assertTrue(replay.exists())

    def test_failed_tool_gives_plain_words_and_the_log_path(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "LOG", Path(folder) / "log"):
            session = app.Session()
            with self.assertRaises(app.LaunchError) as caught:
                session.run(["sh", "-c", "echo 'Error: that inning or half was not played'; exit 1"],
                            cwd=folder, failure_hint="The game couldn't be played.")
            self.assertIn("The game couldn't be played. Error: that inning or half was not played", str(caught.exception))
            self.assertIn(str(app.LOG), str(caught.exception))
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
                        patch.object(app.subprocess, "run") as run, patch.object(session, "run") as npm:
                    session.start_work()
                    run.return_value.returncode = result
                    session.prepare()
                    if result == 0:
                        npm.assert_not_called()
                    else:
                        self.assertEqual(npm.call_args.args[0][:2], ["npm", "ci"])
                        self.assertEqual(npm.call_args.kwargs["cwd"], session.work)
                    session.stop()
                    self.assertEqual(stamp.read_text(), "mine")

    def test_cancel_stops_a_running_tool(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "LOG", Path(folder) / "log"):
            session = app.Session()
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
                        patch.object(session, "run", side_effect=lambda args, cwd, **kw: make_replay(cwd / "public")) as run:
                    session.new_game("42", mode, 31, "bottom")
                    args = run.call_args.args[0]
                    self.assertEqual(args[args.index("--") + 1:], expected)
                    self.assertEqual(run.call_args.kwargs["cwd"], session.work)
                session.stop()


@unittest.skipIf(os.getenv("BB_SKIP_SLOW") or not shutil.which("cargo", path=app.tool_env()["PATH"]),
                 "needs Rust (cargo)")
class Determinism(unittest.TestCase):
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


if __name__ == "__main__":
    unittest.main()
