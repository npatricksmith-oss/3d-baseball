"""Fly-ball hits by where the ball comes down, sim against Statcast 2024 (2026-12-07,
docs/calibration/2026-12-07-outfield-positioning.md).

Savant's spray (hc_x, hc_y) is where the ball was caught or fielded, so the sim's side is taken
from the landing point (land_x, land_y of the fly_hits example), not its launch direction.
Prints the MLB hit rate on the sim's own flies by landing place (field angle x carry, by batter
hand), by exit speed x launch angle x landing direction, and the landing-direction mix.

python3 -I analysis/statcast/fly_hits_landing.py <savant bip dir> <fly_hits csv> [...]
"""
import csv, glob, math, sys, collections
HITS={'single','double','triple'}
mlb=[]
for f in sorted(glob.glob(sys.argv[1] + '/bip_*.csv')):
    for r in csv.DictReader(open(f,encoding='utf-8-sig')):
        try: la=float(r['launch_angle']); x=float(r['hc_x']); y=float(r['hc_y']); d=float(r['hit_distance_sc'])
        except: continue
        if not 25<=la<=50 or r['events']=='home_run': continue
        a=math.degrees(math.atan2(x-125.42,198.27-y))
        mlb.append((a,d,r['events'] in HITS,r['stand']))
def sim(tag):
    out=[]
    for p in tag:
        for r in csv.DictReader(open(p)):
            la=float(r['la_deg'])
            if not 25<=la<=50 or r['hr']=='1': continue
            a=math.degrees(math.atan2(float(r['land_x']),float(r['land_y'])))
            out.append((a,float(r['carry_ft']),r['hit']=='1','L' if r['lefty']=='1' else 'R'))
    return out
def rates(rows,da,dd,byhand):
    c=collections.defaultdict(lambda:[0,0])
    for a,d,h,st in rows:
        k=(math.floor(a/da),math.floor(d/dd))+((st,) if byhand else ())
        c[k][0]+=h; c[k][1]+=1
    return c
for tag in [sys.argv[2:]]:
    S=sim(tag)
    print('== sim', 'sim lefty share', sum(s[3]=='L' for s in S)/len(S), 'MLB', sum(m[3]=='L' for m in mlb)/len(mlb))
    for da,dd,bh in [(15,25,False),(5,15,False),(5,15,True),(3,10,True)]:
        R=rates(mlb,da,dd,bh)
        for lo,hi in [(200,275),(275,350),(350,400)]:
            sub=[s for s in S if lo<=s[1]<hi]; e=[];o=[]
            for a,d,h,st in sub:
                k=(math.floor(a/da),math.floor(d/dd))+((st,) if bh else ())
                if R[k][1]>=15: e.append(R[k][0]/R[k][1]); o.append(h)
            print(f'  bins {da}deg x {dd}ft byhand={bh}: carry {lo}-{hi}: sim {sum(o)/len(o):.3f} vs MLB rate {sum(e)/len(e):.3f} (covered {len(e)/len(sub):.0%})')

print('### overall and spray (landing direction, pull+)')
def pullof(a,st): return a if st=='L' else -a
for tag in [sys.argv[2:]]:
    S=sim(tag)
    for da,dd in [(5,15),(3,10)]:
        R=rates(mlb,da,dd,True); e=[];o=[]
        for a,d,h,st in S:
            k=(math.floor(a/da),math.floor(d/dd),st)
            if R[k][1]>=15: e.append(R[k][0]/R[k][1]); o.append(h)
        print(f'all flies, bins {da}x{dd} by hand: sim {sum(o)/len(o):.3f} vs MLB rate {sum(e)/len(e):.3f} cov {len(e)/len(S):.0%}; sim overall {sum(s[2] for s in S)/len(S):.3f}')
    edges=[-90,-30,-15,0,15,30,90]
    for i in range(6):
        lo,hi=edges[i],edges[i+1]
        m=[x for x in mlb if lo<=pullof(x[0],x[3])<hi]; s=[x for x in S if lo<=pullof(x[0],x[3])<hi]
        print(f'  pull {lo}..{hi}: MLB {len(m)/len(mlb):.1%} hit {sum(x[2] for x in m)/len(m):.3f} | sim {len(s)/len(S):.1%} hit {sum(x[2] for x in s)/max(1,len(s)):.3f}')

print('### EV x LA x direction (15 deg)')
mlb=[]
for f in sorted(glob.glob(sys.argv[1] + '/bip_*.csv')):
    for r in csv.DictReader(open(f,encoding='utf-8-sig')):
        try: la=float(r['launch_angle']); ev=float(r['launch_speed']); x=float(r['hc_x']); y=float(r['hc_y'])
        except: continue
        if not 25<=la<=50 or r['events']=='home_run': continue
        a=math.degrees(math.atan2(x-125.42,198.27-y)); p=-a if r['stand']=='R' else a
        mlb.append((ev,la,p,r['events'] in HITS))
for tag in [sys.argv[2:]]:
    S=[]
    for p in tag:
        for r in csv.DictReader(open(p)):
            la=float(r['la_deg'])
            if not 25<=la<=50 or r['hr']=='1': continue
            a=math.degrees(math.atan2(float(r['land_x']),float(r['land_y']))); land=a if r['lefty']=='1' else -a
            S.append((float(r['ev_mph']),la,land,float(r['spray_pull_deg']),r['hit']=='1'))
    for nm,idx in (('launch dir (old)',3),('landing dir',2)):
        c=collections.defaultdict(lambda:[0,0])
        for ev,la,p,h in mlb: k=(int(ev//5),int(la//5),int((p+60)//15)); c[k][0]+=h; c[k][1]+=1
        e=[];o=[]
        for s in S:
            k=(int(s[0]//5),int(s[1]//5),int((s[idx]+60)//15))
            if c[k][1]>=20: e.append(c[k][0]/c[k][1]); o.append(s[4])
        print(nm,f'sim {sum(o)/len(o):.3f} vs MLB rate {sum(e)/len(e):.3f} cov {len(e)/len(S):.0%}')
