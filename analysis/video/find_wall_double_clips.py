# Find MLB highlight clips of 2024 doubles fielded 88 m or more from home and 25 deg or more off
# centre (any base state), for timing the outfielder's pickup of balls at the wall
# (docs/calibration/2026-12-08-wall-balls.md). Usage: python3 -I find_wall_double_clips.py <bip dir> <max games> <out.csv>
# Usage: python3 -I find_double_depth_clips.py <bip dir> <max games> <out.csv> [empty]
# With 'empty': doubles with the bases empty instead (pickup times not biased toward the runner scoring).
import csv, glob, json, math, urllib.request, random, sys, concurrent.futures as cf
EMPTY = len(sys.argv) > 4 and sys.argv[4] == 'empty'
rows = []
for f in sorted(glob.glob(sys.argv[1] + '/bip_*.csv')):
    for r in csv.DictReader(open(f, encoding='utf-8-sig')):
        if r['events'] != 'double': continue
        if EMPTY:
            if r['on_1b'] or r['on_2b'] or r['on_3b']: continue
        pass
        try: d = 2.5 * 0.3048 * math.hypot(float(r['hc_x']) - 125.42, 198.27 - float(r['hc_y']))
        except ValueError: continue
        ang = math.degrees(math.atan2(float(r["hc_x"]) - 125.42, 198.27 - float(r["hc_y"])))
        if d >= 88 and abs(ang) >= 25: r["fd"] = d; rows.append(r)
games = {}
for r in rows: games.setdefault(r['game_pk'], []).append(r)
keys = sorted(games); random.seed(5); random.shuffle(keys); keys = keys[:int(sys.argv[2])]
print(len(rows), 'doubles in', len(games), 'games; scanning', len(keys), file=sys.stderr)
def get(u):
    for _ in range(3):
        try: return json.load(urllib.request.urlopen(u, timeout=30))
        except Exception: pass
def scan(pk):
    c = get(f'https://statsapi.mlb.com/api/v1/game/{pk}/content')
    if not c: return []
    hl = {}
    for it in c.get('highlights', {}).get('highlights', {}).get('items', []):
        mp4 = [p['url'] for p in it.get('playbacks', []) if p['url'].endswith('.mp4')]
        if it.get('guid') and mp4: hl[it['guid']] = (it.get('headline'), mp4[0])
    if not hl: return []
    pbp = get(f'https://statsapi.mlb.com/api/v1/game/{pk}/playByPlay')
    if not pbp: return []
    out = []
    for r in games[pk]:
        for p in pbp['allPlays']:
            if p['atBatIndex'] + 1 == int(r['at_bat_number']):
                for e in p['playEvents']:
                    if e.get('playId') in hl: out.append((r, hl[e['playId']]))
    return out
with cf.ThreadPoolExecutor(8) as ex: res = list(ex.map(scan, keys))
w = csv.writer(open(sys.argv[3], 'w'))
w.writerow(['game_pk', 'ab', 'date', 'outs', 'fd_m', 'ev', 'la', 'des', 'headline', 'url'])
n = 0
for lst in res:
    for r, (h, u) in lst:
        w.writerow([r['game_pk'], r['at_bat_number'], r['game_date'], r['outs_when_up'], f"{r['fd']:.0f}", r['launch_speed'], r['launch_angle'], r['des'], h, u]); n += 1
print(n, 'clips', file=sys.stderr)
