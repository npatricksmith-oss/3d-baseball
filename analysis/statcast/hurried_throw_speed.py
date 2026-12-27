#!/usr/bin/env python3
"""How much speed an infielder's throw to first loses when he has to hurry.

    python3 analysis/statcast/hurried_throw_speed.py 2024 --cache DIR [--sim CSV]

Each throw is divided by what its length asks for (the game's own curve, which throw_speeds.py
measured) and then by its thrower's own middle throw with 0.3 to 0.8 s to spare. So a man with a
strong arm, or one who fields deep, does not move the table. Source and cache: see
throws_to_first.py. `--sim`: the CSV of bb_game's first_throw_probe.
"""

import argparse
import collections
import csv
import pathlib
import statistics

from arm_slot import path
from throws_to_first import POSITIONS, throws

# INFIELD_TO_FIRST in bb_agents/src/throwing.rs: (length m, share of his arm).
SHARE = [(5, 0.76), (10, 0.80), (14, 0.83), (18, 0.86), (22.5, 0.90), (27.5, 0.925)]
SHARE += [(32.5, 0.957), (37.5, 0.976), (50, 1.0), (99, 1.0)]
# Time to spare at first, s. Savant counts no more than 0.8.
SPARE = [-2.0, -0.2, 0.0, 0.1, 0.2, 0.3, 0.5, 3.0]
AT_EASE = (0.3, 0.8)
FEWEST = 15


def share(length):
    for (a, low), (b, high) in zip(SHARE, SHARE[1:]):
        if length <= b:
            return low + (high - low) * max(0, length - a) / (b - a)
    return 1.0


def tracked(season, folder):
    for man, x in throws(season, folder):
        p = path(x)
        if p and x["bin_time_X10"] is not None and p["speed"] > 20:
            yield {**p, "man": man, "spare": x["bin_time_X10"] / 10}


def played(file):
    with file.open() as f:
        for x in csv.DictReader(f):
            if int(x["pos"]) in POSITIONS and float(x["speed"]) > 20:
                yield {
                    "pos": int(x["pos"]),
                    "man": x["pos"],
                    "length": float(x["length"]),
                    "speed": float(x["speed"]),
                    "spare": float(x["margin"]),
                }


def table(name, found):
    men = collections.defaultdict(list)
    for x in found:
        if 15 < x["length"] < 55:
            men[x["man"], x["pos"]].append({**x, "pace": x["speed"] / share(x["length"])})
    each = []
    for of in men.values():
        own = [x["pace"] for x in of if AT_EASE[0] <= x["spare"] <= AT_EASE[1]]
        if len(own) >= FEWEST:
            normal = statistics.median(own)
            each += [{**x, "part": x["pace"] / normal} for x in of]
    print(f"\n{name}: speed as a part of the man's own normal ({len(each)} throws)")
    print(f"{'to spare, s':14}" + "".join(f"{at:>16}" for at in POSITIONS.values()))
    for lo, hi in zip(SPARE, SPARE[1:]):
        row = f"{lo:5.1f} to {hi:3.1f}  "
        for pos in POSITIONS:
            of = [x["part"] for x in each if x["pos"] == pos and lo <= x["spare"] < hi]
            middle = f"{statistics.median(of):.3f}" if len(of) >= FEWEST else "-"
            row += f"{middle:>8} ({len(of):5})"
        print(row)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("season", type=int)
    ask.add_argument("--cache", type=pathlib.Path, required=True)
    ask.add_argument("--sim", type=pathlib.Path)
    args = ask.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    table(f"MLB {args.season}", tracked(args.season, args.cache))
    if args.sim:
        table("The game", played(args.sim))


if __name__ == "__main__":
    main()
