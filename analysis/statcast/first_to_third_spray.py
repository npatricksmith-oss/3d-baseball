#!/usr/bin/env python3
"""First to third on an outfield single: MLB (Statcast) against the sim, by where the ball is
fielded, the kind of ball, exit velocity and outs. Stdlib only.

  python3 -I analysis/statcast/first_to_third_spray.py SAVANT_DIR SIM_CSV [SIM_CSV ...]

SAVANT_DIR holds Savant `statcast_search/csv` downloads of regular-season singles
(`hfAB=single|`, `type=details`), one file per date window, named s_*.csv. SIM_CSV is the
output of the `runner_timing` example (columns ev_mph, la_deg, spray_deg, pickup_x, pickup_y).

A chance is a runner on first, second base empty, a single fielded by an outfielder (Statcast
`hit_location` 7/8/9; sim: the first fielder to secure the ball). The runner's result comes from
Statcast's play description: "to 3rd" or "scores" (third base empty) = took third; "out at
3rd/home" = put out; otherwise held. Where the ball was fielded: Statcast's hit coordinates
(hc_x, hc_y; home at (125.42, 198.27), 2.5 ft per unit), the sim's pickup point. Angle is from
home, positive toward right field; "rel" is that angle minus the fielder's normal angle
(LF -30, CF 0, RF +30 degrees), signed so that positive is toward the foul line.
"""
import csv, glob, math, re, sys
from collections import defaultdict

FIELDER_ANGLE = {'LF': -30.0, 'CF': 0.0, 'RF': 30.0}
LINE_SIGN = {'LF': -1.0, 'CF': None, 'RF': 1.0}


def rel_bin(field, angle):
    """Toward the line / straight in / toward the gap (for CF: toward LF or RF)."""
    d = angle - FIELDER_ANGLE[field]
    if field == 'CF':
        return 'straight' if abs(d) < 5 else ('toward RF' if d > 0 else 'toward LF')
    d *= LINE_SIGN[field]
    if abs(d) < 5:
        return 'straight'
    return 'toward line' if d > 0 else 'toward CF'


def ev_bin(ev):
    for edge, name in ((80, '<80'), (90, '80-90'), (100, '90-100')):
        if ev < edge:
            return name
    return '100+'


def kind(la):
    return 'GB' if la < 10 else ('LD' if la < 25 else 'FB')


def mlb(d):
    out = []
    for f in sorted(glob.glob(d + '/s_*.csv')):
        with open(f, newline='', encoding='utf-8-sig') as fh:
            for r in csv.DictReader(fh):
                if not r['on_1b'] or r['on_2b'] or r['hit_location'] not in ('7', '8', '9'):
                    continue
                if r['hc_x'] in ('', 'NA') or r['launch_speed'] in ('', 'NA') or r['launch_angle'] in ('', 'NA'):
                    continue
                desc = r['des']
                rest = desc.split('. ', 1)[1] if '. ' in desc else ''
                if re.search(r'out at (3rd|home)', rest):
                    res = 'out'
                elif ' to 3rd' in rest or ('scores' in rest and (not r['on_3b'] or rest.count('scores') >= 2)):
                    res = 'safe'
                else:
                    res = 'held'
                x, y = float(r['hc_x']) - 125.42, 198.27 - float(r['hc_y'])
                out.append(dict(field={'7': 'LF', '8': 'CF', '9': 'RF'}[r['hit_location']],
                                angle=math.degrees(math.atan2(x, y)), dist_ft=2.5 * math.hypot(x, y),
                                ev=float(r['launch_speed']), la=float(r['launch_angle']),
                                outs=int(r['outs_when_up']), res=res))
    return out


