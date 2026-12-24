# Where ground balls become hits, MLB 2024 beside the sim (docs/calibration/2026-12-23-ground-ball-hits.md).
# MLB: the weekly Savant ground-ball files (how to get them: pitcher_gb_by_speed.py), without bunts, launch under 10 degrees.
# Sim: examples/gb_hit_probe.rs output. "Through" = first fielded by an outfielder, "infield" = a hit first fielded by an infielder.
# "same balls" weights the sim's balls to MLB's mix of batter hand x direction x speed x launch angle.
# Usage: python3 -I analysis/statcast/gb_hits_by_part.py <savant dir> <probe dir> [probe dir to compare]
import csv,glob,math,sys
from collections import defaultdict
NAME={1:'P',2:'C',3:'1B',4:'2B',5:'3B',6:'SS'}
def mlb(d):
    out={}
    for f in glob.glob(d+'/gb_*.csv'):
        for r in csv.DictReader(open(f,encoding='utf-8-sig')):
            if not r['events'] or 'bunt' in r['des'].lower() or not r['hc_x'] or not r['launch_speed'] or not r['hit_location']: continue
            if float(r['launch_angle'])>=10: continue
            sp=math.degrees(math.atan2(float(r['hc_x'])-125.42,198.27-float(r['hc_y'])))
            out[r['game_pk'],r['at_bat_number']]=dict(ev=float(r['launch_speed']),la=float(r['launch_angle']),sp=sp,side=r['stand'],pos=int(r['hit_location']),
                hit=r['events'] in('single','double','triple'),err=r['events']=='field_error',on1=bool(r['on_1b']),outs=int(r['outs_when_up']))
    return list(out.values())
def sim(d):
    out=[]
    for f in glob.glob(d+'/g_*.csv'):
        for r in csv.DictReader(open(f)):
            b={k:(v if k in('side','result') else float(v)) for k,v in r.items()}
            b.update(sp=b['spray'],pos=int(b['first_pos']),hit=b['result'].startswith('hit'),err='Error' in b['result'],on1=bool(int(b['bases'])&1),outs=int(b['outs']))
            out.append(b)
    return out
pull=lambda b:-b['sp'] if b['side']=='R' else b['sp']
def bins(v,e): return sum(v>=x for x in e)
EV=[60,70,80,90,100]; LA=[-30,-15,-5,0,5]; SP=[-30,-20,-8,8,20,30]
def key(b): return (b['side'],bins(b['sp'],SP),bins(b['ev'],EV),bins(b['la'],LA))
def weigh(S,M):
    n=defaultdict(int); m=defaultdict(int)
    for b in S: n[key(b)]+=1
    for b in M: m[key(b)]+=1
    for b in S: b['w']=m[key(b)]/n[key(b)] if n[key(b)]>=1 else 0
    return sum(m[k] for k in m if n[k])/len(M)
def stat(L,w=lambda b:1):
    W=sum(map(w,L)) or 1
    th=sum(w(b) for b in L if b['hit'] and b['pos']>=7)/W; inf=sum(w(b) for b in L if b['hit'] and b['pos']<7)/W
    return W,th,inf
def row(name,sel,M,Ss):
    s=f'{name:<16}'
    W,t,i=stat([b for b in M if sel(b)]); s+=f' MLB {100*W/len(M):5.1f}% {t+i:.3f} = {t:.3f}+{i:.3f}'
    for S in Ss:
        L=[b for b in S if sel(b)]
        W,t,i=stat(L); s+=f' | sim {100*W/len(S):5.1f}% {t+i:.3f} = {t:.3f}+{i:.3f}'
        W,t,i=stat(L,lambda b:b['w']); s+=f', same balls {t+i:.3f} = {t:.3f}+{i:.3f}'
    print(s)
if __name__=='__main__':
    M=mlb(sys.argv[1]); Ss=[sim(d) for d in sys.argv[2:]]
    print('MLB',len(M),'sim',[len(S) for S in Ss],'MLB covered',['%.3f'%weigh(S,M) for S in Ss])
    print('share of ground balls, hit rate = through + infield')
    row('all',lambda b:True,M,Ss)
    for nm,k,e in(('speed','ev',EV),('launch','la',LA),('direction','sp',SP)):
        print(nm)
        for j in range(len(e)+1): row(f'  {([-99]+e)[j]}..{(e+[130])[j]}',lambda b:bins(b[k],e)==j,M,Ss)
    print('pull-relative')
    for j in range(len(SP)+1): row(f'  {([-99]+SP)[j]}..{(SP+[99])[j]}',lambda b:bins(pull(b),SP)==j,M,Ss)
    print('first fielder: share of ground balls, hit rate of those')
    for p in range(1,10):
        s=f'  {NAME.get(p,p)!s:<4}'
        L=[b for b in M if b['pos']==p]; s+=f' MLB {100*len(L)/len(M):5.1f}% {sum(b["hit"] for b in L)/max(1,len(L)):.3f}'
        for S in Ss:
            for w in(lambda b:1,lambda b:b['w']):
                L=[b for b in S if b['pos']==p]; W=sum(map(w,L)) or 1
                s+=f' | {100*W/sum(map(w,S)):5.1f}% {sum(w(b) for b in L if b["hit"])/W:.3f}'
        print(s+'   (sim: its own balls | MLB\'s balls)')
