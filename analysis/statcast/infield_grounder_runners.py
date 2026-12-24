# What a runner on second or third who is not forced does on an infield ground ball with 0-1
# out, MLB 2024 (Baseball Savant pitch-level CSVs): he advances, holds, or is put out at the
# next base. By bases, outs and first fielder; then, for a runner on second alone, by exit
# speed and launch angle for each fielder. Bunts, errors and hits are left out. The outcome is
# read from the play's description. Beside the sim's caught_probe example
# (docs/calibration/2026-12-24-stay-costs-the-out-at-first.md).
# Files gb_*.csv in <dir>: statcast_search/csv?all=true&hfBBT=ground%5C.%5C.ball%7C&hfGT=R%7C
#   &hfSea=2024%7C&player_type=batter&type=details with game_date_gt and game_date_lt for about
#   25 days each (Savant stops at 25,000 rows a file).
# Usage: python3 -I infield_grounder_runners.py <dir>
import collections
import csv
import glob
import os
import re
import sys

FIELDERS = {'1': 'P', '3': '1B', '4': '2B', '5': '3B', '6': 'SS'}
SPEED = [0, 60, 70, 80, 90, 100, 125]
LAUNCH = [-90, -50, -30, -15, 0, 10, 20]

by_bases = collections.defaultdict(collections.Counter)
by_ball = collections.defaultdict(collections.Counter)
for path in sorted(glob.glob(os.path.join(sys.argv[1], 'gb_*.csv'))):
    for r in csv.DictReader(open(path, encoding='utf-8-sig')):
        bases = ''.join(n if r[f'on_{n}b'] else '-' for n in '123')
        text, fielder = r['des'], FIELDERS.get(r['hit_location'])
        if bases not in ('-2-', '--3', '-23', '1-3') or r['outs_when_up'] not in ('0', '1') or not fielder:
            continue
        if not r['events'] or r['events'] in ('single', 'double') or 'bunt' in text.lower() or 'error' in text:
            continue
        ahead, base = (r'to 3rd|scores', 'out at 3rd') if bases == '-2-' else (r'scores', 'out at home')
        result = 'out' if base in text else 'advance' if re.search(ahead, text) else 'hold'
        for f in (fielder, 'all'):
            by_bases[bases, r['outs_when_up'], f][result] += 1
            if bases == '-2-':
                by_bases[bases, '0-1', f][result] += 1
        if bases == '-2-' and r['launch_speed'] and r['launch_angle']:
            for name, value, edges in (('mph', float(r['launch_speed']), SPEED), ('launch', float(r['launch_angle']), LAUNCH)):
                for lo, hi in zip(edges, edges[1:]):
                    if lo <= value < hi:
                        by_ball[fielder, name, lo, hi][result] += 1


def line(label, c):
    n = sum(c.values())
    print(f'{label:24} n {n:5}  ' + '  '.join(f'{k} {100 * c[k] / n:3.0f}%' for k in ('advance', 'hold', 'out')))


for key in sorted(by_bases):
    line(' '.join(key), by_bases[key])
print('Runner on second alone:')
for key in sorted(by_ball):
    line(f'{key[0]} {key[1]} {key[2]} to {key[3]}', by_ball[key])
