"""Outfield catches on MLB's own balls, by how hard the catch is and which way the man runs, MLB 2024 beside the game
(#141, docs/calibration/2026-12-25-catch-chance-gate.md).

MLB: Savant's play-by-play Outs Above Average data: for each ball its responsible outfielder, where he stood (15 ft
squares), the feet to where the ball came down, Savant's estimate of the chance of a catch, and the result. One file a team:
  https://baseballsavant.mlb.com/visuals/oaa-data?type=Fielding_Team&playerId=<team id>&startYear=2024&endYear=2024
It has no launch angle, so each ball is matched to the season's weekly balls in play (statcast_search/csv,
hfPR=hit_into_play%7C, type=details): same month, fielder, batter's side, exit speed and result, nearest direction.
Savant gives no time either. Its estimate comes from the time and the distance (data/catch_rate_grid.json), so the time is
read back from the estimate; going straight back (150 deg and over) Savant takes the man 1 ft/s slower, which is allowed for.

  python3 -I outfield_chances.py match <oaa dir> <balls dir> > balls.csv
  python3 -I outfield_chances.py input balls.csv > in.csv
  (sim) cargo run --release -p bb_game --example of_chance_replay < in.csv > game.csv          (50 s for 8,300 balls)
  python3 -I outfield_chances.py compare balls.csv in.csv game.csv [game.csv ...]
  python3 -I outfield_chances.py fixture balls.csv in.csv game.csv > sim/crates/bb_game/tests/fixtures/of_chances.csv

`compare` leaves out balls an infielder of the game caught. The handicap is the feet to add to every run so that Savant's
grid gives the catches seen: 0 is Savant's average run, + is harder. How MLB's men made the catches, on their feet or off
them: outfield_dives.py.
"""
import collections, csv, glob, json, math, os, random, sys

PITCH_S = 0.41  # the pitch's release to contact
num = float


def match(oaa, bip):
    plays = collections.defaultdict(list)
    for f in glob.glob(oaa + '/*.json'):
        for r in json.load(open(f)):
            if r['target_id'] not in ('7', '8', '9') or r['intercept_point_x'] is None or r['intercept_fielder_starting_position_x'] is None or r['h_launch_speed'] is None:
                continue
            res = 'hit' if r['is_hit_into_play_basehit'] == '1' else 'err' if r['is_hit_into_play_field_error'] == '1' else 'out'
            plays[int(r['api_game_date_month_mm']), r['target_mlb_id'], r['resp_bat_side'], int(num(r['h_launch_speed'])), res].append(r)
    pairs = []
    for f in glob.glob(bip + '/*.csv'):
        for r in csv.DictReader(open(f, encoding='utf-8-sig')):
            if not (r['launch_speed'] and r['launch_angle'] and r['hc_x'] and r['events']) or r['events'] == 'home_run' or num(r['launch_angle']) < 5:
                continue
            res = 'hit' if r['events'] in ('single', 'double', 'triple') else 'err' if r['events'] == 'field_error' else 'out'
            x, y = 2.5 * (num(r['hc_x']) - 125.42), 2.5 * (198.27 - num(r['hc_y']))
            for pos in (7, 8, 9):
                for ev in {round(num(r['launch_speed'])), int(num(r['launch_speed']) + .5)}:
                    for p in plays.get((int(r['game_date'][5:7]), r['fielder_%d' % pos], r['stand'], ev, res), ()):
                        if p['target_id'] != str(pos):
                            continue
                        ix, iy = p['intercept_point_x'] + 7.5, p['intercept_point_y'] - 7.5  # corner to middle of the square
                        a = abs(math.degrees(math.atan2(ix, iy) - math.atan2(x, y)))
                        if a <= 12:
                            pairs.append((math.hypot(ix - x, iy - y) / 30 + a / 5 if res == 'out' else a / 3, id(p), r['game_pk'] + '_' + r['at_bat_number'], p, r, pos, res))
    pairs.sort(key=lambda c: c[0])
    w = csv.writer(sys.stdout, lineterminator='\n')
    w.writerow('id,ev,la,dir,stand,pos,dist,angle,run_x,run_y,carry,est,caught,game,inning,fielder,des'.split(','))
    seen, balls, k = set(), set(), 0
    for _, i, g, p, r, pos, res in pairs:
        if i in seen or g in balls:
            continue
        seen.add(i); balls.add(g)
        sx, sy = p['intercept_fielder_starting_position_x'] + 7.5, p['intercept_fielder_starting_position_y'] - 7.5
        ix, iy = p['intercept_point_x'] + 7.5, p['intercept_point_y'] - 7.5
        dx, dy, d = ix - sx, iy - sy, p['intercept_point_distance_for_fielder']
        h = math.hypot(dx, dy)
        if h == 0:
            dx, dy, h = -sx, -sy, math.hypot(sx, sy)
        ang = abs(math.degrees(math.atan2(-sx * dy + sy * dx, -sx * dx - sy * dy)))
        w.writerow([k, r['launch_speed'], r['launch_angle'], '%.2f' % math.degrees(math.atan2(ix, iy)), r['stand'], pos, d, '%.1f' % ang,
                    '%.2f' % (dx / h * d), '%.2f' % (dy / h * d), '%.1f' % math.hypot(ix, iy), '%.4f' % p['adj_estimated_success_rate'], int(res == 'out'), g, r['inning'], p['target_mlb_id'], r['des']])  # an error is no catch
        k += 1
    print('outfield balls', sum(map(len, plays.values())), 'matched', k, file=sys.stderr)


