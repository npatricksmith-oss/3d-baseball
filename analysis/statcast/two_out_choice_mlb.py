# Two-out choice (2026-12-07): Statcast 2024 regular season, ground balls with two out and a runner on first only; the fielder's first out (first, or the force at second) by where he fielded it (hc_x, hc_y in metres) and exit speed. Usage: python3 -I two_out_choice_mlb.py <dir with gb-*.csv> <out.json>. Download per month: statcast_search/csv?all=true&hfBBT=ground_ball|&hfOuts=2|&hfSea=2024|&hfGT=R|&player_type=batter&game_date_gt=..&game_date_lt=..&type=details
import csv,glob,collections,re,math,sys,json
rows=[]
for f in sorted(glob.glob(sys.argv[1]+'/gb-*.csv')):
    rows+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
out=[]
for r in rows:
    if not r['on_1b'] or r['on_2b'] or r['on_3b'] or r['hit_location'] not in ('1','3','4','5','6'): continue
    d=r['des']
    if 'out at 2nd' in d: k=2
    elif re.search(r'grounds out|out at 1st',d): k=1
    else: continue
    if not r['hc_x']: continue
    x=(float(r['hc_x'])-125.42)*2.5*0.3048; y=(198.27-float(r['hc_y']))*2.5*0.3048
    out.append(dict(pos=int(r['hit_location']),k=k,x=x,y=y,ev=float(r['launch_speed'] or 'nan')))
json.dump(out,open(sys.argv[2],'w'))
T=collections.defaultdict(lambda:[0,0])
for o in out:
    dist=math.hypot(o['x'],o['y']); ang=math.degrees(math.atan2(o['x'],o['y']))
    T[(o['pos'],int(dist//5)*5)][o['k']-1]+=1
for key in sorted(T): a,b=T[key]; print(key,a,b,f"{100*b/(a+b):.0f}% 2nd")
