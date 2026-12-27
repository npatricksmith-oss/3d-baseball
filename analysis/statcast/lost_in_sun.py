"""What the sun does to MLB's outfield catches, by how near the ball comes to it, beside the game (#148,
docs/calibration/2026-12-25-lost-in-the-sun.md).

The balls and Savant's chance of each catch come from outfield_chances.py (`match`, one balls file a season). MLB's game feed
gives the time of each at-bat and the weather, and its venue list where each park is and the way it faces. From them: where the
sun stood, and the smallest angle between it and the ball as the outfielder saw it on his way (from 0.3 s after contact to
0.15 s before the ball comes down). His run and the flight are a simple model (drag, typical backspin), good to about 2 deg.

  python3 -I lost_in_sun.py games <dir> 2021 2022 2023 2024 2025            (11,900 games, about 6 minutes)
  python3 -I lost_in_sun.py sun <dir> balls_2021.csv [balls_2022.csv ...] > sun.csv
  python3 -I lost_in_sun.py mlb sun.csv
  python3 -I lost_in_sun.py input sun.csv > with.csv;  cut -d, -f1-10 with.csv > without.csv
  (sim) cargo run --release -p bb_game --example of_chance_replay < with.csv > game_with.csv         (the same for without)
  python3 -I lost_in_sun.py compare sun.csv game_without.csv game_with.csv
  python3 -I lost_in_sun.py starts <dir>                                    (day games by weekday)
"""
import collections, concurrent.futures, csv, datetime, glob, json, math, os, sys, urllib.request
import numpy as np

API = 'https://statsapi.mlb.com/api/'
FEED = 'v1.1/game/%d/feed/live?fields=gamePk,gameData,datetime,dateTime,dayNight,venue,id,weather,condition,liveData,plays,allPlays,about,endTime'
CLEAR = ('Sunny', 'Clear', 'Partly Cloudy')
BINS = (0, 3, 5, 7, 10, 15, 20, 30, 45, 60, 90)
FT = .3048


def get(path):
    for left in (3, 2, 1, 0):
        try:
            return json.load(urllib.request.urlopen(API + path, timeout=90))
        except OSError:
            if not left:
                raise


def games(out, years):
    def save(name, path):
        if not os.path.exists('%s/%s.json' % (out, name)):
            data = get(path)
            with open('%s/%s.json' % (out, name), 'w') as f:
                json.dump(data, f)
    save('venues', 'v1/venues?sportId=1&hydrate=location,fieldInfo')
    ids = set()
    for y in years:
        save('schedule_%s' % y, 'v1/schedule?sportId=1&gameType=R&startDate=%s-03-18&endDate=%s-10-06&hydrate=venue' % (y, y))
        ids |= {g['gamePk'] for d in json.load(open('%s/schedule_%s.json' % (out, y)))['dates'] for g in d['games']}
    with concurrent.futures.ThreadPoolExecutor(12) as pool:
        list(pool.map(lambda g: save(g, FEED % g), sorted(ids)))


def sun_at(ts, lat, lon):
    """Height and bearing from north, degrees (the Astronomical Almanac's short formula, good to 0.01 deg)."""
    n = ts / 86400 + 2440587.5 - 2451545
    g = np.radians((357.528 + .9856003 * n) % 360)
    lam = np.radians((280.460 + .9856474 * n) % 360 + 1.915 * np.sin(g) + .020 * np.sin(2 * g))
    eps = np.radians(23.439 - 4e-7 * n)
    ra, dec = np.arctan2(np.cos(eps) * np.sin(lam), np.cos(lam)), np.arcsin(np.sin(eps) * np.sin(lam))
    hour = np.radians((18.697374558 + 24.06570982441908 * n) % 24 * 15 + lon) - ra
    la = np.radians(lat)
    up = np.arcsin(np.sin(la) * np.sin(dec) + np.cos(la) * np.cos(dec) * np.cos(hour))
    return np.degrees(up), np.degrees(np.arctan2(-np.sin(hour), np.tan(dec) * np.cos(la) - np.sin(la) * np.cos(hour))) % 360


