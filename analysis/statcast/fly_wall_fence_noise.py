# Same fence estimate as fly_wall.py, but the sim fence comes from an MLB-sized HR sample (median HRs per park-sector),
# so both sides carry the same fence error. Note docs/calibration/2026-12-07-wall-flies.md.
# Usage: python3 -I analysis/statcast/fly_wall_fence_noise.py <sim fly_hits csv>...
import csv,glob,math,collections,random,statistics as st,sys
HITS={'single','double','triple'}
def ang(x,y): return math.degrees(math.atan2(x-125.42,198.27-y))
hr=collections.defaultdict(list)
for f in sorted(glob.glob('/tmp/bip/bip_*.csv')):
    for r in csv.DictReader(open(f,encoding='utf-8-sig')):
        if r['events']!='home_run': continue
        try: d=float(r['hit_distance_sc']); a=ang(float(r['hc_x']),float(r['hc_y']))
        except: continue
        sec=int((a+45)//15)
        if 0<=sec<=5 and r['home_team']!='BOS': hr[(r['home_team'],sec)].append(d)
cnt=[len(v) for v in hr.values() if len(v)>=8]
print('MLB HRs per park-sector: median',st.median(cnt),'quartiles',st.quantiles(cnt,n=4))
S=[];simhr=collections.defaultdict(list)
for f in sys.argv[1:]:
    for r in csv.DictReader(open(f)):
        a=math.degrees(math.atan2(float(r['land_x']),float(r['land_y']))); sec=int((a+45)//15)
        if not 0<=sec<=5: continue
        if r['hr']=='1': simhr[sec].append(float(r['carry_ft']))
        elif 25<=float(r['la_deg'])<=50: S.append((sec,float(r['carry_ft']),r['hit']=='1'))
def fence(a): s=max(-1,min(1,a/45)); return 400+(330-400)*s*s
B=[(-25,-10),(-10,0),(0,15)]
def table(F):
    m=collections.defaultdict(lambda:[0,0])
    for sec,d,h in S:
        rel=d-F[sec]
        for i,(lo,hi) in enumerate(B):
            if lo<=rel<hi: m[i][0]+=h;m[i][1]+=1
    return [m[i][0]/max(1,m[i][1]) for i in range(3)]
print('sim HRs per sector',[len(simhr[i]) for i in range(6)])
full={i:sorted(simhr[i])[2] for i in range(6)}
print('fence 3rd-min all sim HRs:',[round(full[i]) for i in range(6)],'hit',['%.3f'%x for x in table(full)])
rng=random.Random(1); n=int(st.median(cnt)); acc=[]
for k in range(200):
    F={i:sorted(rng.sample(simhr[i],min(n,len(simhr[i]))))[2] for i in range(6)}
    acc.append(table(F))
print(f'fence from {n} HRs/sector (MLB-like), mean of 200:',['%.3f'%st.mean(a[i] for a in acc) for i in range(3)])
