"""Run with python3 bin/test_project_folder_guard.py. Needs only git and bash."""
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

BIN = Path(__file__).resolve().parent
ADVICE = "git worktree add ../bb-<short-topic>"


def git(folder, *args, check=True):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    return subprocess.run(
        ["git", "-C", folder, "-c", "user.name=Guard test", "-c", "user.email=test@example.org",
         "-c", "commit.gpgsign=false", *args], env=env, capture_output=True, text=True, check=check)


class Guard(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name).resolve()
        self.project = self.home / "Projects/3D Baseball"  # The space is part of the real path.
        (self.project / "bin").mkdir(parents=True)
        for name in ("project_folder_guard.sh", "install_launcher.sh", "threejs_files.py"):
            shutil.copy(BIN / name, self.project / "bin")
        git(self.project, "init", "-q", "-b", "main")
        git(self.project, "add", ".")
        git(self.project, "commit", "-qm", "The game")
        self.hooks = self.project / ".git/hooks"

    def guard(self, *args, folder=None):
        return subprocess.run([(folder or self.project) / "bin/project_folder_guard.sh", *args],
                              capture_output=True, text=True)

    def edit_and_commit(self, folder):
        (folder / "work").write_text("a change")
        git(folder, "add", "work")
        return git(folder, "commit", "-qm", "A change", check=False)

    def head(self, folder):
        return git(folder, "rev-parse", "HEAD").stdout.strip()

    def test_project_folder_refuses_commits_and_work_folders_take_them(self):
        self.assertEqual(self.guard("--install").returncode, 0)
        before = self.head(self.project)
        result = self.edit_and_commit(self.project)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("project folder", result.stderr)
        self.assertIn(ADVICE, result.stderr)
        self.assertEqual(self.head(self.project), before)
        git(self.project, "reset", "-q", "--hard")

        work = self.home / "Projects/bb-topic"
        made = git(self.project, "worktree", "add", work, "-b", "agent/topic")
        self.assertNotIn("Warning", made.stderr)
        result = self.edit_and_commit(work)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stderr, "")
        # The launcher's own update is a fast-forward with no commit, so it still goes through.
        merged = git(self.project, "merge", "-q", "--ff-only", "agent/topic")
        self.assertEqual(merged.stderr, "")
        self.assertEqual(self.head(self.project), self.head(work))

    def test_switching_the_project_folder_off_main_warns(self):
        self.guard("--install")
        for args, name in ((("switch", "-c", "agent/topic"), "agent/topic"), (("switch", "--detach"), "no branch")):
            result = git(self.project, *args)
            self.assertIn(f"Warning: this is the project folder and it stays on main (AGENTS.md rule 2). "
                          f"It is now on {name}.", result.stderr)
            self.assertIn("git switch main", result.stderr)
            self.assertIn(ADVICE, result.stderr)
            self.assertNotIn("Warning", git(self.project, "switch", "main").stderr)

    def test_check_survives_a_branch_that_predates_it(self):
        self.guard("--install")
        work = self.home / "Projects/bb-old"
        git(self.project, "worktree", "add", work, "-b", "agent/old")
        git(work, "rm", "-q", "bin/project_folder_guard.sh")
        git(work, "commit", "-qm", "As the game was before the check")
        git(self.project, "worktree", "remove", work)
        result = git(self.project, "switch", "agent/old")
        self.assertFalse((self.project / "bin/project_folder_guard.sh").exists())
        self.assertIn("It is now on agent/old.", result.stderr)
        before = self.head(self.project)
        self.assertNotEqual(self.edit_and_commit(self.project).returncode, 0)
        self.assertEqual(self.head(self.project), before)

    def test_install_replaces_its_own_older_hook(self):
        self.hooks.mkdir(exist_ok=True)
        older = self.hooks / "pre-commit"
        older.write_text("#!/bin/sh\n# 3D Baseball project folder guard\nexit 0\n")
        self.assertEqual(self.guard("--install").returncode, 0)
        self.assertEqual(older.read_bytes(), (self.project / "bin/project_folder_guard.sh").read_bytes())
        self.assertNotEqual(self.edit_and_commit(self.project).returncode, 0)

    def test_install_twice_then_uninstall(self):
        self.assertEqual(self.guard("--install").returncode, 0)
        first = {name: (self.hooks / name).stat() for name in ("pre-commit", "post-checkout")}
        self.assertEqual(self.guard("--install").returncode, 0)
        for name, stat in first.items():
            self.assertTrue(os.path.samestat(stat, (self.hooks / name).stat()))
        self.assertEqual(self.guard("--uninstall").returncode, 0)
        for name in first:
            self.assertFalse((self.hooks / name).exists())
        self.assertEqual(self.edit_and_commit(self.project).returncode, 0)

    def test_someone_elses_hook_is_left_alone(self):
        self.hooks.mkdir(exist_ok=True)
        target = self.home / "other"
        target.write_text("unrelated")
        for symlink in (False, True):
            mine = self.hooks / "post-checkout"
            if symlink:
                mine.symlink_to(target)
            else:
                mine.write_text("#!/bin/sh\necho mine\n")
            before = mine.read_text()
            for action in ("--install", "--uninstall"):
                result = self.guard(action)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("Leaving .git/hooks/post-checkout alone", result.stderr)
                self.assertEqual(mine.is_symlink(), symlink)
                self.assertEqual(mine.read_text(), before)
                self.assertFalse((self.hooks / "pre-commit").exists())
            mine.unlink()
        self.assertEqual(target.read_text(), "unrelated")

    def test_work_folder_cannot_turn_it_on(self):
        work = self.home / "Projects/bb-topic"
        git(self.project, "worktree", "add", work, "-b", "agent/topic")
        result = self.guard("--install", folder=work)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("project folder", result.stderr)
        self.assertFalse((self.hooks / "pre-commit").exists())
        self.assertEqual(self.guard().returncode, 2)

    def test_launcher_installer_turns_it_on_only_for_a_real_install(self):
        # A stand-in desktop library is enough for the installer's own check.
        (self.home / "gi").mkdir()
        (self.home / "gi/__init__.py").write_text("def require_version(*args): pass")
        (self.home / "gi/repository.py").write_text("class Adw: SwitchRow = True")
        env = {k: v for k, v in os.environ.items() if k != "XDG_DATA_HOME" and not k.startswith("GIT_")}
        env.update(HOME=str(self.home), PYTHONPATH=str(self.home))

        def install(*args, **extra):
            return subprocess.run([self.project / "bin/install_launcher.sh", *args],
                                  env={**env, **extra}, capture_output=True, text=True)

        trial = install(XDG_DATA_HOME=str(self.home / "trial"))
        self.assertEqual(trial.returncode, 0, trial.stderr)
        self.assertFalse((self.hooks / "pre-commit").exists())
        real = install()
        self.assertEqual(real.returncode, 0, real.stderr)
        self.assertTrue((self.home / ".local/share/applications/3d-baseball-threejs.desktop").is_file())
        self.assertNotEqual(self.edit_and_commit(self.project).returncode, 0)
        self.assertEqual(install("--uninstall").returncode, 0)
        self.assertEqual(self.edit_and_commit(self.project).returncode, 0)


if __name__ == "__main__":
    unittest.main()