def sim(paths):
    out = []
    for p in paths:
        with open(p) as fh:
            rows = list(csv.DictReader(fh))
        second = {(r['seed'], r['play']) for r in rows if r['start'] == '2'}
        for r in rows:
            if r['start'] != '1' or (r['seed'], r['play']) in second:
                continue
            res = {'safe': 'safe', 'out': 'out'}.get(r['outcome'], 'held')
            x, y = float(r['pickup_x']), float(r['pickup_y'])
            out.append(dict(field=r['field'], angle=math.degrees(math.atan2(x, y)),
                            dist_ft=math.hypot(x, y) / 0.3048, ev=float(r['ev_mph']), la=float(r['la_deg']),
                            outs=int(r['outs']), res=res, secure=float(r['secure_s']),
                            margin=float(r['margin_s']) if r['margin_s'] else None))
    return out


def rate(rows):
    n = len(rows)
    if n == 0:
        return '-'
    s = sum(r['res'] == 'safe' for r in rows)
    o = sum(r['res'] == 'out' for r in rows)
    return f"{100 * s / n:.0f}% ({n})" + (f" out {100 * o / n:.1f}%" if o else '')


def table(title, key, keys, real, model):
    print(f'\n### {title}\n')
    print('| | MLB 2023-25 | Sim |')
    print('|---|---:|---:|')
    for k in keys:
        a = [r for r in real if key(r) == k]
        b = [r for r in model if key(r) == k]
        if a or b:
            print(f'| {k} | {rate(a)} | {rate(b)} |')


def main():
    real, model = mlb(sys.argv[1]), sim(sys.argv[2:])
    print(f'MLB chances {len(real)}, sim chances {len(model)}')
    table('All outfield singles', lambda r: 'all', ['all'], real, model)
    table('By fielder', lambda r: r['field'], ['LF', 'CF', 'RF'], real, model)
    table('By outs', lambda r: r['outs'], [0, 1, 2], real, model)
    rels = ['toward line', 'straight', 'toward CF', 'toward LF', 'toward RF']
    keys = [(f, b) for f in ('LF', 'CF', 'RF') for b in rels]
    table('By fielder and where fielded', lambda r: (r['field'], rel_bin(r['field'], r['angle'])), keys, real, model)
    keys = [(f, k) for f in ('LF', 'CF', 'RF') for k in ('GB', 'LD', 'FB')]
    table('By fielder and kind of ball', lambda r: (r['field'], kind(r['la'])), keys, real, model)
    keys = [(f, k, e) for f in ('CF', 'RF') for k in ('GB', 'LD') for e in ('<80', '80-90', '90-100', '100+')]
    table('Straight in at CF and RF, by kind and exit velocity',
          lambda r: (r['field'], kind(r['la']), ev_bin(r['ev'])) if rel_bin(r['field'], r['angle']) == 'straight' else None,
          keys, real, model)
    dkeys = [(f, d) for f in ('LF', 'CF', 'RF') for d in ('<200', '200-240', '240-280', '280+')]
    def dbin(r):
        d = r['dist_ft']
        return '<200' if d < 200 else '200-240' if d < 240 else '240-280' if d < 280 else '280+'
    table('By fielder and distance from home where fielded (ft)', lambda r: (r['field'], dbin(r)), dkeys, real, model)
    print('\n### Mix: share of each fielder\'s singles by kind, and median distance fielded (ft)\n')
    print('| | MLB GB / LD / FB | Sim GB / LD / FB | MLB median ft | Sim median ft |')
    print('|---|---|---|---:|---:|')
    for f in ('LF', 'CF', 'RF'):
        def mix(rows):
            n = len(rows)
            return ' / '.join(f"{100 * sum(kind(r['la']) == k for r in rows) / n:.0f}" for k in ('GB', 'LD', 'FB'))
        a = [r for r in real if r['field'] == f]
        b = [r for r in model if r['field'] == f]
        med = lambda rows: sorted(r['dist_ft'] for r in rows)[len(rows) // 2]
        print(f'| {f} | {mix(a)} | {mix(b)} | {med(a):.0f} | {med(b):.0f} |')


if __name__ == '__main__':
    main()
