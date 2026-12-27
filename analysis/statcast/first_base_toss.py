#!/usr/bin/env python3
"""How hard MLB's first basemen throw to the man who covers first on a ground ball.

    python3 -I analysis/statcast/first_base_toss.py CACHE [--games 800] [--sim sim.csv]

CACHE and the sources are those of `throw_speeds.py` (Savant's tracked throws of 2024, joined
by play id with the Stats API's play-by-play). Used are the first baseman's throws that gave an
out at first with his assist, not in double plays. The published hit spots are too near the
line and too shallow on this side of the field, so they are corrected first
(`hit_spot_check.py`, docs/calibration/2026-12-26-on-his-way-to-first.md section 2).

`--sim` takes the CSV of the game's probe (`cargo run --release -p bb_game --example
throw_speeds -- 60 1000 > sim.csv`) and prints the same table for it.
"""
import argparse
import csv
import math
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import throw_speeds  # noqa: E402

BANDS = ((0, 6), (6, 8), (8, 10), (10, 12), (12, 14), (14, 16), (16, 20), (20, 40))
DEPTH_M = 4.2


def tracked_angle(published):
    """The tracked direction of a ball from its published one, degrees (+ = right)."""
    if published <= -20:
        return published + 1.5
    return published - min(7.5, max(1.5, 1.5 + (published + 20) * 0.15))


def length_m(x, y):
    angle = math.radians(tracked_angle(math.degrees(math.atan2(x, y))))
    depth = math.hypot(x, y) + DEPTH_M
    return math.dist((depth * math.sin(angle), depth * math.cos(angle)), throw_speeds.BASES[1])


def table(name, throws):
    print(f"{name}: {len(throws)} throws; mph, 10th 25th 50th 75th 90th of a hundred")
    for low, high in BANDS:
        mph = sorted(v for d, v in throws if low <= d < high)
        if len(mph) >= 5:
            cut = [mph[int(p * (len(mph) - 1))] for p in (0.1, 0.25, 0.5, 0.75, 0.9)]
            hard = sum(v >= 45 for v in mph) / len(mph)
            print(f"  {low:2}-{high:2} m {len(mph):4}  ", *(f"{v:3.0f}" for v in cut), f"  45 and up: {hard:.0%}")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("cache", type=pathlib.Path)
    args.add_argument("--games", type=int, default=800)
    args.add_argument("--sim", type=pathlib.Path)
    args = args.parse_args()
    plays, top = throw_speeds.tracked(args.cache, throw_speeds.leaderboard(args.cache))
    rows = throw_speeds.play_rows(args.cache, plays, top, args.games)
    table("MLB 2024", [
        (length_m(*r["at"]), r["mph"])
        for r in rows
        if r["pos"] == 3 and r["ground"] and (3, "1") in r["assists"] and r["event"] != "Grounded Into DP"
    ])
    if args.sim:
        with args.sim.open() as lines:
            table("Game", [
                (float(r["length_m"]), float(r["mph"]))
                for r in csv.DictReader(lines)
                if r["pos"] == "3" and r["first"] == "1" and float(r["la_deg"]) < 10 and r["out_base"] == "1"
            ])


if __name__ == "__main__":
    main()
