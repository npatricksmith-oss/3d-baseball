"""Where MLB hitters swing, against how the pitch moves (docs/calibration/2026-12-27-the-curve-still-to-come.md).

  python3 -I analysis/statcast/swing_area_by_movement.py DATA

DATA: a folder with whole days of Statcast pitches (`sc_*.csv`, fetched as in README.md here).
Needs pandas and scipy. About one minute on four cores.

The area of the plate where hitters swing is a soft box round the strike zone. Is its center the
same for every pitch, or does it go with the way the pitch bends? The box is fitted by maximum
likelihood to swings and takes, with a top swing rate and a size for 0, 1 and 2 strikes, and its
center at

    across: share * ax            height: share * (az - usual)

with ax and az the pitch's acceleration in m/s² (Statcast's constant-acceleration fit, gravity
included). `share` is in cm for each m/s². A hitter who leaves out the bend of the last t seconds
has share = 100 t² / 2. `usual` is the upward acceleration at which the box is centered on the zone.

Printed: minus log likelihood without a move, with one share, with one share for each direction,
and with a free center for each pitch type; then the shares inside each pitch type, where only
the differences from pitch to pitch count.
"""
import glob
import os
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np
import pandas as pd
from scipy.optimize import minimize
from scipy.stats import norm

USE = ["description", "game_type", "balls", "strikes", "plate_x", "plate_z", "sz_top", "sz_bot", "pitch_type",
       "ax", "az"]
SWINGS = ["swinging_strike", "swinging_strike_blocked", "foul", "hit_into_play", "foul_tip"]
TYPES = ["CH", "CU", "FC", "FF", "FS", "SI", "SL", "ST"]
CM, M = 30.48, 0.3048
HALF_PLATE = 21.6
SHAPE0 = [0, 1.5, 2.5, 3, 6, 12, 11, 13, 0]  # top rates (logit), sizes, two edge widths, extra height
SAMPLE, PER_TYPE = 60_000, 20_000


def read(path):
    return pd.read_csv(path, usecols=USE, encoding="utf-8-sig")


def pitches(folder):
    with ProcessPoolExecutor(4) as pool:
        d = pd.concat(pool.map(read, sorted(glob.glob(os.path.join(folder, "sc_*.csv")))), ignore_index=True)
    d["pitch_type"] = d.pitch_type.replace({"KC": "CU"})
    d = d[(d.game_type == "R") & (d.balls < 4) & (d.strikes < 3) & d.pitch_type.isin(TYPES)]
    d = d[~d.description.isin(["automatic_ball", "automatic_strike", "foul_bunt", "missed_bunt"])]
    d = d.dropna(subset=["plate_x", "plate_z", "sz_top", "sz_bot", "ax", "az"])
    return pd.DataFrame({
        "ty": d.pitch_type, "x": d.plate_x * CM, "z": (d.plate_z - (d.sz_bot + d.sz_top) / 2) * CM,
        "half": (d.sz_top - d.sz_bot) / 2 * CM, "strikes": d.strikes, "ax": d.ax * M, "az": d.az * M,
        "swing": d.description.isin(SWINGS).astype(float)}).reset_index(drop=True)


def swing_rate(shape, d, across, height):
    s = d.strikes.to_numpy()
    top, size = 1 / (1 + np.exp(-shape[:3]))[s], shape[3:6][s]
    soft_x, soft_z = abs(shape[6]) + 0.5, abs(shape[7]) + 0.5
    x, z = d.x.to_numpy() - across, d.z.to_numpy() - height
    w, h = HALF_PLATE + size, d.half.to_numpy() + size + shape[8]
    box = (norm.cdf((x + w) / soft_x) - norm.cdf((x - w) / soft_x)) * (norm.cdf((z + h) / soft_z) - norm.cdf((z - h) / soft_z))
    return np.clip(0.02 + 0.97 * top * box, 1e-4, 1 - 1e-4)


def none(q, d):
    return 0.0, q[0]


def one_share(q, d):
    return q[0] * d.ax.to_numpy(), q[0] * (d.az.to_numpy() - q[1])


def two_shares(q, d):
    return q[0] * d.ax.to_numpy(), q[1] * (d.az.to_numpy() - q[2])


def by_type(q, d):
    i = d.ty.map({t: k for k, t in enumerate(TYPES)}).to_numpy()
    return q[:8][i] * np.sign(d.ax.to_numpy()), q[8:][i]


def fit(job):
    name, d, center, start = job
    n, y = len(start), d.swing.to_numpy()

    def loss(q):
        p = swing_rate(q[n:], d, *center(q[:n], d))
        return -np.mean(y * np.log(p) + (1 - y) * np.log(1 - p))

    best = minimize(loss, list(start) + SHAPE0, method="L-BFGS-B", options={"maxiter": 400})
    return name, len(d), best.fun * len(d), best.x[:n]


def main():
    d = pitches(sys.argv[1])
    some = d.sample(min(SAMPLE, len(d)), random_state=0)
    print(f"{len(d)} pitches; mean az {d.az.mean():.2f} m/s²")
    jobs = [("no move with the pitch", some, none, [0]), ("one share", some, one_share, [1, -6]),
            ("a share for each direction", some, two_shares, [1, 1, -6]), ("free for each type", some, by_type, [0] * 16)]
    for t in TYPES:
        of = d[d.ty == t]
        of = of.sample(min(PER_TYPE, len(of)), random_state=0)
        jobs.append((f"inside {t}", of, two_shares, [1, 1, of.az.mean()]))
    with ProcessPoolExecutor(4) as pool:
        for name, n, loss, q in pool.map(fit, jobs):
            print(f"{name:28} n {n:6}  -log L {loss:9.1f}  {np.round(q, 2)}")


if __name__ == "__main__":
    main()
