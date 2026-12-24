#!/usr/bin/env python3
"""Checks for the Saved plays window's side in the launcher, offline and in throwaway folders."""
import base64
import http.client
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import threejs_launcher as app
import threejs_saved_plays as saved
from test_threejs_launcher import make_replay, make_viewer
from threejs_flags import FlagError

TOML = 'seed = "7"\nplay = 3\ntimeline = "a.timeline"\ncomment = """\nLook at the throw.\n"""\n'


class Pairs(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.tmp = Path(folder.name)
        self.folder = self.tmp / "saved-plays"
        self.folder.mkdir()
        (self.folder / "a.toml").write_text(TOML)
        (self.folder / "a.timeline").write_bytes(b"\0\1BBTL\xff")

    def ask(self, action, **more):
        def none(*_):
            raise AssertionError("The flagged plays were not asked for.")
        return saved.respond({"action": action, **more}, folder=self.folder, flagged=lambda: [], open_flagged=none)

    def test_lists_and_opens_the_two_files(self):
        (self.folder / "b.toml").write_text(TOML)
        (self.folder / "notes.txt").write_text("Not a play.")
        self.assertEqual(self.ask("list"), {"flagged": [], "pairs": [
            {"name": "a", "toml": TOML, "recorded": True}, {"name": "b", "toml": TOML, "recorded": False}]})
        answer = self.ask("open", kind="pair", name="a")
        self.assertEqual(answer["toml"], TOML)
        self.assertEqual(base64.b64decode(answer["timeline"]), b"\0\1BBTL\xff")

    def test_only_plays_in_the_folder_are_read(self):
        outside = self.tmp / "outside.toml"
        outside.write_text(TOML)
        (self.tmp / "outside.timeline").write_bytes(b"secret")
        os.symlink(outside, self.folder / "link.toml")
        os.symlink(self.tmp / "outside.timeline", self.folder / "link.timeline")
        (self.folder / "big.toml").write_text("#" * (saved.MAX_TOML + 1))
        (self.folder / "binary.toml").write_bytes(b"\xff\xfe")
        self.assertEqual([pair["name"] for pair in self.ask("list")["pairs"]], ["a"])
        for name in ("../outside", "link", "missing", "", ".", None, 3, ["a"], "a\0", str(self.tmp / "outside")):
            with self.subTest(name=name), self.assertRaisesRegex(FlagError, "missing"):
                self.ask("open", kind="pair", name=name)

    def test_no_folder_is_an_empty_list_and_odd_requests_are_refused(self):
        self.folder = self.tmp / "nothing"
        self.assertEqual(self.ask("list")["pairs"], [])
        for request in (None, [], {}, {"action": "erase"}, {"action": "open"}, {"action": "open", "kind": "x"}):
            with self.subTest(request=request), self.assertRaises(FlagError):
                saved.respond(request, folder=self.folder, flagged=list, open_flagged=dict)


class Flagged(unittest.TestCase):
    """Plays flagged in the viewer, in a throwaway folder and without GitHub."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.tmp = Path(folder.name)
        self.saves = self.tmp / "saves"
        game = {"seed": "42", "park": {"base": 27.4}, "plays": [{"index": i, "summary": f"Play {i}"} for i in range(6)]}
        self.replay = make_replay(self.tmp / "session", json.dumps(game))
        self.viewer = make_viewer(self.tmp / "session", self.replay)
        for patcher in (patch.multiple(app, STATE=self.tmp / "state", SAVED=self.saves),
                        patch.object(app.threejs_flags, "file_issue", return_value=(None, "This is a test."))):
            patcher.start()
            self.addCleanup(patcher.stop)

    def flag(self, **report):
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        session.meta = {"seed": "42", "mode": "reel", "inning": None, "half": None, "whole_game": False}
        session.commit, session.replay, session.viewer = "abc1234", self.replay, self.viewer
        result = session.flag({"note": "Look here.", "label": "A play", "time": 1.5, "camera": "action", "speed": "1",
                               **report})
        return Path(result["record"]).name

    def test_a_play_of_a_saved_game_comes_with_the_plays_beside_it(self):
        for play, indexes, at in ((0, [0, 1], 0), (3, [2, 3, 4], 1), (5, [4, 5], 1)):
            with self.subTest(play=play):
                answer = app.open_flagged_play(self.flag(play=play), self.saves)
                recording = answer["recording"]
                self.assertEqual([p["index"] for p in recording["plays"]], indexes)
                self.assertEqual(recording["plays"][answer["at"]]["index"], play)
                self.assertEqual(answer["at"], at)
                self.assertEqual((recording["seed"], recording["park"]), ("42", {"base": 27.4}))
                self.assertEqual(answer["moment"], {"t": 1.5, "camera": "action"})
                self.assertEqual(answer["commit"], "abc1234")

    def league(self):
        play = {"index": 15, "summary": "Ground out", "duration": 4.2, "ball": [[0, [0, 18.4, 1.8]]],
                "actors": [{"id": 1, "track": [[0, [0, 0, 0]], [4.2, [10, 10, 0]]]}]}
        return self.flag(play=14, league={"day": 21, "teams": "BOS @ NYC"}, seed="9001", gameCommit="feedface",
                         matchup="BOS @ NYC", day=21, park={"name": "Harbor Field", "base": 27.4}, playData=play,
                         nextPlay=dict(play, index=16))

    def test_a_league_play_has_its_own_recording(self):
        name = self.league()
        listed, = app.list_flagged_plays(self.saves)
        self.assertEqual((listed["name"], listed["note"]), (name, "Look here."))
        self.assertIn("BOS @ NYC", listed["about"])
        answer = app.open_flagged_play(name, self.saves)
        self.assertEqual([p["index"] for p in answer["recording"]["plays"]], [15, 16])
        self.assertEqual((answer["at"], answer["recording"]["matchup"], answer["commit"]), (0, "BOS @ NYC", "feedface"))

    def save(self, **report):
        """What the viewer sends for Save play, in an exhibition unless `report` says otherwise."""
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        session.meta = {"seed": "42", "mode": "whole", "inning": None, "half": None, "whole_game": True}
        session.commit, session.replay, session.viewer = "abc1234", self.replay, self.viewer
        play = {"index": 15, "summary": "Ground out", "duration": 4.2, "ball": [[0, [0, 18.4, 1.8]]],
                "actors": [{"id": 1, "track": [[0, [0, 0, 0]], [4.2, [10, 10, 0]]]}]}
        report = {"note": "What a catch.\nAgain!", "label": "Inning 3 · Pitch 9", "play": 14, "time": 6.5,
                  "camera": "action", "speed": "1", "seed": "42", "park": {"base": 27.4}, "players": [{"id": 1}],
                  "walkBack": True, "playData": play, "nextPlay": dict(play, index=16), **report}
        return session, report

    def test_one_play_is_saved_with_a_comment_and_nothing_is_sent(self):
        league = {"league": {"day": 21, "teams": "BOS @ NYC practice, seed 9001"}, "seed": "9001", "day": 21,
                  "matchup": "BOS @ NYC", "names": ["Harbors", "Empires"], "kits": [{}, {}],
                  "batting": {"8": {"avg": [3, 9]}}, "inSeason": True}
        for kind, more, about in (("exhibition", {}, "Seed 42 · Inning 3 · Pitch 9"),
                                  ("league", league, "BOS @ NYC, day 21 · Inning 3 · Pitch 9")):
            with self.subTest(kind=kind), patch.object(app.threejs_flags, "file_issue") as sent:
                session, report = self.save(**more)
                name = Path(session.save_play(report)["record"]).name
                answer = app.open_flagged_play(name, self.saves)
                recording = answer["recording"]
                self.assertEqual([p["index"] for p in recording["plays"]], [15, 16])
                self.assertEqual((answer["at"], answer["moment"], answer["commit"]),
                                 (0, {"t": 6.5, "camera": "action"}, "abc1234"))
                self.assertEqual(recording["seed"], report["seed"])
                self.assertEqual(recording["players"], [{"id": 1}])
                for key in ("names", "kits", "batting", "inSeason", "day"):
                    self.assertEqual(recording.get(key), more.get(key), key)
                self.assertEqual(recording.get("codes"), ["BOS", "NYC"] if more else None)
                self.assertEqual((recording["saved"]["about"], recording["saved"]["note"]), (about, report["note"]))
                self.assertIn(name, [play["name"] for play in app.list_flagged_plays(self.saves)])
                listed, = [play for play in app.list_saved_plays(self.saves) if play["name"] == name]
                self.assertEqual((listed["open_source"], listed["note"]), ("archive", report["note"]))
                self.assertIn("(walk-back)", app.describe_saved_play(listed))
                # It is not a report, also not later with --send-reports.
                self.assertEqual(list(app.threejs_flags.send_waiting(
                    self.saves / app.PLAY_REPORTS_DIR, root=self.tmp, env={})), [])
                sent.assert_not_called()
        self.assertEqual(app.list_saved(self.saves), [], "the whole game is not saved")

    def test_a_play_that_cannot_be_saved_leaves_nothing(self):
        for more, words in (({"note": " "}, "note"), ({"playData": None}, "recording"), ({"names": ["One"]}, "club names"),
                            ({"batting": []}, "batting"), ({"park": None}, "ballpark")):
            with self.subTest(more=more):
                session, report = self.save(**more)
                with self.assertRaisesRegex(FlagError, words):
                    session.save_play(report)
        self.assertEqual(app.list_flagged_plays(self.saves), [])
        self.assertFalse((self.saves / app.PLAY_ARCHIVES_DIR).exists())

    def test_plays_without_a_good_recording_are_not_shown(self):
        name = self.league()
        archive, = (self.saves / app.PLAY_ARCHIVES_DIR).iterdir()
        (archive / "replay.json").write_text("{}")
        with self.assertRaisesRegex(app.LaunchError, "damaged"):
            app.open_flagged_play(name, self.saves)
        shutil.rmtree(archive)
        self.assertEqual(app.list_flagged_plays(self.saves), [])
        for bad in (name, "../" + name, "", None, 5):
            with self.subTest(bad=bad), self.assertRaises(app.LaunchError):
                app.open_flagged_play(bad, self.saves)
        (self.saves / app.PLAY_REPORTS_DIR / "odd.json").write_text("[]")
        self.assertEqual(app.list_flagged_plays(self.saves), [])
        self.assertEqual(app.list_flagged_plays(self.tmp / "nothing"), [])

    def test_the_launcher_answers_only_its_own_page(self):
        name = self.flag(play=2)
        public = self.tmp / "public"
        public.mkdir()
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        session.serve(public)
        port = session.server.server_address[1]

        def post(body, path="/saved-plays", **headers):
            connection = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
            self.addCleanup(connection.close)
            connection.request("POST", path, json.dumps(body),
                               {"Content-Type": "application/json", "Origin": f"http://127.0.0.1:{port}", **headers})
            answer = connection.getresponse()
            return answer.status, answer.read()

        session.meta = {"seed": "42", "mode": "reel"}
        self.assertEqual(post({"note": "No play"}, path="/save-play")[0], 400)
        self.assertEqual(post({}, path="/save-play", Origin="http://example.com")[0], 403)
        status, listed = post({"action": "list"})
        self.assertEqual(status, 200)
        self.assertEqual([play["name"] for play in json.loads(listed)["flagged"]], [name])
        self.assertTrue(json.loads(listed)["pairs"], "the saved plays in the repository are listed")
        status, answer = post({"action": "open", "kind": "flagged", "name": name})
        self.assertEqual((status, json.loads(answer)["moment"]["t"]), (200, 1.5))
        status, answer = post({"action": "open", "kind": "flagged", "name": "gone.json"})
        self.assertEqual(status, 400)
        self.assertIn("missing", json.loads(answer)["error"])
        self.assertEqual(post({"action": "list"}, Origin="http://example.com")[0], 403)


if __name__ == "__main__":
    unittest.main()
