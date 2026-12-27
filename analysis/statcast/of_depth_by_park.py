"""Where outfielders stand in each park, MLB 2023-2025 (2026-12-26, docs/calibration/2026-12-26-outfield-depth-by-park.md).

1. fetch <dir>: start positions for each plate appearance of every batter with 200+ PA (Baseball
   Savant, `/visuals/position_data?type=player_at_bat`; positions rounded to 10 ft), and the
   parks' heights and fences (MLB Stats API).
2. parks <dir>: how much deeper the left, center and right fielder stand in each park.

The rows do not name the park. A club plays half its games at home, so the shift at home is
twice the shift of its batters' mean from the league mean for the same year and batter side.
Do not use the club table (`type=player`): its "norm" columns hide the difference between parks.
Stdlib only. Run with python3 -I.
"""
import collections, glob, json, math, os, statistics as st, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor

BASE = 'https://baseballsavant.mlb.com/visuals/position_data?type=player_at_bat&opponent=&firstBase=&shift=&attempts=1'
CLUBS = 'https://statsapi.mlb.com/api/v1/teams?sportId=1&season=2024&hydrate=venue(fieldInfo,location)'
YEARS = (2023, 2024, 2025)


def get(url):
    for _ in range(3):
        try:
            return json.loads(subprocess.run(['curl', '-s', '-m', '90', url], capture_output=True).stdout)
        except ValueError:
            time.sleep(3)
    raise SystemExit(f'no answer: {url}')


def clubs(d):
    return json.load(open(f'{d}/clubs.json'))['teams']


def fetch(d):
    os.makedirs(d, exist_ok=True)
    json.dump(get(CLUBS), open(f'{d}/clubs.json', 'w'))

    def one(job):
        year, club, x = job
        fn = f"{d}/{year}_{x['player_id']}_{x['bat_side']}.json"
        if os.path.exists(fn):
            return
        rows = get(f"{BASE}&season={year}&batSide={x['bat_side']}&player_id={x['player_id']}&teamId=")['positionData']
        depth = {p: [math.hypot(float(r['start_pos_x']), float(r['start_pos_y'])) for r in rows if r['pos_id'] == p]
                 for p in '789'}
        json.dump({'year': year, 'club': club, 'hand': x['bat_side'], 'depth': depth}, open(fn, 'w'))

    jobs = [(y, c['id'], x) for y in YEARS for c in clubs(d)
            for x in get(f"{BASE}&season={y}&batSide=&player_id=&teamId={c['id']}")['table'] if x['n'] >= 200]
    with ThreadPoolExecutor(2) as pool:
        list(pool.map(one, jobs))


def parks(d):
    league, club = collections.defaultdict(list), collections.defaultdict(list)
    batters = [json.load(open(f)) for f in glob.glob(f'{d}/2*.json')]
    for b in batters:
        for p in '789':
            league[b['year'], b['hand'], p] += b['depth'][p]
    mean = {k: st.mean(v) for k, v in league.items()}
    for b in batters:
        for p in '789':
            if len(b['depth'][p]) >= 150:
                club[b['club'], p].append((st.mean(b['depth'][p]) - mean[b['year'], b['hand'], p], len(b['depth'][p]), b['year']))

    def shift(rows):
        return 2 * sum(a * n for a, n, _ in rows) / sum(n for _, n, _ in rows)

    print(f'{len(batters)} batter seasons. Shift at home, ft (+ deeper), one standard error, and center by year')
    for c in sorted(clubs(d), key=lambda c: -shift(club[c['id'], '8'])):
        v = c['venue']
        cells = [f"{shift(r):+6.1f} ±{2 * st.stdev([a for a, *_ in r]) / math.sqrt(len(r)):.1f}" for r in (club[c['id'], p] for p in '789')]
        years = ' '.join(f"{shift([r for r in club[c['id'], '8'] if r[2] == y]):+.1f}" for y in YEARS)
        print(f"{c['abbreviation']:4} {v['location'].get('elevation') or 0:5} ft  {'  '.join(cells)}   {years}")


if __name__ == '__main__':
    {'fetch': fetch, 'parks': parks}[sys.argv[1]](sys.argv[2])
