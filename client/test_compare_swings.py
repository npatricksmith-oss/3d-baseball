"""Exercise capture rejection without requiring Unreal or ImageMagick."""
from pathlib import Path
from tempfile import TemporaryDirectory
import os
import shutil
import subprocess
import sys
import unittest


class CaptureChecks(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.script = root / "compare-swings.py"
        shutil.copyfile(Path(__file__).with_name(self.script.name), self.script)
        self.log = root / "Saved/Logs/BaseballClient.log"
        self.log.parent.mkdir(parents=True)
        shots = root / "Saved/Shots"
        shots.mkdir()
        lines = ["BB_LINEUP_START unix_ms=1700000000000", "BB_LINEUP batter=1 style=Tall left=0 play=9"]
        for frame in range(5):
            lift = 20 if frame == 1 else 0
            lines.append(f"BB_LINEUP_POSE batter=1 frame={frame} width=49 open=-2 lift={lift}")
            lines.append("BB_SWINGPOSE kind=1 leg_short=(0.0,0.0)")
            for angle in ("side", "pitcher", "catcher", "top", "broadcast"):
                name = f"lineup_1_{angle}_{frame}"
                lines.append(f'Tracing Screenshot "{name}" taken with size: 640 x 360')
                (shots / f"{name}.png").touch()
        self.last = shots / "lineup_1_broadcast_4.png"
        self.log.write_text("\n".join(lines + ["BB_SWINGSTRIP done", "BB_RESULT"]))

    def rejected(self, message, *args):
        result = subprocess.run([sys.executable, str(self.script), *args], capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(message, result.stderr)

    def test_old_image_despite_current_trace(self):
        os.utime(self.last, (1000000000, 1000000000))
        self.rejected("Stale capture")

    def test_partial_name_is_not_a_capture(self):
        self.log.write_text(self.log.read_text().replace(self.last.stem, self.last.stem + "0"))
        self.rejected("Missing capture")

    def test_old_log_after_failed_launch(self):
        self.rejected("stale lineup run", "--since-ms", "1700000000001")
