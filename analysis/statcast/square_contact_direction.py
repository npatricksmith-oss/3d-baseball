#!/usr/bin/env python3
"""Where the best-hit major-league balls go against the swing's reported direction.

A ball that is hit squarely leaves close to the way the bat's face points. So the direction
of the best-hit balls, less the direction Statcast reports for the swing (`attack_direction`),
says how much farther round the bat is at contact than the report. The sim's `contact_round`
(agent-models 3.6) is fitted to this; `foul_diag` prints the same numbers for the sim.

"Best-hit" is Statcast's squared-up share: exit speed / (1.23 bat speed + 0.2116 release
speed). Balls in play with launch angle -5 to 30 degrees and a swing within 10 degrees of
straightaway. Directions are pull-positive. The second table gives the direction at a
batter's usual contact depth by launch angle, and the scatter that is left.

Needs numpy. Usage: python3 -I analysis/statcast/square_contact_direction.py <folder of day CSVs>
(the twelve 2025 dates of docs/calibration/2026-11-14-collision-targets.md section 1).
"""
import csv
import glob
import math
import sys

import numpy as np


def load(folder):
    rows = []
    for name in sorted(glob.glob(f"{folder}/sc_*.csv")):
        with open(name, encoding="utf-8-sig") as f:
            for r in csv.DictReader(f):
                if not r["description"].startswith("hit_into_play"):
                    continue
                side = 1 if r["stand"] == "R" else -1
                try:
                    spray = -side * math.degrees(math.atan2(float(r["hc_x"]) - 125.42, 198.27 - float(r["hc_y"])))
                    rows.append((
                        side, int(r["batter"]), spray, -float(r["attack_direction"]), float(r["launch_angle"]),
                        float(r["attack_angle"]), float(r["launch_speed"]), float(r["bat_speed"]), float(r["release_speed"]),
                        float(r["intercept_ball_minus_batter_pos_y_inches"]), -side * float(r["plate_x"]),
                    ))
                except ValueError:
                    continue  # no bat tracking or no coordinates
    return np.array(rows, float)


def main():
    side, batter, spray, ad, la, aa, ev, bat, pitch, depth, inside = load(sys.argv[1]).T
    print(f"{len(side)} balls in play with bat tracking")
    squared = ev / (1.23 * bat + 0.2116 * pitch)
    window = (la >= -5) & (la < 30) & (abs(ad) <= 10) & (bat > 50)
    print("Best-hit balls, medians: direction - attack direction | launch angle - attack angle")
    for name, hand in (("right", side == 1), ("left", side == -1), ("both", side != 0)):
        for least in (0.90, 0.95):
            q = window & hand & (squared > least)
            d, l = (spray - ad)[q], (la - aa)[q]
            se = 1.25 / math.sqrt(q.sum())
            print(f"  {name:5} squared up > {least:.2f}: n {q.sum():4}  {np.median(d):+5.1f} (SE {se * d.std():.1f}) | {np.median(l):+4.1f} (SE {se * l.std():.1f})")

    # Depth against the batter's own mean, batters with at least 10 balls in play.
    rel, keep = np.zeros(len(depth)), np.zeros(len(depth), bool)
    for b in np.unique(batter):
        q = batter == b
        if q.sum() >= 10:
            rel[q], keep[q] = depth[q] - depth[q].mean(), True
    print("By launch angle, at the batter's usual contact depth (within 12 in of it):")
    for lo, hi in ((-60, -20), (-20, -5), (-5, 5), (5, 15), (15, 25), (25, 35), (35, 50), (50, 70)):
        q = keep & (la >= lo) & (la < hi) & (abs(rel) < 12)
        x = np.c_[rel[q], inside[q], rel[q] ** 2, np.ones(q.sum())]
        fit = np.linalg.lstsq(x, spray[q], rcond=None)[0]
        print(f"  {lo:+3} to {hi:+3}: n {q.sum():4}  direction {fit[3]:+5.1f}, {fit[0]:.2f} per inch out front, scatter left {(spray[q] - x @ fit).std():.1f}")


if __name__ == "__main__":
    main()
