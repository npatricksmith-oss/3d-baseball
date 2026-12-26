"""What batted balls become at Coors Field, MLB 2023-2025 (2026-12-26, docs/calibration/2026-12-26-outfield-depth-by-park.md).

1. fetch <dir>: every ball in play in the Rockies' home and road games, both clubs (Savant search).
2. table <dir> [sim.csv]: outcomes by launch angle, home against road; beside the sim if given.
   sim.csv has one line for each ball in play: H or R, game, exit speed in mph, launch angle in
   degrees, outcome (1B, 2B, 3B, HR or out).
Stdlib only. Run with python3 -I.
"""
import collections, csv, glob, os, subprocess, sys, time

BASE = ('https://baseballsavant.mlb.com/statcast_search/csv?all=true&type=details&hfGT=R%7C&team=COL'
        '&hfPR=hit%5C.%5C.into%5C.%5C.play%7C&min_pitches=0&min_results=0')
MONTHS = [('03-20', '04-30'), ('05-01', '05-31'), ('06-01', '06-30'), ('07-01', '07-31'), ('08-01', '08-31'), ('09-01', '10-05')]
HITS = {'single': '1B', 'double': '2B', 'triple': '3B', 'home_run': 'HR'}
KINDS = [('all', -91, 91), ('ground ball, under 10', -91, 10), ('line drive, 10-25', 10, 25), ('fly, 25-50', 25, 50), ('pop-up, over 50', 50, 91)]


def fetch(d):
    os.makedirs(d, exist_ok=True)
    for y in (2023, 2024, 2025):
        for a, b in MONTHS:
            for side in ('Home', 'Road'):
                for who in ('batter', 'pitcher'):
                    fn = f'{d}/{side}_{y}_{a}_{who}.csv'
                    url = f'{BASE}&hfSea={y}%7C&game_date_gt={y}-{a}&game_date_lt={y}-{b}&home_road={side}&player_type={who}'
                    subprocess.run(['curl', '-sL', '-m', '120', url, '-o', fn], check=True)
                    time.sleep(1)


def mlb(d, side):
    rows = [x for f in glob.glob(f'{d}/{side}_*.csv') for x in csv.DictReader(open(f, encoding='utf-8-sig'))]
    return [(x['game_pk'], float(x['launch_speed']), float(x['launch_angle']), HITS.get(x['events'], 'out'))
            for x in rows if x['launch_speed'] and x['launch_angle']]


def table(d, sim=None):
    data = [('MLB', 'Coors', mlb(d, 'Home')), ('MLB', 'road', mlb(d, 'Road'))]
    if sim:
        rows = list(csv.reader(open(sim)))
        data += [('sim', name, [(g, float(v), float(a), o) for k, g, v, a, o in rows if k == key]) for name, key in (('Denver', 'H'), ('others', 'R'))]
    for kind, lo, hi in KINDS:
        print(kind)
        for who, park, balls in data:
            games = len({b[0] for b in balls})
            x = [b for b in balls if lo <= b[2] < hi]
            n = collections.Counter(b[3] for b in x)
            print(f'  {who} {park:7} {len(x) / games:5.1f} a game, {sum(b[1] for b in x) / len(x):5.1f} mph  '
                  + '  '.join(f'{h} {n[h] / len(x):.3f}' for h in HITS.values()) + f"  hits {1 - n['out'] / len(x):.3f}")


if __name__ == '__main__':
    {'fetch': fetch, 'table': table}[sys.argv[1]](*sys.argv[2:])
