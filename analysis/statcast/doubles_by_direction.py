# MLB 2024 vs sim: share, hit rate and doubles per ball in play by type (GB/LD/FB) and direction band
# (|angle| >= 30 line, 15-30 mid, < 15 centre). MLB direction = fielded point, sim = landing point.
# BIP CSVs in /tmp/bip (fly_hits.py fetch). Usage: python3 -I analysis/statcast/doubles_by_direction.py <bip_double_probe csv>...
# Note docs/calibration/2026-12-07-short-doubles.md.
import csv,glob,math,collections,sys
def ang(x,y): return math.degrees(math.atan2(x-125.42,198.27-y))
def typ(la): return 'GB' if la<10 else 'LD' if la<25 else 'FB' if la<50 else 'PU'
def band(a): a=abs(a); return 'line' if a>=30 else 'mid' if a>=15 else 'center'
# Review P2-1 (2026-12-08): an MLB hit fielded past 46 deg (rolled into the corner, picked up in foul
# ground) and 30 m or more from home stays in, in the line band; other balls past 46 deg are left out.
def corner_keep(r,x,y):
    return r['events'] in ('single','double','triple') and 2.5*0.3048*math.hypot(x-125.42,198.27-y)>=30
M=collections.defaultdict(lambda:[0,0,0])  # bip, hits(1B+2B), doubles
for f in sorted(glob.glob('/tmp/bip/bip_*.csv')):
    for r in csv.DictReader(open(f,encoding='utf-8-sig')):
        e=r['events']
        if e in ('home_run','triple') or 'foul' in e: continue
        try: x=float(r['hc_x']);y=float(r['hc_y']);la=float(r['launch_angle'])
        except: continue
        a=ang(x,y)
        if abs(a)>46:
            if not corner_keep(r,x,y): continue
            a=45.0 if a>0 else -45.0
        k=(typ(la),band(a)); M[k][0]+=1; M[k][1]+=e in('single','double'); M[k][2]+=e=='double'
S=collections.defaultdict(lambda:[0,0,0])
for f in sys.argv[1:]:
    for r in csv.DictReader(open(f)):
        h=int(r['hit'])
        if h>=3: continue
        a=math.degrees(math.atan2(float(r['land_x']),float(r['land_y'])))
        if abs(a)>46: continue
        k=(typ(float(r['la'])),band(a)); S[k][0]+=1; S[k][1]+=h in(1,2); S[k][2]+=h==2
tm=sum(v[0] for v in M.values()); ts=sum(v[0] for v in S.values())
dm=sum(v[2] for v in M.values()); ds=sum(v[2] for v in S.values())
print('type band | share of BIP MLB/sim | hit rate MLB/sim | double per BIP MLB/sim | share of all doubles MLB/sim')
for t in ('GB','LD','FB'):
    for b in ('line','mid','center'):
        m=M[(t,b)];s=S[(t,b)]
        print(f'{t} {b:6s} | {m[0]/tm:.3f} {s[0]/ts:.3f} | {m[1]/m[0]:.3f} {s[1]/max(1,s[0]):.3f} | {m[2]/m[0]:.3f} {s[2]/max(1,s[0]):.3f} | {m[2]/dm:.3f} {s[2]/ds:.3f}')
print('doubles per BIP all: MLB %.3f sim %.3f'%(dm/tm,ds/ts))
