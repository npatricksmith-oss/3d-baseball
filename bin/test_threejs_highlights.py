#!/usr/bin/env python3
"""Checks for the kept highlights (bin/threejs_highlights.py), offline and in throwaway folders."""
import http.client
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import threejs_highlights as kept
import threejs_launcher as app
from threejs_flags import FlagError, _check_play


def play(index):
    return {"index": index, "duration": 3.5, "batter": 1, "pitch": {"call": "Ball"},
            "actors": [{"id": 1, "track": [[0, [0, 18.3, 0], 0]]}], "ball": [[0, [0, 16, 1.8]]]}


def recording(number=1, **more):
    return {"seed": number, "park": {"base": 27.4}, "plays": [play(4), play(5)], "title": "Exhibition game",
            "highlights": [{"at": 1, "inning": 9, "top": False, "text": "Home run", "tag": "Walk-off",
                            "score": [2, 3]}], **more}


class Highlights(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.saves = Path(folder.name) / "saves"
        self.folder = self.saves / kept.FOLDER

    def ask(self, action, **fields):
        return kept.respond({"action": action, **fields}, folder=self.saves, commit="abc123")

    def test_a_game_is_kept_once_and_opens_as_it_was(self):
        self.assertEqual(self.ask("list"), {"games": [], "limit": kept.KEEP_GAMES})
        name = self.ask("keep", recording=recording(extra="dropped"))["name"]
        self.assertEqual(self.ask("keep", recording=recording())["name"], name)
        games = self.ask("list")["games"]
        self.assertEqual([(g["name"], g["title"], g["about"], g["count"], g["kept"]) for g in games],
                         [(name, "Away 2, Home 3", "Exhibition game, seed 1", 1, False)])
        self.assertEqual(self.ask("open", name=name), recording())
        self.assertEqual(len(list(self.folder.iterdir())), 2)  # Nothing half-written stays behind.

    def test_pickoffs_can_be_highlights_or_neighbours_without_using_a_pitch_number(self):
        throw = dict(play(None), pitch={"call": "Pickoff"})
        self.assertEqual(_check_play(throw), throw["duration"])
        no_index = throw.copy()
        del no_index["index"]
        for plays in ([throw, play(4)], [play(4), throw, play(5)], [play(4), play(5), throw],
                      [play(4), no_index, throw, play(5)]):
            with self.subTest(plays=plays):
                reel = recording(plays=plays)
                name = self.ask("keep", recording=reel)["name"]
                self.assertEqual(self.ask("open", name=name), reel)

    def test_only_pickoffs_can_lack_a_number_and_their_tracks_are_still_checked(self):
        throw = dict(play(None), pitch={"call": "Pickoff"})
        bad = [play(None), dict(throw, pitch=None), dict(throw, pitch="Pickoff"),
               *(dict(throw, index=index) for index in (True, -1, 1.5, "1")),
               dict(throw, duration=0), dict(throw, actors=[]), dict(throw, ball=None), dict(throw, ball=[]),
               dict(throw, ball=[[0, [1, 2]]])]
        for play_data in bad:
            with self.subTest(play=play_data), self.assertRaises(FlagError):
                self.ask("keep", recording=recording(plays=[play(4), play_data]))
        self.assertFalse(self.folder.exists())

    def test_a_league_game_is_named_by_its_clubs(self):
        self.ask("keep", recording=recording(codes=["BOS", "DEN"], names=["Lanterns", "Miners"], day=12,
                                             title="League game · Day 12"))
        [game] = self.ask("list")["games"]
        self.assertEqual((game["title"], game["about"]), ("Lanterns 2, Miners 3", "League game · Day 12"))

    def test_the_oldest_unmarked_games_go_and_marked_ones_stay(self):
        with patch.object(kept, "KEEP_GAMES", 3), patch.object(kept.time, "strftime", side_effect=self.clock()):
            names = [self.ask("keep", recording=recording(1))["name"]]
            self.assertEqual(self.ask("mark", name=names[0], kept=True), {"kept": True})
            names += [self.ask("keep", recording=recording(n))["name"] for n in range(2, 7)]
            listed = [g["name"] for g in self.ask("list")["games"]]
            self.assertEqual(listed, [names[5], names[4], names[3], names[0]])
            self.assertEqual(len(list(self.folder.iterdir())), 8)
            # Without the mark it is the oldest one, so the next game takes its place.
            self.ask("mark", name=names[0], kept=False)
            names.append(self.ask("keep", recording=recording(7))["name"])
            self.assertEqual([g["name"] for g in self.ask("list")["games"]], [names[6], names[5], names[4]])

    def clock(self):
        second = 0
        while True:
            second += 1
            stamp = f"2026-12-24 12{second // 60:02}{second % 60:02}"
            yield stamp
            yield "2026-12-24T12:00:00+0000"

    def test_other_files_in_the_folder_are_never_touched(self):
        self.folder.mkdir(parents=True)
        strange = {"notes.txt": "mine", "2020-01-01 000000 0123456789ab.json": "{}",
                   "2020-01-02 000000 0123456789ab.json": "not json", "my list.json": '{"kept": false}'}
        for name, text in strange.items():
            (self.folder / name).write_text(text)
        with patch.object(kept, "KEEP_GAMES", 1):
            for number in range(3):
                self.ask("keep", recording=recording(number))
        self.assertEqual(len(self.ask("list")["games"]), 1)
        for name, text in strange.items():
            self.assertEqual((self.folder / name).read_text(), text)

    def test_damaged_missing_and_foreign_names_are_refused(self):
        name = self.ask("keep", recording=recording())["name"]
        packed = self.folder / (name + ".replay.json.gz")
        data = packed.read_bytes()
        packed.write_bytes(data[:-9] + b"123456789")
        with self.assertRaisesRegex(FlagError, "missing or damaged"):
            self.ask("open", name=name)
        packed.unlink()
        self.assertEqual(self.ask("list")["games"], [])
        for bad in (name, "../" + name, None, 3, "", "2026-01-01 000000 0123456789ab"):
            for action in ("open", "mark"):
                with self.subTest(bad=bad, action=action), self.assertRaises(FlagError):
                    self.ask(action, name=bad)
        outside = self.saves / "outside.json"
        outside.write_text("{}")
        os.symlink(outside, self.folder / "2026-01-01 000000 0123456789ab.json")
        self.assertEqual(self.ask("list")["games"], [])

    def test_a_recording_the_viewer_could_not_show_is_refused(self):
        spoiled = [None, {}, recording(plays=[]), recording(plays=[{"index": 1}]), recording(highlights=[]),
                   recording(highlights=[{"at": 2, "score": [0, 0]}]), recording(highlights=[{"at": 0, "score": [0]}]),
                   recording(park=None), recording(codes=["BOS"]), recording(names=[1, 2]), recording(title=5),
                   recording(plays=[play(1)] * (kept.MAX_PLAYS + 1)), recording(batting={"1": [float("nan")]})]
        for data in spoiled:
            with self.subTest(data=str(data)[:80]), self.assertRaises(FlagError):
                self.ask("keep", recording=data)
        with self.assertRaises(FlagError):
            self.ask("erase")
        self.assertFalse(self.folder.exists())

    def test_the_launcher_answers_only_its_own_page(self):
        public = self.saves.parent / "public"
        public.mkdir()
        with patch.multiple(app, SAVED=self.saves):
            session = app.Session(open_browser=False)
            self.addCleanup(session.stop)
            session.serve(public)
            session.controller = "a" * 32
            port = session.server.server_address[1]

            def post(body, **headers):
                connection = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
                self.addCleanup(connection.close)
                connection.request("POST", "/highlights", json.dumps(body),
                                   {"X-Game-Window": session.controller, "Content-Type": "application/json",
                                    "Origin": f"http://127.0.0.1:{port}", **headers})
                answer = connection.getresponse()
                return answer.status, answer.read()

            status, answer = post({"action": "keep", "recording": recording()})
            self.assertEqual(status, 200)
            status, opened = post({"action": "open", "name": json.loads(answer)["name"]})
            self.assertEqual((status, json.loads(opened)), (200, recording()))
            status, answer = post({"action": "open", "name": "nothing"})
            self.assertEqual((status, json.loads(answer)["error"]), (400, "These highlights are missing or damaged."))
            self.assertEqual(post({"action": "list"}, Origin="http://example.com")[0], 403)


if __name__ == "__main__":
    unittest.main()