def grid():
    cells = collections.defaultdict(lambda: [0, 0])
    for r in json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'data/catch_rate_grid.json'))):
        n = int(r['balls_in_play']); c = cells[round(num(r['opportunity_time']), 1), int(r['distance'])]
        c[0] += n; c[1] += n - int(r['balls_landed'])
    times = sorted({k[0] for k in cells})

    def rate(t, d):
        tb = min(times, key=lambda v: abs(v - t)); lo = 5 * int(d // 5)
        one = lambda b: (lambda c: c[1] / c[0] if c[0] >= 15 else None)(cells.get((tb, max(b, 5)), (0, 0)))
        a, b = one(lo), one(lo + 5)
        if a is None or b is None:
            return a if b is None else b
        return a + (b - a) * (d - lo) / 5
    return times, rate


def read(path):
    return {r['id']: r for r in csv.DictReader(open(path))}


def make_input(path):
    times, rate = grid(); random.seed(2)
    for r in read(path).values():
        est, d = num(r['est']), num(r['dist'])
        # A third of the near-certain balls is enough; runs under 25 ft have no clear direction.
        if d < 25 or not .03 < est < .99 or (est > .96 and random.random() > 1 / 3):
            continue
        pts = [(t, rate(t, d + (t if num(r['angle']) >= 150 else 0))) for t in times]
        pts = [p for p in pts if p[1] is not None]
        t = next((t0 + (est - a) / (b - a) * (t1 - t0) for (t0, a), (t1, b) in zip(pts, pts[1:]) if a <= est <= b and b > a), None)
        if t is not None:
            print(','.join([r['id'], r['ev'], r['la'], r['dir'], r['stand'], r['pos'], r['run_x'], r['run_y'], '%.3f' % (t - PITCH_S), r['carry']]))


def compare(balls, inp, games):
    _, rate = grid(); M = read(balls); S = [read(g) for g in games]
    hang = {l.split(',')[0]: num(l.split(',')[8]) for l in open(inp)}
    infield = {i for s in S for i, r in s.items() if r['caught'] == '1' and r['who'] not in '789'}
    ids = [i for i in S[0] if i not in infield]
    ang, est = (lambda i: num(M[i]['angle'])), (lambda i: num(M[i]['est']))

    def handicap(L, caught):
        lo, hi = -30, 30
        for _ in range(25):
            mid = (lo + hi) / 2
            if sum(rate(hang[i] + PITCH_S, max(5, num(M[i]['dist']) + mid)) or 0 for i in L) > caught:
                lo = mid
            else:
                hi = mid
        return lo
    got = lambda s, L: sum(s[i]['caught'] == '1' for i in L)
    print(len(ids), 'balls;', len(infield), 'left out (an infielder of the game caught them)')
    print('\nhandicap, ft, by the way he runs (0 = straight in, 180 = straight back)')
    for a, b in ((0, 30), (30, 60), (60, 90), (90, 120), (120, 150), (150, 165), (165, 181)):
        L = [i for i in ids if a <= ang(i) < b and .05 < est(i) < .96]
        if len(L) >= 30:
            print(f'{a:3d}-{b:3d} n {len(L):4d} MLB {handicap(L, got(M, L)):+5.1f}  game', *['%+5.1f' % handicap(L, got(s, L)) for s in S])
    print('\nshare caught, by Savant\'s chance')
    for name, a, b in (('all', 0, 181), ('in', 0, 45), ('side', 60, 120), ('back', 150, 181)):
        for p, q in ((.03, .25), (.25, .5), (.5, .75), (.75, .9), (.9, .95), (.95, 1)):
            L = [i for i in ids if a <= ang(i) < b and p <= est(i) < q]
            if len(L) >= 30:
                print(f'{name:5s}{p:.2f}-{q:.2f} n {len(L):4d} MLB {got(M, L) / len(L):.3f}  game', *['%.3f' % (got(s, L) / len(L)) for s in S])


def fixture(balls, inp, game):
    M = read(balls); random.seed(141)
    has_launch = read(game)
    L = [l.strip() for l in open(inp) if l.split(',')[0] in has_launch]; m = lambda l: M[l.split(',')[0]]
    est, ang = (lambda l: num(m(l)['est'])), (lambda l: num(m(l)['angle']))
    mid = lambda l: .25 <= est(l) < .95
    groups = [(120, lambda l: est(l) < .25), (120, lambda l: .25 <= est(l) < .5), (120, lambda l: .5 <= est(l) < .75), (120, lambda l: est(l) >= .95),
              (150, lambda l: mid(l) and ang(l) < 45),
              (150, lambda l: mid(l) and 60 <= ang(l) < 120), (150, lambda l: mid(l) and ang(l) >= 150)]
    pick = {l for n, ok in groups for l in random.sample([l for l in L if ok(l)], n)}
    for l in sorted(pick, key=lambda l: int(l.split(',')[0])):
        print(l, m(l)['est'], m(l)['caught'], m(l)['angle'], sep=',')


if __name__ == '__main__':
    cmd, a = sys.argv[1], sys.argv[2:]
    if cmd == 'match': match(*a)
    elif cmd == 'input': make_input(*a)
    elif cmd == 'compare': compare(a[0], a[1], a[2:])
    elif cmd == 'fixture': fixture(*a)
