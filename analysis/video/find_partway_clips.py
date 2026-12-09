# Find MLB 2024 highlight clips of balls in the air to the outfield (launch angle 10 deg or more,
# fielded 60 m or more out) with only a runner on first and fewer than two out, for timing how far
# and how fast the runner goes partway while the ball is in the air
# (docs/calibration/2026-12-09-partway-hold.md).
# Usage: python3 -I find_partway_clips.py <bip dir> <max games> <out.csv> <events, comma list>
import csv, glob, json, math, urllib.request, random, sys, concurrent.futures as cf
EV = set(sys.argv[4].split(','))
rows = []
for f in sorted(glob.glob(sys.argv[1] + '/bip_*.csv')):
    for r in csv.DictReader(open(f, encoding='utf-8-sig')):
        if r['events'] not in EV: continue
        if not r['on_1b'] or r['on_2b'] or r['on_3b'] or r['outs_when_up'] == '2': continue
        try:
            d = 2.5 * 0.3048 * math.hypot(float(r['hc_x']) - 125.42, 198.27 - float(r['hc_y']))
            la = float(r['launch_angle'])
        except ValueError: continue
        if d >= 60 and la >= 10: r['fd'] = d; rows.append(r)
games = {}
for r in rows: games.setdefault(r['game_pk'], []).append(r)
keys = sorted(games); random.seed(9); random.shuffle(keys); keys = keys[:int(sys.argv[2])]
print(len(rows), 'plays in', len(games), 'games; scanning', len(keys), file=sys.stderr)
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
w.writerow(['game_pk', 'ab', 'date', 'event', 'outs', 'fd_m', 'ev', 'la', 'hang', 'des', 'headline', 'url'])
n = 0
for lst in res:
    for r, (h, u) in lst:
        w.writerow([r['game_pk'], r['at_bat_number'], r['game_date'], r['events'], r['outs_when_up'], f"{r['fd']:.0f}", r['launch_speed'], r['launch_angle'], r.get('hang_time', ''), r['des'], h, u]); n += 1
print(n, 'clips', file=sys.stderr)
