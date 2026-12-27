"""Where MLB's corner infielders start on a bunt, how far they run and where they pick it up
(docs/calibration/2026-12-27-bunts.md).

  python3 -I analysis/statcast/bunt_fielders.py DATA OAA

DATA: a folder with whole days of Statcast pitches (`sc_*.csv`, fetched as in README.md here).
OAA: Savant's infield Outs Above Average files of the same season, one a team, as in
infield_range.py. They give the tracked spots, on 15 ft squares (centre at +7.5, -7.5 ft).
Needs pandas. A few seconds.

The two files have no common play number. A bunt is matched by month, fielder, batter's side,
exit speed and result; of several plays the one nearest to the published spot is taken. Those
that lie more than 20 degrees apart are two different balls.
"""
import glob
import json
import math
import os
import sys
from collections import defaultdict

import pandas as pd

USE = """game_type game_date description des events launch_speed hc_x hc_y stand hit_location fielder_3 fielder_5
on_1b on_2b on_3b outs_when_up""".split()


def spot(row, name):
    return row[name + "_x"] + 7.5, row[name + "_y"] - 7.5


def direction(p):
    return math.degrees(math.atan2(*p))


def tracked(folder):
    plays = defaultdict(list)
    for path in glob.glob(os.path.join(folder, "*.json")):
        with open(path) as f:
            rows = json.load(f)
        for r in rows:
            known = r["intercept_point_x"] is not None and r["intercept_fielder_starting_position_x"] is not None
            if r["target_id"] in ("3", "5") and r["h_launch_speed"] and known:
                safe, error = r["is_hit_into_play_basehit"] == "1", r["is_hit_into_play_field_error"] == "1"
                result = "hit" if safe else "error" if error else "out"
                key = (int(r["api_game_date_month_mm"]), r["target_mlb_id"], r["resp_bat_side"])
                plays[key + (int(float(r["h_launch_speed"])), result)].append(r)
    return plays


def bunts(folder):
    d = pd.concat([pd.read_csv(f, usecols=USE) for f in glob.glob(os.path.join(folder, "sc_*.csv"))])
    d = d.drop_duplicates()
    bunt = (d.description == "hit_into_play") & d.des.fillna("").str.contains(" bunt")
    return d[(d.game_type == "R") & bunt & d.launch_speed.notna() & d.hc_x.notna() & d.hit_location.isin([3, 5])]


def main():
    plays, rows = tracked(sys.argv[2]), []
    for b in bunts(sys.argv[1]).itertuples():
        pos = int(b.hit_location)
        man = str(int(getattr(b, f"fielder_{pos}")))
        result = {"single": "hit", "double": "hit", "field_error": "error"}.get(b.events, "out")
        key = (int(b.game_date[5:7]), man, b.stand)
        near = [p for e in {round(b.launch_speed), int(b.launch_speed)} for p in plays.get(key + (e, result), ())]
        near = [p for p in near if p["target_id"] == str(pos)]
        published = ((b.hc_x - 125.42) * 2.5, (198.27 - b.hc_y) * 2.5)
        if not near:
            continue
        p = min(near, key=lambda p: math.dist(spot(p, "intercept_point"), published))
        met = spot(p, "intercept_point")
        if abs(direction(met) - direction(published)) > 20:
            continue
        on = "".join(str(n) if pd.notna(getattr(b, f"on_{n}b")) else "-" for n in (1, 2, 3))
        start = math.hypot(*spot(p, "intercept_fielder_starting_position"))
        rows.append((on, b.outs_when_up, pos, start, p["intercept_point_distance_for_fielder"], math.hypot(*met),
                     math.hypot(*published), direction(met), direction(published)))
    d = pd.DataFrame(rows, columns=["on", "outs", "position", "starts, ft", "runs, ft", "picks up, ft", "published, ft",
                                    "direction", "published direction"])
    print(len(d), "bunts by the first and third basemen in both files; medians, ft from home and degrees")
    print(d.drop(columns="outs").groupby("position").median(numeric_only=True).round(0).to_string())
    print("where they start, by runners and outs")
    g = d.groupby(["on", "outs", "position"])
    print(g["starts, ft"].agg(["size", "median"]).round(0).to_string())


if __name__ == "__main__":
    main()
