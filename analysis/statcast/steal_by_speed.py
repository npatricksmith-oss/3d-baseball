"""Statcast Basestealing Run Value leaderboard (Baseball Savant), target base 2B: attempts per
opportunity and the share safe by the runner's sprint speed, per season.

Usage: python3 -I analysis/statcast/steal_by_speed.py page2023.html page2024.html ...
Each file is the saved page of https://baseballsavant.mlb.com/leaderboard/basestealing-run-value
for one season (URL below with {y} set; `curl -o page2024.html '<url>'`). The page's
`data`: one row per runner; n_init = his opportunities, n_sb, n_cs, sprint speed
r_sprint_speed_top50percent, primary lead r_primary_lead in ft).
"""
import sys, re, json
from collections import defaultdict
URL = ('https://baseballsavant.mlb.com/leaderboard/basestealing-run-value?game_type=All&n=0&pitch_hand=all'
       '&runner_moved=All&target_base=2B&split=no&season_end={y}&season_start={y}')
def grab(h, name):
    m = re.search(r'(?:const|let|var)\s+' + name + r'\s*=', h)
    return json.JSONDecoder().raw_decode(h[m.end():].lstrip())[0]
if len(sys.argv) < 2:
    sys.exit('save the page for each season first:\n  ' + URL)
pooled = defaultdict(lambda: [0, 0, 0, 0])
years = []
for f in sys.argv[1:]:
    h = open(f, encoding='utf-8').read()
    d = grab(h, 'data'); y = d[0]['start_year']; years.append(y)
    opp = sum(r['n_init'] for r in d); sb = sum(r['n_sb'] for r in d); cs = sum(r['n_cs'] for r in d)
    print('%d: runners %d, opportunities %d, attempts %d (%.2f%%), safe %.1f%%' % (y, len(d), opp, sb + cs, 100 * (sb + cs) / opp, 100 * sb / (sb + cs)))
    for r in d:
        s = r['r_sprint_speed_top50percent']
        if not s: continue
        k = max(25.5, min(29.5, round(float(s) * 2) / 2))
        x = pooled[k]; x[0] += r['n_init']; x[1] += r['n_sb']; x[2] += r['n_cs']; x[3] += 1
print('pooled %s, by sprint speed (ft/s, nearest 0.5; ends open):' % '-'.join(map(str, years)))
for k in sorted(pooled):
    o, sb, cs, n = pooled[k]
    print('  %.1f  runners %4d  opportunities %6d  attempts/opp %5.2f%%  safe %5.1f%%' % (k, n, o, 100 * (sb + cs) / o, 100 * sb / max(1, sb + cs)))
