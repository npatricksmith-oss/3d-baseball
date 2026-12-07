# Outfielders' jump (2026-12-07): Statcast's Outfielder Jump split (reaction = ft in the first
# 1.5 s after the pitch's release, any direction; burst = ft in the next 1.5 s; route = ft lost
# against the direct line; jump = ft toward the ball in the first 3 s) for the sim's nearest
# outfielder (reaction and burst are path lengths: Statcast's 'distance covered', Sportradar's
# Statcast field definitions), on balls MLB catches 90% or less (Statcast's filter), cells from
# data/catch_rate_grid.json. Sim: CSV from `cargo run --release -p bb_game --example of_jump`.
# Usage: python3 -I analysis/statcast/of_jump.py analysis/statcast/data/catch_rate_grid.json <csv>...
import csv, json, sys, collections, statistics as st
grid = json.load(open(sys.argv[1]))
mlb = collections.defaultdict(lambda: [0, 0])
for r in grid:
    t = round(float(r['opportunity_time']), 1); d = int(r['distance'])
    n = int(r['balls_in_play']); mlb[(t, d)][0] += n; mlb[(t, d)][1] += n - int(r['balls_landed'])
rows = [r for f in sys.argv[2:] for r in csv.DictReader(open(f))]
def rate(r):
    c = mlb.get((round(float(r['opp_s']), 1), 5 * round(float(r['dist_ft']) / 5)))
    return c[1] / c[0] if c and c[0] >= 5 else None
sel = [r for r in rows if (p := rate(r)) is not None and p <= 0.9 and float(r['dist_ft']) >= 2.5]
f = lambda k, rs: st.mean(float(r[k]) for r in rs)
def show(name, rs):
    if not rs: return
    re_, bu, ju = f('path15_ft', rs), f('path30_ft', rs), f('jump_ft', rs)
    sp = f'  sprint {f("sprint1s_fps", rs):4.1f}' if 'sprint1s_fps' in rs[0] else ''
    print(f'{name:28s} n={len(rs):5d} reaction {re_:5.1f} burst {bu:5.1f} route {re_+bu-ju:4.1f} jump {ju:5.1f}{sp}  displ0-1.5 {f("reaction_ft",rs):5.1f}  first move {st.median(float(r["move_s"]) for r in rs if r["move_s"]!="NaN"):.2f}s  contact {f("contact_s",rs):.2f}s  v@1.5 {f("v15_fps",rs):4.1f} vmax {f("vmax3_fps",rs):4.1f} ft/s  opp {f("opp_s",rs):.2f}')
print('MLB 2022-2025 league (Savant outfield_jump, weighted by plays): reaction 6.5 burst 29.6 route 2.8 jump 33.5; fielder sprint speed on these plays 23.8 ft/s; opp time 4.2 s')
show('sim, MLB-rate<=90% balls', sel)
for lo, hi in ((0, 3.5), (3.5, 4.0), (4.0, 4.5), (4.5, 5.0), (5.0, 9)):
    show(f'  opp {lo}-{hi} s', [r for r in sel if lo <= float(r['opp_s']) < hi])
for lo, hi in ((0, 30), (30, 60), (60, 90), (90, 300)):
    show(f'  dist {lo}-{hi} ft', [r for r in sel if lo <= float(r['dist_ft']) < hi])
show('  mostly back (depth>|lat|)', [r for r in sel if float(r['depth_ft']) > abs(float(r['lateral_ft']))])
show('  mostly in (-depth>|lat|)', [r for r in sel if -float(r['depth_ft']) > abs(float(r['lateral_ft']))])
show('  mostly lateral', [r for r in sel if float(r['lateral_ft']) >= abs(float(r['depth_ft']))])
