"""What a pitcher's attention to a runner on first costs him against the batter, Statcast pitch
data (fastballs FF/SI, regular season). Note docs/calibration/2026-12-13-steal-choice.md §6.

Usage: python3 -I analysis/statcast/quick_delivery_cost.py sprint.csv ff_*.csv
  ff_*.csv: Savant statcast_search/csv (type=details, hfPT=FF|SI|), any date ranges.
  sprint.csv: Savant sprint_speed leaderboard csv for the same season.

Two comparisons, each within the same pitcher and pitch type (pitcher-type means removed):
 1. runner on first alone (second open) vs bases empty: stretch + attention vs (mostly) windup.
 2. runner on first alone, by the runner's sprint speed: same stretch, more attention to the
    faster runner (slide steps, holds). Pitches on which the runner went are kept.
Outputs: release speed, miss of the zone heart (|plate_x|, plate_z - 2.5 ft), called-ball share,
batter's run value per pitch (delta_run_exp with steals/pickoffs removed: events that are not
the batter's).
"""
import sys, csv, math
from collections import defaultdict
sp = {}
with open(sys.argv[1], encoding='utf-8-sig') as f:
    for r in csv.DictReader(f):
        try: sp[r['player_id']] = float(r['sprint_speed'])
        except ValueError: pass
rows = []
for fn in sys.argv[2:]:
    with open(fn, encoding='utf-8-sig') as f:
        for r in csv.DictReader(f):
            try: v = float(r['release_speed'])
            except ValueError: continue
            if r['on_2b'] or r['on_3b']: continue
            g = 'R1' if r['on_1b'] else 'E'
            if g == 'R1' and r['on_1b'] not in sp: continue
            desc = r['description']
            batter_run = desc not in ('pickoff_1b',) and 'caught_stealing' not in (r['events'] or '') and 'stolen_base' not in (r['events'] or '') and 'pickoff' not in (r['events'] or '')
            try: px, pz = float(r['plate_x']), float(r['plate_z'])
            except ValueError: continue
            try: dre = float(r['delta_run_exp']) if batter_run else None
            except ValueError: dre = None
            rows.append((r['pitcher'] + r['pitch_type'], g, sp.get(r['on_1b']), v, abs(px), pz - 2.5, desc in ('ball', 'blocked_ball'), dre, int(r['balls']), int(r['strikes'])))
print('pitches', len(rows))
# pitcher-type means over all pitches
mean = defaultdict(lambda: [0, 0.0, 0.0, 0.0, 0.0])
for k, g, s, v, ax, dz, b, dre, *_ in rows:
    m = mean[k]; m[0] += 1; m[1] += v; m[2] += ax; m[3] += abs(dz); m[4] += b
def grp(sel, label):
    n = 0; dv = dax = ddz = db = 0.0; rv = []; 
    for k, g, s, v, ax, dz, b, dre, *_ in rows:
        m = mean[k]
        if m[0] < 50 or not sel(g, s): continue
        n += 1; dv += v - m[1] / m[0]; dax += ax - m[2] / m[0]; ddz += abs(dz) - m[3] / m[0]; db += b - m[4] / m[0]
        if dre is not None: rv.append(dre)
    mrv = sum(rv) / len(rv); sd = math.sqrt(sum((x - mrv) ** 2 for x in rv) / len(rv)) / math.sqrt(len(rv))
    print('%-26s n %7d  speed %+.3f mph  |x| %+.4f ft  |z-2.5| %+.4f ft  ball %+.4f  batter RV/pitch %+.5f +- %.5f' % (label, n, dv / n, dax / n, ddz / n, db / n, mrv, sd))
grp(lambda g, s: g == 'E', 'bases empty')
grp(lambda g, s: g == 'R1', 'runner on 1st alone')
for lo, hi in ((0, 26.5), (26.5, 27.5), (27.5, 28.5), (28.5, 29.5), (29.5, 40)):
    grp(lambda g, s, lo=lo, hi=hi: g == 'R1' and lo <= s < hi, 'R1 sprint %.1f-%.1f' % (lo, hi))
