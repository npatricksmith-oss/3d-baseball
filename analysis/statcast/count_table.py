"""Strikes thrown, swings, contact and fouls by count, MLB beside our game
(docs/calibration/2026-12-27-the-curve-still-to-come.md).

  cargo run --release -p bb_game --example count_table_probe -- 60 0 > sim.csv
  python3 -I analysis/statcast/count_table.py DATA sim.csv

DATA: a folder with whole days of Statcast pitches (`sc_*.csv`, fetched as in README.md here).
Needs pandas. About one minute.

"In the zone": the ball touches the zone (its center at most 3.7 cm outside the edge). The second
table has the swing rate by the distance of the ball's center from the edge (minus is inside).
The third has the way a time at bat ends if each count's pitches go on as measured, and our game's
with one part at a time taken from MLB. That shows which part makes the walks and strikeouts.
"""
import glob
import os
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np
import pandas as pd

USE = ["description", "game_type", "balls", "strikes", "plate_x", "plate_z", "sz_top", "sz_bot", "pitch_type"]
SWINGS = ["swinging_strike", "swinging_strike_blocked", "foul", "hit_into_play", "foul_tip", "foul_bunt", "missed_bunt"]
CONTACT = ["foul", "hit_into_play", "foul_bunt"]
M, HALF_PLATE, BALL = 0.3048, 21.59, 3.7
EDGES = [-99, -12, -6, 0, 3.7, 8, 13, 20, 30, 45, 300]
COUNT = ["balls", "strikes"]


def edge_distance(x, z, bottom, top):
    dx = x.abs() * 100 - HALF_PLATE
    dz = np.maximum(bottom - z, z - top) * 100
    outside = np.hypot(dx.clip(lower=0), dz.clip(lower=0))
    return np.where((dx < 0) & (dz < 0), np.maximum(dx, dz), outside)


def read(path):
    return pd.read_csv(path, usecols=USE, encoding="utf-8-sig")


def mlb(folder):
    with ProcessPoolExecutor(4) as pool:
        d = pd.concat(pool.map(read, sorted(glob.glob(os.path.join(folder, "sc_*.csv")))), ignore_index=True)
    d = d[(d.game_type == "R") & (d.balls < 4) & (d.strikes < 3) & ~d.pitch_type.isin(["PO", "FA", "EP"])]
    d = d[~d.description.isin(["automatic_ball", "automatic_strike"])].dropna(subset=["plate_x"])
    return pd.DataFrame({
        "balls": d.balls, "strikes": d.strikes,
        "edge": edge_distance(d.plate_x * M, d.plate_z * M, d.sz_bot * M, d.sz_top * M),
        "swing": d.description.isin(SWINGS), "contact": d.description.isin(CONTACT),
        "in_play": d.description == "hit_into_play", "called": d.description == "called_strike"})


def sim(path):
    d = pd.read_csv(path)
    edge = pd.Series(edge_distance(d.x, d.z, d.bottom, d.top), d.index).where(d.x.notna(), 99.0)
    return pd.DataFrame({
        "balls": d.balls, "strikes": d.strikes, "edge": edge, "swing": d.swung == 1, "contact": d.contact == 1,
        "in_play": d.call == "InPlay", "called": d.call == "CalledStrike"})


def rates(d):
    zone = d.edge <= BALL
    return pd.Series({
        "in zone": zone.mean(), "swing": d.swing.mean(), "swing, zone": d.swing[zone].mean(),
        "swing, outside": d.swing[~zone].mean(), "contact": d.contact[d.swing].mean(),
        "foul of contact": 1 - d.in_play[d.contact].mean(), "ball": (~d.swing & ~d.called).mean()}) * 100


def parts(d):
    """For each count: share in the zone and, in and outside it, swing, contact, foul and called."""
    out = {}
    for count, g in d.groupby(COUNT):
        zone = g.edge <= BALL
        q = {"zone": zone.mean()}
        for name, h in (("in", g[zone]), ("out", g[~zone])):
            swung, taken, met = h[h.swing], h[~h.swing], h[h.contact]
            q["swing", name] = h.swing.mean()
            q["contact", name] = swung.contact.mean()
            q["foul", name] = 1 - met.in_play.mean()
            q["called", name] = taken.called.mean()
        out[count] = {k: (0.0 if np.isnan(v) else v) for k, v in q.items()}
    return out


def results(per_count):
    """Strikeouts, walks and balls in play of 100 times at bat, and the pitches each takes."""
    at, end, pitches = {(0, 0): 1.0}, {"K": 0.0, "BB": 0.0, "in play": 0.0}, 0.0
    for _ in range(60):
        after = {}

        def go(count, share):
            after[count] = after.get(count, 0.0) + share

        for (balls, strikes), share in at.items():
            q = per_count[balls, strikes]
            pitches += share
            for name, here in (("in", q["zone"]), ("out", 1 - q["zone"])):
                here *= share
                swing, met, foul = here * q["swing", name], q["contact", name], q["foul", name]
                strike = swing * (1 - met) + (here - swing) * q["called", name]
                ball = (here - swing) * (1 - q["called", name])
                if strikes == 2:
                    end["K"] += strike
                else:
                    go((balls, strikes + 1), strike)
                if balls == 3:
                    end["BB"] += ball
                else:
                    go((balls + 1, strikes), ball)
                go((balls, min(strikes + 1, 2)), swing * met * foul)
                end["in play"] += swing * met * (1 - foul)
        at = after
    return "  ".join(f"{k} {100 * v:5.1f}" for k, v in end.items()) + f"  pitches {pitches:.2f}"


def main():
    real, ours = mlb(sys.argv[1]), sim(sys.argv[2])
    pd.set_option("display.width", 200)
    both = {"MLB": real, "ours": ours}
    table = pd.concat({k: d.groupby(COUNT)[list(d.columns)].apply(rates) for k, d in both.items()}, axis=1)
    print(table.swaplevel(axis=1)[rates(real).index].round(1).to_string())
    print(pd.DataFrame({k: rates(d) for k, d in both.items()}).T.round(1).to_string())
    by_edge = {k: d.groupby([pd.cut(d.edge, EDGES), "strikes"], observed=True).swing.mean().unstack() * 100 for k, d in both.items()}
    print(pd.concat(by_edge, axis=1).round(1).to_string())
    m, o = parts(real), parts(ours)
    print("MLB".ljust(28), results(m))
    print("ours".ljust(28), results(o))
    for part in ("zone", "swing", "contact", "foul", "called"):
        mixed = {c: {k: (m[c][k] if k == part or k[0] == part else v) for k, v in q.items()} for c, q in o.items()}
        print(f"ours, {part} from MLB".ljust(28), results(mixed))


if __name__ == "__main__":
    main()
