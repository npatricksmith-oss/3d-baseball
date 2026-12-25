"""How often MLB's outfielders leave their feet for a catch, by how hard the catch is, beside the game
(#146, docs/calibration/2026-12-25-fly-dives.md).

No public table has it. MLB puts a video on each game's page for most good plays, and its title or text says how the catch
was made ("diving catch", "slides", "lays out"). Each caught ball of outfield_chances.py is matched to the clips of its game
that name its fielder and also the batter, the inning or the whole play. The clips miss many ordinary catches and some good
ones, and some do not say how, so the shares are the least that MLB's can be.

  python3 -I outfield_dives.py clips <clips dir>                       (2024, 2,429 games, about 1.5 minutes)
  python3 -I outfield_chances.py match <oaa dir> <balls dir> > balls.csv
  python3 -I outfield_dives.py how balls.csv <clips dir> > how.csv
  python3 -I outfield_dives.py compare balls.csv how.csv game.csv [game.csv ...]   (game.csv: example of_chance_replay)

`compare` counts, among the balls the game can play, MLB's catches with a dive and with a slide, and the game's with a dive.
"""
import collections, concurrent.futures, csv, json, os, re, sys, unicodedata, urllib.request

API = 'https://statsapi.mlb.com/api/v1/'
DIVE = re.compile(r'\b(dives?|diving|dove|lays? (it )?(all )?out|laying out|laid out|full extension|fully extended|lunges?|lunging|sprawl\w*)\b')
SLIDE = re.compile(r'\b(slides?|sliding|slid)\b')
LEAP = re.compile(r'\b(leaps?|leaping|jumps?|jumping|wall)\b')
BANDS = [0, .05, .25, .5, .75, .9, .95, 1.01]


def clips(out):
    def get(path):
        for left in (3, 2, 1, 0):
            try:
                return json.load(urllib.request.urlopen(API + path, timeout=60))
            except OSError:
                if not left:
                    raise

    def one(game):
        items = ((get('game/%d/content' % game).get('highlights') or {}).get('highlights') or {}).get('items') or []
        rows = [[i.get('headline'), i.get('description'), i.get('slug'),
                 [k['value'][9:] for k in i.get('keywordsAll') or [] if k.get('type') == 'player']] for i in items]
        with open('%s/%d.json' % (out, game), 'w') as f:
            json.dump(rows, f)
    days = get('schedule?sportId=1&gameType=R&startDate=2024-03-18&endDate=2024-09-30')['dates']
    games = {g['gamePk'] for d in days for g in d['games'] if g['status']['detailedState'].startswith(('Final', 'Completed'))}
    os.makedirs(out, exist_ok=True)
    with concurrent.futures.ThreadPoolExecutor(14) as pool:
        list(pool.map(one, sorted(games)))
    print(len(games), 'games', file=sys.stderr)


def plain(s):
    s = unicodedata.normalize('NFKD', (s or '').lower().replace('-', ' ')).encode('ascii', 'ignore').decode()
    return re.sub(r'[^a-z ]', '', s)


def how_caught(ball, rows):
    """dive, slide, leap, clip (a clip that does not say), or nothing: no clip."""
    batter = re.split(r' (?:flies|lines|pops|hits|out on)\b', plain(ball['des']))[0].split()
    if batter and batter[-1] in ('jr', 'sr', 'ii', 'iii'):
        batter.pop()
    man = re.search(r'(?:left|center|right) fielder ([^.]*?)(?:\.| to |,|  )', ball['des'])
    man = plain(man.group(1)) if man else ''
    play = plain(ball['des'])[:40]
    found = []
    for head, text, slug, players in rows:
        words, slug = plain(head) + ' ' + plain(text), plain(slug)
        if ball['fielder'] not in players and not (man and man in words + ' ' + slug):
            continue
        inning = re.search(r'\b(\d+)(?:st|nd|rd|th)\b', (head or '') + ' ' + (text or ''))
        fits = (2 * (slug[:40] == play) + bool(batter and batter[-1] in (words + ' ' + slug).split())
                + bool(inning and inning.group(1) == ball['inning']))
        if fits:
            found.append((fits, words))
    if not found:
        return ''
    best = max(found)[0]
    words = ' '.join(w for f, w in found if f == best)
    return 'dive' if DIVE.search(words) else 'slide' if SLIDE.search(words) else 'leap' if LEAP.search(words) else 'clip'


def how(balls, folder):
    seen = {}
    w = csv.writer(sys.stdout, lineterminator='\n')
    w.writerow(['id', 'how'])
    for b in csv.DictReader(open(balls)):
        game = b['game'].split('_')[0]
        if game not in seen:
            path = '%s/%s.json' % (folder, game)
            seen[game] = json.load(open(path)) if os.path.exists(path) else []
        w.writerow([b['id'], how_caught(b, seen[game]) if b['caught'] == '1' else ''])


def compare(balls, hows, games):
    ball = {b['id']: b for b in csv.DictReader(open(balls))}
    way = {b['id']: b['how'] for b in csv.DictReader(open(hows))}
    n = collections.Counter(way.values())
    print("all of MLB's balls:", n['dive'], 'caught with a dive,', n['slide'], 'with a slide')
    for name in games:
        rows = [r for r in csv.DictReader(open(name)) if r['who'] in ('0', '7', '8', '9')]
        print(name, '\nchance      balls | MLB caught, dive, slide, no clip | game caught, dive | dives a ball, held')
        for lo, hi in zip(BANDS, BANDS[1:]):
            x = [r for r in rows if lo <= float(ball[r['id']]['est']) < hi]
            mlb = [way[r['id']] for r in x if ball[r['id']]['caught'] == '1']
            got = [r for r in x if r['caught'] == '1']
            dove, tried = sum(r['dove'] == '1' for r in got), sum(r.get('of_dive') == '1' for r in x)
            c, m, g = collections.Counter(mlb), max(1, len(mlb)), max(1, len(got))
            print('%.2f-%.2f %6d | %.3f %.3f %.3f %.3f | %.3f %.3f | %.3f %.2f' % (
                lo, hi, len(x), len(mlb) / max(1, len(x)), c['dive'] / m, c['slide'] / m, c[''] / m,
                len(got) / max(1, len(x)), dove / g, tried / max(1, len(x)), dove / max(1, tried)))


if __name__ == '__main__':
    a = sys.argv[1:]
    if a[0] == 'clips':
        clips(a[1])
    elif a[0] == 'how':
        how(a[1], a[2])
    else:
        compare(a[1], a[2], a[3:])
