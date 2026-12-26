# Where MLB's ground balls were taken: Savant's published hit spots (hc_x, hc_y) beside its tracked intercepts (docs/calibration/2026-12-26-on-his-way-to-first.md).
# The tracked spots are in the infield Outs Above Average files of infield_range.py (15 ft squares; centre at +7.5, -7.5 ft).
# A ball counts when month, fielder, batter's side, speed and result name one ball only in both files, so its direction plays no part in the match.
# Tables: the mean direction and depth of outs by infielders, both ways, by published direction; and the share of right-side balls by direction.
# Usage: python3 -I analysis/statcast/hit_spot_check.py <oaa dir> <ground-ball dir>
import csv,glob,json,math,sys
from collections import Counter,defaultdict
ang=lambda x,y:math.degrees(math.atan2(x,y))
def tracked(d):
    P=defaultdict(list)
    for f in glob.glob(d+'/*.json'):
        for r in json.load(open(f)):
            if r['target_id'] in('3','4','5','6') and r['h_launch_speed'] and r['intercept_point_x'] is not None:
                P[int(r['api_game_date_month_mm']),r['target_mlb_id'],r['resp_bat_side'],int(float(r['h_launch_speed'])),r['is_hit_into_play_basehit']=='1'].append((r['intercept_point_x']+7.5,r['intercept_point_y']-7.5))
    return P
def published(d):
    G=defaultdict(list)
    for f in glob.glob(d+'/gb_*.csv'):
        for r in csv.DictReader(open(f,encoding='utf-8-sig')):
            if not(r['events'] and 'bunt' not in r['des'].lower() and r['launch_speed'] and r['hc_x'] and float(r['launch_angle'])<10): continue
            if r['events'] in('single','double','triple') or r['hit_location'] not in('3','4','5','6'): continue
            G[int(r['game_date'][5:7]),r['fielder_'+r['hit_location']],r['stand'],int(float(r['launch_speed'])+.5),False].append((2.5*(float(r['hc_x'])-125.42),2.5*(198.27-float(r['hc_y']))))
    return G
if __name__=='__main__':
    P,G=tracked(sys.argv[1]),published(sys.argv[2])
    B=[(g[0],P[k][0]) for k,g in G.items() if len(g)==1 and len(P.get(k,()))==1]
    B=[(h,t) for h,t in B if abs(ang(*h)-ang(*t))<25]   # farther apart they are two balls
    print(len(B),'outs by infielders in both files')
    T=defaultdict(list)
    for h,t in B: T[int(ang(*h)//10)*10].append((ang(*h),ang(*t),math.hypot(*h),math.hypot(*t)))
    print('published direction: balls, mean direction published / tracked (0 = centre, + = right), mean depth ft')
    for k in sorted(T):
        if len(T[k])>=100: print(f'{k:4d} {len(T[k]):5d}  {sum(a[0] for a in T[k])/len(T[k]):6.1f} / {sum(a[1] for a in T[k])/len(T[k]):6.1f}   {sum(a[2] for a in T[k])/len(T[k]):4.0f} / {sum(a[3] for a in T[k])/len(T[k]):4.0f}')
    print('balls past 40 degrees to the right: published %.1f%%, tracked %.1f%%'%tuple(100*sum(ang(*b[i])>=40 for b in B)/len(B) for i in(0,1)))
