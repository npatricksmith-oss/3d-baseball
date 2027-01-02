"""Offline checks for the live first-base report."""
import contextlib
import io
import pathlib
import tempfile
import unittest
from unittest.mock import patch

from analysis.statcast import throws_to_first as first


class PhysicalComparison(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.directory = pathlib.Path(folder.name)
        self.report = self.directory / "throws.csv"
        self.report.write_text(
            "seed,play,pos,kind,control,out\n"
            "1,1,4,On Target,1,0\n"  # Catch too late
            "1,2,5,Low,0,1\n"  # Recovered
            "1,3,6,Wide,0,0\n"
            "1,4,6,Beyond,0,0\n"
            "1,5,1,Low,0,1\n"
        )

    def compare(self, *reports):
        plays = [
            ("test", dict(throw_location_code_full="A. On Target", runners_on_cd=runners,
                          throw_pos_id=pos, is_hit_into_play_field_out=out))
            for pos, runners, out in [(6, 0, 1), (4, 0, 1), (5, 0, 0), (6, 1, 0), (1, 0, 0)]
        ]
        output = io.StringIO()
        with patch.object(first, "throws", return_value=plays), contextlib.redirect_stdout(output):
            first.physical(2024, self.directory, reports)
        return [" ".join(line.split()) for line in output.getvalue().splitlines()]

    def test_eligible_plays_keep_misses_late_catches_and_recoveries(self):
        lines = self.compare(self.report)
        self.assertIn("All 2/3 (66.67%) 1/3 (33.33%) 1/3 (33.33%)", lines)
        self.assertIn("On Target 2/3 (66.67%) 0/1 (0.00%) 1/1 (100.00%)", lines)
        self.assertIn("Low — 1/1 (100.00%) 0/1 (0.00%)", lines)
        self.assertIn("Beyond — 0/1 (0.00%) 0/1 (0.00%)", lines)
        self.assertIn("unavailable: 1", lines)

    def test_first_touch_relative_to_the_catch_includes_ties(self):
        self.report.write_text(
            "seed,play,pos,kind,control,out,impact_s,control_s,runner_s\n"
            "1,0,4,On Target,1,0,4.1,4.125,4.1\n"
            "1,1,5,High,1,0,4.1,4.125,4.125\n"
            "1,2,6,Wide,1,0,4.1,4.125,4.126\n"
            "1,3,6,Wide,1,0,4.1,4.125,4.325\n"
            "1,4,6,Beyond,1,0,4.1,4.125,4.5\n"
            "1,5,4,On Target,1,1,4.1,4.125,\n"
            "1,6,4,Low,0,0,4.1,,4.5\n"
        )
        lines = self.compare(self.report)
        self.assertIn("by entry: 1", lines)
        self.assertIn("during closure: 1", lines)
        self.assertIn("under 0.2 s later: 1", lines)
        self.assertIn("at least 0.2 s later: 1", lines)
        self.assertFalse(any("unavailable" in line for line in lines))

    def test_overlapping_samples_fail(self):
        with self.assertRaisesRegex(ValueError, "duplicate"):
            self.compare(self.report, self.report)

    def test_empty_sample_fails(self):
        self.report.write_text("seed,play,pos,kind,control,out\n")
        with self.assertRaisesRegex(ValueError, "no comparable"):
            self.compare(self.report)


if __name__ == "__main__":
    unittest.main()
