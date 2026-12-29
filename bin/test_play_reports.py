"""Offline checks for the agents' play report command."""
import contextlib
import io
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import play_reports as app
import threejs_flags as flags

COMMIT = "abc1234567"


def issue(number=7, *, league=None, meta=None, commit=COMMIT, saved="2026 seed 42", **changes):
    report = flags.clean({"note": "Legs cross.", "play": 6, "label": "Inning 3 · Pitch 7/62 · Logan", "time": 0.78,
                          "camera": "action", "league": league, **changes})
    meta = meta or {"seed": "42", "mode": "whole"}
    return {"number": number, "title": "Play report", "html_url": f"https://github.com/o/r/issues/{number}",
            "state": "open", "created_at": "2026-12-20T00:00:00Z", "labels": [{"name": flags.LABEL}],
            "body": flags.body(report, meta, commit=commit, saved=saved, hash_link=flags.hash_link(report))}


class ReadTests(unittest.TestCase):
    def test_every_camera_and_moment_the_viewer_can_flag_has_a_link(self):
        for camera in flags.CAMERAS:
            for time in (-0.75, 0, 12.5):
                with self.subTest(camera=camera, time=time):
                    report = app._report(issue(camera=camera, time=time))
                    self.assertEqual(report["link"], f"#play=7&t={time:.3f}&view={camera}")

    def test_the_game_is_read_back_from_what_the_viewer_wrote(self):
        for meta, options in [({"mode": "whole"}, ("--whole-game",)), ({"mode": "reel"}, ()),
                              ({"mode": "inning", "inning": 3, "half": "top"}, ("--inning", "3", "--half", "top")),
                              ({"mode": "inning", "inning": 12}, ("--inning", "12", "--half", "both"))]:
            with self.subTest(meta=meta):
                report = app._report(issue(meta=dict(meta, seed="42")))
                self.assertEqual(app.game_of(report), ("42", options, COMMIT))
                self.assertEqual(app.play_label(report), "Inning 3 · Pitch 7/62 · Logan")

    def test_a_seed_or_commit_that_is_not_one_is_never_used(self):
        with self.assertRaisesRegex(app.ReplayError, "seed"):
            app.game_of(app._report(issue(meta={"seed": "--open", "mode": "whole"})))
        self.assertEqual(app.game_of(app._report(issue(commit="--upload-pack=x")))[2], "")

    def test_custom_exhibition_teams_round_trip_and_invalid_teams_are_refused(self):
        meta = {"seed": "777", "mode": "whole", "away": 0, "home": 27, "codes": ["BOS", "DEN"]}
        report = app._report(issue(meta=meta, saved=None))
        self.assertEqual((report["away"], report["home"]), (0, 27))
        self.assertEqual(app.game_of(report), ("777", ("--teams", "0", "27", "--whole-game"), COMMIT))
        self.assertEqual(app.with_todays_code(report), (None, ("--serve", "777", "--teams", "0", "27", "--whole-game", "--no-update")))
        self.assertEqual(app.as_seen(report), (COMMIT, ("--serve", "777", "--teams", "0", "27", "--whole-game", "--no-update")))
        self.assertIn("BOS @ DEN (away 0, home 27)", report["details"]["Teams"])
        for bad_teams in ("away 0, home 0", "away 0, home 30", "junk"):
            bad = dict(report, details=dict(report["details"], Teams=bad_teams))
            with self.subTest(bad_teams=bad_teams), self.assertRaisesRegex(app.ReplayError, "teams"):
                app.game_of(bad)

    def test_an_issue_without_the_label_is_refused(self):
        with patch.object(app, "api", return_value=dict(issue(), labels=[])), \
                self.assertRaisesRegex(app.ReplayError, "not a play report"):
            app.one_report(7)


