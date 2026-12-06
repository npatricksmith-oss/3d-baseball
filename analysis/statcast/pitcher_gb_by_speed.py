# Pitchers on ground balls (2026-12-06, docs/calibration/2026-12-06-pitcher-ground-balls.md): MLB 2024 share of ground balls
# first fielded by the pitcher (hit_location 1), by exit speed and by direction, his fielding errors, and the hit rate.
# Input: weekly ground-ball details from Baseball Savant, gb_<from>.csv, fetched with
#   https://baseballsavant.mlb.com/statcast_search/csv?all=true&hfBBT=ground_ball%7C&hfSea=2024%7C&hfGT=R%7C
#     &game_date_gt=<from>&game_date_lt=<to>&type=details&player_type=batter
# Optional second argument: the sim probe's output (examples/pitcher_gb_probe.rs) to print beside it.
# Usage: python3 -I analysis/statcast/pitcher_gb_by_speed.py <dir> [probe.txt]
import csv,glob,math,sys,collections
rows=[]
for f in sorted(glob.glob(sys.argv[1]+'/gb_*.csv')): rows+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
rows=[r for r in rows if r['events'] and 'bunt' not in r['des'].lower()]
games=len(set(r['game_pk'] for r in rows))
p=[r for r in rows if r['hit_location']=='1']
ferr=[r for r in rows if 'fielding error by pitcher' in r['des'].lower()]
print('MLB non-bunt GB',len(rows),'games',games,'pitcher first',len(p),'(%.1f%%, %.2f per team-game)'%(100*len(p)/len(rows),len(p)/games/2))
print('  his fielding errors',len(ferr),'(%.2f%% of the balls he fielded); singles %.1f%%'%(100*len(ferr)/len(p),100*sum(r['events']=='single' for r in p)/len(p)))
M=[]
for r in rows:
    if not r['hc_x'] or not r['launch_speed']: continue
    x=float(r['hc_x'])-125.42; y=198.27-float(r['hc_y'])  # where it was fielded; hc is coarse (metres)
    M.append(dict(ev=float(r['launch_speed']),sp=math.degrees(math.atan2(x,y)),p=r['hit_location']=='1',hit=r['events'] in('single','double','triple')))
G=[]
if len(sys.argv)>2:
    for l in open(sys.argv[2]):
        if l.startswith('BIP'):
            q=l.split()[1:]
            if float(q[1])<10: G.append(dict(ev=float(q[0])/0.44704,sp=float(q[2]),p=int(q[6])==0,hit=int(q[4])))
def share(S): return '%5.1f%% hit %.3f n=%d'%(100*sum(b['p'] for b in S)/max(1,len(S)),sum(b['hit'] for b in S)/max(1,len(S)),len(S))
print('By exit speed: pitcher first fielder, hit rate (MLB | sim)')
for lo,hi in [(0,60),(60,70),(70,80),(80,90),(90,100),(100,130)]:
    print(f'  {lo}-{hi} mph  MLB {share([b for b in M if lo<=b["ev"]<hi])}' + (f' | sim {share([b for b in G if lo<=b["ev"]<hi])}' if G else ''))
print('By direction, all speeds: share of GB and hit rate (MLB | sim)')
for lo,hi in [(-50,-30),(-30,-20),(-20,-8),(-8,8),(8,20),(20,30),(30,50)]:
    m=[b for b in M if lo<=b['sp']<hi]; s=[b for b in G if lo<=b['sp']<hi]
    print(f'  {lo}..{hi} deg  MLB {100*len(m)/len(M):4.1f}% hit {sum(b["hit"] for b in m)/len(m):.3f}' + (f' | sim {100*len(s)/len(G):4.1f}% hit {sum(b["hit"] for b in s)/max(1,len(s)):.3f}' if G else ''))
if G:
    bands=[(-60,-20),(-20,-12),(-12,-6),(-6,-2),(-2,2),(2,6),(6,12),(12,20),(20,60)]
    print('Sim pitcher share with the sim balls reweighted to MLB directions:')
    for lo,hi in [(0,70),(70,85),(85,95),(95,130)]:
        tot=w=0
        for a,b in bands:
            s=[x for x in G if lo<=x['ev']<hi and a<=x['sp']<b]; m=[x for x in M if lo<=x['ev']<hi and a<=x['sp']<b]
            if s: tot+=len(m)*sum(x['p'] for x in s)/len(s); w+=len(m)
        mm=[x for x in M if lo<=x['ev']<hi]
        print(f'  {lo}-{hi} mph  sim {100*tot/w:5.1f}% | MLB {100*sum(x["p"] for x in mm)/len(mm):5.1f}%')
