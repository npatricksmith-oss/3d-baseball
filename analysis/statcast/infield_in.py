"""How often and how far in big-league infields stand with a runner on third, 0-1 out (issue #910).

Usage: python3 -I analysis/statcast/infield_in.py <oaa dir> <search dir>

<oaa dir>: Savant's infield Outs Above Average data, <year>-<team id>.json (see infield_range.py).
<search dir>: weekly Statcast Search files of the pitches with a runner on third and 0-1 out,
  https://baseballsavant.mlb.com/statcast_search/csv?all=true&hfGT=R%7C&hfSea=2024%7C&hfOuts=0%7C1%7C
  &game_date_gt=2024-04-01&game_date_lt=2024-04-07&player_type=batter&hfRO=3%7C&type=details

Statcast calls an infield "Strategic" when it is neither in its usual places nor shaded: infield
in, corners in, guarding the lines, five infielders. The tables:
  1. share of Strategic on balls in play, by bases and outs, then by inning and lead;
  2. where the man who was responsible for a ground ball stood (Savant gives it to 15 ft);
  3. what the runner on third did on ground balls to an infielder, by alignment.
"""
import collections
import csv
import glob
import json
import math
import re
import sys

POS = {3: "1B", 4: "2B", 5: "3B", 6: "SS"}


def bases(r):
    return "".join(b if r[f"on_{b}b"] else "-" for b in "123")


def share(name, rows, key):
    n = collections.defaultdict(lambda: [0, 0])
    for r in rows:
        k = n[key(r)]
        k[0] += r["if_fielding_alignment"] == "Strategic"
        k[1] += 1
    print(f"\n{name}: Strategic, percent (balls)")
    for k in sorted(n):
        print(f"  {k}: {100 * n[k][0] / n[k][1]:.0f} ({n[k][1]})")


def starts(oaa, rows):
    """Each ground ball with the place its responsible infielder started from (depth ft, angle)."""
    find = collections.defaultdict(list)
    for f in glob.glob(oaa + "/*.json"):
        for p in json.load(open(f)):
            if p["target_id"] in "3456" and p["h_launch_speed"] and None not in (
                    p["intercept_point_x"], p["intercept_fielder_starting_position_x"]):
                find[p["year"], int(p["api_game_date_month_mm"]), p["target_mlb_id"],
                     p["resp_bat_side"], int(float(p["h_launch_speed"]))].append(p)
    used, out = set(), []
    for r in rows:
        if not r["launch_speed"] or not r["hc_x"]:
            continue
        ev = float(r["launch_speed"])
        spray = math.degrees(math.atan2(float(r["hc_x"]) - 125.42, 198.27 - float(r["hc_y"])))
        best = None
        for pos in POS:
            for speed in {round(ev), int(ev + 0.5)}:
                key = (r["game_date"][:4], int(r["game_date"][5:7]), r[f"fielder_{pos}"], r["stand"], speed)
                for p in find.get(key, ()):
                    at = math.degrees(math.atan2(p["intercept_point_x"] + 7.5, p["intercept_point_y"] - 7.5))
                    if id(p) not in used and p["target_id"] == str(pos) and abs(at - spray) < 15:
                        if best is None or abs(at - spray) < best[0]:
                            best = (abs(at - spray), p, pos)
        if best:
            p = best[1]
            used.add(id(p))
            x = p["intercept_fielder_starting_position_x"] + 7.5
            y = p["intercept_fielder_starting_position_y"] - 7.5
            out.append((r, best[2], math.hypot(x, y), math.degrees(math.atan2(x, y))))
    return out


def main():
    rows = []
    for f in sorted(glob.glob(sys.argv[2] + "/w*.csv")):
        rows += csv.DictReader(open(f, encoding="utf-8-sig"))
    rows = [r for r in rows if r["on_3b"] and r["type"] == "X" and r["if_fielding_alignment"]
            and "bunt" not in r["des"]]
    share("Bases and outs", rows, lambda r: (bases(r), r["outs_when_up"]))

    def game(r):
        lead = int(r["fld_score"]) - int(r["bat_score"])
        innings = "7-" if int(r["inning"]) > 6 else "4-6" if int(r["inning"]) > 3 else "1-3"
        return ("first taken" if r["on_1b"] else "first open", innings, max(-4, min(4, lead)))

    share("Lead of the club in the field", rows, game)
    ground = [r for r in rows if r["launch_angle"] and float(r["launch_angle"]) < 10]
    n = collections.defaultdict(list)
    for r, pos, depth, _ in starts(sys.argv[1], ground):
        n[bool(r["on_1b"]), pos, r["if_fielding_alignment"]].append(depth)
    print("\nDepth at the pitch, ft: mean, 10th, 25th, 50th, 75th, 90th percentile (balls)")
    for k in sorted(n):
        d = sorted(n[k])
        cut = [f"{d[int(q * (len(d) - 1))]:.0f}" for q in (0.1, 0.25, 0.5, 0.75, 0.9)]
        print(f"  {'first taken' if k[0] else 'first open '} {POS[k[1]]} {k[2]:14} {sum(d) / len(d):.0f}  {' '.join(cut)}  ({len(d)})")
    ends = collections.defaultdict(collections.Counter)
    for r in ground:
        if r["hit_location"] not in ("1", "2", "3", "4", "5", "6"):
            continue
        third = re.search(r"(\S+) out at home", r["des"])
        end = "out at home" if third else "scores" if int(r["post_bat_score"]) > int(r["bat_score"]) else "stays"
        for outs in (r["outs_when_up"] + " out", "all"):
            ends[bases(r), outs, r["if_fielding_alignment"]][end] += 1
    print("\nGround balls to an infielder: the runner on third, percent (balls)")
    for k in sorted(ends):
        of = sum(ends[k].values())
        print(f"  {k[0]} {k[1]:6} {k[2]:14}" + "  ".join(
            f"{e} {100 * ends[k][e] / of:.0f}" for e in ("scores", "stays", "out at home")) + f"  ({of})")


if __name__ == "__main__":
    main()
