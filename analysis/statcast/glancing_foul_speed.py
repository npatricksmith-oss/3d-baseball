#!/usr/bin/env python3
"""How fast major-league fouls leave the bat, by launch angle.

A ball that only clips the bat keeps most of the pitch's speed if the bat slides past it, and
loses much of it if the bat grips it. So the speed of the high fouls measures the friction
between ball and bat at game speed, which no laboratory has measured (physics-spec 8.2.2).
`foul_diag` prints the same table for the sim.

Fouls Statcast tracked (12% have no launch angle and are left out); foul tips and bunts are not
counted. Needs numpy.
Usage: python3 -I analysis/statcast/glancing_foul_speed.py <folder of day CSVs>
(the twelve 2025 dates of docs/calibration/2026-11-14-collision-targets.md section 1).
"""
import csv
import glob
import sys

import numpy as np

QUANTILES = (10, 25, 50, 75, 90)


def main():
    rows = []
    for name in sorted(glob.glob(f"{sys.argv[1]}/sc_*.csv")):
        with open(name, encoding="utf-8-sig") as f:
            for r in csv.DictReader(f):
                if r["description"] != "foul" or not r["launch_angle"] or not r["launch_speed"]:
                    continue
                rows.append((float(r["launch_angle"]), float(r["launch_speed"])))
    launch, speed = np.array(rows).T
    print(f"{len(rows)} tracked fouls; exit speed mph at p" + "/".join(map(str, QUANTILES)))
    for lo, hi in ((-90, -10), (-10, 10), (10, 30), (30, 50), (50, 90)):
        q = (launch >= lo) & (launch < hi)
        print(f"  {lo:+3} to {hi:+3}: n {q.sum():4}  " + " ".join(f"{v:5.1f}" for v in np.percentile(speed[q], QUANTILES)))


if __name__ == "__main__":
    main()