class SourceTests(unittest.TestCase):
    def setUp(self):
        for name in ("list_saved", "list_saved_plays"):
            patcher = patch.object(app.launcher, name, return_value=[])
            setattr(self, name, patcher.start())
            self.addCleanup(patcher.stop)

    def test_the_saved_game_comes_before_the_old_code(self):
        report = app._report(issue())
        self.assertEqual(app.as_seen(report), (COMMIT, ("--serve", "42", "--whole-game", "--no-update")))
        self.list_saved.return_value = [{"path": Path("/saves/2026 seed 42")}]
        self.assertEqual(app.as_seen(report), (None, ("--open-saved", "2026 seed 42")))

    def test_a_league_or_practice_play_needs_its_own_recording(self):
        for league in ({"day": 3, "teams": "BOS @ NYE"}, {"teams": "BOS @ NYE", "practice": True}):
            with self.subTest(league=league):
                self.list_saved_plays.return_value = []
                report = app._report(issue(league=league, saved=None))
                self.assertTrue(report["link"])
                with self.assertRaisesRegex(app.ReplayError, "league or practice"):
                    app.as_seen(report)
                self.list_saved_plays.return_value = [
                    {"issue": report["url"], "has_play_archive": True, "name": "a.json"}]
                self.assertEqual(app.as_seen(report), (None, ("--open-saved-play", "a.json")))

    def test_code_that_is_not_on_main_is_not_run(self):
        with patch.object(app, "git", return_value=None), \
                patch.object(app, "api", return_value={"status": "diverged"}), \
                self.assertRaisesRegex(app.ReplayError, "not on main"):
            app.full_commit(COMMIT)


class ReplayTests(unittest.TestCase):
    def replay(self, labels, name="as-seen", end=99):
        """Replay one report per label, with a stand-in launcher and browser."""
        opened = []

        class Stand:
            url = "http://127.0.0.1:1/"

            def __init__(self, root, args):
                opened.append(args)

            def __enter__(self):
                return self

            def __exit__(self, *_):
                pass

        def photograph(url, shots):
            return [{"label": label, "moments": [{"file": time["file"], "t": min(end, 0.78 + time["offset"])}
                                                 for time in shot["times"]]} for label, shot in zip(labels, shots)]

        items = [(app._report(issue(number)), Path("/pictures"), None) for number, _ in enumerate(labels, 1)]
        out = io.StringIO()
        with patch.object(app, "Viewer", Stand), patch.object(app, "photograph", photograph), \
                patch.object(app, "say"), contextlib.redirect_stdout(out):
            problems = app.replay(items, name, app.with_todays_code, 0.5)
        return problems, out.getvalue(), opened

    def test_reports_from_one_game_open_it_once(self):
        same = "Inning 3 · Pitch 7/62 · Logan"
        problems, out, opened = self.replay([same, same])
        self.assertEqual((problems, len(opened)), (0, 1))
        for text in ("#1 as-seen: 0.280 s", "#1 as-seen: 0.780 s", "#2 as-seen: 1.280 s"):
            self.assertIn(text, out)

    def test_another_play_at_that_place_is_said_and_fails_only_the_first_replay(self):
        for name, expected in (("as-seen", 1), ("today", 0)):
            problems, out, _ = self.replay(["Inning 3 · Pitch 7/62 · Smith"], name)
            self.assertEqual(problems, expected)
            self.assertIn("A DIFFERENT PLAY", out)
        self.assertIn("different number of pitches", self.replay(["Inning 3 · Pitch 7/80 · Logan"], "today")[1])


    def test_a_replay_that_ends_too_soon_is_said(self):
        problems, out, _ = self.replay(["Inning 3 · Pitch 7/62 · Logan"], end=0.5)
        self.assertEqual(problems, 1)
        self.assertIn("NOT HIS MOMENT", out)


class OldCodeTests(unittest.TestCase):
    def test_each_version_has_its_own_code_and_build_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo, cache = Path(tmp) / "repo", Path(tmp) / "cache"
            repo.mkdir()

            def git(*args):
                return subprocess.run(["git", "-C", repo, "-c", "user.name=t", "-c", "user.email=t@t", *args],
                                      check=True, capture_output=True, text=True).stdout.strip()

            git("init", "-q", "-b", "main")
            commits = []
            for version in ("one", "two"):
                for folder in app.CODE_FOLDERS:
                    (repo / folder).mkdir(exist_ok=True)
                    (repo / folder / "file").write_text(version)
                git("add", ".")
                git("commit", "-q", "-m", version)
                commits.append(git("rev-parse", "HEAD"))
            git("update-ref", "refs/remotes/origin/main", "HEAD")
            with patch.object(app, "ROOT", repo), patch.object(app, "CACHE", cache), patch.object(app, "say"), \
                    patch.dict(app.os.environ, {"CARGO_TARGET_DIR": "/shared"}):
                folders = [app.old_code(commit[:10]) for commit in commits]
                self.assertEqual([(folder / "sim/file").read_text() for folder in folders], ["one", "two"])
                self.assertEqual(app.old_code(commits[0][:10]), folders[0])
                self.assertNotIn("CARGO_TARGET_DIR", app.Viewer(folders[0], ()).env)


if __name__ == "__main__":
    unittest.main()
