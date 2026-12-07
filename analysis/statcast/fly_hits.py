"""Fly-ball hits, sim against Statcast (2026-12-07, docs/calibration/2026-12-07-fly-ball-hits.md).

Hit rate (home runs left out, as BABIP) of balls launched 25-50 deg, split by exit speed and
launch angle, by carry distance and by spray; then each side's mix with the other side's rates.
Stdlib only.

python3 -I analysis/statcast/fly_hits.py <savant dir with bip_*.csv> <sim csv from the fly_hits example> [...]

Savant CSVs: `statcast_search/csv?all=true&hfPR=hit_into_play%7C&hfGT=R%7C&hfSea=2024%7C&player_type=batter
&game_date_gt=<d0>&game_date_lt=<d1>&type=details` for six-day windows over the 2024 season.
"""
import csv, glob, math, sys

HITS = {'single', 'double', 'triple'}


def real(d):
    out = []
    for f in sorted(glob.glob(d + '/bip_*.csv')):
        with open(f, newline='', encoding='utf-8-sig') as fh:
            for r in csv.DictReader(fh):
                if r['launch_speed'] in ('', 'NA') or r['launch_angle'] in ('', 'NA'):
                    continue
                sp = None
                if r['hc_x'] not in ('', 'NA') and r['hc_y'] not in ('', 'NA'):
                    a = math.degrees(math.atan2(float(r['hc_x']) - 125.42, 198.27 - float(r['hc_y'])))
                    sp = -a if r['stand'] == 'R' else a  # pull-positive
                dist = float(r['hit_distance_sc']) if r['hit_distance_sc'] not in ('', 'NA') else None
                out.append(dict(ev=float(r['launch_speed']), la=float(r['launch_angle']), sp=sp, dist=dist,
                                hr=r['events'] == 'home_run', hit=r['events'] in HITS, ev_name=r['events'],
                                loc=r['hit_location']))
    return out


def sim(paths):
    out = []
    for p in paths:
        with open(p) as fh:
            for r in csv.DictReader(fh):
                out.append(dict(ev=float(r['ev_mph']), la=float(r['la_deg']), sp=float(r['spray_pull_deg']),
                                dist=float(r['carry_ft']), hr=r['hr'] == '1', hit=r['hit'] == '1',
                                caught=r['caught'] == '1', pos=int(r['first_pos']), hang=float(r['hang_s']),
                                ofd=float(r['of_dist_ft']), x=float(r['land_x']), y=float(r['land_y'])))
    return out


def rate(rows):
    nh = [r for r in rows if not r['hr']]
    return (sum(r['hit'] for r in nh) / len(nh) if nh else float('nan')), len(nh)


def binof(x, e):
    if x is None:
        return None
    for i in range(len(e) - 1):
        if e[i] <= x < e[i + 1]:
            return i
    return None


def table(title, key, edges, labels, R, S):
    print(f'\n### {title}\n')
    print('| bin | MLB share % | MLB hit | sim share % | sim hit |')
    print('|---|---|---|---|---|')
    for i, lab in enumerate(labels):
        r = [x for x in R if binof(key(x), edges) == i]
        s = [x for x in S if binof(key(x), edges) == i]
        hr, nr = rate(r)
        hs, ns = rate(s)
        print(f'| {lab} | {100*len(r)/len(R):.1f} | {hr:.3f} (n {nr}) | {100*len(s)/len(S):.1f} | {hs:.3f} (n {ns}) |')


def cross(title, keyf, R, S):
    """Each side's mix with the other side's rates, over cells from keyf (None = skip)."""
    def cells(rows):
        c = {}
        for x in rows:
            if x['hr']:
                continue
            k = keyf(x)
            if k is None:
                continue
            n, h = c.get(k, (0, 0))
            c[k] = (n + 1, h + x['hit'])
        return c
    cr, cs = cells(R), cells(S)
    def mix(a, b):  # a's mix, b's rates (cells missing in b keep a's rate)
        n = sum(v[0] for v in a.values())
        t = 0.0
        for k, (na, ha) in a.items():
            nb, hb = b.get(k, (0, 0))
            t += na * (hb / nb if nb >= 20 else ha / na)
        return t / n
    own = lambda c: sum(v[1] for v in c.values()) / sum(v[0] for v in c.values())
    print(f'\n{title}: MLB {own(cr):.3f}, sim {own(cs):.3f}; sim mix with MLB rates {mix(cs, cr):.3f}; MLB mix with sim rates {mix(cr, cs):.3f}')


