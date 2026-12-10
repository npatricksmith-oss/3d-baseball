# Usage: python3 -I find_corner_r1_clips.py <bip dir with Savant 2024 double CSVs bip_*.csv> <max games> <out.csv>
# Corner doubles (>=30 deg off centre, fielded 80-110 m) with only a runner on first, 2024; highlight clips; R1 result.
import csv, glob, json, math, urllib.request, random, sys, concurrent.futures as cf
rows=[]
for f in sorted(glob.glob(sys.argv[1]+'/bip_*.csv')):
    for r in csv.DictReader(open(f,encoding='utf-8-sig')):
        if r['events']!='double' or not r['on_1b'] or r['on_2b'] or r['on_3b']: continue
        try: x=float(r['hc_x'])-125.42; y=198.27-float(r['hc_y'])
        except ValueError: continue
        d=2.5*0.3048*math.hypot(x,y); ang=math.degrees(math.atan2(x,y))
        if 80<=d<110 and abs(ang)>=30: r['fd']=d; r['ang']=ang; rows.append(r)
games={}
for r in rows: games.setdefault(r['game_pk'],[]).append(r)
keys=sorted(games); random.seed(7); random.shuffle(keys); keys=keys[:int(sys.argv[2])]
print(len(rows),'doubles in',len(games),'games; scanning',len(keys),file=sys.stderr)
def get(u):
    for _ in range(3):
        try: return json.load(urllib.request.urlopen(u,timeout=30))
        except Exception: pass
def scan(pk):
    c=get(f'https://statsapi.mlb.com/api/v1/game/{pk}/content')
    if not c: return []
    hl={}
    for it in c.get('highlights',{}).get('highlights',{}).get('items',[]):
        mp4=[p['url'] for p in it.get('playbacks',[]) if p['url'].endswith('.mp4')]
        if it.get('guid') and mp4: hl[it['guid']]=(it.get('headline'),mp4[0])
    if not hl: return []
    pbp=get(f'https://statsapi.mlb.com/api/v1/game/{pk}/playByPlay')
    if not pbp: return []
    out=[]
    for r in games[pk]:
        for p in pbp['allPlays']:
            if p['atBatIndex']+1==int(r['at_bat_number']):
                res='?'
                for rn in p.get('runners',[]):
                    m=rn['movement']
                    if m.get('originBase')=='1B':
                        res='out' if m.get('isOut') else (m.get('end') or '?')
                for e in p['playEvents']:
                    if e.get('playId') in hl: out.append((r,res,hl[e['playId']]))
    return out
with cf.ThreadPoolExecutor(8) as ex: res=list(ex.map(scan,keys))
w=csv.writer(open(sys.argv[3],'w'))
w.writerow(['game_pk','ab','date','outs','fd_m','ang','ev','la','r1','des','headline','url'])
n=0
for lst in res:
    for r,rr,(h,u) in lst:
        w.writerow([r['game_pk'],r['at_bat_number'],r['game_date'],r['outs_when_up'],f"{r['fd']:.0f}",f"{r['ang']:.0f}",r['launch_speed'],r['launch_angle'],rr,r['des'],h,u]); n+=1
print(n,'clips',file=sys.stderr)
