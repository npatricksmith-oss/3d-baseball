"""Called-strike share of taken pitches against the signed distance of the plate crossing from the
ball-widened rulebook zone edge (Statcast per-pitch sz_top/sz_bot; negative = inside), 2 cm bins,
with the 50% point by side (beside / below / above). Same distance rule as swing_curve_by_edge_distance.py
and the sim's probes. For plate-discipline note §37: is MLB's called zone the rulebook zone?

Usage: python3 -I called_strike_by_edge_distance.py <folder of Savant type=details day CSVs>"""
import csv, glob, math, sys
BR = 1.44 / 12; HW = 17 / 24 + BR; FT = 30.48
bins = {}
side = {}
for f in sorted(glob.glob(sys.argv[1] + '/*.csv')):
    for r in csv.DictReader(open(f, encoding='utf-8-sig')):
        if r['game_type'] != 'R' or r['plate_x'] in ('', 'NA') or r['sz_top'] in ('', 'NA'): continue
        d = r['description']
        if d not in ('ball', 'called_strike', 'blocked_ball'): continue
        x = float(r['plate_x']); z = float(r['plate_z']); top = float(r['sz_top']) + BR; bot = float(r['sz_bot']) - BR
        ex = abs(x) - HW; ez = max(z - top, bot - z)
        dist = math.hypot(max(ex, 0), max(ez, 0)) * FT if (ex > 0 or ez > 0) else -min(-ex, -ez) * FT
        b = math.floor(dist / 2) * 2
        if not -20 <= b < 30: continue
        s = 'beside' if ex >= ez else ('above' if z > top - 0.0 and z - top >= bot - z else 'below')
        for key in ('all', s):
            c = bins.setdefault((key, b), [0, 0]); c[0] += 1; c[1] += d == 'called_strike'
for key in ('all', 'beside', 'below', 'above'):
    print(key)
    prev = None
    for b in range(-20, 30, 2):
        c = bins.get((key, b))
        if not c: continue
        p = c[1] / c[0]
        print(f'  {b:+4d}..{b+2:+d} cm  n {c[0]:5d}  called strike {100*p:5.1f}%')
        if prev and prev[1] >= 0.5 > p:
            x = prev[0] + 1 + (prev[1] - 0.5) / (prev[1] - p) * 2
            print(f'  -> 50% at {x:+.1f} cm')
        prev = (b, p)
