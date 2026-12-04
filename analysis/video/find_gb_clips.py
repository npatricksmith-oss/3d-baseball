# Find MLB highlight clips of 2024-25 ground-ball singles to the outfield: Savant singles CSVs
# (sim/target/data/savant_singles) matched to statsapi highlights by play id. Usage: python3 find_gb_clips.py <games to scan>
import csv,glob,json,urllib.request,random,sys,concurrent.futures as cf
rows=[]
for f in glob.glob('/home/user/3d-baseball/sim/target/data/savant_singles/s_202[45]_*.csv'):
    rows+=[x for x in csv.DictReader(open(f,encoding='utf-8-sig')) if x['bb_type']=='ground_ball' and x['hit_location'] in ('7','8','9') and x['launch_speed'] and x['hc_x']]
games={}
for r in rows: games.setdefault(r['game_pk'],[]).append(r)
keys=sorted(games); random.seed(3); random.shuffle(keys)
print(len(rows),'GB OF singles in',len(keys),'games',file=sys.stderr)
def get(u):
    for _ in range(3):
        try: return json.load(urllib.request.urlopen(u,timeout=30))
        except Exception: pass
def scan(pk):
    c=get(f'https://statsapi.mlb.com/api/v1/game/{pk}/content')
    if not c: return []
    hl={}
    for it in c.get('highlights',{}).get('highlights',{}).get('items',[]):
        pid=it.get('guid'); 
        if not pid: continue
        mp4=[p['url'] for p in it.get('playbacks',[]) if p['url'].endswith('.mp4')]
        if mp4: hl[pid]=(it.get('headline'),mp4[0])
    if not hl: return []
    pbp=get(f'https://statsapi.mlb.com/api/v1/game/{pk}/playByPlay')
    if not pbp: return []
    out=[]
    for r in games[pk]:
        ab=int(r['at_bat_number'])
        for p in pbp['allPlays']:
            if p['atBatIndex']+1==ab:
                for e in p['playEvents']:
                    if e.get('playId') in hl: out.append((r,hl[e['playId']]))
    return out
n=int(sys.argv[1])
with cf.ThreadPoolExecutor(8) as ex:
    res=list(ex.map(scan,keys[:n]))
w=csv.writer(open('matches.csv','w'))
w.writerow(['game_pk','ab','date','ev','la','hc_x','hc_y','loc','des','headline','url'])
k=0
for lst in res:
    for r,(h,u) in lst:
        w.writerow([r['game_pk'],r['at_bat_number'],r['game_date'],r['launch_speed'],r['launch_angle'],r['hc_x'],r['hc_y'],r['hit_location'],r['des'],h,u]); k+=1
print(k,'matches',file=sys.stderr)
