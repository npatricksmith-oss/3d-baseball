"""Statcast Basestealing Run Value (target 2B): a runner's success against how often he goes,
by sprint speed. Same saved pages as steal_by_speed.py (one per season).

Usage: python3 -I analysis/statcast/steal_choice_by_rate.py page2023.html page2024.html ...
Runners with at least 100 opportunities. Note docs/calibration/2026-12-13-steal-choice.md §3.
"""
import sys, re, json
from collections import defaultdict
def grab(h):
    m = re.search(r'(?:const|let|var)\s+data\s*=', h)
    return json.JSONDecoder().raw_decode(h[m.end():].lstrip())[0]
rows = []
for f in sys.argv[1:]:
    rows += grab(open(f, encoding='utf-8').read())
print('opportunities %d, attempts %d, pickoffs %d' % (sum(r['n_init'] for r in rows), sum(r['n_sb'] + r['n_cs'] for r in rows), sum(r['n_pk'] for r in rows)))
by = defaultdict(lambda: [0, 0, 0, 0])
for r in rows:
    s, o = r['r_sprint_speed_top50percent'], r['n_init']
    if not s or o < 100: continue
    s = float(s); a = r['n_sb'] + r['n_cs']; f = a / o
    k = (0 if s < 27.5 else 1 if s < 28.5 else 2, 0 if f < 0.02 else 1 if f < 0.05 else 2)
    x = by[k]; x[0] += o; x[1] += a; x[2] += r['n_sb']; x[3] += r['n_pk']
for k in sorted(by):
    o, a, sb, pk = by[k]
    print('%-10s %-5s opp %7d  att/opp %5.2f%%  safe %5.1f%% (n %4d)  pickoffs/opp %.2f%%' % (['<27.5', '27.5-28.5', '>=28.5'][k[0]], ['<2%', '2-5%', '>=5%'][k[1]], o, 100 * a / o, 100 * sb / max(a, 1), a, 100 * pk / o))
