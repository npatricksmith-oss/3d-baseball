"""Catches at the wall, MLB 2024 against the sim (2026-12-13, docs/calibration/2026-12-13-too-few-doubles.md).

Statcast's "wall ball" (mlb.com, "Catch Probability updated to account for walls", 2018): a ball
projected to land within 8 ft of the outfield wall, no more than 8 ft up it. MLB side: Savant 2024
balls in play (fly_hits.py fetch, bip_*.csv) with each park's 2024 fence distances and heights from
Savant's park-factors "dimensions" page (the page's own `var data`, saved as HTML), fence
linear in field angle between the lines (±45°), the gaps (±22.5°) and centre. Only the parts of
the wall no higher than 10 ft are kept (the sim's wall is 8 ft). Direction = Savant hit point.
Sim side: CSV rows of examples/bip_double_probe (free path's first ground or wall touch), the
reference park fence (330/400/330 ft, quadratic).

python3 -I analysis/statcast/wall_ball_catches.py <savant bip dir> <park dims html> <sim csv>...
"""
import csv, glob, json, math, sys, collections

FT = 0.3048
CLUB = {'D-backs': 'AZ', 'Tigers': 'DET', 'Dodgers': 'LAD', 'Red Sox': 'BOS', 'Rangers': 'TEX', 'Reds': 'CIN',
        'White Sox': 'CWS', 'Royals': 'KC', 'Astros': 'HOU', 'Nationals': 'WSH', 'Athletics': 'ATH', 'Giants': 'SF',
        'Orioles': 'BAL', 'Pirates': 'PIT', 'Guardians': 'CLE', 'Blue Jays': 'TOR', 'Mariners': 'SEA', 'Twins': 'MIN',
        'Rays': 'TB', 'Cubs': 'CHC', 'Yankees': 'NYY', 'Marlins': 'MIA', 'Brewers': 'MIL', 'Cardinals': 'STL',
        'Mets': 'NYM', 'Phillies': 'PHI', 'Rockies': 'COL', 'Padres': 'SD', 'Braves': 'ATL', 'Angels': 'LAA'}
KEYS = ['lf_line', 'lf_gap', 'cf', 'rf_gap', 'rf_line']
ANG = [-45.0, -22.5, 0.0, 22.5, 45.0]


def interp(vals, a):
    a = max(-45.0, min(45.0, a))
    for k in range(4):
        if a <= ANG[k + 1]:
            w = (a - ANG[k]) / 22.5
            return vals[k] * (1 - w) + vals[k + 1] * w
    return vals[-1]


def parks(path):
    s = open(path).read(); i = s.index('var data = ') + 11
    out = {}
    for r in json.loads(s[i:s.index(';\n', i)]):
        if r['name_display_club'] in CLUB:
            out[CLUB[r['name_display_club']]] = ([r['distance_' + k] for k in KEYS], [r['height_' + k] for k in KEYS])
    return out


def kind(ev):
    return {'single': '1B', 'double': '2B', 'triple': '3B', 'home_run': 'HR'}.get(ev, 'out')


def mlb(d, pk):
    rows = []
    for f in sorted(glob.glob(d + '/bip_*.csv')):
        for r in csv.DictReader(open(f, encoding='utf-8-sig')):
            p = pk.get(r['home_team'])
            try:
                x = float(r['hc_x']); y = float(r['hc_y']); dist = float(r['hit_distance_sc']); la = float(r['launch_angle'])
            except ValueError:
                continue
            if p is None or la < 10: continue
            a = math.degrees(math.atan2(x - 125.42, 198.27 - y))
            if abs(a) > 45: continue
            fence = interp(p[0], a); h = interp(p[1], a)
            if h > 10.0: continue
            rows.append((dist - fence, kind(r['events']), r['hit_location']))
    return rows


def sim(paths):
    rows = []
    for f in paths:
        for r in csv.DictReader(open(f)):
            if float(r['la']) < 10: continue
            x, y = float(r['land_x']), float(r['land_y'])
            a = math.degrees(math.atan2(x, y))
            if abs(a) > 45: continue
            s = (a / 45.0) ** 2
            fence = 400.0 + (330.0 - 400.0) * s
            d_ft = float(r['land_m']) / FT
            if r['land_kind'] == 'over': d_ft = fence + 30
            k = {'1': '1B', '2': '2B', '3': '3B', '4': 'HR'}.get(r['hit'], 'out')
            rows.append((d_ft - fence, k, ''))
    return rows


def table(name, rows):
    print(f'== {name}')
    print('  ft from wall (projected landing) | balls | out | 1B | 2B | 3B | HR')
    for lo, hi in [(-40, -24), (-24, -16), (-16, -8), (-8, 0), (0, 400)]:
        s = [k for (g, k, _) in rows if lo <= g < hi]
        c = collections.Counter(s); n = len(s) or 1
        print(f'  {lo:4d} to {hi:4d} | {len(s):5d} | ' + ' | '.join(f'{c[k]/n:.3f}' for k in ('out', '1B', '2B', '3B', 'HR')))
    w = [k for (g, k, _) in rows if g >= -8 and k != 'HR']
    c = collections.Counter(w)
    print(f'  wall balls (within 8 ft or past, not HR): {len(w)}, caught {c["out"]/len(w):.3f}, 2B {c["2B"]/len(w):.3f}, 3B {c["3B"]/len(w):.3f}')


if __name__ == '__main__':
    pk = parks(sys.argv[2])
    table('MLB 2024 (walls <= 10 ft)', mlb(sys.argv[1], pk))
    table('sim', sim(sys.argv[3:]))
