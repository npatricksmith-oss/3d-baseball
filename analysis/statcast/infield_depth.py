"""How far in infielders take ground balls: MLB 2024 beside the sim (docs/calibration/2026-12-26-infield-depth.md).

Only balls that a man took and turned into an out: for these Savant's intercept point is the place where he and
the ball met (Tango's infield OAA paper). `in` = his depth at the start less the depth of the ball where he took it.
Both are distances from home, so a step to the side does not count. Input as in infield_range.py.
Usage: python3 -I analysis/statcast/infield_depth.py <oaa dir> <ground-ball dir> <gb_hit_probe dir>
"""
import csv, glob, math, os, sys
from statistics import mean, median, stdev
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from infield_range import mlb

BANDS = [(0, 60), (60, 70), (70, 80), (80, 90), (90, 95), (95, 100), (100, 105), (105, 125)]
NAME = {3: '1B', 4: '2B', 5: '3B', 6: 'SS'}


def sim(d):
    out = []
    for f in glob.glob(d + '/g_*.csv'):
        for r in csv.DictReader(open(f)):
            if r['first_pos'] in '3456' and r['result'] != '' and int(r['outs_made']) > 0:
                x, y, sx, sy = (float(r[k]) for k in ('x', 'y', 'sx', 'sy'))
                b = int(r['bases'])
                out.append(dict(ev=float(r['ev']), la=float(r['la']), pos=int(r['first_pos']), r=math.hypot(sx, sy), ri=math.hypot(x, y),
                                off=math.hypot(sx, sy) * math.sin(math.atan2(x, y) - math.atan2(sx, sy)), on1=bool(b & 1), outs=int(r['outs']), t=float(r['t_touch'])))
    return out


def cell(L):
    if len(L) < 8:
        return f'{"-":>6} {"":>5} {len(L):5d}'
    v = [q['r'] - q['ri'] for q in L]
    return f'{mean(v):6.2f} ±{stdev(v) / len(v) ** .5:4.2f} {len(L):5d}'


if __name__ == '__main__':
    M = [q for q in mlb(sys.argv[1], sys.argv[2])[0] if q['ok']]
    S = sim(sys.argv[3])
    for name, keep in [('all', lambda q: True), ('nobody on first', lambda q: not q['on1']), ('at him (3 m to a side)', lambda q: abs(q['off']) < 3)]:
        print(f'\n{name}: metres in from the start, MLB | sim (mean ± error, n)')
        for pos in (3, 4, 5, 6):
            m, s = ([q for q in L if q['pos'] == pos and keep(q)] for L in (M, S))
            print(f' {NAME[pos]} start depth {mean(q["r"] for q in m):.1f} | {mean(q["r"] for q in s):.1f}')
            for lo, hi in BANDS:
                a, b = ([q for q in L if lo <= q['ev'] < hi] for L in (m, s))
                print(f'   {lo:3d}-{hi:3d} mph {cell(a)} | {cell(b)}   launch {median([q["la"] for q in a] or [0]):5.1f} | {median([q["la"] for q in b] or [0]):5.1f}')
