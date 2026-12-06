# Ground-ball hits: fielding or direction? (2026-12-06, docs/calibration/2026-12-06-pitcher-ground-balls.md §7.)
# The sim's ground-ball hit rate reweighted to MLB 2024's mix of batter hand x pull-relative direction (5° bands) x exit speed
# (10 mph bins). Inputs: the weekly Savant ground-ball CSVs (see pitcher_gb_by_speed.py) and pitcher_gb_probe output files
# (BIP lines with the batter's side as the last field; recorded games).
# Usage: python3 -I analysis/statcast/gb_hit_direction_mix.py <savant dir> <probe.txt>...
import csv,glob,math,sys
from collections import defaultdict
M=[]
for f in sorted(glob.glob(sys.argv[1]+'/gb_*.csv')):
    for r in csv.DictReader(open(f,encoding='utf-8-sig')):
        if not r['events'] or 'bunt' in r['des'].lower() or not r['hc_x'] or not r['launch_speed'] or not r['hit_location']: continue
        x=float(r['hc_x'])-125.42; y=198.27-float(r['hc_y'])
        M.append(dict(ev=float(r['launch_speed']),sp=math.degrees(math.atan2(x,y)),hit=r['events'] in('single','double','triple'),stand=r['stand']))
G=[]
for f in sys.argv[2:]:
    for l in open(f):
        if l.startswith('BIP'):
            q=l.split()[1:]
            if float(q[1])<10 and q[10] in 'RL': G.append(dict(ev=float(q[0])/0.44704,sp=float(q[2]),hit=int(q[4]),stand=q[10]))
def key(b):
    pr=-b['sp'] if b['stand']=='R' else b['sp']  # + = pull side
    return (b['stand'],min(max(int((pr+50)//5),0),19),min(int(b['ev']//10),11))
S=defaultdict(lambda:[0,0]); W=defaultdict(int)
for b in G: k=key(b); S[k][0]+=1; S[k][1]+=b['hit']
for b in M: W[key(b)]+=1
num=den=0
for k,w in W.items():
    if S[k][0]>=5: num+=w*S[k][1]/S[k][0]; den+=w
pull=lambda L:100*sum((-b['sp'] if b['stand']=='R' else b['sp'])>=20 for b in L)/len(L)
print('pull side (20°+) share of GB: sim %.1f%%, MLB %.1f%%'%(pull(G),pull(M)))
print('GB hit: sim %.3f; sim reweighted to MLB mix %.3f (cells cover %.0f%% of MLB balls); MLB %.3f'%(sum(b['hit'] for b in G)/len(G),num/den,100*den/len(M),sum(b['hit'] for b in M)/len(M)))
