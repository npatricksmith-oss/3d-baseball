# How far an infielder gets on a ground ball, MLB 2024 beside the sim (docs/calibration/2026-12-23-ground-ball-hits.md).
# MLB: Savant's play-by-play infield Outs Above Average data: for each ball its responsible fielder, where he stood, where he
# and the ball meet, the ball's speed and the result. One file a team, <dir>/<team id>.json:
#   https://baseballsavant.mlb.com/visuals/oaa-data?type=Fielding_Team&playerId=<team id>&startYear=2024&endYear=2024
# It does not say which balls were ground balls, so each is matched to a ground ball in the weekly files of pitcher_gb_by_speed.py
# (same month, fielder, batter's side, speed and result, nearest direction).
# Table: the sideways distance at which infielders reach half the balls, by the time the ball takes to get to their depth.
# MLB: Savant's own distance (to 1 ft) from his spot to the intercept. Sim: from the nearest usual spot, square to the ball's line.
# Savant's points are the corners of 15 ft squares, the one nearest third base and farthest from home: +7.5 ft in x and -7.5 ft in y
# give the centre (2026-12-25; with it the mean start spots agree with Savant's positioning page, and the fewest balls get through at them).
# Last table: the sim's rates for the sim's balls, weighted to the majors' mix of speed (5 mph) and distance to go (1 m, the probe's need_m).
# Savant gives no ball times, so an MLB ball gets the mean time of the sim's balls with the same speed and launch.
# Usage: python3 -I analysis/statcast/infield_range.py <oaa dir> <ground-ball dir> <probe dir>...
import csv,glob,json,math,sys
from collections import defaultdict
FT=0.3048
def mlb(oaa,gb):
    P=defaultdict(list)
    for f in glob.glob(oaa+'/*.json'):
        for r in json.load(open(f)):
            if r['target_id'] in '3456' and r['h_launch_speed'] and r['intercept_point_x'] is not None and r['intercept_fielder_starting_position_x'] is not None:
                res='hit' if r['is_hit_into_play_basehit']=='1' else 'err' if r['is_hit_into_play_field_error']=='1' else 'out'
                P[int(r['api_game_date_month_mm']),r['target_mlb_id'],r['resp_bat_side'],int(float(r['h_launch_speed'])),res].append(r)
    G={}
    for f in glob.glob(gb+'/gb_*.csv'):
        for r in csv.DictReader(open(f,encoding='utf-8-sig')):
            if r['events'] and 'bunt' not in r['des'].lower() and r['launch_speed'] and r['hc_x'] and float(r['launch_angle'])<10: G[r['game_pk'],r['at_bat_number']]=r
    out=[]; used=set()
    for r in G.values():
        hit=r['events'] in('single','double','triple'); res='hit' if hit else 'err' if r['events']=='field_error' else 'out'
        sp=math.degrees(math.atan2(float(r['hc_x'])-125.42,198.27-float(r['hc_y'])))
        best=None
        for pos in(3,4,5,6):
            for e in{round(float(r['launch_speed'])),int(float(r['launch_speed'])+.5)}:
                for p in P.get((int(r['game_date'][5:7]),r['fielder_%d'%pos],r['stand'],e,res),()):
                    if id(p) in used or p['target_id']!=str(pos): continue
                    a=math.degrees(math.atan2(p['intercept_point_x']+7.5,p['intercept_point_y']-7.5))
                    if abs(a-sp)<15 and (best is None or abs(a-sp)<best[0]): best=(abs(a-sp),p,a,pos)
        if best:
            used.add(id(best[1])); p=best[1]
            sx,sy=(p['intercept_fielder_starting_position_x']+7.5)*FT,(p['intercept_fielder_starting_position_y']-7.5)*FT
            out.append(dict(ev=float(r['launch_speed']),la=float(r['launch_angle']),sp=best[2],hc=sp,pos=best[3],side=r['stand'],res=res,ok=res=='out',
                through=hit and r['hit_location'] in('7','8','9'),r=math.hypot(sx,sy),ri=math.hypot(p['intercept_point_x']+7.5,p['intercept_point_y']-7.5)*FT,a=math.degrees(math.atan2(sx,sy)),
                off=math.hypot(sx,sy)*math.sin(math.radians(best[2]-math.degrees(math.atan2(sx,sy)))),dist=p['intercept_point_distance_for_fielder'],esr=p['adj_estimated_success_rate'],on1=bool(r['on_1b']),outs=int(r['outs_when_up']),loc=r['hit_location']))
    return out,len(G)
SPOT={('R',0):[(114.1,29.6),(152.9,6.8),(122.0,-36.4),(148.3,-18.3)],('R',1):[(88.0,40.5),(148.7,6.7),(118.8,-36.5),(144.8,-17.3)],
      ('L',0):[(123.9,37.6),(148.2,19.1),(116.1,-27.1),(152.6,-6.2)],('L',1):[(88.9,41.0),(143.1,19.0),(113.8,-27.2),(148.8,-5.7)]}