def flights(ev, la):
    """Distance and height (m) every 1/60 s: drag 0.35, lift by launch angle."""
    v, a = ev * .44704, np.radians(la)
    vx, vz, x, z = v * np.cos(a), v * np.sin(a), np.zeros_like(v), np.full_like(v, .9)
    k, dt, lift = .5 * 1.19 * .00426 / .1453, 1 / 60, np.where(la > 50, .12, np.clip(.1 + la * .0035, 0, .24))
    xs, zs = [x], [z]
    for _ in range(480):
        s = np.hypot(vx, vz)
        x, z = x + vx * dt, z + vz * dt
        vx, vz = vx - k * s * (.35 * vx + lift * vz) * dt, vz - (9.81 + k * s * (.35 * vz - lift * vx)) * dt
        xs.append(x); zs.append(z)
    return np.array(xs), np.array(zs)


def sun(folder, files):
    parks = {v['id']: v for v in json.load(open(folder + '/venues.json'))['venues']}
    feeds, rows = {}, []
    for f in files:
        for b in csv.DictReader(open(f)):
            pk, at_bat = b['game'].split('_')
            if pk not in feeds:
                path = '%s/%s.json' % (folder, pk)
                feeds[pk] = json.load(open(path)) if os.path.exists(path) else None
            g = feeds[pk]
            park = g and parks.get(g['gameData']['venue']['id'])
            if not park or park['location'].get('azimuthAngle') is None or park['fieldInfo'].get('roofType') == 'Dome':
                continue
            plays, sky = g['liveData']['plays']['allPlays'], g['gameData'].get('weather', {}).get('condition', '')
            if int(at_bat) > len(plays) or 'endTime' not in plays[int(at_bat) - 1]['about'] or sky in ('Dome', 'Roof Closed'):
                continue
            end = datetime.datetime.strptime(plays[int(at_bat) - 1]['about']['endTime'][:19], '%Y-%m-%dT%H:%M:%S')
            at, spot = end.replace(tzinfo=datetime.timezone.utc).timestamp() - 8, park['location']
            where = spot['defaultCoordinates']
            rows.append((b, sky, at, where['latitude'], where['longitude'], spot['azimuthAngle']))
    col = lambda k: np.array([float(r[0][k]) for r in rows])
    at, lat, lon, faces = (np.array([r[k] for r in rows], float) for k in (2, 3, 4, 5))
    up, north = sun_at(at, lat, lon)
    rel, e = np.radians(north - faces), np.radians(up)
    to_sun = np.cos(e) * np.sin(rel), np.cos(e) * np.cos(rel), np.sin(e)
    X, Z = flights(col('ev'), col('la'))
    tick, ball = np.arange(len(X))[:, None], np.arange(len(rows))
    down = np.argmax((Z < 2) & (tick > 10) & (np.gradient(Z, axis=0) < 0), axis=0)
    down = np.where(down == 0, len(X) - 1, down)
    d, carry = np.radians(col('dir')), col('carry') * FT
    land, run = np.stack([np.sin(d), np.cos(d)]) * carry, np.stack([col('run_x'), col('run_y')]) * FT
    along = X * carry / np.maximum(X[down, ball], 1)
    there = np.maximum(np.minimum(down / 60, .7 + np.hypot(*run) / 7), .71)  # he runs at 7 m/s and waits
    gone = np.clip((tick / 60 - .5) / (there - .5), 0, 1)
    dx, dy = (np.stack([np.sin(d), np.cos(d)])[k] * along - (land - run)[k] - run[k] * gone for k in (0, 1))
    dz = Z - 1.65
    cos = (dx * to_sun[0] + dy * to_sun[1] + dz * to_sun[2]) / np.maximum(np.sqrt(dx * dx + dy * dy + dz * dz), 1e-6)
    off = np.where((tick >= 18) & (tick <= np.maximum(down - 9, 18)), np.degrees(np.arccos(np.clip(cos, -1, 1))), 999).min(0)
    out = csv.writer(sys.stdout, lineterminator='\n')
    out.writerow('id,ev,la,dir,stand,pos,run_x,run_y,hang,carry,sun_up,sun_to,nearest,est,caught,sky'.split(','))
    for k, (b, sky, *_) in enumerate(rows):
        out.writerow([k] + [b[c] for c in ('ev', 'la', 'dir', 'stand', 'pos', 'run_x', 'run_y')]
                     + ['%.2f' % (down[k] / 60), b['carry'], '%.1f' % up[k], '%.1f' % (np.degrees(rel[k]) % 360), '%.1f' % off[k], b['est'], b['caught'], sky])


