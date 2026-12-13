# Find MLB highlight clips of steals of second (caught stealing and safe), for timing the
# cover man's catch-to-tag and where the throw arrives (steal-tag note). Scans statsapi game
# content of one season's regular-season games for highlight headlines about steals.
# Usage: python3 -I find_steal_clips.py <season> <games to scan> <out.csv>
import csv, json, re, random, sys, urllib.request, concurrent.futures as cf
season, n, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]
def get(u):
    for _ in range(3):
        try: return json.load(urllib.request.urlopen(u, timeout=30))
        except Exception: pass
sch = get(f'https://statsapi.mlb.com/api/v1/schedule?sportId=1&season={season}&gameType=R')
pks = [g['gamePk'] for d in sch['dates'] for g in d['games']]
random.seed(11); random.shuffle(pks)
pat = re.compile(r'(caught stealing|throws out|nabs|guns down|cuts down|throw(s)? .* out .*second|steals second|swipes second|stolen base|steal of second|picks off)', re.I)
def scan(pk):
    c = get(f'https://statsapi.mlb.com/api/v1/game/{pk}/content')
    res = []
    if not c: return res
    for it in (c.get('highlights', {}).get('highlights', {}) or {}).get('items', []) or []:
        h = (it.get('headline') or '') + ' | ' + (it.get('blurb') or '')
        if not pat.search(h) or 'third' in h.lower() or 'home' in h.lower(): continue
        mp4 = [p['url'] for p in it.get('playbacks', []) if p['url'].endswith('.mp4')]
        if mp4: res.append((pk, it.get('guid'), it.get('headline'), it.get('blurb'), mp4[0]))
    return res
with cf.ThreadPoolExecutor(12) as ex:
    rs = list(ex.map(scan, pks[:n]))
w = csv.writer(open(out, 'w'))
w.writerow(['game_pk', 'play_id', 'headline', 'blurb', 'url'])
k = 0
for lst in rs:
    for r in lst: w.writerow(r); k += 1
print(k, 'clips from', n, 'games', file=sys.stderr)
