# Fly hit rate by carry minus fence, MLB 2024 (BIP CSVs in /tmp/bip, from fly_hits.py fetch) vs sim fly_hits CSVs.
# Fence = 3rd-shortest HR per park x 15-deg sector (BOS left out). Note docs/calibration/2026-12-07-wall-flies.md.
# Usage: python3 -I analysis/statcast/fly_wall.py <sim fly_hits csv>...
import csv,glob,math,collections,statistics as st,sys
HITS={'single','double','triple'}
def ang(x,y): return math.degrees(math.atan2(x-125.42,198.27-y))
hr=collections.defaultdict(list); fl=[]
for f in sorted(glob.glob('/tmp/bip/bip_*.csv')):
    for r in csv.DictReader(open(f,encoding='utf-8-sig')):
        try: la=float(r['launch_angle']); d=float(r['hit_distance_sc']); a=ang(float(r['hc_x']),float(r['hc_y']))
        except: continue
        sec=int((a+45)//15)  # 0..5 sectors of 15 deg
        if not 0<=sec<=5: continue
        if r['events']=='home_run': hr[(r['home_team'],sec)].append(d)
        elif 25<=la<=50: fl.append((r['home_team'],sec,a,d,r['events'] in HITS))
F={k:sorted(v)[2] for k,v in hr.items() if len(v)>=8}
print('parks x sectors with fence est', len(F))
def sim_fence(a):
    s=max(-1,min(1,a/45)); side=330
    return 400+(side-400)*s*s
# sim fence by sector via same estimator? use exact
S=[]
for f in sys.argv[1:]:
    for r in csv.DictReader(open(f)):
        la=float(r['la_deg'])
        if 25<=la<=50 and r['hr']=='0':
            a=math.degrees(math.atan2(float(r['land_x']),float(r['land_y'])))
            S.append((a,float(r['carry_ft']),r['hit']=='1'))
# sim estimator check: HR min per sector
simhr=collections.defaultdict(list)
for f in sys.argv[1:]:
    for r in csv.DictReader(open(f)):
        if r['hr']=='1':
            a=math.degrees(math.atan2(float(r['land_x']),float(r['land_y']))); sec=int((a+45)//15)
            simhr[sec].append(float(r['carry_ft']))
print('sim fence exact at sector centres', [round(sim_fence(-37.5+15*i)) for i in range(6)], 'sim estimator 3rd-min HR', [round(sorted(simhr[i])[2]) if len(simhr[i])>2 else None for i in range(6)])
B=[(-80,-60),(-60,-40),(-40,-25),(-25,-10),(-10,0),(0,15)]
M=collections.defaultdict(lambda:[0,0]); 
for team,sec,a,d,h in fl:
    if team=='BOS' or (team,sec) not in F: continue
    rel=d-F[(team,sec)]
    for i,(lo,hi) in enumerate(B):
        if lo<=rel<hi: M[i][0]+=h; M[i][1]+=1
Sm=collections.defaultdict(lambda:[0,0])
simF={i:sorted(simhr[i])[2] for i in range(6) if len(simhr[i])>2}
for a,d,h in S:
    sec=int((a+45)//15)
    if sec not in simF: continue
    rel=d-simF[sec]
    for i,(lo,hi) in enumerate(B):
        if lo<=rel<hi: Sm[i][0]+=h; Sm[i][1]+=1
print('carry minus fence (ft): MLB hit (n) | sim hit (n)  [fence = 3rd-shortest HR in park x 15-deg sector, both]')
for i,(lo,hi) in enumerate(B):
    print(f'{lo:4d}..{hi:4d}: MLB {M[i][0]/max(1,M[i][1]):.3f} ({M[i][1]}) | sim {Sm[i][0]/max(1,Sm[i][1]):.3f} ({Sm[i][1]})')
