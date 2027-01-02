"""Run with python3 bin/test_play_inspector.py. No Cargo or browser required."""

import io
import json
import subprocess
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest.mock import patch

import play_inspector as app

OPEN = '<script id="recording" type="application/json">'
PAGE = "<main>Inspector</main>" + OPEN + "</script><footer>End</footer>"


class InspectorTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.template = self.root / "analysis/play-inspector/index.html"
        self.template.parent.mkdir(parents=True)
        self.template.write_text(PAGE, encoding="utf-8")
        self.source = self.root / "recording.json"
        self.output = self.root / "export/plays.html"
        self.args = ["--input", str(self.source), "--output", str(self.output)]
        self.recording = {"format": "3d-baseball/play-inspector", "version": 1,
                          "title": "Practice", "plays": [{"label": "One"}, {"label": "Two"}]}
        self.enterContext(patch.object(app, "ROOT", self.root))
        self.cargo = self.enterContext(patch.object(subprocess, "run"))
        self.enterContext(redirect_stdout(io.StringIO()))

    def assert_error(self, args, expected):
        with redirect_stderr(io.StringIO()) as errors, self.assertRaises(SystemExit) as exc:
            app.main(args)
        self.assertEqual(exc.exception.code, 2)
        self.assertIn(expected, errors.getvalue())

    def assert_recording(self, path, expected):
        page = path.read_text(encoding="utf-8")
        self.assertEqual(page.lower().count("</script>"), 1)
        payload = page.split(OPEN)[1].split("</script>")[0]
        self.assertEqual(json.loads(payload), expected)
        self.assertEqual(page.replace(payload, ""), PAGE)

    def test_default_runs_locked_rust_example(self):
        self.cargo.return_value.stdout = json.dumps(self.recording)
        app.main([])
        self.cargo.assert_called_once_with(
            ["cargo", "run", "--locked", "-p", "bb_game", "--example", "first_base",
             "--", "--recording"],
            cwd=self.root / "sim", stdout=subprocess.PIPE, encoding="utf-8", check=True,
        )
        self.assert_recording(self.root / "sim/target/play-inspector.html", self.recording)

    def test_saved_json_round_trips_both_formats_and_escapes_html(self):
        self.recording["plays"][0]["label"] = "Peña </ScRiPt><script>alert(1)</script><!--"
        for data in [self.recording, self.recording["plays"]]:
            self.source.write_text(json.dumps(data), encoding="utf-8")
            app.main(self.args)
            self.assert_recording(self.output, data)
        self.cargo.assert_not_called()

    def test_live_game_keeps_only_plays_with_recorded_evidence(self):
        play = {"pitch": {"before": {"inning": 3}}, "physicalFirst": {"version": 1}}
        data = {"seed": "19", "plays": [{"index": 2}, play]}
        self.source.write_text(json.dumps(data), encoding="utf-8")
        app.main(self.args)
        self.assert_recording(self.output, dict(data, plays=[play]))
        self.cargo.assert_not_called()

    def test_bad_input_leaves_previous_export_untouched(self):
        self.output.parent.mkdir()
        self.output.write_text("previous", encoding="utf-8")
        for raw, message in [
            ("{", "Invalid JSON"), ("[]", "nonempty list"), ("[null]", "nonempty list"),
            (json.dumps(dict(self.recording, version=2)), "version 1"),
            (json.dumps(dict(self.recording, plays={})), "nonempty list"),
        ]:
            self.source.write_text(raw, encoding="utf-8")
            self.assert_error(self.args, message)
        self.assertEqual(self.output.read_text(encoding="utf-8"), "previous")

    def test_source_and_template_are_protected(self):
        self.source.write_text(json.dumps(self.recording), encoding="utf-8")
        for path in (self.source, self.template):
            self.assert_error(self.args[:-1] + [str(path)], "separate")
        for page in ("<main></main>", PAGE * 2):
            self.template.write_text(page, encoding="utf-8")
            self.assert_error([], "one empty recording slot")
        self.cargo.assert_not_called()

    def test_exporter_failure_does_not_create_a_page(self):
        self.cargo.side_effect = subprocess.CalledProcessError(1, "cargo")
        self.assert_error(["--output", str(self.output)], "could not export")
        self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
