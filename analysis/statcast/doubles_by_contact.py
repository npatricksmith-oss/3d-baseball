# Two-out wall doubles (2026-12-04, docs/calibration/2026-12-04-two-out-wall-doubles.md). Usage: python3 -I analysis/statcast/doubles_by_contact.py <savant csv dir> <bip_double_probe csv>...
import csv, sys, glob, math, collections
MPH = 0.44704
def mlb(d):
    rows = []
    for f in sorted(glob.glob(d + '/sc_*.csv')):
        for r in csv.DictReader(open(f, encoding='utf-8-sig')):
            if r['type'] != 'X' or not r['launch_speed'] or not r['launch_angle']: continue
            ev = r['events']
            hit = {'single':1,'double':2,'triple':3,'home_run':4}.get(ev, 0)
            if ev in ('foul', ''): continue
            hd = None
            if r['hc_x'] and r['hc_y']:
                hd = 2.5 * math.hypot(float(r['hc_x']) - 125.42, 198.27 - float(r['hc_y'])) * 0.3048
            rows.append(dict(outs=int(r['outs_when_up']), on1=r['on_1b'] not in ('', 'NA'), ev=float(r['launch_speed']), la=float(r['launch_angle']), hit=hit, where=hd, dist=float(r['hit_distance_sc'])*0.3048 if r['hit_distance_sc'] else None))
    return rows
def sim(fs):
    rows = []
    for f in fs:
        for r in csv.DictReader(open(f)):
            h = int(r['hit'])
            if h < 0: continue
            rows.append(dict(outs=int(r['outs']), on1=r['on1']=='1', ev=float(r['ev_mps'])/MPH, la=float(r['la']), hit=h, where=float(r['secure_m']) if float(r['secure_m'])>0 else None, dist=float(r['land_m']), wall=r['wall_hit']=='1', kind=r['land_kind']))
    return rows
def report(name, rows):
    print(f'== {name}: {len(rows)} fair balls in play')
    c = collections.Counter(r['hit'] for r in rows)
    n = len(rows)
    print('  1B %.3f 2B %.3f 3B %.3f HR %.3f per BIP; 2B/1B %.3f' % (c[1]/n, c[2]/n, c[3]/n, c[4]/n, c[2]/c[1]))
    for o in range(3):
        s = [r for r in rows if r['outs']==o]; cc = collections.Counter(r['hit'] for r in s)
        print(f'  outs {o}: n {len(s)}, 2B/BIP {cc[2]/len(s):.3f}, 2B/1B {cc[2]/cc[1]:.3f}')
    d = [r for r in rows if r['hit']==2 and r['where']]
    for lo in (0, 60, 80, 90, 95, 100, 105, 110):
        print(f'  doubles fielded >= {lo} m: {sum(r["where"]>=lo for r in d)/len(d):.2f}')
def bins(rows):
    t = collections.defaultdict(lambda: [0, 0, 0, 0])
    for r in rows:
        eb = min(max(int(r['ev'] // 10) * 10, 60), 110); lb = min(max(int(r['la'] // 10) * 10, -10), 50)
        k = (eb, lb); t[k][0] += 1; t[k][1] += r['hit'] == 2; t[k][2] += r['hit'] == 1; t[k][3] += r['hit'] == 0
    return t
if __name__ == '__main__':
    m = mlb(sys.argv[1]); s = sim(sys.argv[2:])
    report('MLB', m); report('sim', s)
    tm, ts = bins(m), bins(s)
    nm, ns = len(m), len(s)
    print('EV bin (mph) / LA bin: MLB share, MLB 2B rate | sim share, sim 2B rate | MLB 2B per BIP contrib vs sim')
    for k in sorted(set(tm) | set(ts)):
        a, b = tm.get(k, [0]*4), ts.get(k, [0]*4)
        if a[0] + b[0] < 100: continue
        ra = a[1]/a[0] if a[0] else float('nan'); rb = b[1]/b[0] if b[0] else float('nan')
        print(f'  {k[0]:>3} {k[1]:>3}: {a[0]/nm:6.3f} {ra:5.2f} | {b[0]/ns:6.3f} {rb:5.2f} | {a[1]/nm:6.4f} {b[1]/ns:6.4f}')
    # decomposition: sim 2B with MLB rates on sim mix, and MLB mix with sim rates
    mix_s_rate_m = sum(ts[k][0]/ns * (tm[k][1]/tm[k][0] if k in tm and tm[k][0] else 0) for k in ts)
    mix_m_rate_s = sum(tm[k][0]/nm * (ts[k][1]/ts[k][0] if k in ts and ts[k][0] else 0) for k in tm)
    print(f'2B per BIP: MLB {sum(r["hit"]==2 for r in m)/nm:.4f}, sim {sum(r["hit"]==2 for r in s)/ns:.4f}; sim mix x MLB rates {mix_s_rate_m:.4f}; MLB mix x sim rates {mix_m_rate_s:.4f}')
    sd = [r for r in s if r['hit']==2]
    print('sim doubles: wall touched %.2f; free path kind %s' % (sum(r['wall'] for r in sd)/len(sd), collections.Counter(r['kind'] for r in sd)))

def pct(v, q):
    v = sorted(v); return v[int(q * (len(v) - 1))]
def landing(m, s):
    print('Doubles in the air (LA 10-40): landing distance and fielding distance, m (p25/p50/p75)')
    for name, rows, lk in (('MLB', m, 'dist'), ('sim', s, 'dist')):
        d = [r for r in rows if r['hit'] == 2 and 10 <= r['la'] < 40 and r[lk] and r['where']]
        L = [r[lk] for r in d]; W = [r['where'] for r in d]; G = [r['where'] - r[lk] for r in d]
        print(f'  {name} n {len(d)} land {pct(L,.25):.0f}/{pct(L,.5):.0f}/{pct(L,.75):.0f}  fielded {pct(W,.25):.0f}/{pct(W,.5):.0f}/{pct(W,.75):.0f}  fielded-land {pct(G,.25):.0f}/{pct(G,.5):.0f}/{pct(G,.75):.0f}')
    for name, rows in (('MLB', m), ('sim', s)):
        d = [r for r in rows if 10 <= r['la'] < 40 and r['dist'] and 85 <= r['ev'] < 105]
        print(f'  {name} all balls EV 85-105, LA 10-40: n {len(d)}, landing p50 {pct([r["dist"] for r in d],.5):.0f} m')
        for lo, hi in ((50, 70), (70, 85), (85, 95), (95, 105), (105, 130)):
            b = [r for r in d if lo <= r['dist'] < hi]
            if b: print(f'    land {lo}-{hi} m: n {len(b)} out {sum(r["hit"]==0 for r in b)/len(b):.2f} 1B {sum(r["hit"]==1 for r in b)/len(b):.2f} 2B {sum(r["hit"]==2 for r in b)/len(b):.2f}')
landing(m, s)