def sim(d):
    out=[]
    for f in glob.glob(d+'/g_*.csv'):
        for r in csv.DictReader(open(f)):
            on1=int(r['bases'])&1; s=list(SPOT[r['side'],int(on1 and int(r['outs'])<2)]); on2=int(r['bases'])&2
            s[0]=SPOT[r['side'],int(on1 and not on2)][0]
            sp=float(r['spray']); L=[(abs(q*FT*math.sin(math.radians(sp-a))),q*FT*math.sin(math.radians(sp-a)),i+3,q*FT) for i,(q,a) in enumerate(s)]
            _,off,pos,q=min(L); hit=r['result'].startswith('hit'); fp=int(r['first_pos'])
            if fp==1: continue   # the pitcher's balls are not an infielder's chance in Savant's file either
            out.append(dict(ev=float(r['ev']),la=float(r['la']),sp=sp,pos=pos,side=r['side'],ok=int(r['outs_made'])>0,through=hit and fp>=7,off=off,r=q,on1=bool(on1),outs=int(r['outs']),
                stop=3<=fp<=6,t45=float(r['t_through'])))
    return out
def same(d):
    """Balls that get through, and hits and errors (as Savant counts them), at the same speed and distance to go."""
    out=[]
    for f in glob.glob(d+'/g_*.csv'):
        for r in csv.DictReader(open(f)):
            if r['first_pos'] in('1','2'): continue
            out.append(dict(ev=float(r['ev']),d=float(r['need_m']),through=r['result'].startswith('hit') and int(r['first_pos'])>=7,safe=r['result'].startswith(('hit','ReachedOnError'))))
    return out
def half(L):
    """Distance at which half the balls are reached: a logistic curve in distance, best of a grid (0.05 m steps)."""
    N=defaultdict(lambda:[0,0])
    for d,stop in L: N[round(d*5)/5][stop]+=1
    best=(-1e18,0)
    for w in(.4,.6,.8,1.0,1.2,1.5,1.8,2.2):
        for k in range(20,241):
            m=k/20; ll=0
            for d,(no,yes) in N.items():
                p=min(1-1e-6,max(1e-6,.97/(1+math.exp(min(50,(d-m)/w))))); ll+=yes*math.log(p)+no*math.log(1-p)
            best=max(best,(ll,m))
    return best[1]
if __name__=='__main__':
    M,n=mlb(sys.argv[1],sys.argv[2]); Ss=[sim(d) for d in sys.argv[3:]]
    print('MLB ground balls',n,'matched',len(M),'through %.3f'%(sum(b['through'] for b in M)/len(M)),'sim',[(len(S),round(sum(b['through'] for b in S)/len(S),3)) for S in Ss])
    cell=lambda b:(int(b['ev']//5),max(-6,int(b['la']//5)))
    T=defaultdict(list)
    for S in Ss:
        for b in S:
            if b['t45']==b['t45']: T[cell(b)].append(b['t45'])
    A=[(b['dist']*FT,sum(T[cell(b)])/len(T[cell(b)])*b['r']/45,not b['through'],b['la']) for b in M if T.get(cell(b)) and b['r']>33]
    B=[[(abs(b['off']),b['t45']*b['r']/45,b['stop'],b['la']) for b in S if b['t45']==b['t45']] for S in Ss]
    for name,ok in(('all launches',lambda l:True),('launch below 0',lambda l:l<0)):
        print(name+': ball reaches his depth in, distance at which half are reached (balls)')
        for lo,hi in((1.0,1.15),(1.15,1.25),(1.25,1.35),(1.35,1.45),(1.45,1.6),(1.6,1.8)):
            c=[[(d,s) for d,t,s,l in D if lo<=t<hi and ok(l)] for D in [A]+B]
            print(f'  {lo:.2f}-{hi:.2f} s','MLB / sim: ',' | '.join(f'{half(L):5.2f} m ({len(L)})' if len(L)>40 else '    -' for L in c))
    cell=lambda ev,d:(int(ev//5),min(10,int(d)))
    print('through / hit or error, at the same speed and distance to go (his own balls in brackets)')
    for d in sys.argv[3:]:
        S=same(d); T=defaultdict(lambda:[0,0,0])
        for b in S:
            t=T[cell(b['ev'],b['d'])]; t[0]+=1; t[1]+=b['through']; t[2]+=b['safe']
        for lo,hi in((0,130),(0,80),(80,90),(90,100),(100,130)):
            K=[b for b in M if lo<=b['ev']<hi and T[cell(b['ev'],b['dist']*FT)][0]>=5]; O=[b for b in S if lo<=b['ev']<hi]
            sim=[sum(T[c][j]/T[c][0] for c in(cell(b['ev'],b['dist']*FT) for b in K))/len(K) for j in(1,2)]
            print(f'  {d} {lo}-{hi} mph: MLB {sum(b["through"] for b in K)/len(K):.3f} / {sum(not b["ok"] for b in K)/len(K):.3f}, sim {sim[0]:.3f} / {sim[1]:.3f} ({sum(b["through"] for b in O)/len(O):.3f} / {sum(b["safe"] for b in O)/len(O):.3f}), {len(K)} balls')
