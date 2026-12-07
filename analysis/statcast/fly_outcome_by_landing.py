"""Fly outcomes (infield out, outfield out, hit) by landing place, sim against Statcast 2024
(2026-12-07, docs/calibration/2026-12-07-outfield-in-and-back.md). Launch 20-60 deg, no home runs.
MLB rate at the same landing place: field angle 5 deg x carry 15 ft x batter hand.
python3 -I analysis/statcast/fly_outcome_by_landing.py <savant bip dir> <fly_hits csv>...
"""
import sys
import csv,glob,math,collections
HITS={'single','double','triple'}
def cls(ev,loc):
    if ev in HITS: return 'hit'
    return 'IF' if loc in ('1','2','3','4','5','6') else 'OF'
mlb=[]
for f in sorted(glob.glob(sys.argv[1] + '/bip_*.csv')):
    for r in csv.DictReader(open(f,encoding='utf-8-sig')):
        try: la=float(r['launch_angle']); x=float(r['hc_x']); y=float(r['hc_y']); d=float(r['hit_distance_sc'])
        except: continue
        if not 20<=la<=60 or r['events']=='home_run' or d>420: continue
        if r['events'] not in HITS and r['events'] not in ('field_out','sac_fly','double_play','sac_fly_double_play','field_error','fielders_choice','force_out','grounded_into_double_play'): continue
        a=math.degrees(math.atan2(x-125.42,198.27-y)); mlb.append((a,d,r['stand'],cls(r['events'],r['hit_location'])))
S=[]
for f in sys.argv[2:]:
    for r in csv.DictReader(open(f)):
        la=float(r['la_deg'])
        if not 20<=la<=60 or r['hr']=='1': continue
        a=math.degrees(math.atan2(float(r['land_x']),float(r['land_y']))); fp=int(r['first_pos'])
        c='hit' if r['hit']=='1' else ('IF' if 1<=fp<=6 else 'OF')
        S.append((a,float(r['carry_ft']),'L' if r['lefty']=='1' else 'R',c))
R=collections.defaultdict(collections.Counter)
for a,d,h,c in mlb: R[(math.floor(a/5),math.floor(d/15),h)][c]+=1
for lo,hi in [(100,150),(150,200),(200,250),(250,300),(300,350),(350,420)]:
    e=collections.Counter(); o=collections.Counter(); n=0
    for a,d,h,c in S:
        if not lo<=d<hi: continue
        k=R[(math.floor(a/5),math.floor(d/15),h)]; tot=sum(k.values())
        if tot<15: continue
        n+=1; o[c]+=1
        for kk,v in k.items(): e[kk]+=v/tot
    print(f'carry {lo}-{hi}: n {n} | sim IF {o["IF"]/n:.3f} OF {o["OF"]/n:.3f} hit {o["hit"]/n:.3f} | MLB same places IF {e["IF"]/n:.3f} OF {e["OF"]/n:.3f} hit {e["hit"]/n:.3f}')
