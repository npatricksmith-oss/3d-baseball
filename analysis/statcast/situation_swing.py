"""How MLB hitters change their swing with the runners and the outs, for the same hitter at the same
kind of pitch in the same place and the same kind of count
(docs/calibration/2026-12-26-hitting-for-the-runners.md).

  python3 -I analysis/statcast/situation_swing.py DATA

DATA: a folder with whole days of Statcast pitches (`sc_*.csv`, fetched as in README.md here).
Needs pandas.

The method is that of count_swing.py, with one more key in each cell: two strikes, ahead, or
another count. Each base-out state is compared with the bases empty. The direction of the bat and
of the ball is positive toward the opposite field (right field for a right-handed hitter). The
number after each difference is its standard error.
"""
import glob
import os
import sys

import numpy as np
import pandas as pd

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from count_swing import DEPTH, SWINGS, USE, same_hitter  # noqa: E402

MORE = ["on_1b", "on_2b", "on_3b", "outs_when_up", "attack_direction", "hc_x", "hc_y", "bb_type"]
SHOW = {"bat_speed": "speed, mph", DEPTH: "depth, in", "attack_angle": "attack, deg",
        "attack_direction": "bat to oppo, deg", "whiff": "whiffs, pts", "oppo": "ball to oppo, deg",
        "ground": "grounders, pts"}


def load(folder):
    files = sorted(glob.glob(os.path.join(folder, "sc_*.csv")))
    if not files:
        sys.exit(f"no sc_*.csv in {folder}")
    d = pd.concat(pd.read_csv(f, usecols=USE + MORE, encoding="utf-8-sig") for f in files)
    d = d[(d.game_type == "R") & d.description.isin(SWINGS) & (d.bat_speed > 50)].reset_index(drop=True)
    side = np.where(d.stand == "R", 1, -1)
    d["px"] = d.plate_x * side
    d["fast"] = d.pitch_type.isin(["FF", "SI", "FC"])
    d["whiff"] = d.description.str.startswith("swinging_strike") * 100.0
    in_play = d.bb_type.notna()
    d["oppo"] = np.where(in_play, side * np.degrees(np.arctan2(d.hc_x - 125.42, 198.27 - d.hc_y)), np.nan)
    d["ground"] = np.where(in_play, (d.bb_type == "ground_ball") * 100.0, np.nan)
    return d


def compare(d, cell, a, b, key):
    """The mean of group a less that of group b inside the cells, and its standard error."""
    ok = d[key].notna()
    a, b = [d.loc[g & ok, key].groupby(cell[g & ok]).agg(["mean", "size"]) for g in (a, b)]
    both = a.join(b, how="inner", lsuffix="_a", rsuffix="_b")
    w = both.size_a * both.size_b / (both.size_a + both.size_b)
    spread = (d[key] - d.groupby(cell)[key].transform("mean")).std()
    return np.average(both.mean_a - both.mean_b, weights=w), spread / np.sqrt(w.sum())


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    d = load(sys.argv[1])
    two = d.strikes == 2
    ahead = ~two & (d.balls - d.strikes >= 2)
    cell = same_hitter(d) + np.where(two, "t", np.where(ahead, "a", "e"))
    first, second, third = [d[c].notna() for c in ("on_1b", "on_2b", "on_3b")]
    outs = d.outs_when_up
    empty = ~(first | second | third)
    states = {
        "second, 0 out": ~first & second & ~third & (outs == 0),
        "second, 1 out": ~first & second & ~third & (outs == 1),
        "second, 2 out": ~first & second & ~third & (outs == 2),
        "1st+2nd, 0 out": first & second & ~third & (outs == 0),
        "first, 0 out": first & ~second & ~third & (outs == 0),
        "first, 1 out": first & ~second & ~third & (outs == 1),
        "first, 2 out": first & ~second & ~third & (outs == 2),
        "third, 0-1 out": third & (outs < 2),
        "third, 2 out": third & (outs == 2),
    }
    for stand in "RL":
        mine = d.stand == stand
        print(f"\nbats {stand}, {int((mine & empty).sum())} swings with the bases empty")
        print(f"{'':16}{'swings':>7}" + "".join(f"{name:>19}" for name in SHOW.values()))
        for name, state in states.items():
            row = [compare(d, cell, state & mine, empty & mine, key) for key in SHOW]
            print(f"{name:16}{int((state & mine).sum()):7d}" + "".join(f"{m:+12.2f} ({e:.2f})" for m, e in row))


if __name__ == "__main__":
    main()