def main():
    R = real(sys.argv[1])
    S = sim(sys.argv[2:])
    print(f'MLB {len(R)} balls in play, sim {len(S)}')
    for lo, hi, n in [(-90, 10, 'GB'), (10, 25, 'LD'), (25, 50, 'FB'), (50, 91, 'PU')]:
        r = [x for x in R if lo <= x['la'] < hi]
        s = [x for x in S if lo <= x['la'] < hi]
        print(f'{n}: MLB share {100*len(r)/len(R):.1f}% hit {rate(r)[0]:.3f} HR/ball {sum(x["hr"] for x in r)/len(r):.3f}'
              f' | sim share {100*len(s)/len(S):.1f}% hit {rate(s)[0]:.3f} HR/ball {sum(x["hr"] for x in s)/len(s):.3f}')
    RF = [x for x in R if 25 <= x['la'] < 50]
    SF = [x for x in S if 25 <= x['la'] < 50]
    EVE = [0, 70, 80, 85, 90, 95, 100, 105, 999]
    EVL = ['<70', '70-80', '80-85', '85-90', '90-95', '95-100', '100-105', '105+']
    LAE = [25, 30, 35, 40, 45, 50]
    LAL = ['25-30', '30-35', '35-40', '40-45', '45-50']
    table('Flies 25-50 deg by exit speed', lambda x: x['ev'], EVE, EVL, RF, SF)
    table('Flies 25-50 deg by launch angle', lambda x: x['la'], LAE, LAL, RF, SF)
    DE = [0, 150, 200, 225, 250, 275, 300, 325, 350, 375, 400, 999]
    DL = ['<150', '150-200', '200-225', '225-250', '250-275', '275-300', '300-325', '325-350', '350-375', '375-400', '400+']
    table('Flies 25-50 deg by carry distance ft', lambda x: x['dist'], DE, DL, RF, SF)
    SPE = [-60, -30, -15, 0, 15, 30, 60]
    SPL = ['oppo 30-45', 'oppo 15-30', 'oppo 0-15', 'pull 0-15', 'pull 15-30', 'pull 30-45']
    table('Flies 25-50 deg by spray (pull +)', lambda x: x['sp'], SPE, SPL, RF, SF)
    cross('Flies by EV x LA (5 mph x 5 deg)', lambda x: (int(x['ev'] // 5), int(x['la'] // 5)), RF, SF)
    cross('Flies by EV x LA x spray (5 mph x 5 deg x 15 deg)',
          lambda x: None if x['sp'] is None else (int(x['ev'] // 5), int(x['la'] // 5), int((x['sp'] + 60) // 15)), RF, SF)
    cross('Flies by carry x spray (25 ft x 15 deg)',
          lambda x: None if x['sp'] is None or x['dist'] is None else (int(x['dist'] // 25), int((x['sp'] + 60) // 15)), RF, SF)
    # Mix of where flies go: carry distance x spray share, both sides.
    print('\n### Carry x spray: MLB hit / sim hit (n MLB / n sim), flies 25-50 deg, no HR\n')
    SP3 = [-60, -15, 15, 60]
    SP3L = ['oppo', 'middle', 'pull']
    print('| carry ft | ' + ' | '.join(SP3L) + ' |')
    print('|---|---|---|---|')
    for i, lab in enumerate(DL):
        cells = []
        for j in range(3):
            r = [x for x in RF if not x['hr'] and binof(x['dist'], DE) == i and binof(x['sp'], SP3) == j]
            s = [x for x in SF if not x['hr'] and binof(x['dist'], DE) == i and binof(x['sp'], SP3) == j]
            cells.append(f"{rate(r)[0]:.3f} / {rate(s)[0]:.3f} ({len(r)}/{len(s)})")
        print(f'| {lab} | ' + ' | '.join(cells) + ' |')


main()
