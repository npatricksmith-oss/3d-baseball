"""Width of the swing curve (swing % against signed distance from the ball-widened zone edge) with and
without the spread between batters, for MLB (Savant type=details day CSVs) or the sim
(swing_curve_probe BB_CSV output).

Model, fitted by maximum likelihood on pitches from -20 to +40 cm:
    P(swing) = f_j + (c_k - f_j) * sigmoid((m_k + v_t + u_b - d) / s)
k = count (12), j = strikes (floor), t = pitch group (d50 offset, FF+SI = 0), b = batter (d50 shift
from the pooled rest; only in the 'within' fit), s = common scale. Width 75->25% of the drop = 2 ln3 s.
The 'pooled' fit leaves out u_b, so its s also carries the spread of the batters' own lean.
Batters with fewer than MIN_N pitches in the window share one shift of 0 in the within fit.

Usage: python3 -I swing_curve_within_batter.py savant <folder of day CSVs> [min_n]
       python3 -I swing_curve_within_batter.py sim <csv> [min_n]
Needs numpy."""
import csv, glob, math, sys
import numpy as np

MIN_N = int(sys.argv[3]) if len(sys.argv) > 3 else 100
G = {'FF': 0, 'SI': 0, 'FC': 0, 'SL': 1, 'ST': 1, 'SV': 2, 'CU': 2, 'KC': 2, 'CH': 3, 'FS': 3, 'FO': 3,
     'FourSeam': 0, 'Sinker': 0, 'Cutter': 0, 'Slider': 1, 'Curveball': 2, 'Changeup': 3, 'Splitter': 3}
rows = []
if sys.argv[1] == 'savant':
    SW = {'swinging_strike', 'swinging_strike_blocked', 'foul', 'foul_tip', 'hit_into_play'}
    TK = {'ball', 'called_strike', 'blocked_ball'}
    BR = 1.44 / 12; HW = 17 / 24 + BR; FT = 30.48
    for f in sorted(glob.glob(sys.argv[2] + '/*.csv')):
        for r in csv.DictReader(open(f, encoding='utf-8-sig')):
            if r['game_type'] != 'R' or r['plate_x'] in ('', 'NA') or r['sz_top'] in ('', 'NA'): continue
            d = r['description']
            if d not in SW | TK or (d == 'hit_into_play' and 'bunt' in r['des'].lower()): continue
            if r['pitch_type'] not in G: continue
            x = float(r['plate_x']); z = float(r['plate_z']); top = float(r['sz_top']) + BR; bot = float(r['sz_bot']) - BR
            ex = abs(x) - HW; ez = max(z - top, bot - z)
            dist = math.hypot(max(ex, 0), max(ez, 0)) * FT if (ex > 0 or ez > 0) else -min(-ex, -ez) * FT
            rows.append((r['batter'], int(r['balls']), int(r['strikes']), dist, d in SW, G[r['pitch_type']]))
else:
    for r in csv.DictReader(open(sys.argv[2])):
        if r['ptype'] not in G: continue
        rows.append((r['batter'], int(r['balls']), int(r['strikes']), float(r['dist_cm']), r['swing'] == '1', G[r['ptype']]))
rows = [t for t in rows if -20 <= t[3] < 40 and t[1] <= 3 and t[2] <= 2]
cnt = {}
for t in rows: cnt[t[0]] = cnt.get(t[0], 0) + 1
bats = sorted(b for b, n in cnt.items() if n >= MIN_N)
bix = {b: i + 1 for i, b in enumerate(bats)}  # 0 = pooled rest
B = np.array([bix.get(t[0], 0) for t in rows]); K = np.array([t[1] * 3 + t[2] for t in rows])
J = np.array([t[2] for t in rows]); T = np.array([t[5] for t in rows])
D = np.array([t[3] for t in rows]); Y = np.array([t[4] for t in rows], dtype=float)
nb = len(bats) + 1


def unpack(p):
    c = 1 / (1 + np.exp(-p[0:12])); f = 1 / (1 + np.exp(-p[12:15])); m = p[15:27]
    v = np.concatenate([[0.0], p[27:30]]); s = np.exp(p[30]); u = np.concatenate([[0.0], p[31:]])
    return c, f, m, v, s, u


def nll_grad(p, within):
    c, f, m, v, s, u = unpack(p)
    uu = u[B] if within else 0.0
    a = (m[K] + v[T] + uu - D) / s
    g = 1 / (1 + np.exp(-a))
    P = np.clip(f[J] + (c[K] - f[J]) * g, 1e-9, 1 - 1e-9)
    nll = -np.sum(Y * np.log(P) + (1 - Y) * np.log(1 - P))
    dP = -(Y / P - (1 - Y) / (1 - P))  # d nll / dP
    gr = np.zeros_like(p)
    gr[0:12] = np.bincount(K, dP * g, 12) * c * (1 - c)
    gr[12:15] = np.bincount(J, dP * (1 - g), 3) * f * (1 - f)
    da = dP * (c[K] - f[J]) * g * (1 - g)  # d nll / d a
    gr[15:27] = np.bincount(K, da / s, 12)
    gr[27:30] = np.bincount(T, da / s, 4)[1:]
    gr[30] = np.sum(da * -a)
    if within:
        gb = np.bincount(B, da / s, nb)
        gr[31:] = gb[1:] + p[31:] * 1e-4  # tiny ridge keeps the shifts identified
    return nll, gr


def fit(within):
    p = np.zeros(31 + nb - 1)
    p[0:12] = 1.0; p[12:15] = -3.0; p[15:27] = 5.0; p[30] = math.log(5.0)
    mom = np.zeros_like(p); vel = np.zeros_like(p); lr = 0.05
    for it in range(1, 6001):
        _, gr = nll_grad(p, within)
        gr = gr / len(Y)
        mom = 0.9 * mom + 0.1 * gr; vel = 0.999 * vel + 0.001 * gr * gr
        p -= lr * (mom / (1 - 0.9 ** it)) / (np.sqrt(vel / (1 - 0.999 ** it)) + 1e-8)
        if it == 4000: lr = 0.01
    return p


print(f'pitches {len(Y)}, batters {len(cnt)}, with >= {MIN_N} pitches: {len(bats)} ({sum(cnt[b] for b in bats)} pitches)')
for within in (False, True):
    p = fit(within)
    c, f, m, v, s, u = unpack(p)
    nll, _ = nll_grad(p, within)
    print(f"{'within-batter' if within else 'pooled'}: scale s {s:.2f} cm -> width 75-25% {2 * math.log(3) * s:.1f} cm; nll {nll:.0f}")
    print('  d50 by count (cm) ' + ' '.join(f'{b}-{st}:{m[b * 3 + st]:+.1f}' for b in range(4) for st in range(3)))
    print('  plateau by count % ' + ' '.join(f'{b}-{st}:{100 * c[b * 3 + st]:.0f}' for b in range(4) for st in range(3)))
    print('  floor by strikes % ' + ' '.join(f'{100 * x:.1f}' for x in f) + '; d50 offset SL/CU/CH ' + ' '.join(f'{x:+.1f}' for x in v[1:]))
    if within:
        print(f'  batter shift SD {np.std(u[1:]):.1f} cm (n {nb - 1})')
