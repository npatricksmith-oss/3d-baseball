# How far an infielder gets on a ground ball, MLB 2024 beside the sim (docs/calibration/2026-12-23-ground-ball-hits.md).
# MLB: Savant's play-by-play infield Outs Above Average data: for each ball its responsible fielder, where he stood, where he
# and the ball meet, the ball's speed and the result. One file a team, <dir>/<team id>.json:
#   https://baseballsavant.mlb.com/visuals/oaa-data?type=Fielding_Team&playerId=<team id>&startYear=2024&endYear=2024
# It does not say which balls were ground balls, so each is matched to a ground ball in the weekly files of pitcher_gb_by_speed.py
# (same month, fielder, batter's side, speed and result, nearest direction).
# "Off his spot" = from where he stood, square to the ball's line from home plate: the same sum for MLB and the sim.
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
                    a=math.degrees(math.atan2(p['intercept_point_x'],p['intercept_point_y']))
                    if abs(a-sp)<15 and (best is None or abs(a-sp)<best[0]): best=(abs(a-sp),p,a,pos)
        if best:
            used.add(id(best[1])); p=best[1]
            sx,sy=p['intercept_fielder_starting_position_x']*FT,p['intercept_fielder_starting_position_y']*FT
            out.append(dict(ev=float(r['launch_speed']),la=float(r['launch_angle']),sp=best[2],hc=sp,pos=best[3],side=r['stand'],res=res,ok=res=='out',
                through=hit and r['hit_location'] in('7','8','9'),r=math.hypot(sx,sy),a=math.degrees(math.atan2(sx,sy)),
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
            out.append(dict(ev=float(r['ev']),la=float(r['la']),sp=sp,pos=pos,side=r['side'],ok=int(r['outs_made'])>0,through=hit and fp>=7,off=off,r=q,on1=bool(on1),outs=int(r['outs'])))
    return out
if __name__=='__main__':
    M,n=mlb(sys.argv[1],sys.argv[2]); Ss=[sim(d) for d in sys.argv[3:]]
    print('MLB ground balls',n,'matched',len(M),'out rate %.3f'%(sum(b['ok'] for b in M)/len(M)),'sim',[(len(S),round(sum(b['ok'] for b in S)/len(S),3)) for S in Ss])
    E=[0,1,2,3,4,5,6,7,8,12]
    for lo,hi in((0,75),(75,90),(90,100),(100,125)):
        print(f'{lo}-{hi} mph: share of balls this far off the nearest man, out rate, through rate')
        for a,b in zip(E,E[1:]):
            s=f'  {a}-{b} m '
            for D in [M]+Ss:
                T=[x for x in D if lo<=x['ev']<hi]; L=[x for x in T if a<=abs(x['off'])<b]
                k=max(1,len(L)); s+=f' | {100*len(L)/len(T):5.1f}% out {sum(x["ok"] for x in L)/k:.3f} thr {sum(x["through"] for x in L)/k:.3f} n {len(L):5d}'
            print(s)
