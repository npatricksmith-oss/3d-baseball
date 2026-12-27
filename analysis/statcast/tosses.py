#!/usr/bin/env python3
"""How MLB's infielders choose between a toss and a throw on short feeds, and how hard they are.

    python3 -I analysis/statcast/tosses.py CACHE [--games 800] [--sim sim.csv]

CACHE and the sources are those of `throw_speeds.py` (Savant's tracked throws of 2024, joined
by play id with the Stats API's play-by-play). Used are ground balls with the thrower's assist on
an out: the first baseman's throws to first (no double plays), and the second baseman's and the
shortstop's to second. The published hit spots are too near the line and too shallow, so they are
corrected first (`hit_spot_check.py`, docs/calibration/2026-12-26-on-his-way-to-first.md
section 2). A throw under 45 mph counts as a toss. The last line of each table tells how much
the thrower's own arm matters for his tosses (correlation).

`--sim` takes the CSV of the game's probe (`cargo run --release -p bb_game --example
throw_speeds -- 200 1000 > sim.csv`) and prints the same tables for it.
"""
import argparse
import csv
import math
import pathlib
import statistics
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import throw_speeds  # noqa: E402

TOSS_MPH = 45
BANDS = ((0, 6), (6, 8), (8, 10), (10, 12), (12, 14), (14, 16), (16, 20), (20, 40))
DEPTH_M = 4.2
FEEDS = {"1B to first": (3, 1), "2B to second": (4, 2), "SS to second": (6, 2)}


def tracked_angle(published):
    """The tracked direction of a ball from its published one, degrees (+ = right)."""
    if published <= -20:
        return published + 1.5
    return published - min(7.5, max(1.5, 1.5 + (published + 20) * 0.15))


def length_m(at, base):
    x, y = at
    angle = math.radians(tracked_angle(math.degrees(math.atan2(x, y))))
    depth = math.hypot(x, y) + DEPTH_M
    return math.dist((depth * math.sin(angle), depth * math.cos(angle)), throw_speeds.BASES[base])


def cuts(mph):
    mph = sorted(mph)
    return " ".join(f"{mph[int(p * (len(mph) - 1))]:3.0f}" for p in (0.1, 0.25, 0.5, 0.75, 0.9))


def table(name, throws):
    """`throws`: (length, mph, the thrower's arm strength or None)."""
    soft = [t for t in throws if t[1] < TOSS_MPH]
    if not soft:
        return
    print(f"{name}: {len(throws)} throws, {len(soft)} tosses at {cuts(t[1] for t in soft)} mph (10th to 90th)")
    for low, high in BANDS:
        mph = [t[1] for t in throws if low <= t[0] < high]
        if len(mph) >= 8:
            tosses = sum(v < TOSS_MPH for v in mph) / len(mph)
            print(f"  {low:2}-{high:2} m {len(mph):4}  tosses {tosses:4.0%}  all {cuts(mph)} mph")
    if soft[0][2]:
        print(f"  arm and toss speed: r = {statistics.correlation([t[2] for t in soft], [t[1] for t in soft]):+.2f}")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("cache", type=pathlib.Path)
    args.add_argument("--games", type=int, default=800)
    args.add_argument("--sim", type=pathlib.Path)
    args = args.parse_args()
    plays, top = throw_speeds.tracked(args.cache, throw_speeds.leaderboard(args.cache))
    rows = throw_speeds.play_rows(args.cache, plays, top, args.games)
    for name, (pos, base) in FEEDS.items():
        table(f"MLB 2024, {name}", [
            (length_m(r["at"], base), r["mph"], r["mph"] / r["share"])
            for r in rows
            if r["pos"] == pos and r["ground"] and (pos, str(base)) in r["assists"]
            and (base == 2 or r["event"] != "Grounded Into DP")
        ])
    if args.sim:
        with args.sim.open() as lines:
            game = [r for r in csv.DictReader(lines) if r["first"] == "1" and float(r["la_deg"]) < 10]
        for name, (pos, base) in FEEDS.items():
            table(f"Game, {name}", [
                (float(r["length_m"]), float(r["mph"]), None)
                for r in game
                if r["pos"] == str(pos) and r["out_base"] == str(base)
            ])


if __name__ == "__main__":
    main()
