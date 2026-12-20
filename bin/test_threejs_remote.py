#!/usr/bin/python3
"""Checks bin/threejs_remote.sh with a stand-in for ssh and for the browser opener."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parent / "threejs_remote.sh"

# Stands in for ssh. The first call plays the game laptop: it prints what the launcher prints and
# then waits for its input to close. Later calls (-O forward, -O exit) are only written down.
FAKE_SSH = """#!/usr/bin/env bash
printf '%s\\n' "$*" >>"$BB_LOG/ssh"
case " $* " in
  *" -O "*) [[ " $* " != *" -O forward "* ]] || exit "${BB_FORWARD:-0}" ;;
  *"icon.svg"*) echo '<svg/>' ;;
  *) echo "Up to date."; echo "URL http://127.0.0.1:45678/"; cat >/dev/null; exit "${BB_GAME_EXIT:-0}" ;;
esac
"""
FAKE_OPEN = """#!/usr/bin/env bash
printf '%s\\n' "$*" >>"$BB_LOG/open"
"""


class Remote(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.home = Path(self.tmp.name)
        tools = self.home / "tools"
        tools.mkdir()
        for name, text in (("fake-ssh", FAKE_SSH), ("xdg-open", FAKE_OPEN)):
            (tools / name).write_text(text)
            (tools / name).chmod(0o755)
        self.env = dict(os.environ, HOME=str(self.home), BB_LOG=str(self.home), BB_SSH=str(tools / "fake-ssh"),
                        PATH=f"{tools}{os.pathsep}{os.environ['PATH']}", XDG_DATA_HOME=str(self.home / "data"))
        self.env.pop("BB_HOST", None)

    def tearDown(self):
        self.tmp.cleanup()

    def play(self, *args, **env):
        """Start a game, let it reach the browser, then close the input the way a closed window does."""
        run = subprocess.Popen(["bash", str(SCRIPT), *args], env=dict(self.env, **env), text=True,
                               stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        out, _ = run.communicate("", timeout=30)
        return run.returncode, out

    def log(self, name):
        path = self.home / name
        return path.read_text().splitlines() if path.exists() else []

    def test_plays_on_the_game_laptop_and_opens_the_page_here(self):
        code, out = self.play("gamebox", "--seed", "42", "--whole-game")
        self.assertEqual(code, 0, out)
        started, forwarded = self.log("ssh")[:2]
        self.assertIn("gamebox", started)
        self.assertIn('cd "$HOME/Projects/3D Baseball"', started)
        self.assertTrue(started.endswith("bin/threejs_launcher.py --serve 42 --whole-game"), started)
        self.assertIn("-O forward -L 127.0.0.1:45678:127.0.0.1:45678 gamebox", forwarded)
        self.assertEqual(self.log("open"), ["http://127.0.0.1:45678/"])
        self.assertIn("Up to date.", out)
        self.assertIn("Ready: http://127.0.0.1:45678/", out)

    def test_a_blank_seed_and_one_half_inning(self):
        code, out = self.play("--inning", "3", "--half", "top")
        self.assertEqual(code, 0, out)
        started = self.log("ssh")[0]
        self.assertIn(" fedora ", started)
        self.assertTrue(started.endswith("threejs_launcher.py --serve --inning 3 --half top"), started)

    def test_the_reel_adds_no_option(self):
        self.assertEqual(self.play("--reel", "--seed", "7")[0], 0)
        self.assertTrue(self.log("ssh")[0].endswith("threejs_launcher.py --serve 7"))

    def test_bad_input_never_reaches_the_game_laptop(self):
        for args in (["--seed", "4; rm -rf x"], ["--inning", "two"], ["--inning", "2", "--half", "left"],
                     ["bad host"], ["a", "b"], ["--speed"]):
            code, out = self.play(*args)
            self.assertEqual(code, 1, (args, out))
            self.assertEqual(self.log("ssh"), [], args)

    def test_a_busy_port_stops_the_game_and_says_so(self):
        code, out = self.play("--reel", BB_FORWARD="1")
        self.assertEqual(code, 1, out)
        self.assertIn("already using port 45678", out)
        self.assertEqual(self.log("open"), [])
        self.assertTrue(any("-O exit" in line for line in self.log("ssh")))

    def test_a_lost_connection_and_a_failed_game_are_reported(self):
        code, out = self.play("--reel", BB_GAME_EXIT="255")
        self.assertEqual(code, 1, out)
        self.assertIn("could not sign in", out)
        code, out = self.play("--reel", BB_GAME_EXIT="1")
        self.assertEqual(code, 1, out)
        self.assertIn("stopped with a problem", out)

    def test_install_adds_a_shortcut_that_runs_its_own_copy(self):
        code, out = self.play("--install", "gamebox")
        self.assertEqual(code, 0, out)
        program = self.home / ".local/bin/3d-baseball-remote"
        self.assertEqual(program.read_bytes(), SCRIPT.read_bytes())
        self.assertTrue(os.access(program, os.X_OK))
        shortcut = (self.home / "data/applications/3d-baseball-remote.desktop").read_text()
        self.assertIn("Name=3D Baseball (on gamebox)\n", shortcut)
        self.assertIn(f'Exec="{program}" gamebox\n', shortcut)
        self.assertIn("Terminal=true\n", shortcut)
        self.assertIn(f"Icon={self.home}/data/icons/3d-baseball.svg\n", shortcut)
        self.assertEqual((self.home / "data/icons/3d-baseball.svg").read_text(), "<svg/>\n")


if __name__ == "__main__":
    unittest.main()
