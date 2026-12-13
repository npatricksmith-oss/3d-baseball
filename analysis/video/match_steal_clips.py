# Keep the highlight clips (from find_steal_clips.py) that show a steal of second on a pitch:
# the clip's play id is a pitch, and the play's events then record a stolen base of second or
# a caught stealing at second. Usage: python3 -I match_steal_clips.py <clips.csv> <out.csv>
import csv, json, sys, urllib.request, concurrent.futures as cf
def get(u):
    for _ in range(3):
        try: return json.load(urllib.request.urlopen(u, timeout=30))
        except Exception: pass
rows = list(csv.DictReader(open(sys.argv[1])))
bad = ('first pitch', 'picks off', 'at the plate', 'at 3rd', 'third', 'home', 'catch', 'homer', 'leaping')
rows = [r for r in rows if not any(b in r['headline'].lower() for b in bad)]
games = {}
for r in rows: games.setdefault(r['game_pk'], []).append(r)
def scan(pk):
    pbp = get(f'https://statsapi.mlb.com/api/v1/game/{pk}/playByPlay')
    out = []
    if not pbp: return out
    for r in games[pk]:
        for p in pbp['allPlays']:
            ev = p['playEvents']
            for i, e in enumerate(ev):
                if e.get('playId') != r['play_id']: continue
                # the steal action that follows this pitch (or the play's own runners)
                kinds = [x.get('details', {}).get('eventType', '') for x in ev[i + 1:i + 3] if x.get('type') == 'action']
                kinds += [x['details'].get('eventType', '') for x in p.get('runners', []) if x['details'].get('playIndex', -1) in (i, i + 1, i + 2)]
                k = [s for s in kinds if s in ('stolen_base_2b', 'caught_stealing_2b')]
                if k:
                    out.append(dict(r, kind=k[0], inning=p['about']['inning'], ab=p['atBatIndex'] + 1, pitch_index=i))
    return out
with cf.ThreadPoolExecutor(10) as ex:
    res = [x for l in ex.map(scan, list(games)) for x in l]
w = csv.DictWriter(open(sys.argv[2], 'w'), fieldnames=['game_pk', 'ab', 'inning', 'pitch_index', 'kind', 'play_id', 'headline', 'blurb', 'url'])
w.writeheader()
for r in res: w.writerow(r)
print(len(res), 'steal clips of', len(rows), file=sys.stderr)
