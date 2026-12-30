"""Run with python3 bin/test_threejs_league.py. Only the simulator is mocked."""
import fcntl
import http.client
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from pathlib import Path
from threading import Event
from unittest.mock import patch

import threejs_launcher as app
import threejs_league as league
from test_threejs_launcher import make_replay, make_viewer


class LeagueEndpoint(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.saves = self.tmp / "threejs-leagues"
        self.enterContext(patch.object(app, "STATE", self.tmp))
        self.execute = self.enterContext(patch.object(league, "execute", side_effect=self.simulate))
        self.session = app.Session(open_browser=False)
        self.addCleanup(self.session.stop)
        self.session.controller = "a" * 32

    def simulate(self, root, env, args, jobs):
        # Use real files so the request handler has to notice stale writes.
        action, path, *extra = args
        file = Path(path)
        if action == "create":
            view = {"day": 0, "myClub": None}
        else:
            view = json.loads(file.read_text())
        if action in ("day", "watch"):
            view["day"] += 1
        if action == "replay":
            return json.dumps({"game": int(extra[0]), "plays": []}).encode()
        if action == "box":
            return {"id": int(extra[0]), "teams": []}
        if action == "keep":
            Path(extra[0]).write_bytes(b"history")
            return {}
        if action == "copy":
            Path(extra[0]).write_text(file.read_text())
            Path(extra[0] + "-wal").touch()
            return {}
        if action == "club":
            view["myClub"] = int(extra[0])
        if action != "open":
            file.write_text(json.dumps(view))
            timestamp = 1_700_000_000 + self.execute.call_count * 2
            os.utime(file, (timestamp, timestamp))
        return view

    def post(self, data, status=200, path="/league", **headers):
        if not self.session.server:
            viewer = self.tmp / "public"
            viewer.mkdir()
            self.session.serve(viewer)
        port = self.session.server.server_port
        fields = {"Origin": f"http://127.0.0.1:{port}", "Content-Type": "application/json"}
        fields["X-Game-Window"] = self.session.controller
        fields.update(headers)
        body = data if isinstance(data, bytes) else json.dumps(data).encode()
        connection = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
        try:
            connection.request("POST", path, body, {k: v for k, v in fields.items() if v is not None})
            with connection.getresponse() as response:
                raw = response.read()
                self.assertEqual(response.status, status, raw[:200])
                self.assertEqual(response.getheader("Cache-Control"), "no-store")
                if status in (403, 404):
                    return
                self.assertEqual(response.headers.get_content_type(), "application/json")
                self.assertEqual(int(response.getheader("Content-Length")), len(raw))
                result = json.loads(raw)
                if status != 200:
                    self.assertTrue(result["error"])
                return result
        finally:
            connection.close()

    def test_a_practice_game_takes_orders_for_its_own_token_and_ends(self):
        name = "Practice"
        view = self.post({"action": "create", "name": name, "seed": "1"})
        # Stand in for the simulator with a process that speaks the same lines.
        script = self.tmp / "sim.py"
        script.write_text("""import json, sys
print(json.dumps({"recording": {"practice": True, "plays": [1]}, "before": {"at": 0}, "state": {"at": 1}}), flush=True)
for line in sys.stdin:
    order = json.loads(line)
    if order["do"] == "next" and order["at"] == 1:
        print(json.dumps({"play": 2, "state": {"at": 2}}), flush=True)
    elif order.get("player") == 9:
        print(json.dumps({"error": "Your pitcher must stay in."}), flush=True)
    elif order["at"] == 99:
        break
    else:
        print(json.dumps({"echo": order}), flush=True)
""")
        start = {"action": "practice", "name": name, "revision": view["revision"], "opponent": 4, "place": "home"}
        with patch.object(league, "simulator", return_value=[sys.executable, "-I", str(script)]) as simulator:
            for bad in ({"opponent": True}, {"opponent": 30}, {"place": "moon"}, {"revision": "old"}):
                self.post({**start, **bad}, 409)
            simulator.assert_not_called()
            first = self.post(start)
            args = simulator.call_args.args[1]
            self.assertEqual(args[:4], ["practice", str(self.saves / "Practice.bbl"), "4", "home"])
            old = self.session.league_jobs.practice.process
            order = {"action": "pitcher", "token": first["token"], "at": 3, "player": 7}
            self.assertEqual(self.post(order)["echo"], {"do": "pitcher", "at": 3, "player": 7})
            self.assertEqual(self.post({**order, "action": "next"})["echo"], {"do": "next", "at": 3})
            self.assertEqual(self.post({**order, "action": "visit"})["echo"], {"do": "visit", "at": 3})
            self.assertEqual(self.post({**order, "action": "look"})["echo"], {"do": "look", "at": 3})
            self.assertIs(self.post({**order, "takeBack": True})["echo"]["takeBack"], True)
            self.assertNotIn("takeBack", self.post({**order, "takeBack": "yes"})["echo"])
            for fields in ({"action": "hitter", "player": 7}, {"action": "runner", "player": 7, "base": 2},
                           {"action": "walk", "batter": 8}, {"action": "sign", "sign": "hitrun"},
                           {"action": "tactic", "about": "infield", "tell": "in"}, {"action": "throw", "base": 1},
                           {"action": "warm", "player": 7}, {"action": "sit", "player": 7},
                           {"action": "fielder", "player": 7, "position": 6},
                           {"action": "switch", "player": 7, "position": 9}, {"action": "auto", "until": "inning"}):
                sent = {**fields, "at": 3}
                echo = self.post({**sent, "token": first["token"], "extra": 1})["echo"]
                self.assertEqual(echo, {("do" if k == "action" else k): v for k, v in sent.items()})
                last = list(fields)[-1]
                self.post({**sent, "token": first["token"], last: "x"}, 409)
            self.assertIn("must stay in", self.post({**order, "player": 9}, 409)["error"])
            for bad in ({"token": "x"}, {"token": None}, {"at": -1}, {"at": "3"}, {"player": None}):
                self.post({**order, **bad}, 409)
            # A handoff resumes the same process, even with a repeated next.
            for _ in range(2):
                self.post(dict(action="next", at=1, token=first["token"]))
            newest = self.post({"action": "resume", "name": name})["pitch"]
            delivery = dict(token=first["token"], at=2, stamp=newest["stamp"])
            released = self.post(dict(delivery, action="release"))["pitch"]
            self.assertFalse(released["shown"])
            self.assertFalse(released["canTakeBack"])
            self.post(dict(order, at=1, takeBack=True), 409)
            shown = self.post(dict(delivery, action="show"))
            self.assertTrue(shown["pitch"]["shown"])
            self.assertFalse(shown["pitch"]["canTakeBack"])
            self.post(dict(action="next", at=1, token=first["token"]))  # duplicate
            self.post(dict(action="show", at=2, token=first["token"], stamp=first["pitch"]["stamp"]), 409)
            self.post(dict(order, at=1, takeBack=True), 409)
            old_key = self.session.controller
            self.session.controller = "b" * 32
            self.post(start, 409)
            leave = dict(action="end", token=first["token"])
            self.post(leave, 409, **{"X-Game-Window": old_key})
            self.assertEqual(self.post({"action": "list"})["live"], name)
            resumed = self.post({"action": "resume", "name": name})
            self.assertEqual(resumed["token"], first["token"])
            self.assertEqual(resumed["pitch"], shown["pitch"])
            self.post(dict(order, at=1, takeBack=True), 409)
            self.assertEqual(resumed["recording"]["plays"], [1, 2])
            self.assertEqual(resumed["earlier"], [{"at": 0}])
            self.assertIsNone(old.poll())
            self.post(leave)
            self.post(leave)  # The reply to Leave was lost.
            second = self.post(start)
            self.assertIsNotNone(old.returncode)
            self.post(order, 409)
            self.post({"action": "open", "name": name})
            # A simulator that stops gives a plain answer.
            order["token"] = second["token"]
            self.assertIn("stopped", self.post({**order, "at": 99}, 409)["error"])
            third = self.post(start)
            self.assertEqual(self.post({"action": "end", "token": third["token"]}), {})
            self.post({**order, "token": third["token"]}, 409)
            self.post(start)
            running = self.session.league_jobs.practice.process
        self.session.stop()
        self.assertIsNotNone(running.returncode)

    def test_a_league_game_goes_on_in_a_new_window_until_it_is_finished(self):
        name = "Managed"
        view = self.post({"action": "create", "name": name, "seed": "1"})
        # The simulator saves each pitch, so the save changes while the game goes on.
        script = self.tmp / "sim.py"
        script.write_text("""import json, os, sys
save = sys.argv[2]
def keep():
    os.utime(save, ns=(1, os.stat(save).st_mtime_ns + 1000))
if sys.argv[3] == "9":
    print('{"changed":true}')
    sys.exit()
keep()
print('{"recording":{"plays":[1.50]},"before":{"at":0},"state":{"at":1},"earlier":[],"writer":"%s"}' % sys.argv[4], flush=True)
for line in sys.stdin:
    keep()
    print(json.dumps({"echo": json.loads(line)}), flush=True)
""")
        real = league.simulator
        live = lambda root, args: ([sys.executable, "-I", str(script), *args] if args[0] == "manage"
                                   else real(root, args))
        start = {"action": "manage", "name": name, "revision": view["revision"], "game": 100007}
        with patch.object(league, "simulator", side_effect=live):
            for bad in ({"game": None}, {"game": 0}, {"game": "7"}, {"revision": "old"}):
                self.post({**start, **bad}, 409)
            self.assertIsNone(self.session.league_jobs.practice)
            first = self.post(start)
            self.assertEqual(first["recording"]["plays"], [1.5])
            old = self.session.league_jobs.practice.process
            order = {"action": "next", "token": first["token"], "at": 1}
            self.assertEqual(self.post(order)["echo"], {"do": "next", "at": 1})
            # Another window still has the league from before the game.
            self.post(start, 409)
            start["revision"] = self.post({"action": "open", "name": name})["revision"]
            second = self.post(start)
            self.assertNotEqual(first["writer"], second["writer"])
            self.assertIsNotNone(old.returncode)
            self.post(order, 409)
            # Nothing plays the game any further while its day is finished or it is forgotten.
            for action in ("finish", "abandon"):
                start["revision"] = self.post({"action": "open", "name": name})["revision"]
                self.post(start)
                running = self.session.league_jobs.practice.process
                now = self.post({"action": "open", "name": name})["revision"]
                with patch.object(league, "execute", return_value={"day": 1}) as execute:
                    answer = self.post({"action": action, "name": name, "revision": now, "game": 100007})
                self.assertEqual(execute.call_args.args[2], [action, str(self.saves / "Managed.bbl"), "100007"])
                self.assertEqual((answer["day"], answer["name"]), (1, name))
                self.assertIsNone(self.session.league_jobs.practice)
                self.assertIsNotNone(running.returncode)
            start["revision"] = self.post({"action": "open", "name": name})["revision"]
            self.assertEqual(self.post({**start, "game": 9}), {"changed": True})
            self.assertIsNone(self.session.league_jobs.practice)

    def test_statistics_come_from_one_reader_until_the_save_changes(self):
        name = "Stats"
        view = self.post({"action": "create", "name": name, "seed": "1"})
        script = self.tmp / "sim.py"
        script.write_text("""import json, sys
print("{}", flush=True)
for line in sys.stdin:
    question = json.loads(line)
    if question["do"] == "past":
        print(json.dumps({"echo": question}), flush=True)
    elif question["season"] == 9:
        print(json.dumps({"error": "The league has not played that season."}), flush=True)
    elif question["season"] == 99:
        break
    else:
        print(json.dumps({"echo": question}), flush=True)
""")
        ask = {"action": "stats", "name": name, "revision": view["revision"], "season": 1, "level": 0}
        jobs = self.session.league_jobs
        real = league.simulator
        fake = lambda root, args: [sys.executable, "-I", str(script)] if args[0] == "browse" else real(root, args)
        with patch.object(league, "simulator", side_effect=fake) as simulator:
            for bad in ({"revision": "old"}, {"season": "1"}, {"season": -1}, {"level": None}, {"level": True},
                        {"action": "player"}, {"action": "player", "player": 1.5}):
                self.post({**ask, **bad}, 409)
            simulator.assert_not_called()
            self.assertEqual(self.post({**ask, "extra": 1})["echo"], {"do": "stats", "season": 1, "level": 0})
            self.assertEqual(simulator.call_args.args[1], ["browse", str(self.saves / "Stats.bbl")])
            self.assertEqual(self.post({**ask, "action": "player", "player": 7, "level": 2})["echo"],
                             {"do": "player", "season": 1, "level": 2, "player": 7})
            for action in ("logs", "scouting"):
                self.assertEqual(self.post({**ask, "action": action})["echo"]["do"], action)
            history = {"action": "past", "name": name, "revision": view["revision"], "page": "y1946"}
            for bad in ({"page": None}, {"page": 7}, {"page": ""}, {"page": "p" * 61}, {"revision": "old"}):
                self.post({**history, **bad}, 409)
            self.assertEqual(self.post({**history, "season": 3})["echo"], {"do": "past", "page": "y1946"})
            self.assertIn("not played", self.post({**ask, "season": 9}, 409)["error"])
            self.assertEqual(simulator.call_count, 1)
            # One that stops gives a plain answer, and the next question starts another.
            self.assertIn("Could not read", self.post({**ask, "season": 99}, 409)["error"])
            self.assertIsNone(jobs.reader)
            self.post(ask)
            self.assertEqual(simulator.call_count, 2)
            # Reading other things leaves it open. A write ends it first.
            old = jobs.reader.process
            self.post({"action": "open", "name": name})
            self.assertIs(jobs.reader.process, old)
            view = self.post({"action": "club", "name": name, "revision": view["revision"], "club": 2})
            self.assertIsNotNone(old.returncode)
            self.assertIsNone(jobs.reader)
            self.post(ask, 409)
            self.post({**ask, "revision": view["revision"]})
            running = jobs.reader.process
        self.session.stop()
        self.assertIsNotNone(running.returncode)

    def test_days_still_in_the_write_ahead_log_change_the_revision(self):
        self.saves.mkdir(exist_ok=True)
        (self.saves / "Two.bbl").write_bytes(b"league")
        wal = self.saves / "Two.bbl-wal"
        with league.directory(self.saves) as folder:
            alone = league.revision(folder, "Two.bbl")
            wal.write_bytes(b"")
            self.assertEqual(league.revision(folder, "Two.bbl"), alone)
            wal.write_bytes(b"a day")
            self.assertNotEqual(league.revision(folder, "Two.bbl"), alone)

    def test_create_open_select_and_advance_only_the_latest_save(self):
        name = "My league_1-2"
        path = str(self.saves / (name + ".bbl"))
        seed = str(2**64 - 1)
        self.assertEqual(self.post({"action": "list"}), {"saves": [], "histories": [], "points": []})
        created = self.post({"action": "create", "name": name, "seed": seed})
        self.assertEqual(created["name"], name)
        self.assertTrue(created["revision"])
        self.assertEqual(self.post({"action": "list"}), {"saves": [name], "histories": [], "points": []})
        self.post({"action": "create", "name": name, "seed": seed}, 409)
        self.assertEqual(self.post({"action": "open", "name": name}), created)
        change = {"name": name, "revision": created["revision"]}
        selected = self.post(dict(change, action="club", club=0))
        self.assertEqual(selected["myClub"], 0)
        self.assertNotEqual(selected["revision"], created["revision"])
        self.post(dict(change, action="day"), 409)
        self.post(dict(change, action="club", club=29), 409)
        self.post({"action": "day", "name": name}, 409)
        played = self.post({"action": "day", "day": 1, "name": name, "revision": selected["revision"]})
        self.assertEqual(played["day"], created["day"] + 1)
        self.assertEqual(played["myClub"], 0)
        self.assertNotEqual(played["revision"], selected["revision"])
        self.assertEqual([call.args[2] for call in self.execute.call_args_list], [
            ["create", path, seed], ["open", path], ["club", path, "0"], ["day", path, "1"],
        ])

    def test_a_copy_gets_its_own_name_and_never_replaces_a_league(self):
        view = self.post(dict(action="create", name="First", seed="1"))
        self.post(dict(action="create", name="Other", seed="2"))
        copy = dict(action="copy", name="First", to="First copy")
        self.saves.joinpath(".copy.part").write_text("left by a stopped copy")
        self.assertEqual(self.post(copy), {"saves": ["First", "First copy", "Other"], "histories": [], "points": []})
        self.assertEqual(sorted(p.name for p in self.saves.iterdir()), ["First copy.bbl", "First.bbl", "Other.bbl"])
        self.assertEqual(self.post(dict(action="open", name="First")), view)
        calls = self.execute.call_count
        for bad in (dict(copy), dict(copy, to="Other"), dict(copy, to="First"), dict(copy, name="Missing", to="New"),
                    dict(copy, to="../New"), dict(copy, to=" New"), dict(copy, to=None), dict(copy, to="")):
            self.post(bad, 409)
        self.assertEqual(self.execute.call_count, calls)
        # A copy that fails leaves nothing behind, and the name stays free.
        def fail(root, env, args, jobs):
            Path(args[2]).write_text("half")
            raise league.LeagueError("Stopped.")
        with patch.object(league, "execute", side_effect=fail):
            self.post(dict(copy, to="Second"), 409)
        self.assertEqual(len(list(self.saves.iterdir())), 3)
        self.assertIn("Second", self.post(dict(copy, to="Second"))["saves"])

    def test_a_league_can_go_back_to_a_point_that_it_kept(self):
        view = self.post(dict(action="create", name="First", seed="1"))
        folder = self.saves / "backups" / "First"
        folder.mkdir(parents=True)
        for age, name in enumerate(("season-10-start", "season-9-end", "season-9-start")):
            point = folder / (name + ".bbl")
            point.write_text(json.dumps({"day": 0, "myClub": age}))
            os.utime(point, (1000 - age, 1000 - age))
        # Half a copy, a stranger's file, a link and a folder are no points.
        for name in ("new.part", "season-0-end.bbl", "season-2-middle.bbl", "notes.txt"):
            (folder / name).write_text("{}")
        (folder / "season-3-end.bbl").symlink_to(folder / "season-9-end.bbl")
        (folder / "season-4-end.bbl").mkdir()
        (self.saves / "backups" / "Linked").symlink_to(folder)
        # A league that was deleted keeps its points.
        gone = self.saves / "backups" / "Gone"
        gone.mkdir()
        (gone / "season-1-start.bbl").write_text(json.dumps(view))
        points = [{"name": "First", "season": 10, "end": False}, {"name": "First", "season": 9, "end": True},
                  {"name": "First", "season": 9, "end": False}, {"name": "Gone", "season": 1, "end": False}]
        self.assertEqual(self.post({"action": "list"}), {"saves": ["First"], "histories": [], "points": points})

        back = dict(points[1], action="restore", to="First again")
        calls = self.execute.call_count
        for bad in (dict(back, season=8), dict(back, season="9"), dict(back, season=None), dict(back, end=None),
                    dict(back, name="Missing"), dict(back, name="../First"), dict(back, name="Linked"),
                    dict(back, to="First"), dict(back, to="../New"), dict(back, to=None)):
            self.post(bad, 409)
        self.assertEqual(self.execute.call_count, calls)
        self.assertEqual(self.post(back), {"saves": ["First", "First again"], "histories": [], "points": points})
        self.assertEqual(self.execute.call_args.args[2],
                         ["copy", str(folder / "season-9-end.bbl"), str(self.saves / ".copy.part")])
        # The new league is the point, and the league it came from is as it was.
        self.assertEqual(self.post(dict(action="open", name="First again"))["myClub"], 1)
        self.assertEqual(self.post(dict(action="open", name="First")), dict(view, points=points))
        self.assertIn("From Gone", self.post(dict(points[3], action="restore", to="From Gone"))["saves"])
        self.assertFalse(list(self.saves.glob(".copy*")))

    def test_a_history_can_be_made_saved_and_used_again(self):
        def last():
            return self.execute.call_args.args[2]
        view = self.post(dict(action="create", name="First", seed="1", history="new"))
        path = str(self.saves / "First.bbl")
        self.assertEqual(last(), ["create", path, "1 new"])
        keep = dict(action="keep", name="First", revision=view["revision"], to="Old times")
        self.assertEqual(self.post(keep), {"saves": ["First"], "histories": ["Old times"], "points": []})
        # Saving it left the league alone, and never replaces another saved history.
        self.assertEqual(self.post(dict(action="open", name="First")), view)
        for bad in (keep, dict(keep, to="../Old"), dict(keep, to=""), dict(keep, to=None), dict(keep, name="Missing", to="B")):
            self.post(bad, 409)
        def fail(root, env, args, jobs):
            Path(args[2]).write_text("half")
            raise league.LeagueError("Stopped.")
        with patch.object(league, "execute", side_effect=fail):
            self.post(dict(keep, to="Half"), 409)
        self.assertEqual(sorted(p.name for p in self.saves.iterdir()), ["First.bbl", "Old times.history"])
        # A new league and an old one can both start from it.
        old = str(self.saves / "Old times.history")
        self.post(dict(action="create", name="Second", seed="2", history="saved", **{"from": "Old times"}))
        self.assertEqual(last(), ["create", str(self.saves / "Second.bbl"), "2 " + old])
        plain = self.post(dict(action="create", name="Third", seed="3", history="none"))
        self.assertEqual(last()[2], "3")
        give = dict(action="history", name="Third", revision=plain["revision"], history="saved", **{"from": "Old times"})
        calls = self.execute.call_count
        for bad in (dict(give, revision="old"), dict(give, history="none"), dict(give, history="other"),
                    dict(give, **{"from": "Missing"}), dict(give, **{"from": "../First"}), dict(give, **{"from": None})):
            self.post(bad, 409)
        self.post(dict(action="create", name="Fourth", seed="4", history="saved", **{"from": "Missing"}), 409)
        self.assertEqual(self.execute.call_count, calls)
        self.post(give)
        self.assertEqual(last(), ["history", str(self.saves / "Third.bbl"), old])

    def test_the_next_season_needs_the_current_save(self):
        view = self.post(dict(action="create", name="Winter", seed="1"))
        start = dict(action="season", name="Winter", season=2, revision=view["revision"])
        self.post(dict(start, revision="old"), 409)
        self.post(start)
        self.post(start, 409)
        self.assertEqual(self.execute.call_args.args[2][0], "season")
        self.assertEqual(self.execute.call_args.args[2][2:], ["2"])

    def test_lineup_needs_three_lists_of_nine_different_players_and_the_current_save(self):
        name = "Lineup"
        view = self.post(dict(action="create", name=name, seed="1"))
        nine = list(range(2**32 - 9, 2**32))
        good = dict(action="lineup", name=name, revision=view["revision"],
                    defense=nine, vsRight=nine[::-1], vsLeft=nine)
        for key in ("defense", "vsRight", "vsLeft"):
            for bad in (None, "123456789", nine[:8], nine + [1], [nine[0]] * 9,
                        nine[:8] + [2**32], nine[:8] + [-1], nine[:8] + [True], nine[:8] + ["1"], nine[:8] + [[]]):
                self.post(dict(good, **{key: bad}), 409)
        self.execute.assert_called_once()
        saved = self.post(good)
        self.assertNotEqual(saved["revision"], view["revision"])
        self.post(good, 409)
        action, _, card = self.execute.call_args.args[2]
        self.assertEqual((action, json.loads(card)), ("lineup", [nine, nine[::-1], nine]))

    def test_pitching_staff_and_roster_moves_need_player_numbers_and_the_current_save(self):
        name = "Staff"
        view = self.post(dict(action="create", name=name, seed="1"))
        pen = [[6, "Closer"], [7, "Setup"], [2**32 - 1, "Long"]]
        staff = dict(action="pitching", name=name, revision=view["revision"], rotation=[1, 2, 3, 4, 5], bullpen=pen)
        for bad in (None, [1, 2, 3, 4], [1, 2, 3, 4, 4], [1, 2, 3, 4, True], [1, 2, 3, 4, "5"], [1, 2, 3, 4, 2**32], [1, 2, 3, 4, []]):
            self.post(dict(staff, rotation=bad), 409)
        for bad in (None, {}, [6], [[6]], [[6, "Spare"]], [[6, None]], [[6, ["Closer"]]], [["6", "Closer"]], [[-1, "Closer"]], pen * 9):
            self.post(dict(staff, bullpen=bad), 409)
        move = dict(action="move", name=name, revision=view["revision"], up=8, down=9)
        for bad in (None, "8", True, -1, 2**32, 9, [8]):
            self.post(dict(move, up=bad), 409)
        self.execute.assert_called_once()
        path = str(self.saves / (name + ".bbl"))
        for request, args in ((staff, ["pitching", path, json.dumps([[1, 2, 3, 4, 5], pen], separators=(",", ":"))]),
                              (move, ["move", path, "[8,9]"]), (dict(move, action="automatic"), ["automatic", path])):
            saved = self.post(dict(request, revision=view["revision"]))
            self.assertEqual(self.execute.call_args.args[2], args)
            self.assertNotEqual(saved["revision"], view["revision"])
            self.post(dict(request, revision=view["revision"]), 409)
            view = saved

    def test_office_orders_need_a_whole_card_and_the_current_save(self):
        name = "Office"
        view = self.post(dict(action="create", name=name, seed="1"))
        good = dict(action="office", name=name, revision=view["revision"], board=[2**32 - 1, 3], autoDraft=False,
                    autoTrades=True, autoMoves=True, offers=False, autoContracts=True, autoSignings=False,
                    autoCuts=True, scouting="Hard")
        for key, wrong in (("board", (None, 3, {}, [3, 3], [-1], [True], ["3"], [2**32], list(range(16)))),
                           ("autoDraft", (None, 1, "yes")), ("autoTrades", (None, 0)), ("autoMoves", (None, 1)), ("offers", (None, 1)), ("autoContracts", (None, 1)), ("autoSignings", (None, "no")), ("autoCuts", (None, 0)), ("scouting", ("hard", 1, True, []))):
            for bad in wrong:
                self.post(dict(good, **{key: bad}), 409)
        self.execute.assert_called_once()
        path = str(self.saves / (name + ".bbl"))
        for change, card in (({}, '[[4294967295,3],[false,true,true,false,true,false,true],"Hard"]'), ({"board": [], "scouting": None}, "[[],[false,true,true,false,true,false,true],null]")):
            saved = self.post(dict(good, revision=view["revision"], **change))
            self.assertEqual(self.execute.call_args.args[2], ["office", path, card])
            self.assertNotEqual(saved["revision"], view["revision"])
            self.post(dict(good, revision=view["revision"]), 409)
            view = saved

    def test_a_new_manager_has_a_known_style(self):
        name = "Managers"
        view = self.post(dict(action="create", name=name, seed="1"))
        good = dict(action="manager", name=name, revision=view["revision"], style="Quick hook")
        for bad in (None, 1, "quick hook", ["Quick hook"], {}, "--help"):
            self.post(dict(good, style=bad), 409)
        for bad in (-1, True, "3", 2**31, [3]):
            self.post(dict(good, man=bad), 409)
        self.execute.assert_called_once()
        saved = self.post(good)
        path = str(self.saves / (name + ".bbl"))
        self.assertEqual(self.execute.call_args.args[2], ["manager", path, "Quick hook"])
        self.assertNotEqual(saved["revision"], view["revision"])
        self.post(dict(action="manager", name=name, revision=saved["revision"], man=31))
        self.assertEqual(self.execute.call_args.args[2], ["manager", path, "31"])
        self.post(good, 409)

    def test_a_trade_offer_is_answered_with_yes_or_no(self):
        name = "Offers"
        view = self.post(dict(action="create", name=name, seed="1"))
        path = str(self.saves / (name + ".bbl"))
        for bad in (None, 1, "true", [True], {}):
            self.post(dict(action="answer", name=name, revision=view["revision"], yes=bad), 409)
        self.execute.assert_called_once()
        for yes, card in ((False, "false"), (True, "true")):
            good = dict(action="answer", name=name, revision=view["revision"], yes=yes)
            view = self.post(good)
            self.assertEqual(self.execute.call_args.args[2], ["answer", path, card])
            self.post(good, 409)

    def test_news_that_was_read_stays_read_and_changes_no_save(self):
        name = "News"
        view = self.post(dict(action="create", name=name, seed="1"))
        self.assertEqual(view["newsRead"], 0)
        read = dict(action="seen", name=name, seed="1", stamp=10007)
        for bad in (dict(stamp=0), dict(stamp="7"), dict(stamp=True), dict(seed=None), dict(name="../x")):
            self.post({**read, **bad}, 409)
        self.assertFalse((self.saves / "news.json").exists())
        stored = {name + " 1": 10007}
        self.assertEqual(self.post(read), {})
        self.assertEqual(json.loads((self.saves / "news.json").read_text()), stored)
        self.post(dict(read, stamp=5))  # It never goes back.
        self.assertEqual(json.loads((self.saves / "news.json").read_text()), stored)
        with patch.object(league, "execute", side_effect=lambda *_: {"seed": "1"}):
            again = self.post(dict(action="open", name=name))
        self.assertEqual((again["newsRead"], again["revision"]), (10007, view["revision"]))
        self.assertEqual(self.post({"action": "list"})["saves"], [name])
        # A damaged file only makes old news new.
        (self.saves / "news.json").write_text("{oops")
        self.assertEqual(self.post(dict(action="open", name=name))["newsRead"], 0)

    def test_front_office_cards_are_checked_before_a_question_or_a_write(self):
        name = "Front"
        view = self.post(dict(action="create", name=name, seed="1"))
        script = self.tmp / "sim.py"
        script.write_text("""import json, sys
print("{}", flush=True)
for line in sys.stdin:
    print(json.dumps({"echo": json.loads(line)}), flush=True)
""")
        real = league.simulator
        fake = lambda root, args: [sys.executable, "-I", str(script)] if args[0] == "browse" else real(root, args)
        deals = (None, [], [1, [2]], [30, [2], []], [True, [2], []], [1, [], []], [1, [2, 2], []], [1, [2, 3, 4, 5], []],
                 [1, ["2"], []], [1, 2, 3], [1, [-1], [3]], [1, ["3-0", "3-0"], []], [1, ["3-0x"], []],
                 [1, [2, 3, 4, "3-0"], []], [1, ["3--1"], []])
        pairs = (None, [1], [1, 1], [1, 2, 3], [1, True], [1, 2**32])
        choices = (None, [], [0, [], 0], [-1, [], False], [True, [], False], [1, [[5, 100]], False], [1, [[5, 100, 0]], False],
                   [1, [[5, 100, 6]], False], [1, [[5, -1, 1]], False], [1, [[5, 100, 1], [5, 200, 1]], False], [1, [5], False])
        cards = (("deal", "trade", "deal", deals, [1, [2, 3, "0-0"], ["12-4", 4]]), ("signing", "contract", "players", pairs, [7, 8]),
                 ("check", "choose", "choice", choices, [1, [[5, 250, 2]], True]))
        with patch.object(league, "simulator", side_effect=fake) as simulator:
            start = dict(name=name, revision=view["revision"])
            for question, deed, key, wrong, _ in cards:
                for action in (question, deed):
                    for bad in wrong:
                        self.post(dict(start, action=action, **{key: bad}), 409)
            for bad in (None, "7", True, -1):
                self.post(dict(start, action="shop", player=bad), 409)
            simulator.assert_not_called()
            for action in ("market", "winter"):
                self.assertEqual(self.post(dict(start, action=action))["echo"], {"do": action})
            self.assertEqual(self.post(dict(start, action="shop", player=7))["echo"], {"do": "shop", "player": 7})
            for question, deed, key, _, good in cards:
                self.assertEqual(self.post(dict(start, action=question, **{key: good}))["echo"], {"do": question, key: good})
                saved = self.post(dict(start, action=deed, **{key: good}))
                command = self.execute.call_args.args[2]
                self.assertEqual(command[:2], [deed, str(self.saves / (name + ".bbl"))])
                self.assertEqual(json.loads(command[2]), good)
                self.assertIsNone(self.session.league_jobs.reader)
                self.post(dict(start, action=question, **{key: good}), 409)
                start["revision"] = saved["revision"]

    def test_scheduled_game_and_replay_require_current_revision_and_exact_target(self):
        name = "Home"
        view = self.post(dict(action="create", name=name, seed="1"))
        start = dict(name=name, revision=view["revision"])
        for action, key, limit in (("watch", "game", 2**32), ("replay", "game", 2**32), ("box", "game", 2**32), ("day", "day", 2**16), ("season", "season", 2**16)):
            for bad in (None, 0, -1, "1", True, 1.5, limit):
                self.post(dict(start, action=action, **{key: bad}), 409)
        self.execute.assert_called_once()
        watch = dict(start, action="watch", game=100005)
        final = self.post(watch)
        self.post(watch, 409)
        self.post(dict(watch, action="replay"), 409)
        replay = dict(watch, action="replay", revision=final["revision"])
        self.assertEqual(self.post(replay)["game"], watch["game"])
        self.assertEqual(self.post(replay), self.post(replay))
        self.assertEqual(self.post(dict(replay, action="box")), {"id": watch["game"], "teams": []})
        self.assertEqual(self.post(dict(action="open", name=name)), final)
        commands = [call.args[2] for call in self.execute.call_args_list]
        self.assertEqual([c[0] for c in commands], ["create", "watch", "replay", "replay", "replay", "box", "open"])
        for command in commands[1:-1]:
            self.assertEqual(command[2:], [str(watch["game"])])

    def test_archived_viewer_has_no_league_access(self):
        src = self.tmp / "original"
        replay = make_replay(src)
        folder = app.save_game({"seed": "42", "mode": "reel"}, replay,
                               make_viewer(src, replay), "", self.tmp / "archive")
        game = dict(json.loads((folder / "game.json").read_text()), path=folder)
        self.session.open_saved(game)
        self.post({"action": "list"}, 404)
        self.post({"action": "create", "name": "League", "seed": "42"}, 404)
        self.post({"action": "replay", "name": "League", "game": 1}, 404)
        self.assertFalse(self.saves.exists())
        self.execute.assert_not_called()

    def test_only_the_current_loopback_page_can_post_json(self):
        data = {"action": "create", "name": "League", "seed": "0"}
        for headers in [
            {"Origin": None}, {"Origin": "null"}, {"Origin": "https://example.org"},
            {"Origin": "http://127.0.0.1:1"}, {"Host": "example.org"}, {"Host": "127.0.0.1:1"},
            {"Content-Type": "text/plain"}, {"Content-Type": None}, {"Transfer-Encoding": "chunked"},
        ]:
            with self.subTest(headers=headers):
                self.post(data, 403, **headers)
        self.post(data, 404, path="/league/other")
        self.assertFalse(self.saves.exists())
        self.execute.assert_not_called()

    def test_malformed_or_oversized_payloads_do_not_reach_the_simulator(self):
        valid = b'{"action":"list"}'
        for raw in [b"", b"{", b"\xff", valid.ljust(1025)]:
            with self.subTest(length=len(raw)):
                self.post(raw, 400)
        for length in ["0", "-1", "invalid"]:
            self.post(valid, 400, **{"Content-Length": length})
        for data in [None, [], 1, "create", {}, {"action": "delete"}]:
            self.post(data, 409)
        self.assertEqual(self.post(valid.ljust(1024), **{"Content-Type": "application/json; charset=utf-8"}),
                         {"saves": [], "histories": [], "points": []})
        self.execute.assert_not_called()

    def test_reject_invalid_names_seeds_and_club_ids(self):
        for name in [None, "", ".", " A", "A ", "A/B", "../other", "A.bbl", "A\n", "a" * 41]:
            with self.subTest(name=name):
                self.post({"action": "create", "name": name, "seed": "0"}, 409)
        for seed in [None, -1, True, "1.5", "1e4", "１２", str(2**64), "0" * 21]:
            with self.subTest(seed=seed):
                self.post({"action": "create", "name": "A", "seed": seed}, 409)
        self.post({"action": "open", "name": "Missing"}, 409)
        self.execute.assert_not_called()
        created = self.post({"action": "create", "name": "A", "seed": "0"})
        for club in [None, True, "2", 1.5, -1, 30]:
            with self.subTest(club=club):
                self.post({"action": "club", "name": "A", "revision": created["revision"], "club": club}, 409)
        self.execute.assert_called_once()

    def test_links_and_stray_sqlite_sidecars_cannot_be_used_as_saves(self):
        self.saves.mkdir()
        outside = self.tmp / "outside"
        outside.write_text("unchanged")
        (self.saves / "Linked.bbl").symlink_to(outside)
        (self.saves / "Alias.bbl").hardlink_to(outside)
        (self.saves / "Folder.bbl").mkdir()
        for name in ("Linked", "Alias", "Folder"):
            self.post({"action": "open", "name": name}, 409)
        for suffix in ("-journal", "-wal", "-shm"):
            with self.subTest(suffix=suffix):
                name = "League" + suffix
                file = self.saves / (name + ".bbl")
                sidecar = self.saves / (file.name + suffix)
                sidecar.touch()
                self.post({"action": "create", "name": name, "seed": "1"}, 409)
                sidecar.unlink()
                file.touch()
                sidecar.symlink_to(outside)
                self.post({"action": "open", "name": name}, 409)
        self.execute.assert_not_called()
        self.assertEqual(outside.read_text(), "unchanged")

    def test_list_only_offers_valid_save_files_in_name_order(self):
        self.saves.mkdir()
        for filename in ("Boston.bbl", "atlanta.bbl", "Trailing .bbl", ".hidden.bbl",
                         "Wrong.txt", "Unsafe.bbl", "Boston.bbl-wal"):
            (self.saves / filename).touch()
        (self.saves / "Folder.bbl").mkdir()
        (self.saves / "Link.bbl").symlink_to(self.saves / "Boston.bbl")
        (self.saves / "Unsafe.bbl-shm").symlink_to(self.tmp / "missing")
        self.assertEqual(self.post({"action": "list"}), {"saves": ["atlanta", "Boston"], "histories": [], "points": []})
        self.execute.assert_not_called()

    def test_simulator_error_releases_lock_and_keeps_local_paths_private(self):
        create = {"action": "create", "name": "League", "seed": "1"}
        self.execute.side_effect = OSError(str(self.tmp))
        error = self.post(create, 500)
        self.assertNotIn(str(self.tmp), error["error"])
        self.execute.side_effect = self.simulate
        self.assertEqual(self.post(create)["name"], create["name"])

    def test_redirected_league_directory_is_refused(self):
        outside = self.tmp / "outside"
        outside.mkdir()
        self.saves.symlink_to(outside)
        self.post({"action": "create", "name": "League", "seed": "1"}, 500)
        self.assertEqual(list(outside.iterdir()), [])
        self.execute.assert_not_called()

    def test_second_window_must_retry_after_the_other_save_finishes(self):
        self.saves.mkdir()
        with league.directory(self.saves) as folder:
            fcntl.flock(folder, fcntl.LOCK_EX)
            self.post({"action": "create", "name": "League", "seed": "1"}, 409)
            self.post({"action": "list"}, 409)
        self.execute.assert_not_called()
        self.assertEqual(self.post({"action": "list"}), {"saves": [], "histories": [], "points": []})
        self.post({"action": "create", "name": "League", "seed": "1"})
        self.execute.assert_called_once()


class LeagueShutdown(unittest.TestCase):
    """Use the real HTTP handler with a fake Cargo and a gated SQLite writer."""

    def setUp(self):
        self.tmp = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.state = self.tmp / "3d-baseball"
        self.saves = self.state / "threejs-leagues"
        self.saves.mkdir(parents=True)
        self.file = self.saves / "Test.bbl"
        with closing(sqlite3.connect(self.file)) as db:
            db.execute("PRAGMA journal_mode=WAL")
            db.execute("CREATE TABLE days(day INTEGER)")
        self.env = dict(os.environ, HOME=str(self.tmp), XDG_STATE_HOME=str(self.tmp),
                        PATH=str(self.tmp) + os.pathsep + os.environ["PATH"])
        cargo = self.tmp / "cargo"
        cargo.write_text("""#!/usr/bin/python3
import json, os, signal, sqlite3, sys, time
from pathlib import Path

action, file, day = sys.argv[-3:]
assert action == 'day'
signal.signal(signal.SIGTERM, signal.SIG_IGN)
parent = os.getpid()
if os.fork():
    if os.getenv('EXIT_EARLY'):
        os._exit(0)
    os.wait()
    print(json.dumps({'day': int(day)}))
else:
    db = sqlite3.connect(file)
    db.execute('INSERT INTO days VALUES (?)', (day,))
    root = Path.home()
    (root / 'starting').write_text(f'{parent} {os.getpid()}')
    (root / 'starting').rename(root / 'ready')
    for _ in range(1000):
        if (root / 'commit').exists():
            db.commit()
            break
        time.sleep(0.01)
""")
        cargo.chmod(0o700)

    def session(self):
        self.enterContext(patch.object(app, "STATE", self.state))
        self.enterContext(patch.object(app, "tool_env", return_value=self.env))
        session = app.Session(open_browser=False)
        self.addCleanup(session.stop)
        session.serve(self.tmp)
        return session

    def post_day(self, url):
        host = url.removeprefix("http://").rstrip("/")
        client = http.client.HTTPConnection(host, timeout=5)
        self.addCleanup(client.close)
        key = "a" * 32
        info = http.client.HTTPConnection(host, timeout=5)
        headers = {"Origin": url.rstrip("/"), "Content-Type": "application/json", "X-Game-Window": key}
        info.request("POST", "/control", json.dumps(dict(action="check")), headers)
        window = json.load(info.getresponse())["window"]
        info.request("POST", "/control", json.dumps(dict(action="join", window=window)), headers)
        self.assertTrue(json.load(info.getresponse())["owner"])
        info.close()
        body = dict(action="day", name="Test", revision=str(self.file.stat().st_mtime_ns), day=1)
        client.request("POST", "/league", json.dumps(body), headers)
        return client

    def wait_for_writer(self):
        ready = self.tmp / "ready"
        for _ in range(500):
            if ready.exists():
                return [int(pid) for pid in ready.read_text().split()]
            time.sleep(0.01)
        self.fail("Fake Cargo child never reached the commit gate")

    def days(self):
        with closing(sqlite3.connect(self.file, timeout=1)) as db:
            self.assertEqual(db.execute("PRAGMA integrity_check").fetchone(), ("ok",))
            return db.execute("SELECT day FROM days").fetchall()

    def check_stopped(self, pids):
        (self.tmp / "commit").touch()
        for pid in pids:
            try:
                self.assertEqual(Path(f"/proc/{pid}/stat").read_text().split()[2], "Z")
            except FileNotFoundError:
                pass
        with league.directory(self.saves) as folder:
            fcntl.flock(folder, fcntl.LOCK_EX | fcntl.LOCK_NB)
        self.assertEqual(self.days(), [])

    def test_stop_before_commit_kills_the_writer_and_allows_a_normal_retry(self):
        session = self.session()
        self.post_day(session.url)
        pids = self.wait_for_writer()
        session.stop()
        self.check_stopped(pids)
        with self.post_day(self.session().url).getresponse() as response:
            self.assertEqual(response.status, 200)
            self.assertEqual(json.load(response)["day"], 1)
        self.assertEqual(self.days(), [(1,)])

    def test_cli_termination_stops_the_writer_even_after_cargo_exits(self):
        script = """
import threejs_launcher as app
app.Session.new_game = lambda self, *args: self.serve(app.STATE)
raise SystemExit(app.main_cli(['--serve', '42', '--no-update']))
"""
        with subprocess.Popen([sys.executable, "-c", script], cwd=app.ROOT / "bin",
                              env=dict(self.env, EXIT_EARLY="1"), stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True) as launcher:
            try:
                url = launcher.stdout.readline().removeprefix("URL ").strip()
                self.post_day(url)
                pids = self.wait_for_writer()
                launcher.terminate()
                self.assertEqual(launcher.wait(timeout=5), 0)
                self.check_stopped(pids)
            finally:
                if launcher.poll() is None:
                    launcher.kill()

    def test_stop_during_spawn_cannot_miss_an_unregistered_child(self):
        session = self.session()
        starting, resume = Event(), Event()
        popen = subprocess.Popen

        def spawn(*args, **kwargs):
            process = popen(*args, **kwargs)
            starting.set()
            resume.wait(5)
            return process

        with patch.object(league.subprocess, "Popen", spawn), ThreadPoolExecutor(1) as pool:
            self.post_day(session.url)
            self.assertTrue(starting.wait(5))
            pids = self.wait_for_writer()
            stop = pool.submit(session.stop)
            self.assertTrue(session.cancelled.wait(5))
            resume.set()
            stop.result(timeout=5)
        self.check_stopped(pids)

    def test_shutdown_closes_admission_even_for_a_request_about_to_spawn(self):
        session = self.session()
        entered, resume = Event(), Event()
        execute = league.execute

        def delayed(*args):
            entered.set()
            resume.wait(5)
            return execute(*args)

        with patch.object(league, "execute", delayed), patch.object(league.subprocess, "Popen") as spawn:
            client = self.post_day(session.url)
            self.assertTrue(entered.wait(5))
            session.cancel()
            with self.assertRaises(OSError):
                session.league_jobs.request(self.saves, app.ROOT, self.env, {"action": "list"})
            resume.set()
            session.stop()
            spawn.assert_not_called()
            with client.getresponse() as response:
                self.assertEqual(response.status, 500)
        self.assertEqual(self.days(), [])


if __name__ == "__main__":
    unittest.main()
