"""How much a steal of second varies from attempt to attempt in MLB, for the runner's jump and
the pitcher's delivery time (note docs/calibration/2026-12-13-runner-jump.md).

Usage: python3 -I analysis/statcast/steal_timing_spread.py CT.html PRG2023.html ... -- BSR2023.html ...
  CT.html:  https://baseballsavant.mlb.com/leaderboard/catcher-throwing (saved with curl;
            `allAttempts`: pop, dist (runner's distance from second at the catch, ft), is_cs)
  PRG*.html: pitcher-running-game leaderboard, target base 2B, one season each
  BSR*.html: basestealing-run-value leaderboard, target base 2B, one season each
            (URLs as in steal_by_speed.py; `r_sec_minus_prim_lead_sbx` = ground gained from
            the pitcher's first move to the release on steal attempts)
Optional sim rows (from examples/steal_decisions with STEAL_ROWS=file): --sim rows.csv
"""
import sys, re, json, math
import numpy as np

def grab(path, name):
    h = open(path, encoding='utf-8').read()
    m = re.search(r'(?:const|let|var)\s+' + name + r'\s*=', h)
    return json.JSONDecoder().raw_decode(h[m.end():].lstrip())[0]

def Phi(z):
    return 0.5 * (1 + np.vectorize(math.erf)(z / math.sqrt(2)))

def probit_fit(d, p, y):
    """CS = Phi((dist - d0 - b (pop - 1.9)) / s) by grid search: s is the outcome's spread left
    once the runner's distance at the catch and the pop time are known, ft."""
    best = None
    for d0 in np.arange(50, 66, 0.25):
        for b in np.arange(0, 60, 2.5):
            for s in np.arange(0.5, 8, 0.25):
                q = np.clip(Phi((d - d0 - b * (p - 1.9)) / s), 1e-9, 1 - 1e-9)
                L = -np.sum(y * np.log(q) + (1 - y) * np.log(1 - q))
                if best is None or L < best[0]:
                    best = (L, d0, b, s)
    return best[1:]

args = sys.argv[1:]
sim = None
if '--sim' in args:
    i = args.index('--sim'); sim = args[i + 1]; args = args[:i] + args[i + 2:]
ct, rest = args[0], args[1:]
cut = rest.index('--') if '--' in rest else len(rest)
prg, bsr = rest[:cut], rest[cut + 1:]

a = [x for x in grab(ct, 'allAttempts') if x['pop'] and x['year'] >= 2023]
d = np.array([x['dist'] for x in a]); p = np.array([float(x['pop']) for x in a]); y = np.array([x['is_cs'] for x in a])
print('Catcher Throwing 2023+: %d attempts, distance at the catch mean %.2f ft, sd %.2f ft; pop sd %.3f s; CS %.1f%%' % (len(a), d.mean(), d.std(), p.std(), 100 * y.mean()))
print('  outcome given distance and pop: CS = Phi((dist - %.2f - %.1f (pop - 1.9)) / %.2f)' % probit_fit(d, p, y))

def spread(files, key):
    rows = []
    for f in files:
        for r in grab(f, 'data'):
            k = r['n_sb'] + r['n_cs']
            if k < 1 or r.get(key) in (None, ''):
                continue
            rows.append((k, float(r[key])))
    k = np.array([r[0] for r in rows], float); x = np.array([r[1] for r in rows])
    m = np.sum(k * x) / k.sum(); y2 = (x - m) ** 2; s = k >= 4
    # E[(mean_i - m)^2] = between^2 + within^2 / k, fitted on entities with 4+ attempts
    X = np.c_[np.ones(s.sum()), 1 / k[s]]
    sol = np.linalg.lstsq(X * np.sqrt(k[s])[:, None], y2[s] * np.sqrt(k[s]), rcond=None)[0]
    return len(rows), k.sum(), m, math.sqrt(max(sol[0], 0)), math.sqrt(max(sol[1], 0))

for name, files in (('pitchers', prg), ('runners', bsr)):
    if not files:
        continue
    for key, label in (('r_sec_minus_prim_lead_sbx', 'gain first move to release'), ('r_primary_lead_sbx', 'primary lead')):
        n, k, m, b, w = spread(files, key)
        print('%s (%d, %d attempts): %s mean %.2f ft; between %s sd %.2f ft, attempt to attempt sd %.2f ft' % (name, n, k, label, m, name, b, w))
if bsr:
    sp = []
    for f in bsr:
        for r in grab(f, 'data'):
            k = r['n_sb'] + r['n_cs']
            if k and r.get('r_sprint_speed_top50percent'):
                sp += [float(r['r_sprint_speed_top50percent'])] * k
    print('stealers\' sprint speed over attempts: mean %.2f, sd %.2f ft/s' % (np.mean(sp), np.std(sp)))

if sim:
    t = np.genfromtxt(sim, delimiter=',', names=True)
    print('sim %s: %d races, distance sd %.2f ft; CS = Phi((dist - %.2f - %.1f (pop - 1.9)) / %.2f)' % ((sim, len(t), t['dist'].std()) + probit_fit(t['dist'], t['pop'], t['cs'])))
