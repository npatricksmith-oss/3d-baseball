#!/usr/bin/env python3
"""How high infielders let their throws to first go, and how such throws curve and drop.

    python3 analysis/statcast/arm_slot.py 2024 --cache DIR [--sim CSV]

Source: the paths that Baseball Savant's First Base Receiving service fits to each throw (see
throws_to_first.py, which shares the cache). Each path is a parabola in all three directions, so
it gives where the ball left the hand and one acceleration: across its way (+ to the right) and up.
The two hold gravity, drag and spin. `--sim`: the CSV of bb_game's first_throw_probe, for the
game's release heights.
"""

import argparse
import csv
import math
import pathlib
import statistics

from throws_to_first import FT, POSITIONS, throws

HEIGHTS = [0.6, 1.1, 1.3, 1.5, 1.7, 1.9, 2.4]
LENGTHS = [12, 18, 20, 22, 24, 26, 28, 32, 40]


def path(x):
    """One throw: length and height at the release (m), speed, and how it is pushed (m/s²)."""
    t = x["intercept_ball_was_released_time"]
    a, b, c = ([x[f"quadratic_{axis}_{k}"] for axis in "xyz"] for k in "abc")
    if t is None or None in a + b + c:
        return None
    at = [FT * (p * t * t + q * t + r) for p, q, r in zip(a, b, c)]
    v = [FT * (2 * p * t + q) for p, q in zip(a, b)]
    push = [2 * FT * p for p in a]
    flat = math.hypot(v[0], v[1])
    return {
        "pos": x["throw_pos_id"],
        "length": math.hypot(x["bag_x"] * FT - at[0], x["bag_y"] * FT - at[1]),
        "z": at[2],
        "speed": math.hypot(*v),
        "side": (push[0] * v[1] - push[1] * v[0]) / flat,
        "up": push[2],
    }


def tenths(found):
    return statistics.quantiles(found, n=10) if len(found) > 1 else [math.nan] * 9


def heights(name, found):
    print(f"\n{name}: release height of throws over 15 m, m (10th, 50th, 90th percentile)")
    for pos, at in POSITIONS.items():
        z = [x["z"] for x in found if x["pos"] == pos and x["length"] > 15]
        q = tenths(z)
        print(f"  {at}  {q[0]:.2f}  {q[4]:.2f}  {q[8]:.2f}   {len(z)} throws")


def pushed(title, found, key, edges):
    print(f"\n{title:16}{'throws':>8}{'speed':>8}{'side':>8}{'up':>8}")
    for lo, hi in zip(edges, edges[1:]):
        of = [x for x in found if lo <= x[key] < hi]
        if of:
            middle = [statistics.median(x[k] for x in of) for k in ("speed", "side", "up")]
            print(f"{lo:>6} to {hi:<6}{len(of):8}" + "".join(f"{m:8.2f}" for m in middle))


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("season", type=int)
    ask.add_argument("--cache", type=pathlib.Path, required=True)
    ask.add_argument("--sim", type=pathlib.Path)
    args = ask.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    found = [p for _, x in throws(args.season, args.cache) if (p := path(x))]
    heights(f"MLB {args.season}", found)
    pushed("Height, over 25 m", [x for x in found if 25 <= x["length"] < 45], "z", HEIGHTS)
    pushed("Length", found, "length", LENGTHS)
    if args.sim:
        with args.sim.open() as f:
            rows = [
                {"pos": int(x["pos"]), "length": float(x["length"]), "z": float(x["release"])}
                for x in csv.DictReader(f)
            ]
        heights("The game", rows)


if __name__ == "__main__":
    main()
