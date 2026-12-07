"""Outfield catches by the direction the fielder runs, sim against Statcast (2026-12-07,
docs/calibration/2026-12-07-outfield-in-and-back.md).

MLB: the catch-rate grid by opportunity time and distance (data/catch_rate_grid.json, from
statcast_catch_probability). Statcast's own direction study (mlb.com, "Catch Probability updated
to include direction", 2017): coming in and to the side play to the time-and-distance model;
going back (150-210 deg, 0 = toward home) plays as if the fielder were 1 ft/s slower. So the MLB
expectation for a sim ball is the grid's rate at its time and distance, with the distance raised
by 1 ft/s x opportunity time when it is a going-back ball.
Sim: CSV from `examples/catch_grid.rs` (dir_deg, carry_ft columns).

python3 -I analysis/statcast/catch_by_direction.py analysis/statcast/data/catch_rate_grid.json <sim csv>... [--offset FT]
"""
import csv, json, sys, collections
args = [a for a in sys.argv[1:]]
off = 0.0
if '--offset' in args:
    i = args.index('--offset'); off = float(args[i + 1]); del args[i:i + 2]
grid = json.load(open(args[0]))
G = collections.defaultdict(lambda: [0, 0])
for r in grid:
    t = round(float(r['opportunity_time']), 1); d = int(r['distance']); n = int(r['balls_in_play'])
    G[(t, d)][0] += n; G[(t, d)][1] += n - int(r['balls_landed'])
TS = sorted({k[0] for k in G})


def rate(t, d):
    """MLB catch rate at (t, d), linear in distance between 5 ft bin centres; None if thin."""
    tb = min(TS, key=lambda v: abs(v - t))
    lo = 5 * int(d // 5); hi = lo + 5
    def r1(db):
        if db < 5: db = 5
        n, c = G.get((tb, db), (0, 0))
        return c / n if n >= 15 else None
    a, b = r1(lo), r1(hi)
    if a is None or b is None:
        return a if b is None else b
    w = (d - lo) / 5
    return a * (1 - w) + b * w


rows = []
for f in args[1:]:
    for r in csv.DictReader(open(f)):
        rows.append(r)
CLS = [('in (0-30)', 0, 30), ('in-side (30-90)', 30, 90), ('back-side (90-150)', 90, 150), ('back (150-180)', 150, 181)]
CARRY = [('all', 0, 999), ('<250 ft', 0, 250), ('250-300', 250, 300), ('300-350', 300, 350), ('350+', 350, 999)]
print(f'distance offset {off:+.0f} ft (sim distance to landing + offset)')
for cname, c0, c1 in CARRY:
    print(f'## carry {cname}')
    for name, a0, a1 in CLS:
        n = 0; caught = 0; exp = 0.0; dist = 0.0; tt = 0.0; wall = 0
        for r in rows:
            dd = float(r['dir_deg']); cy = float(r['carry_ft'])
            if not (a0 <= dd < a1 and c0 <= cy < c1):
                continue
            t = float(r['opp_s']); d = max(0.0, float(r['dist_ft']) + off)
            if a0 >= 150:
                d += 1.0 * t  # going back: 1 ft/s slower
            p = rate(t, d)
            if p is None or t < 3.0 or t > 6.6:
                continue
            n += 1; caught += int(r['caught']); exp += p; dist += float(r['dist_ft']); tt += t; wall += int(r['wall_first'])
        if n:
            print(f'  {name:20s} n {n:5d}  sim caught {caught / n:.3f}  MLB expect {exp / n:.3f}  diff {(caught - exp) / n:+.3f}  (mean dist {dist / n:.0f} ft, time {tt / n:.2f} s, wall {wall / n:.0%})')