def flies(name):
    return [r for r in csv.DictReader(open(name)) if float(r['la']) >= 20]


def line(name, rows, more=''):
    if rows:
        est = [float(r['est']) for r in rows]
        n, se = len(rows), math.sqrt(sum(p * (1 - p) for p in est))
        print('%-24s %6d  %+6.2f (%.2f)%s' % (name, n, 100 * (sum(int(r['caught']) for r in rows) - sum(est)) / n, 100 * se / n, more))


def mlb(name):
    rows = flies(name)
    day = [r for r in rows if float(r['sun_up']) > 5]
    clear = [r for r in day if r['sky'] in CLEAR]
    print("balls launched at 20 deg or more: number, catches less Savant's estimate in points (standard error)")
    for title, some in (('clear sky', clear), ('cloudy', [r for r in day if r['sky'] in ('Cloudy', 'Overcast')])):
        print(title)
        for lo, hi in zip(BINS, BINS[1:]):
            line('  %d-%d deg from the sun' % (lo, hi), [r for r in some if lo <= float(r['nearest']) < hi])
    print('within 10 deg of the sun, clear sky')
    for lo, hi in ((0, 5), (5, 10), (10, 15), (15, 25), (25, 40), (40, 55), (55, 90)):
        line('  sun %d-%d deg up' % (lo, hi), [r for r in rows if r['sky'] in CLEAR and float(r['nearest']) < 10 and lo <= float(r['sun_up']) < hi])
    print('easy balls (0.95 and over)')
    for title, lo, hi in (('day', 5, 91), ('twilight', -6, 5), ('night', -91, -6)):
        line('  ' + title, [r for r in rows if float(r['est']) >= .95 and lo <= float(r['sun_up']) < hi])


def to_play(name):
    return [r for r in flies(name) if r['sky'] in CLEAR and float(r['sun_up']) > 10 and float(r['nearest']) < 20]


def compare(name, without, with_sun):
    game = [{r['id']: int(r['caught']) for r in csv.DictReader(open(f))} for f in (without, with_sun)]
    rows = [r for r in to_play(name) if r['id'] in game[0] and r['id'] in game[1]]
    print("number, MLB's catches less Savant's estimate (standard error), the game's with the sun less without, points")

    def show(title, some):
        if some:
            a, b = (sum(g[r['id']] for r in some) for g in game)
            line(title, some, '  %+6.2f' % (100 * (b - a) / len(some)))
    for lo, hi in zip(BINS[:6], BINS[1:7]):
        show('%d-%d deg from the sun' % (lo, hi), [r for r in rows if lo <= float(r['nearest']) < hi])
    print('nearer than 5 deg')
    near = [r for r in rows if float(r['nearest']) < 5]
    for key, bands in (('est', (0, .9, .99, 1.01)), ('la', (20, 30, 40, 50, 60, 90))):
        for lo, hi in zip(bands, bands[1:]):
            show('  %s %g-%g' % (key, lo, hi), [r for r in near if lo <= float(r[key]) < hi])


def starts(folder):
    by_day = collections.defaultdict(list)
    for f in glob.glob(folder + '/schedule_*.json'):
        for d in json.load(open(f))['dates']:
            for g in d['games']:
                by_day[datetime.date.fromisoformat(d['date']).weekday()].append(g['dayNight'] == 'day')
    print('share of day games, Monday to Sunday:', ' '.join('%.3f' % (sum(v) / len(v)) for _, v in sorted(by_day.items())))


if __name__ == '__main__':
    verb, args = sys.argv[1], sys.argv[2:]
    if verb == 'games':
        games(args[0], args[1:])
    elif verb == 'sun':
        sun(args[0], args[1:])
    elif verb == 'input':
        for r in to_play(args[0]):
            v = list(r.values())
            print(','.join(v[:10] + ['sun'] + v[10:12]))
    else:
        {'mlb': mlb, 'compare': compare, 'starts': starts}[verb](*args)
