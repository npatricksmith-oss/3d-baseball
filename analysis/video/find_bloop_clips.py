# Find MLB highlight clips of bloopers an infielder ran back on (2024; short-flies note,
# docs/calibration/2026-12-07-short-flies.md): Savant ball-in-play CSVs (bip_*.csv in <dir>),
# launch 20-50 deg, hit_distance_sc 140-260 ft, caught by an infielder (hit_location 3-6) or a
# hit, matched to statsapi highlights by play id. Usage:
# python3 -I find_bloop_clips.py <dir> <out.csv>
import csv, glob, json, urllib.request, sys, concurrent.futures as cf
HITS = {'single', 'double', 'triple'}
rows = []
for f in glob.glob(sys.argv[1] + '/bip_*.csv'):
    for x in csv.DictReader(open(f, encoding='utf-8-sig')):
        try: la = float(x['launch_angle']); d = float(x['hit_distance_sc'])
        except ValueError: continue
        if 20 <= la <= 50 and 140 <= d <= 260 and (x['hit_location'] in ('3', '4', '5', '6') or x['events'] in HITS):
            rows.append(x)
games = {}
for r in rows: games.setdefault(r['game_pk'], []).append(r)
print(len(rows), 'bloopers in', len(games), 'games', file=sys.stderr)
def get(u):
    for _ in range(3):
        try: return json.load(urllib.request.urlopen(u, timeout=30))
        except Exception: pass
def scan(pk):
    c = get(f'https://statsapi.mlb.com/api/v1/game/{pk}/content')
    if not c: return []
    hl = {}
    for it in c.get('highlights', {}).get('highlights', {}).get('items', []):
        pid = it.get('guid')
        mp4 = [p['url'] for p in it.get('playbacks', []) if p['url'].endswith('.mp4')]
        if pid and mp4: hl[pid] = (it.get('headline'), mp4[0])
    if not hl: return []
    pbp = get(f'https://statsapi.mlb.com/api/v1/game/{pk}/playByPlay')
    if not pbp: return []
    out = []
    for r in games[pk]:
        ab = int(r['at_bat_number'])
        for p in pbp['allPlays']:
            if p['atBatIndex'] + 1 == ab:
                for e in p['playEvents']:
                    if e.get('playId') in hl: out.append((r, hl[e['playId']]))
    return out
with cf.ThreadPoolExecutor(8) as ex:
    res = list(ex.map(scan, sorted(games)))
w = csv.writer(open(sys.argv[2], 'w'))
w.writerow(['game_pk', 'ab', 'date', 'events', 'loc', 'ev', 'la', 'dist', 'hc_x', 'hc_y', 'stand', 'des', 'headline', 'url'])
k = 0
for lst in res:
    for r, (h, u) in lst:
        w.writerow([r['game_pk'], r['at_bat_number'], r['game_date'], r['events'], r['hit_location'], r['launch_speed'], r['launch_angle'], r['hit_distance_sc'], r['hc_x'], r['hc_y'], r['stand'], r['des'], h, u]); k += 1
print(k, 'clips', file=sys.stderr)
