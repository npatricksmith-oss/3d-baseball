"""MLB's own hits played by the game's fielders: how often a low hard hit gets past the outfielders, and where hits
are picked up (docs/calibration/2026-12-25-ball-on-the-ground.md). Standard library only.

1. Savant hits (singles, doubles, triples), one file a month:
   curl -s "https://baseballsavant.mlb.com/statcast_search/csv?all=true&hfAB=single%7Cdouble%7Ctriple%7C&hfGT=R%7C&hfSea=2024%7C&player_type=batter&game_date_gt=2024-05-01&game_date_lt=2024-05-31&type=details" -o hits_05.csv
2. python3 -I ball_on_the_ground.py balls hits_*.csv > balls.csv        (bases empty, -40 to 20 deg, 75+ mph)
3. cd sim && cargo run --release -p bb_game --example mlb_bip_replay < balls.csv > sim.csv     (30 s for 6,500 balls)
4. python3 -I ball_on_the_ground.py compare balls.csv sim.csv [more sim files]

The direction is Savant's fielded point (hc_x, hc_y; 2.5 ft a unit), so a ball that curves is started where it ended.
On balls caught in the outfield that point lies within 1 m of Statcast's tracked distance (June 2024).
"""
import csv
import math
import statistics
import sys

BASES = {"single": 1, "double": 2, "triple": 3}


def balls(files):
    n = 0
    for name in files:
        for r in csv.DictReader(open(name, encoding="utf-8-sig")):
            if r["events"] not in BASES or r["on_1b"] or r["on_2b"] or r["on_3b"]:
                continue
            try:
                x, y, la, ev = (float(r[k]) for k in ("hc_x", "hc_y", "launch_angle", "launch_speed"))
            except ValueError:
                continue
            x, y = x - 125.42, 198.27 - y
            angle, depth = math.degrees(math.atan2(x, y)), 2.5 * 0.3048 * math.hypot(x, y)
            if not (-40 <= la <= 20) or ev < 75 or abs(angle) > 44.8 or depth < 55:
                continue
            n += 1
            # The replay reads the first five columns; the rest are MLB's result.
            print(f"{n},{ev},{la},{angle:.2f},{r['stand']},{BASES[r['events']]},{depth:.1f}")


def rows(ball_file, sim_files):
    mlb = {}
    for line in open(ball_file):
        i, ev, la, angle, _, bases, depth = line.split(",")
        mlb[i] = (float(ev), float(la), abs(float(angle)), int(bases), float(depth))
    out = [("MLB", {i: (b[3], b[4], None) for i, b in mlb.items()})]
    for name in sim_files:
        sim = {}
        for r in csv.DictReader(open(name)):
            if r["who"] in "789" and r["dead"] == "0" and r["out"] == "0":
                sim[r["id"]] = (int(r["bases"]), math.hypot(float(r["pick_x"]), float(r["pick_y"])), float(r["pick_s"]))
        out.append((name, sim))
    return mlb, out


def compare(ball_file, sim_files):
    mlb, sets = rows(ball_file, sim_files)
    print("Extra-base hits as a share of hits, 90+ mph:")
    for name, got in sets:
        cells = []
        for zone, (a, b) in (("gap 8-20 deg", (8, 20)), ("line 36-45 deg", (36, 45))):
            for lo, hi in ((-40, 8), (8, 15)):
                hits = [got[i][0] for i, m in mlb.items() if m[0] >= 90 and lo <= m[1] < hi and a <= m[2] < b and got.get(i, (0,))[0]]
                p = sum(h > 1 for h in hits) / len(hits)
                cells.append(f"{zone}, launch {lo} to {hi}: {p:.3f} +- {math.sqrt(p * (1 - p) / len(hits)):.3f} (n {len(hits)})")
        print(f"  {name}: " + "; ".join(cells))
    print("Singles hit near an outfielder: pickup deeper than MLB's, median m, and the pickup time of 95+ mph balls under 8 deg:")
    near = [i for i, m in mlb.items() if (m[2] < 8 or 20 <= m[2] < 36) and m[3] == 1]
    for name, got in sets[1:]:
        cells = []
        for label, lo, hi, e0, e1 in (("under 0, <95", -40, 0, 75, 95), ("under 0, 95+", -40, 0, 95, 130), ("0-8, <95", 0, 8, 75, 95), ("0-8, 95+", 0, 8, 95, 130), ("8-15", 8, 15, 75, 130), ("15-20", 15, 21, 75, 130)):
            d = [got[i][1] - mlb[i][4] for i in near if lo <= mlb[i][1] < hi and e0 <= mlb[i][0] < e1 and got.get(i, (0,))[0] == 1]
            cells.append(f"{label}: {statistics.median(d):+.1f}")
        t = [got[i][2] for i in near if mlb[i][1] < 8 and mlb[i][0] >= 95 and got.get(i, (0,))[0] == 1]
        print(f"  {name}: " + "; ".join(cells) + f"; pickup {statistics.median(t):.2f} s")


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "balls":
        balls(sys.argv[2:])
    elif len(sys.argv) > 3 and sys.argv[1] == "compare":
        compare(sys.argv[2], sys.argv[3:])
    else:
        sys.exit(__doc__)
