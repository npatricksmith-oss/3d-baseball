# Find MLB highlight clips of pitcher-fielded ground balls thrown to second, runner on first, 0-1 out (2024; double-plays note §8), from find_chop_clips.py.
# (gb_*.csv in <dir>, events field_out / grounded_into_double_play / force_out / double_play)
# matched to statsapi highlights by play id, for timing the infielders' exchange (catch to
# release). Usage: python3 -I find_if_clips.py <dir> <games to scan> <out.csv>
import csv, glob, json, urllib.request, random, sys, concurrent.futures as cf
rows = []
for f in glob.glob(sys.argv[1] + '/gb_*.csv'):
    rows += [x for x in csv.DictReader(open(f, encoding='utf-8-sig')) if x['hit_location'] == '1' and 'bunt' not in x['des'].lower() and x['on_1b'] and x['outs_when_up'] in ('0','1') and ('to shortstop' in x['des'] or 'to second baseman' in x['des']) and x['events'] in ('grounded_into_double_play','force_out','double_play')]
games = {}
for r in rows: games.setdefault(r['game_pk'], []).append(r)
keys = sorted(games); random.seed(7); random.shuffle(keys)
print(len(rows), 'IF ground-ball outs in', len(keys), 'games', file=sys.stderr)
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
n = int(sys.argv[2])
with cf.ThreadPoolExecutor(8) as ex:
    res = list(ex.map(scan, keys[:n]))
w = csv.writer(open(sys.argv[3], 'w'))
w.writerow(['game_pk', 'ab', 'date', 'events', 'loc', 'outs', 'on_1b', 'ev', 'la', 'des', 'headline', 'url'])
k = 0
for lst in res:
    for r, (h, u) in lst:
        w.writerow([r['game_pk'], r['at_bat_number'], r['game_date'], r['events'], r['hit_location'], r['outs_when_up'], 'y' if r['on_1b'] else '', r['launch_speed'], r['launch_angle'], r['des'], h, u]); k += 1
print(k, 'clips', file=sys.stderr)
