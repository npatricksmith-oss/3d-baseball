"""Batter-runner to third on his hit, Retrosheet 2024 (docs/calibration/2026-12-13-triples.md).

Counts triples, doubles, and doubles on which the batter was put out at third (BX3, no error)
by the fielder who handled the ball. Event files: Chadwick mirror on raw GitHub
(seasons/2024/2024TEAM.EVA / .EVN). python3 -I analysis/retrosheet/batter_to_third.py <dir>
"""
import collections, glob, re, sys

c, by = collections.Counter(), collections.Counter()
for f in glob.glob(sys.argv[1] + '/2024*.EV?'):
    for line in open(f, errors='ignore'):
        if not line.startswith('play,'): continue
        ev = line.strip().split(',', 6)[6]
        m = re.match(r'^(D|T)(\d)?', ev)
        if not m or ev.startswith(('DI', 'DGR')): continue
        adv = ev.split('.', 1)[1] if '.' in ev else ''
        if m.group(1) == 'T': k = 'triple'
        elif re.search(r'BX3(?!\([^)]*E)', adv): k = 'out at third'
        elif 'B-3' in adv: k = 'double, to third on throw/error'
        else: k = 'double'
        c[k] += 1; by[(k, m.group(2))] += 1
print(dict(c))
for p in '789':
    d, t, x = by[('double', p)], by[('triple', p)], by[('out at third', p)]
    print(f'fielder {p}: doubles {d} triples {t} out at third {x}; triple share {t / (d + t + x):.3f}, out {x / (d + t + x):.4f}')
