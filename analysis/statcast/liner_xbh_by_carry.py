# Liners (10-25 deg): hit and extra-base rate by carry and direction, MLB 2024 vs sim (bip_double_probe CSVs).
# Note docs/calibration/2026-12-07-short-doubles.md.
import csv,glob,math,collections,sys
def ang(x,y): return math.degrees(math.atan2(x-125.42,198.27-y))
B=[(30,50),(50,65),(65,80),(80,95),(95,110)]
def bb(d):
    for i,(lo,hi) in enumerate(B):
        if lo<=d<hi: return i
def bandf(a): return 'line' if abs(a)>=30 else 'mid' if abs(a)>=15 else 'ctr'
# Review P2-1 (2026-12-08): an MLB hit fielded past 46 deg (rolled into the corner, picked up in foul
# ground) and 30 m or more from home stays in, in the line band; other balls past 46 deg are left out.
def corner_keep(r,x,y):
    return r['events'] in ('single','double','triple') and 2.5*0.3048*math.hypot(x-125.42,198.27-y)>=30
M=collections.defaultdict(lambda:[0,0,0]); S=collections.defaultdict(lambda:[0,0,0])
for f in sorted(glob.glob('/tmp/bip/bip_*.csv')):
    for r in csv.DictReader(open(f,encoding='utf-8-sig')):
        e=r['events']
        if e=='home_run' or 'foul' in e: continue
        try: x=float(r['hc_x']);y=float(r['hc_y']);la=float(r['launch_angle']);d=float(r['hit_distance_sc'])*0.3048
        except: continue
        if not 10<=la<25: continue
        a=ang(x,y); i=bb(d)
        if i is None: continue
        if abs(a)>46:
            if not corner_keep(r,x,y): continue
            a=45.0 if a>0 else -45.0
        k=(bandf(a),i); M[k][0]+=1; M[k][1]+=e in('single','double','triple'); M[k][2]+=e in('double','triple')
for f in sys.argv[1:]:
    for r in csv.DictReader(open(f)):
        la=float(r['la'])
        if not 10<=la<25 or r['land_kind']!='ground' and r['land_kind']!='wall': pass
        if not 10<=la<25: continue
        d=float(r['land_m']); a=math.degrees(math.atan2(float(r['land_x']),float(r['land_y']))); i=bb(d); h=int(r['hit'])
        if i is None or abs(a)>46 or h==4: continue
        k=(bandf(a),i); S[k][0]+=1; S[k][1]+=h>0; S[k][2]+=h>=2
print('liners 10-25 deg, by carry (m) and direction: n MLB/sim | hit MLB/sim | XBH(2B+3B) per ball MLB/sim')
for b in ('line','mid','ctr'):
    for i,(lo,hi) in enumerate(B):
        m=M[(b,i)];s=S[(b,i)]
        if m[0]<50 or s[0]<20: continue
        print(f'{b:4s} {lo:3d}-{hi:3d} | {m[0]:5d} {s[0]:4d} | {m[1]/m[0]:.2f} {s[1]/s[0]:.2f} | {m[2]/m[0]:.2f} {s[2]/s[0]:.2f}')
