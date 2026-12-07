# Find MLB highlight clips of doubles with only a runner on first (2024): Savant double CSVs
# (d-*.csv in <dir>, with names.json: on_1b id -> name) matched to statsapi highlights by play
# id, for timing the race home (pickup, relay, throw, runner). Plays where the runner from first
# was put out at home come first (they show the whole relay), then the others at random.
# Usage: python3 -I find_double_clips.py <dir> <other games to scan> <out.csv>
import csv, glob, json, urllib.request, random, sys, concurrent.futures as cf
names = json.load(open(sys.argv[1] + '/names.json'))
rows = []
for f in glob.glob(sys.argv[1] + '/d-*.csv'):
    rows += [x for x in csv.DictReader(open(f, encoding='utf-8-sig')) if x['on_1b'] and not x['on_2b'] and not x['on_3b']]
def fate(r):
    nm = names.get(r['on_1b'], '?'); d = r['des']
    if nm not in d: return '?'
    t = d[d.index(nm) + len(nm):].lstrip()
    return 'scored' if t.startswith('scores') else 'out_home' if t.startswith('out at home') else 'out' if t.startswith('out') else 'held'
games = {}
for r in rows: r['fate'] = fate(r); games.setdefault(r['game_pk'], []).append(r)
first = sorted({r['game_pk'] for r in rows if r['fate'] == 'out_home'})
rest = sorted(set(games) - set(first)); random.seed(11); random.shuffle(rest)
keys = first + rest[:int(sys.argv[2])]
print(len(rows), 'doubles,', len(first), 'games with an out at home', file=sys.stderr)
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
    res = list(ex.map(scan, keys))
w = csv.writer(open(sys.argv[3], 'w'))
w.writerow(['game_pk', 'ab', 'date', 'fate', 'outs', 'loc', 'ev', 'la', 'dist', 'des', 'headline', 'url'])
k = 0
for lst in res:
    for r, (h, u) in lst:
        w.writerow([r['game_pk'], r['at_bat_number'], r['game_date'], r['fate'], r['outs_when_up'], r['hit_location'], r['launch_speed'], r['launch_angle'], r['hit_distance_sc'], r['des'], h, u]); k += 1
print(k, 'clips', file=sys.stderr)
