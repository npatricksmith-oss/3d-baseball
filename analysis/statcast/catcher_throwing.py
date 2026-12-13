"""Statcast Catcher Throwing leaderboard (Baseball Savant): league means of the steal race
and the caught-stealing rate by the runner's distance from second when the pitch crosses
the plate and the catcher's pop time (per-attempt points the page carries, 2016-2026).

Usage: python3 -I analysis/statcast/catcher_throwing.py [page.html]
Without an argument it downloads https://baseballsavant.mlb.com/leaderboard/catcher-throwing
(the page's `data`: per catcher, current season; `allAttempts`: pop, dist, is_cs per attempt).
"""
import sys, json, urllib.request, statistics as st
from collections import defaultdict
if len(sys.argv) > 1:
    h = open(sys.argv[1], encoding='utf-8').read()
else:
    h = urllib.request.urlopen('https://baseballsavant.mlb.com/leaderboard/catcher-throwing').read().decode('utf-8')
def grab(name):
    import re
    m = re.search(r'(?:const|let|var)\s+' + name + r'\s*=', h)
    j = m.end()
    return json.JSONDecoder().raw_decode(h[j:].lstrip())[0]
d = grab('data'); a = grab('allAttempts')
def w(k):
    s = n = 0
    for r in d:
        if r.get(k) not in (None, ''):
            s += float(r[k]) * r['n']; n += r['n']
    return s / n
print('season', d[0]['timeframe'], 'catchers', len(d), 'attempts', sum(r['n'] for r in d))
for k in ['start_distance_to_target', 'distance_to_target', 'time_to_target', 'pop_time', 'exchange_time', 'flight_time', 'arm_strength', 'time_diff', 'seasonal_sprint_speed', 'rate_cs', 'rate_throw_tracked']:
    print('  %-26s %.4f' % (k, w(k)))
for yr in (None, 2024, 2025, 2026):
    xs = [x for x in a if x['pop'] and (yr is None or x['year'] == yr)]
    pops = [float(x['pop']) for x in xs]
    print('attempts', yr or 'all', len(xs), 'pop mean %.3f sd %.3f' % (st.mean(pops), st.pstdev(pops)), 'dist mean %.1f sd %.1f' % (st.mean(x['dist'] for x in xs), st.pstdev([x['dist'] for x in xs])), 'CS %.1f%%' % (100 * st.mean(x['is_cs'] for x in xs)))
# CS rate by dist (ft from 2B at plate) and pop, 2022-2026 (after the 2023 rule change the leads grew)
cells = defaultdict(lambda: [0, 0])
for x in a:
    if not x['pop'] or x['year'] < 2023: continue
    db = int(x['dist'] // 3) * 3; pb = round(float(x['pop']) * 10) / 10
    cells[(db, pb)][0] += 1; cells[(db, pb)][1] += x['is_cs']
pbs = [1.8, 1.9, 2.0, 2.1]
print('CS rate (2023-2026) by distance from 2B at the plate (ft) and pop (s, rounded to 0.1):')
print('dist   ' + ''.join('  pop %.1f      ' % p for p in pbs))
for db in range(45, 72, 3):
    print('%2d-%2d ' % (db, db + 3) + ''.join(('  %5.1f%% (%4d)' % (100 * cells[(db, p)][1] / cells[(db, p)][0], cells[(db, p)][0])) if cells[(db, p)][0] >= 20 else '        -      ' for p in pbs))
