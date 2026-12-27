"""Bunts in MLB: how often, when, who, how they leave the bat and what becomes of them
(docs/calibration/2026-12-27-bunts.md).

  python3 -I analysis/statcast/bunts.py DATA [SPEED.csv]

DATA: a folder with whole days of Statcast pitches (`sc_*.csv`, fetched as in README.md here).
SPEED.csv: Savant's sprint speeds of the season, for the last part
(https://baseballsavant.mlb.com/leaderboard/sprint_speed?year=2025&min=10&csv=true).
Needs pandas. About one minute.

The last part is the fit behind the numbers of `sim/crates/bb_game/src/bunt.rs`: the log odds that
a hitter tries to bunt in a plate appearance, by the runners and outs, his bat speed, his running
speed, the score and the inning.
"""
import glob
import os
import sys

import numpy as np
import pandas as pd

USE = """game_pk at_bat_number pitch_number game_type description des events launch_speed launch_angle
bb_type hit_location stand on_1b on_2b on_3b outs_when_up inning bat_score fld_score batter bat_speed""".split()
MPH, FT = 0.44704, 0.3048
LAUNCH = [-90, -60, -40, -20, 0, 10, 20, 30, 45, 90]


def pitches(folder):
    files = glob.glob(os.path.join(folder, "sc_*.csv"))
    d = pd.concat([pd.read_csv(f, usecols=USE) for f in files])
    d = d[d.game_type == "R"].drop_duplicates(["game_pk", "at_bat_number", "pitch_number"])
    in_play = (d.description == "hit_into_play") & d.des.fillna("").str.contains(" bunt")
    d["bunt"] = d.description.str.contains("bunt", na=False) | in_play
    d["spot"] = sum((d[f"on_{b}b"].notna().map({True: str(b), False: "-"}) for b in (2, 3)),
                    d.on_1b.notna().map({True: "1", False: "-"}))
    return d.reset_index(drop=True)


def on_the_bat(d):
    b, games = d[d.bunt], d.game_pk.nunique()
    h = b[b.description == "hit_into_play"]
    foul = b.description.eq("foul_bunt").sum()
    missed = b.description.isin(["missed_bunt", "bunt_foul_tip"]).sum()
    print(f"{games} games. A game: {len(h) / games:.2f} in play, {foul / games:.2f} foul, {missed / games:.2f} missed")
    seen = h[h.launch_speed.notna() & h.launch_angle.notna()]
    print("exit speed, mph:", seen.launch_speed.quantile([.1, .25, .5, .75, .9]).round(1).tolist())
    band = pd.cut(seen.launch_angle, LAUNCH).value_counts(normalize=True, sort=False)
    print("launch angle:", {str(k): round(v, 2) for k, v in band.items()})
    print("caught in the air:", round(h.bb_type.isin(["popup", "line_drive"]).mean(), 2))
    print("first fielder:", h.hit_location.value_counts(normalize=True).round(2).to_dict())
    print(h.groupby(["spot", "outs_when_up"]).events.value_counts().unstack(fill_value=0).to_string())


def plate_appearances(d):
    swing = d[d.bat_speed > 50].groupby("batter").bat_speed.agg(["mean", "size"])
    p = d.sort_values("pitch_number").groupby(["game_pk", "at_bat_number"])
    first = p.first()
    first["tried"] = p.bunt.any()
    first["lead"] = first.bat_score - first.fld_score
    first["bat"] = first.batter.map(swing[swing["size"] >= 15]["mean"])
    return first


def when(p):
    print("tried, % of plate appearances, by runners and outs")
    print((100 * p.groupby(["spot", "outs_when_up"]).tried.mean()).unstack().round(1).to_string())
    main = p[p.spot.isin(["1--", "-2-", "12-"]) & (p.outs_when_up == 0)]
    fifth = pd.qcut(p.bat, 5, labels=["slowest", "2", "3", "4", "fastest"]).reindex(main.index)
    print("by bat speed, none out:", (100 * main.groupby(fifth, observed=False).tried.mean()).round(1).to_dict())


def logit(rows, terms, ridge=0.5):
    """Coefficients and their standard errors; `terms`: name -> column."""
    x, y = np.column_stack(list(terms.values())).astype(float), rows.tried.to_numpy(float)
    w = np.zeros(x.shape[1])
    for _ in range(40):
        q = 1 / (1 + np.exp(-x @ w))
        curve = (x * (q * (1 - q))[:, None]).T @ x + ridge * np.eye(len(w))
        w += np.linalg.solve(curve, x.T @ (y - q) - ridge * w)
    for name, a, e in zip(terms, w, np.sqrt(np.diag(np.linalg.inv(curve)))):
        print(f"  {name:18}{a:6.2f} +- {e:.2f}")


def who_and_when(p, speeds):
    s = pd.read_csv(speeds, encoding="utf-8-sig").set_index("player_id").sprint_speed
    p = p.assign(run=p.batter.map(s))
    p = p[p.run.notna() & p.bat.notna()]
    mean = p[["bat", "run"]].mean()
    print(f"average hitter: bat {mean.bat:.1f} mph, run {mean.run:.1f} ft/s")

    def fit(name, rows, spots):
        early = rows.inning <= 6
        terms = {k: v(rows) for k, v in spots.items()}
        terms |= {"bat, m/s": (rows.bat - mean.bat) * MPH, "run, m/s": (rows.run - mean.run) * FT}
        terms |= {"innings 7-9": rows.inning.between(7, 9), "extra innings": rows.inning > 9}
        for label, m in (("behind 3+", rows.lead <= -3), ("behind 1-2", rows.lead.between(-2, -1)),
                         ("ahead 1-2", rows.lead.between(1, 2)), ("ahead 3+", rows.lead >= 3)):
            terms |= {label: m & early, label + " late": m & ~early}
        print(name, len(rows), "plate appearances,", int(rows.tried.sum()), "tried")
        logit(rows, terms)

    def at(spots):
        return {s: (lambda r, s=s: r.spot == s) for s in spots}

    for outs, spots in ((0, ["1--", "-2-", "12-", "1-3"]), (1, ["1-3", "--3", "1--", "12-"])):
        fit(f"{outs} out", p[p.spot.isin(spots) & (p.outs_when_up == outs)], at(spots))
    fit("nobody on", p[p.spot == "---"], {f"{o} out": (lambda r, o=o: r.outs_when_up == o) for o in range(3)})


def main():
    d = pitches(sys.argv[1])
    on_the_bat(d)
    p = plate_appearances(d)
    when(p)
    if len(sys.argv) > 2:
        who_and_when(p, sys.argv[2])


if __name__ == "__main__":
    main()
