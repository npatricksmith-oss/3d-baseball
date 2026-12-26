"""What a fielder's sprint speed is worth in MLB, and how much quicker fast men start (#801,
docs/calibration/2026-12-26-fielders-speed.md).

  python3 -I speed_in_the_field.py <dir>

<dir> holds, for each season Y (all from https://baseballsavant.mlb.com):
  sprint_Y.csv   /leaderboard/sprint_speed?min_season=Y&max_season=Y&position=&team=&min=0&csv=true
  splits_Y.csv   /leaderboard/running_splits?type=raw&bats=&year=Y&position=&team=&min=0&csv=true
  jump_Y.html    /leaderboard/outfield_jump?year=Y&min=1
  oaa_<team>_Y.json   /visuals/oaa-data?type=Fielding_Team&playerId=<team id>&startYear=Y&endYear=Y

One step is ten grade points of `Speed`: 1.509 ft/s (0.46 m/s). Prints
1. outs above average for one step, a man playing his position all season (each man's outs over Savant's
   chance on the balls he was responsible for, against his speed, weighted by balls);
2. for outfielders the same for one ball, by the way he had to run;
3. the time over the first 15, 30 and 90 ft for 1 ft/s more, and the sd of what is left between men of one
   speed that comes back the next year;
4. Outfielder Jump: feet more in the first 1.5 s from the pitch's release and in the next 1.5 s for 1 ft/s more.
"""
import collections
import csv
import glob
import json
import math
import re
import sys

import numpy as np

STEP = 1.509


def table(path):
    return list(csv.DictReader(open(path, encoding='utf-8-sig')))


def line(x, y, w, extra=None):
    """Weighted least squares: slope on x, its robust error, and the residuals."""
    a = np.column_stack([x, np.ones(len(x)) if extra is None else extra])
    inverse = np.linalg.pinv(a.T @ (a * w[:, None]))
    b = inverse @ (a.T @ (w * y))
    left = y - a @ b
    e = (left * w)[:, None] * a
    return b[0], math.sqrt((inverse @ (e.T @ e) @ inverse)[0, 0]), left


def outs(folder, speed):
    men = collections.defaultdict(lambda: [0, 0.0])
    total, clubs, balls = collections.Counter(), set(), []
    for f in glob.glob(folder + '/oaa_*.json'):
        team, year = re.search(r'oaa_(\d+)_(\d+)', f).groups()
        clubs.add((team, year))
        for r in json.load(open(f)):
            pos, chance = int(r['target_id']), r['adj_estimated_success_rate']
            if chance is None:
                continue
            total[pos] += 1
            who = year, r['target_mlb_id']
            men[(*who, pos)][0] += 1
            men[(*who, pos)][1] += r['outs_above_average']
            if pos >= 7 and who in speed and r['intercept_point_x'] is not None and r['intercept_fielder_starting_position_x'] is not None:
                sx, sy = r['intercept_fielder_starting_position_x'] + 7.5, r['intercept_fielder_starting_position_y'] - 7.5
                dx, dy = r['intercept_point_x'] + 7.5 - sx, r['intercept_point_y'] - 7.5 - sy
                if (dx or dy) and r['intercept_point_distance_for_fielder'] >= 25 and .03 < chance < .99:
                    way = abs(math.degrees(math.atan2(-sx * dy + sy * dx, -sx * dx - sy * dy)))
                    balls.append((speed[who] / STEP, r['outs_above_average'], way, pos))
    print('1. outs a season for one step of speed')
    for name, ps in (('1B', [3]), ('2B', [4]), ('3B', [5]), ('SS', [6]), ('2B 3B SS', [4, 5, 6]), ('LF', [7]), ('CF', [8]), ('RF', [9]), ('LF CF RF', [7, 8, 9])):
        rows = [(speed[y, i] / STEP, a[1] / a[0], a[0], p) for (y, i, p), a in men.items() if p in ps and (y, i) in speed]
        x, y, n, pos = np.array(rows).T
        season = sum(total[p] for p in ps) / len(clubs) / len(ps)
        b, e, _ = line(x, y, n, np.array([pos == p for p in ps]).T * 1.0)
        print(f'   {name:9} {b * season:5.1f} +- {e * season:.1f}  ({len(rows)} fielder seasons, {season:.0f} balls a season)')
    x, y, way, pos = np.array(balls).T
    print('2. outs for one ball (25 ft and more, chance 3 to 99%), by the way he runs (0 = straight in)')
    for a, b in ((0, 45), (45, 135), (135, 181)):
        m = (way >= a) & (way < b)
        s, e, _ = line(x[m], y[m], np.ones(m.sum()), np.array([pos[m] == p for p in (7, 8, 9)]).T * 1.0)
        print(f'   {a:3}-{b:3} deg {s:.4f} +- {e:.4f} ({m.sum()} balls)')


def splits(folder, years):
    rows = []
    for y in years:
        speed = {r['player_id']: r for r in table(f'{folder}/sprint_{y}.csv')}
        for r in table(f'{folder}/splits_{y}.csv'):
            s = speed.get(r['player_id'])
            if s and int(s['competitive_runs'] or 0) >= 40:
                rows.append((y, r['player_id'], float(s['sprint_speed']), r['bat_side'], [float(r[f'seconds_since_hit_{ft:03}']) for ft in (15, 30, 90)]))
    v = np.array([r[2] for r in rows])
    side = np.array([[r[3] == 'L', r[3] == 'S', 1] for r in rows]) * 1.0
    print(f'3. running splits, {len(rows)} player seasons: quicker for 1 ft/s; sd between men of one speed that lasts')
    for k, ft in enumerate((15, 30, 90)):
        b, e, left = line(v, np.array([r[4][k] for r in rows]), np.ones(len(rows)), side)
        by = {(r[0], r[1]): x for r, x in zip(rows, left)}
        pairs = np.array([(by[y, i], by[y + 1, i]) for y, i in by if (y + 1, i) in by])
        print(f'   {ft:2} ft {-b:.4f} +- {e:.4f} s; {math.sqrt(max(0.0, np.cov(pairs.T)[0, 1])):.4f} s')


def jump(folder, years, speed):
    rows = []
    for y in years:
        page = open(f'{folder}/jump_{y}.html').read()
        data, _ = json.JSONDecoder().raw_decode(page[page.index('var data = [') + 11:])
        rows += [(speed[str(y), r['resp_fielder_id']], float(r['n']), r) for r in data if (str(y), r['resp_fielder_id']) in speed]
    x, n = np.array([r[0] for r in rows]), np.array([r[1] for r in rows])
    print(f'4. Outfielder Jump, {len(rows)} seasons: feet more for 1 ft/s')
    for name, key in (('first 1.5 s', 'f_reaction_distance'), ('next 1.5 s', 'f_burst_distance'), ('toward the ball in 3 s', 'f_bootup_distance')):
        b, e, _ = line(x, np.array([float(r[2][key]) for r in rows]), n)
        print(f'   {name:23} {b:.2f} +- {e:.2f}')


def main():
    folder = sys.argv[1]
    years = sorted(int(re.search(r'(\d+)\.csv', f).group(1)) for f in glob.glob(folder + '/sprint_*.csv'))
    speed = {(str(y), r['player_id']): float(r['sprint_speed']) for y in years for r in table(f'{folder}/sprint_{y}.csv') if int(r['competitive_runs'] or 0) >= 20}
    outs(folder, speed)
    splits(folder, years)
    jump(folder, years, speed)


if __name__ == '__main__':
    main()
