"""Outfield catches by direction on balls of a given MLB catch chance (2026-12-13,
docs/calibration/2026-12-13-going-back-catches.md).

MLB chance of each sim ball: Statcast's catch-rate grid (data/catch_rate_grid.json) at its
opportunity time and distance to the landing point (Statcast's own measure: "his shortest
possible line from start point to ball landing", Petriello, MLB.com 2017), with Statcast's
going-back adjustment (1 ft/s x time, 150-180 deg). Balls an infielder caught and balls that
reached the wall are left out. Also prints the nearest man's progress toward the landing point
on balls of 20-80% chance with 4.3-5.8 s opportunity time.
Sim: CSV from `examples/catch_grid_run.rs`.

python3 -I analysis/statcast/catch_band_by_direction.py analysis/statcast/data/catch_rate_grid.json <sim csv>...
"""
import csv, json, sys, collections, statistics as st
grid = json.load(open(sys.argv[1]))
G = collections.defaultdict(lambda: [0, 0])
for r in grid:
    t = round(float(r['opportunity_time']), 1); d = int(r['distance']); n = int(r['balls_in_play'])
    G[(t, d)][0] += n; G[(t, d)][1] += n - int(r['balls_landed'])
TS = sorted({k[0] for k in G})


def rate(t, d):
    tb = min(TS, key=lambda v: abs(v - t)); lo = 5 * int(d // 5); hi = lo + 5
    def r1(db):
        db = max(db, 5); n, c = G.get((tb, db), (0, 0)); return c / n if n >= 15 else None
    a, b = r1(lo), r1(hi)
    if a is None or b is None:
        return a if b is None else b
    w = (d - lo) / 5
    return a * (1 - w) + b * w


rows = [r for f in sys.argv[2:] for r in csv.DictReader(open(f))]
DIRS = [('in', 0, 30, 0), ('in-side', 30, 90, 0), ('back-side', 90, 150, 0), ('straight back', 150, 181, 1)]


def chance(r, back):
    t = float(r['opp_s']); return rate(t, float(r['dist_ft']) + (t if back else 0.0))


def keep(r, lo, hi):
    if not (lo <= float(r['dir_deg']) < hi) or r['wall_first'] == '1':
        return False
    return not (r['caught'] == '1' and r['catcher'] not in ('7', '8', '9'))


print('direction        MLB chance 20-80%: balls, sim caught, MLB    | 80-95%: balls, sim, MLB')
for name, lo, hi, back in DIRS:
    out = []
    for plo, phi in [(0.2, 0.8), (0.8, 0.95)]:
        n = c = e = 0
        for r in rows:
            if not keep(r, lo, hi):
                continue
            p = chance(r, back)
            if p is None or not (plo <= p < phi):
                continue
            n += 1; c += r['caught'] == '1'; e += p
        out.append(f'{n:5d} {c / max(n, 1):.2f} {e / max(n, 1):.2f}')
    print(f'{name:16s} ' + '   |   '.join(out))
print('\nprogress toward the landing point (ft) at 1/2/3/4/4.5 s after the release, 20-80% balls, 4.3-5.8 s')
for name, lo, hi, back in DIRS:
    b = [r for r in rows if keep(r, lo, hi) and 4.3 <= float(r['opp_s']) < 5.8 and (lambda p: p is not None and 0.2 <= p < 0.8)(chance(r, back))]
    if len(b) < 5:
        continue
    m = lambda k: st.median(float(r[k]) for r in b if r[k] != 'NaN')
    print(f"{name:16s} n {len(b):3d} caught {sum(r['caught'] == '1' for r in b) / len(b):.2f} time {m('opp_s'):.2f} s, distance {m('dist_ft'):.0f} ft: "
          f"{m('j1'):.1f} {m('j2'):.1f} {m('jump_ft'):.1f} {m('j4'):.1f} {m('j45'):.1f}")
