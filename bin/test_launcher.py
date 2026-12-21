"""Run with python3 bin/test_launcher.py. No desktop, network or engine required."""
from contextlib import closing
import sqlite3
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, call, patch

import launcher as app


def git(root, *args):
    return subprocess.check_output(
        ["git", "-C", root, "-c", "user.name=Launcher test", "-c", "user.email=test@example.org",
         "-c", "commit.gpgsign=false", *args], text=True,
    ).strip()


class Update(unittest.TestCase):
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
        self.enterContext(patch.multiple(app, ROOT=self.root, MAIN=self.root))
        self.blocker = self.enterContext(patch.object(app, "game_blocker", return_value=None))

    def test_running_game_prevents_fetch(self):
        before = git(self.root, "rev-parse", "HEAD")
        self.blocker.return_value = "A game is already open."
        self.assertIn("already open", app.update())
        self.assertEqual(git(self.root, "rev-parse", "refs/remotes/origin/main"), before)
        self.assertEqual(git(self.root, "rev-parse", "HEAD"), before)

    def test_game_started_during_fetch_prevents_merge(self):
        self.blocker.side_effect = [None, "A game is already open."]
        self.assertIn("already open", app.update())
        self.assertEqual(git(self.root, "rev-parse", "refs/remotes/origin/main"),
                         git(self.origin, "rev-parse", "HEAD"))
        self.assertEqual((self.root / "game").read_text(), "original")

    def test_fetch_has_timeout_but_merge_can_finish(self):
        with patch.object(subprocess, "run", wraps=subprocess.run) as run:
            self.assertIn("Updated", app.update())
        timeouts = {call.args[0][3]: call.kwargs.get("timeout") for call in run.call_args_list}
        self.assertEqual(timeouts["fetch"], 30)
        self.assertIsNone(timeouts["merge"])

    def test_local_tag_cannot_redirect_update(self):
        local = git(self.root, "commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "Local commit")
        git(self.root, "tag", "origin/main", local)
        self.assertIn("Updated", app.update())
        self.assertEqual(git(self.root, "rev-parse", "HEAD"), git(self.origin, "rev-parse", "HEAD"))
        self.assertEqual((self.root / "game").read_text(), "updated")

    def test_fast_forward_leaves_linked_checkout_alone(self):
        other = self.origin / "other"
        git(self.root, "worktree", "add", "-q", "-b", "other", other)
        before = git(other, "rev-parse", "HEAD")
        (other / "game").write_text("other job")
        with patch.object(app, "ROOT", other):
            self.assertIn("without updating", app.update())
        self.assertIn("Updated", app.update())
        self.assertEqual(git(self.root, "rev-parse", "HEAD"), git(self.origin, "rev-parse", "HEAD"))
        self.assertEqual((self.root / "game").read_text(), "updated")
        self.assertEqual(git(other, "rev-parse", "HEAD"), before)
        self.assertEqual((other / "game").read_text(), "other job")
        self.assertIn("up to date", app.update())

    def test_local_changes_and_divergence(self):
        local = self.root / "new file"
        local.write_text("keep")
        self.assertIn("local changes", app.update())
        git(self.root, "add", local)
        self.assertIn("local changes", app.update())
        git(self.root, "commit", "-qm", "Local work")
        before = git(self.root, "rev-parse", "HEAD")
        self.assertIn("fast-forward", app.update())
        self.assertEqual(git(self.root, "rev-parse", "HEAD"), before)
        self.assertEqual(local.read_text(), "keep")
        self.assertEqual((self.root / "game").read_text(), "original")

    def test_offline(self):
        git(self.root, "remote", "set-url", "origin", str(self.root / "offline"))
        self.assertIn("Couldn't update", app.update())
        self.assertEqual((self.root / "game").read_text(), "original")

    def leave_on_branch(self):
        """An agent's finished job: a branch with its own commit, nothing unsaved."""
        git(self.root, "switch", "-qc", "feature")
        (self.root / "game").write_text("agent's job")
        git(self.root, "commit", "-qam", "Agent's job")
        return git(self.root, "rev-parse", "HEAD")

    def test_clean_folder_on_a_branch_goes_back_to_main(self):
        job = self.leave_on_branch()
        self.assertIn("Updated", app.update())
        self.assertEqual(git(self.root, "branch", "--show-current"), "main")
        self.assertEqual(git(self.root, "rev-parse", "HEAD"), git(self.origin, "rev-parse", "HEAD"))
        self.assertEqual((self.root / "game").read_text(), "updated")
        self.assertEqual(git(self.root, "rev-parse", "feature"), job)
        self.assertIn("up to date", app.update())

    def test_branch_with_the_same_files_as_main_needs_no_restart(self):
        self.assertIn("Updated", app.update())
        git(self.root, "switch", "-qc", "feature")
        self.assertIn("up to date", app.update())
        self.assertEqual(git(self.root, "branch", "--show-current"), "main")

    def test_offline_still_goes_back_to_main(self):
        self.leave_on_branch()
        git(self.root, "remote", "set-url", "origin", str(self.root / "offline"))
        self.assertIn("Updated", app.update())
        self.assertEqual(git(self.root, "branch", "--show-current"), "main")
        self.assertEqual((self.root / "game").read_text(), "original")
        self.assertIn("Couldn't update", app.update())

    def test_unsaved_work_on_a_branch_is_left_alone(self):
        job = self.leave_on_branch()
        for name, staged in (("game", False), ("new file", False), ("new file", True)):
            (self.root / name).write_text("unsaved")
            if staged:
                git(self.root, "add", name)
            message = app.update()
            self.assertIn("not on main", message)
            self.assertIn("local changes", message)
            self.assertEqual(git(self.root, "branch", "--show-current"), "feature")
            self.assertEqual(git(self.root, "rev-parse", "HEAD"), job)
            self.assertEqual((self.root / name).read_text(), "unsaved")
            git(self.root, "reset", "-q", "--hard")
            git(self.root, "clean", "-qfd")

    def test_commits_on_no_branch_are_left_alone(self):
        git(self.root, "switch", "-q", "--detach")
        self.assertIn("Updated", app.update())  # Nothing here that main does not already have.
        self.assertEqual(git(self.root, "branch", "--show-current"), "main")
        git(self.root, "switch", "-q", "--detach")
        (self.root / "game").write_text("stray")
        git(self.root, "commit", "-qam", "Stray commit")
        stray = git(self.root, "rev-parse", "HEAD")
        (self.origin / "game").write_text("newer")
        git(self.origin, "commit", "-qam", "Newer version")
        self.assertIn("on no branch", app.update())
        self.assertEqual(git(self.root, "rev-parse", "HEAD"), stray)
        self.assertEqual(git(self.root, "branch", "--show-current"), "")

    def test_own_commits_on_main_keep_the_branch_in_place(self):
        (self.root / "mine").write_text("x")
        git(self.root, "add", "mine")
        git(self.root, "commit", "-qm", "Local commit on main")
        job = self.leave_on_branch()
        self.assertIn("fast-forward", app.update())
        self.assertEqual(git(self.root, "branch", "--show-current"), "feature")
        self.assertEqual(git(self.root, "rev-parse", "HEAD"), job)


class Launch(unittest.TestCase):
    def test_running_game_blocks_launch_before_build(self):
        finished = Mock()
        with patch.object(subprocess, "run") as run, patch.object(subprocess, "Popen") as build, \
                patch.object(app, "LOG"):
            run.return_value.returncode = 0
            app.launch(app.game_command(app.HUB, True, 0, "", None), Mock(), finished)
            run.assert_called_once_with(
                ["pgrep", "-f", r"UnrealEditor.*BaseballClient\.uproject"], stdout=subprocess.DEVNULL)
            build.assert_not_called()
            app.LOG.open.assert_not_called()
        self.assertIn("already open", finished.call_args.args[0])

    def test_only_no_match_allows_play(self):
        with patch.object(subprocess, "run") as run:
            run.return_value.returncode = 1
            self.assertIsNone(app.game_blocker())
            run.return_value.returncode = 2
            self.assertIn("Couldn't check", app.game_blocker())


class DesktopActions(unittest.TestCase):
    def setUp(self):
        self.launcher = Mock()
        self.create_window = Mock()

    def invoke(self, *args):
        command = Mock()
        command.get_arguments.return_value = ["launcher.py", *args]
        self.assertEqual(app.command_line(self.launcher, command, self.create_window), 0)

    def test_first_window_uses_desktop_choice(self):
        self.launcher.get_windows.return_value = []
        for args, expected in [((), app.HUB), (("--ask",), app.EXHIBITION), (("--rerun",), app.RERUN)]:
            self.invoke(*args)
            self.create_window.assert_called_once_with(self.launcher, expected)
            self.create_window.reset_mock()

    def test_desktop_actions_switch_modes_only_when_idle(self):
        window = Mock()
        self.launcher.get_windows.return_value = [window]
        window.mode.is_visible.return_value = True
        self.invoke("--ask")
        self.invoke("--rerun")
        self.invoke()
        window.mode.is_visible.return_value = False
        self.invoke("--ask")
        self.assertEqual(window.mode.set_selected.call_args_list, [call(app.EXHIBITION), call(app.RERUN)])
        self.assertEqual(window.present.call_count, 4)
        self.create_window.assert_not_called()


class Choices(unittest.TestCase):
    def test_club_ids_and_models(self):
        with tempfile.TemporaryDirectory() as folder:
            league = Path(folder) / "sample.bbl"
            with patch.object(app, "LEAGUE", league):
                self.assertEqual(app.clubs()[1], (1, "New York Skyliners"))
                with closing(sqlite3.connect(league)) as db, db:
                    db.execute("CREATE TABLE team (id INTEGER, city TEXT, nickname TEXT)")
                    db.execute("INSERT INTO team VALUES (7, 'Detroit', 'Foundry')")
                self.assertEqual(app.clubs(), [(7, "Detroit Foundry")])
        self.assertEqual(app.game_command(app.HUB, False, 7, "", None),
                         [app.ROOT / "client/league.sh", "hub", "-BbClub=7"])
        self.assertEqual(app.game_command(app.HUB, True, None, "", None),
                         [app.ROOT / "client/league.sh", "hub", "-BbBaseLineup"])
        self.assertIn("-BbClub=0", app.game_command(app.HUB, True, 0, "", None))

    def test_seed_and_saved_play(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(app, "UE", Path(folder)):
            editor = app.UE / "Engine/Binaries/Linux/UnrealEditor"
            editor.parent.mkdir(parents=True)
            editor.touch()
            self.assertEqual(app.game_command(app.EXHIBITION, True, 0, "42", None),
                             [app.ROOT / "client/run.sh", "42", "-BbBaseLineup"])
            for seed in ["-1", "-ExecCmds", "4.2", str(2**64)]:
                with self.assertRaises(ValueError):
                    app.game_command(app.EXHIBITION, False, 0, seed, None)
            play = Path(folder) / "a play.toml"
            with self.assertRaises(ValueError):
                app.game_command(app.REPLAY, False, 0, "", play)
            play.touch()
            self.assertEqual(app.game_command(app.REPLAY, False, 0, "", play),
                             [app.ROOT / "client/run.sh", f"-BbSavedPlay={play}"])


if __name__ == "__main__":
    unittest.main()
