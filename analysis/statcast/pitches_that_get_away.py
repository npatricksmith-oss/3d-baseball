"""Pitches that get away from big-league catchers, and the runners who go on them (issue #491).

Usage: python3 -I analysis/statcast/pitches_that_get_away.py <pbp dir> [<file for loose_pitch_fit>]

<pbp dir>: play-by-play files of the MLB Stats API, one <game id>.json for each game,
  https://statsapi.mlb.com/api/v1/game/<game id>/playByPlay

The tables:
  1. wild pitches and passed balls in a team's game, and which way runners went on them;
  2. where all pitches cross or would cross the front of the plate: the tails;
  3. pitches that were not hit, with men on: how often a runner advanced on them, by where the
     ball bounced or crossed;
  4. what the scorer called them, by where they came to the catcher.
With a second argument it also writes the pitches of table 3 for the example `loose_pitch_fit`:
the men on base, the bases somebody left on the pitch, and the tracked path (feet).
"""
import collections
import glob
import json
import math
import os
import sys

FRONT_Y = 17 / 12  # the front of the plate, ft
TAKEN = set("BCSWM") | {"*B"}  # balls, called strikes and misses
WILD = {"wild_pitch", "passed_ball"}


def scored_as(runner):
    d = runner["details"]
    text = f"{d.get('eventType')} {d.get('movementReason')}".lower()
    return "WP" if "wild" in text else "PB" if "passed" in text else None


def pitches(path):
    """Each tracked pitch of a game: men on, call, path, and the runners' moves on it."""
    game = json.load(open(path))
    half, bases = None, set()
    for play in game.get("allPlays", []):
        about = play["about"]
        if (about["inning"], about.get("isTopInning")) != half:
            half = about["inning"], about.get("isTopInning")
            bases = {2} if about["inning"] >= 10 else set()
        events = play["playEvents"]
        thrown = [e["index"] for e in events if e.get("isPitch")]
        action = {e["index"]: e["details"].get("eventType") for e in events if e["type"] == "action"}
        moves = collections.defaultdict(list)
        for r in play["runners"]:
            at = r["details"].get("playIndex")
            # A wild pitch is an event of its own, after its pitch.
            if action.get(at) in WILD | {"other_out"} and any(k < at for k in thrown):
                at = max(k for k in thrown if k < at)
            moves[at].append(r)
        for e in events:
            here = moves[e["index"]]
            c = e.get("pitchData", {}).get("coordinates", {})
            if e.get("isPitch") and "vZ0" in c and "pX" in c:
                code = e["details"].get("call", {}).get("code") or e["details"].get("code")
                yield sorted(bases), code, c, [(scored_as(r), r["movement"]) for r in here if scored_as(r)]
            for r in here:
                start = r["movement"]["start"]
                if start in ("1B", "2B", "3B"):
                    bases.discard(int(start[0]))
            for r in here:
                end = r["movement"]["end"]
                if end in ("1B", "2B", "3B") and not r["movement"].get("isOut"):
                    bases.add(int(end[0]))
        after = play["matchup"]
        bases = {b for b, k in ((1, "postOnFirst"), (2, "postOnSecond"), (3, "postOnThird")) if after.get(k)}


def bounce(c):
    """Where the ball meets the ground, ft: along the field and to the side."""
    a, b, h = c["aZ"] / 2, c["vZ0"], c["z0"] - 0.12
    t = (-b - math.sqrt(b * b - 4 * a * h)) / (2 * a)
    return c["y0"] + c["vY0"] * t + c["aY"] / 2 * t * t, c["x0"] + c["vX0"] * t + c["aX"] / 2 * t * t


def place(c):
    y, x = bounce(c)
    if y > FRONT_Y:
        ahead = y - FRONT_Y
        return f"dirt, {'0-2' if ahead < 2 else '2-4' if ahead < 4 else 'over 4'} ft in front", abs(x)
    if y > -0.6:
        return "dirt at the plate", abs(c["pX"])
    return "air, " + ("high" if c["pZ"] > 4.8 else "low" if c["pZ"] < 1.2 else "middle"), abs(c["pX"])


def main(folder, out=None):
    files = sorted(glob.glob(os.path.join(folder, "*.json")))
    rows = [p for f in files for p in pitches(f)]
    team_games = 2 * len(files)
    print(f"{len(files)} games, {len(rows)} tracked pitches")

    print("\n1. In a team's game")
    calls = collections.Counter(moves[0][0] for *_, moves in rows if moves)
    print("  ", ", ".join(f"{k} {n / team_games:.3f}" for k, n in sorted(calls.items())))
    ways = collections.Counter((m["start"], "out" if m.get("isOut") else m["end"]) for *_, moves in rows for _, m in moves)
    for (a, b), n in ways.most_common(8):
        print(f"   {a} to {b}: {n / team_games:.3f}")

    print("\n2. Share of all pitches, %")
    n = len(rows) / 100
    for text, test in (
        ("below the ground", lambda c: c["pZ"] < 0),
        ("above 4.5 ft", lambda c: c["pZ"] > 4.5),
        ("more than 2 ft to the side", lambda c: abs(c["pX"]) > 2),
        ("in the zone", lambda c: abs(c["pX"]) < 0.83 and 1.55 < c["pZ"] < 3.45),
    ):
        print(f"   {text}: {sum(test(c) for _, _, c, _ in rows) / n:.2f}")

    taken = [r for r in rows if r[0] and r[1] in TAKEN]
    print(f"\n3. {len(taken)} pitches not hit, with men on: pitches, somebody advanced, %")
    table = collections.defaultdict(lambda: [0, 0])
    for _, _, c, moves in taken:
        where, side = place(c)
        cell = table[where, min(3, int(side))]
        cell[0] += 1
        cell[1] += bool(moves)
    for (where, side), (k, went) in sorted(table.items()):
        print(f"   {where:26} {side} ft to the side {k:6} {went:4} {100 * went / k:6.2f}")

    print("\n4. The scorer's word: wild pitch, passed ball")
    word = collections.defaultdict(collections.Counter)
    for _, _, c, moves in taken:
        if moves:
            easy = bounce(c)[0] < -0.6 and abs(c["pX"]) < 1.64 and 1.2 < c["pZ"] < 4
            word["in the air near the middle" if easy else "elsewhere"][moves[0][0]] += 1
    for k, v in word.items():
        print(f"   {k}: {v['WP']}, {v['PB']}")

    if out:
        with open(out, "w") as f:
            for on, _, c, moves in taken:
                left = "".join(sorted({m["start"][0] for _, m in moves if m["start"] and not m.get("isOut")}))
                path = " ".join(str(c[k]) for k in ("x0", "y0", "z0", "vX0", "vY0", "vZ0", "aX", "aY", "aZ"))
                print("".join(str(b) if b in on else "-" for b in (1, 2, 3)), left or "-", path, file=f)


main(*sys.argv[1:])
