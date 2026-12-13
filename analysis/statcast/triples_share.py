"""Triples as a share of doubles + triples, MLB 2024 (docs/calibration/2026-12-13-triples.md).

By fielder, hit distance, batted-ball type, spray and the batter's sprint speed. Stdlib only.

python3 -I analysis/statcast/triples_share.py <dir with x_*.csv> <sprint.csv>

Savant CSVs: statcast_search/csv?all=true&hfPR=hit_into_play%7C&hfAB=double%7Ctriple%7C&hfGT=R%7C
&hfSea=2024%7C&player_type=batter&game_date_gt=<d0>&game_date_lt=<d1>&type=details, half-month windows.
Sprint speed: leaderboard/sprint_speed?min_season=2024&max_season=2024&min=0&csv=true
"""
import collections, csv, glob, math, sys

rows, seen = [], set()
for f in sorted(glob.glob(sys.argv[1] + '/x_*.csv')):
    for r in csv.DictReader(open(f, encoding='utf-8-sig')):
        k = (r['game_pk'], r['at_bat_number'])
        if k not in seen:
            seen.add(k); rows.append(r)
sprint = {}
for r in csv.DictReader(open(sys.argv[2], encoding='utf-8-sig')):
    try: sprint[r['player_id']] = float(r['sprint_speed'])
    except ValueError: pass


def show(name, key):
    n, t = collections.Counter(), collections.Counter()
    for r in rows:
        k = key(r)
        if k is None: continue
        n[k] += 1; t[k] += r['events'] == 'triple'
    print(name, {k: (n[k], round(t[k] / n[k], 3)) for k in sorted(n)})


def num(r, k):
    try: return float(r[k])
    except ValueError: return None


print(len(rows), collections.Counter(r['events'] for r in rows))
show('fielder', lambda r: r['hit_location'] or None)
show('dist ft (40 ft bins)', lambda r: None if num(r, 'hit_distance_sc') is None else int(num(r, 'hit_distance_sc') // 40 * 40))
show('bb_type', lambda r: r['bb_type'])
show('spray, field (15 deg, - = LF)', lambda r: None if not r['hc_x'] else int((math.degrees(math.atan2(float(r['hc_x']) - 125.42, 198.27 - float(r['hc_y']))) + 45) // 15) * 15 - 45)
show('sprint ft/s', lambda r: None if r['batter'] not in sprint else max(b for b in (0, 26, 27, 28, 29, 30) if sprint[r['batter']] >= b))
