"""Outfield positioning by batter, MLB 2024 (2026-12-07, docs/calibration/2026-12-07-outfield-positioning.md).

1. fetch <dir>: per-batter start positions from Baseball Savant (Batter Positioning visual's
   endpoint, `/visuals/position_data?type=player_at_bat&player_id=<id>&season=2024&attempts=1`;
   each row is one PA, positions rounded to 10 ft). Batters with 150+ PA. Only LF/CF/RF kept.
2. spread <dir>: league mean by batter hand, spread of batter means, per-PA spread.
3. corr <dir> <savant bip dir>: batter's own flies (25-50 deg, landing direction from hc_x/hc_y,
   hit_distance_sc) against where the outfield stands for him.
Stdlib only. Run with python3 -I.
"""
import csv, glob, json, math, os, statistics as st, subprocess, sys, time

BASE = 'https://baseballsavant.mlb.com/visuals/position_data?type=player_at_bat'


def fetch(out):
    os.makedirs(out, exist_ok=True)
    ids = []
    for h in 'RL':
        url = f'{BASE}&player_id=&teamId=&opponent=&firstBase=0&shift=0&season=2024&attempts=1&batSide={h}'
        t = json.loads(subprocess.run(['curl', '-s', '-m', '120', url], capture_output=True).stdout)['table']
        ids += [(x['player_id'], h, x['name'], x['n']) for x in t if x['bat_side'] == h and x['n'] >= 150]
    for pid, h, name, n in ids:
        fn = f'{out}/{pid}_{h}.json'
        if os.path.exists(fn):
            continue
        url = f'{BASE}&player_id={pid}&teamId=&opponent=&firstBase=&shift=&season=2024&attempts=1&batSide={h}'
        d = json.loads(subprocess.run(['curl', '-s', '-m', '120', url], capture_output=True).stdout)['positionData']
        rows = [[x['pos_id'], float(x['start_pos_x']), float(x['start_pos_y']), x['group_runners_on_cd'], x['is_shift_infield']]
                for x in d if x['pos_id'] in ('7', '8', '9')]
        json.dump({'id': pid, 'hand': h, 'name': name, 'n': n, 'rows': rows}, open(fn, 'w'))
        time.sleep(0.3)
def spread(d):
    B = [json.load(open(f)) for f in glob.glob(d + "/*.json")]
    POS = {"7": "LF", "8": "CF", "9": "RF"}
    def polar(x, y): return math.hypot(x, y), math.degrees(math.atan2(x, y))
    for h in 'RL':
        bs=[b for b in B if b['hand']==h]
        print(f'== {h}HB: {len(bs)} batters')
        for p in '789':
            means=[]; allr=[]
            for b in bs:
                r=[polar(x,y) for (q,x,y,ro,sh) in b['rows'] if q==p]
                if len(r)<100: continue
                means.append((st.mean(d for d,a in r), st.mean(a for d,a in r), len(r)))
                allr+=r
            D=[m[0] for m in means]; A=[m[1] for m in means]
            # within-batter sd (per PA) for scale
            print(f'  {POS[p]}: league {st.mean(d for d,a in allr):.1f} ft {st.mean(a for d,a in allr):+.1f} deg | batter means: depth sd {st.pstdev(D):.1f} ft (5-95%: {sorted(D)[len(D)//20]:.0f}-{sorted(D)[-len(D)//20-1]:.0f}), angle sd {st.pstdev(A):.1f} deg ({sorted(A)[len(A)//20]:+.1f} to {sorted(A)[-len(A)//20-1]:+.1f}) | per-PA sd depth {st.pstdev([d for d,a in allr]):.1f} angle {st.pstdev([a for d,a in allr]):.1f}')


def corr_with_flies(d, bipdir):
    B={ (b['id'],b['hand']):b for b in (json.load(open(f)) for f in glob.glob(d + '/*.json'))}
    fly={}
    for f in sorted(glob.glob(bipdir + '/bip_*.csv')):
        for r in csv.DictReader(open(f,encoding='utf-8-sig')):
            try: la=float(r['launch_angle']); x=float(r['hc_x']); y=float(r['hc_y']); d=float(r['hit_distance_sc'])
            except: continue
            if not 25<=la<=50: continue
            a=math.degrees(math.atan2(x-125.42,198.27-y)); sp=-a if r['stand']=='R' else a
            fly.setdefault((int(r['batter']),r['stand']),[]).append((sp,d))
    def corr(a,b):
        ma,mb=st.mean(a),st.mean(b); return sum((x-ma)*(y-mb) for x,y in zip(a,b))/math.sqrt(sum((x-ma)**2 for x in a)*sum((y-mb)**2 for y in b))
    def slope(a,b):
        ma,mb=st.mean(a),st.mean(b); return sum((x-ma)*(y-mb) for x,y in zip(a,b))/sum((x-ma)**2 for x in a)
    for h in 'RL':
        X=[];Y=[];D=[];Dp=[]
        for (pid,hh),b in B.items():
            if hh!=h or (pid,h) not in fly or len(fly[(pid,h)])<40: continue
            f=fly[(pid,h)]
            ang=[]; dep=[]
            for (q,x,y,ro,sh) in b['rows']:
                a=math.degrees(math.atan2(x,y)); ang.append(-a if h=='R' else a); dep.append(math.hypot(x,y))
            X.append(st.mean(s for s,d in f)); Y.append(st.mean(ang)); D.append(st.mean(d for s,d in f)); Dp.append(st.mean(dep))
        print(h, len(X), f'fly pull vs OF shift toward pull: r={corr(X,Y):.2f} slope={slope(X,Y):.2f} deg per deg (batter fly spray sd {st.pstdev(X):.1f} deg, OF shift sd {st.pstdev(Y):.2f})',
              f'| fly carry vs OF depth: r={corr(D,Dp):.2f} slope={slope(D,Dp):.2f} ft/ft (carry sd {st.pstdev(D):.1f})')


if __name__ == '__main__':
    cmd, d = sys.argv[1], sys.argv[2]
    if cmd == 'fetch':
        fetch(d)
    elif cmd == 'spread':
        spread(d)
    elif cmd == 'corr':
        corr_with_flies(d, sys.argv[3])
