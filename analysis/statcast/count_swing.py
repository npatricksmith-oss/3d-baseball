"""How MLB hitters change their swing with the count, for the same hitter at pitches in the same
place (docs/calibration/2026-12-26-count-swing.md). The sim's side is
`cargo run --release -p bb_game --example count_swing_probe`.

  python3 -I analysis/statcast/count_swing.py DATA

DATA: a folder with whole days of Statcast pitches (`sc_*.csv`, fetched as in README.md here), or
one pickle of them. Needs pandas.

Every swing of a regular-season game with a bat speed over 50 mph goes into a cell: the hitter,
fastball or other pitch, four columns by four rows of the zone (columns mirrored for left-handed
hitters). Two groups of counts are compared inside each cell. A cell with nA and nB swings has the
weight nA nB / (nA + nB). Then the same swings go into the 13 cells of the sim's probe, once as the
probe has them (the place only) and once with fastballs and other pitches apart. This shows how much
of a difference comes from the pitches that hitters see in each count.
"""
import glob
import os
import sys

import numpy as np
import pandas as pd

DEPTH = "intercept_ball_minus_batter_pos_y_inches"
SWINGS = ["swinging_strike", "swinging_strike_blocked", "foul", "foul_tip", "hit_into_play"]
USE = ["game_type", "game_date", "batter", "stand", "description", "pitch_type", "balls", "strikes", "plate_x",
       "plate_z", "sz_top", "sz_bot", "bat_speed", "attack_angle", DEPTH]
SHOW = {"bat_speed": "bat speed, mph", DEPTH: "contact depth, in", "attack_angle": "attack angle, deg",
        "whiff": "whiffs, points"}


def load(path):
    if os.path.isdir(path):
        files = sorted(glob.glob(os.path.join(path, "sc_*.csv")))
        if not files:
            sys.exit(f"no sc_*.csv in {path}")
        d = pd.concat(pd.read_csv(f, usecols=USE, encoding="utf-8-sig") for f in files)
        print(f"{d.game_date.nunique()} days")
    else:
        d = pd.read_pickle(path)
    s = d[(d.game_type == "R") & d.description.isin(SWINGS) & (d.bat_speed > 50)].reset_index(drop=True)
    s["whiff"] = s.description.str.startswith("swinging_strike") * 100.0
    s["px"] = np.where(s.stand == "R", s.plate_x, -s.plate_x)
    s["fast"] = s.pitch_type.isin(["FF", "SI", "FC"])
    return s


def same_hitter(s):
    """The hitter, the kind of pitch and the place."""
    fast = s.fast.map({True: "F", False: "B"})
    column = pd.cut(s.px, [-9, -0.5, 0, 0.5, 9]).cat.codes.astype(str)
    row = pd.cut(s.plate_z, [-9, 2, 2.6, 3.2, 9]).cat.codes.astype(str)
    return s.batter.astype(str) + fast + "_" + column + row


def compare(s, cell, a, b):
    """The mean of group a less that of group b, inside the cells."""
    a, b = s[a].groupby(cell[a]), s[b].groupby(cell[b])
    na, nb = a.size().align(b.size(), "inner")
    w = na * nb / (na + nb)
    diff = a[list(SHOW)].mean().loc[w.index] - b[list(SHOW)].mean().loc[w.index]
    return pd.Series({k: np.average(diff[k][ok], weights=w[ok]) for k in SHOW for ok in [diff[k].notna()]})


def probe_cells(s):
    """The cells of the sim's probe: nine in the zone and four around it."""
    u = s.px / (17 / 24)
    v = 2 * (s.plate_z - s.sz_bot) / (s.sz_top - s.sz_bot) - 1

    def third(w):
        return np.where(w < -1 / 3, 0, np.where(w <= 1 / 3, 1, 2))

    inside = (u.abs() <= 1) & (v.abs() <= 1)
    side = u.abs() > v.abs()
    return pd.Series(np.where(inside, 3 * third(v) + third(u), np.where(side, 9 + (u > 0), 11 + (v > 0))), s.index)


def as_probe(s, cell, groups):
    """Each group's mean with the same weight for each cell, less that of the last group."""
    n = s.groupby(cell).size()
    means = [(s[g].groupby(cell[g])[list(SHOW)].mean().mul(n, axis=0)).sum() / n.sum() for g in groups]
    return [m - means[-1] for m in means[:-1]]


def table(title, columns):
    print(f"\n{title}")
    print(f"{'':20}" + "".join(f"{name:>26}" for name, _ in columns))
    for key, name in SHOW.items():
        print(f"{name:20}" + "".join(f"{d[key]:26.2f}" for _, d in columns))


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    s = load(sys.argv[1])
    two = s.strikes == 2
    ahead = ~two & (s.balls - s.strikes >= 2)
    even = ~two & ~ahead
    print(f"{len(s)} swings")
    for name, g in [("two strikes", two), ("ahead (2-0, 3-0, 3-1)", ahead), ("other counts", even)]:
        print(f"  {name:22} {g.sum():6d}, {100 * g.mean():4.1f}%, bat speed {s.bat_speed[g].mean():.1f} mph as it is, "
              f"{100 * s.fast[g].mean():.0f}% at fastballs")
    cell = same_hitter(s)
    table("same hitter, same kind of pitch, same place", [
        ("2 strikes - all others", compare(s, cell, two, ~two)),
        ("2 strikes - other counts", compare(s, cell, two, even)),
        ("ahead - other counts", compare(s, cell, ahead, even)),
    ])
    if "sz_top" in s:
        place = probe_cells(s)
        for title, cell in [("same place only, as the sim's probe", place),
                            ("same place and same kind of pitch, any hitter", place + 13 * s.fast)]:
            two_even, ahead_even = as_probe(s, cell, [two, ahead, even])
            table(title, [("2 strikes - other counts", two_even), ("ahead - other counts", ahead_even)])


if __name__ == "__main__":
    main()
