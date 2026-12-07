# Fielders' reach, stretch and dive (2026-12-07, docs/calibration/2026-12-07-reach-and-dive.md).
# MLB: Statcast's catch-rate breakdown by opportunity time (pitch release to the ball coming
# down, 0.1 s bins) and distance (outfielder's spot to where it lands, 5 ft bins), fetched
# 2026-12-07 from https://baseballsavant.mlb.com/statcast_catch_probability?hang_time=all
# into data/catch_rate_grid.json (the page's own chart data; every tracked season).
# Sim: CSV lines from `cargo run --release -p bb_game --example catch_grid -- <seed> <games>`.
# Usage: python3 -I analysis/statcast/catch_grid.py analysis/statcast/data/catch_rate_grid.json <sim csv>...
import csv, json, sys, collections
grid = json.load(open(sys.argv[1]))
mlb = collections.defaultdict(lambda: [0, 0])  # (t bin, d bin) -> [balls, caught]
for r in grid:
    t = round(float(r['opportunity_time']), 1); d = int(r['distance'])
    n = int(r['balls_in_play']); landed = int(r['balls_landed'])
    mlb[(t, d)][0] += n; mlb[(t, d)][1] += n - landed
sim = collections.defaultdict(lambda: [0, 0]); how = collections.defaultdict(collections.Counter)
rows = []
for f in sys.argv[2:]:
    for r in csv.DictReader(open(f)):
        if not r['opp_s'] or r['opp_s'] == 'opp_s': continue
        rows.append(r)
        t = float(r['opp_s']); d = float(r['dist_ft'])
        tb = round(t, 1); db = 5 * round(d / 5)  # Savant's labels are bin centres (counts rise as 1:2:3 with distance)
        if db == 0: continue  # Savant shows no 0 ft bin
        sim[(tb, db)][0] += 1; sim[(tb, db)][1] += int(r['caught'])
        if r['caught'] == '1': how[(tb, db)][r['how']] += 1
TB = [3.0 + 0.2 * i for i in range(14)]
def agg(tab, t0):
    out = collections.defaultdict(lambda: [0, 0])
    for (t, d), (n, c) in tab.items():
        if t0 - 1e-9 <= t < t0 + 0.2 - 1e-9:
            out[d][0] += n; out[d][1] += c
    return out
def d50(row):
    ds = sorted(row)
    pts = [(d, row[d][1] / row[d][0]) for d in ds if row[d][0] >= 15]
    for (d1, p1), (d2, p2) in zip(pts, pts[1:]):
        if p1 >= 0.5 > p2: return d1 + (p1 - 0.5) / (p1 - p2) * (d2 - d1)
    return float('nan')
import math
def logit50(pts, centre, half=30.0):
    # Logistic fit of caught on distance within centre +- half ft (weighted points (d, n, c)); returns d50, slope.
    pts = [(d, n, c) for d, n, c in pts if abs(d - centre) <= half and n > 0]
    a, b = 0.0, 0.0
    m = sum(d * n for d, n, c in pts) / max(1, sum(n for d, n, c in pts))
    for _ in range(50):
        g0 = g1 = h00 = h01 = h11 = 0.0
        for d, n, c in pts:
            x = d - m; z = max(-30.0, min(30.0, a + b * x)); p = 1 / (1 + math.exp(-z)); w = n * p * (1 - p)
            g0 += c - n * p; g1 += (c - n * p) * x; h00 += w; h01 += w * x; h11 += w * x * x
        det = h00 * h11 - h01 * h01
        if det <= 0: break
        a += (h11 * g0 - h01 * g1) / det; b += (h00 * g1 - h01 * g0) / det
    return (m - a / b if b else float('nan')), b
simraw = collections.defaultdict(list)
for r in rows:
    simraw[round(float(r['opp_s']), 1)].append((float(r['dist_ft']), 1, int(r['caught'])))
print('Distance (ft) at which half the balls are caught, by opportunity time (pitch release to coming down);')
print('logistic fit within 30 ft of the MLB 50% point; width = ft from 75% to 25%')
print(' t s     MLB    sim   sim-MLB   width MLB  sim   (sim n in fit window)')
for t0 in TB:
    a = agg(mlb, t0); m50 = d50(a)
    mp = [(d, n, c) for d, (n, c) in a.items()]
    sp = [x for t in (round(t0, 1), round(t0 + 0.1, 1)) for x in simraw.get(t, [])]
    if m50 != m50: continue
    mf, mb = logit50(mp, m50); sf, sb = logit50(sp, m50)
    nwin = sum(1 for d, n, c in sp if abs(d - m50) <= 30)
    print(f'{t0:4.1f}  {mf:6.1f} {sf:6.1f}  {sf-mf:+6.1f}   {-2*math.log(3)/mb:6.1f} {-2*math.log(3)/sb if sb else float("nan"):6.1f}   ({nwin})')
print('\nCatch rate in rings around the 50% line (MLB d50 per 0.2 s bin; ring = distance minus MLB d50, ft)')
ring = {'mlb': collections.defaultdict(lambda: [0, 0]), 'sim': collections.defaultdict(lambda: [0, 0])}
hw = collections.defaultdict(collections.Counter)
for t0 in TB:
    a = agg(mlb, t0); m50 = d50(a)
    if m50 != m50: continue
    for name, tab in (('mlb', mlb), ('sim', sim)):
        for d, (n, c) in agg(tab, t0).items():
            k = int((d - m50 + 100) // 10) * 10 - 100
            ring[name][k][0] += n; ring[name][k][1] += c
    for (t, d), cn in how.items():
        if t0 - 1e-9 <= t < t0 + 0.2 - 1e-9:
            k = int((d - m50 + 100) // 10) * 10 - 100; hw[k].update(cn)
print(' ring ft     MLB n   rate     sim n   rate    sim catches: stand/stretch/dive')
for k in sorted(set(ring['mlb']) | set(ring['sim'])):
    if not -40 <= k <= 30: continue
    a = ring['mlb'][k]; b = ring['sim'][k]; h = hw[k]
    print(f'{k:+4d}..{k+10:+3d}  {a[0]:7d} {a[1]/max(a[0],1):6.3f}   {b[0]:6d} {b[1]/max(b[0],1):6.3f}    {h["stand"]}/{h["stretch"]}/{h["dive"]}')
n = len(rows); c = sum(r['caught'] == '1' for r in rows)
print(f'\nsim balls {n}, caught {c/n:.3f}; dives by nearest OF {sum(r["dove"]=="1" for r in rows)}')
