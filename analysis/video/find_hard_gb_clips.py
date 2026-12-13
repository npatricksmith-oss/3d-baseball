# Find MLB highlight clips of ground-ball singles to CF/RF in an exit-speed band (2026-12-13,
# docs/calibration/2026-12-13-hard-grounder-pickup.md). Savant singles CSVs (ground_ball, s_*.csv)
# matched to statsapi highlights by play id.
# Usage: python3 find_hard_gb_clips.py <games to scan> <csv dir> <out.csv> <ev_lo mph> <ev_hi mph>
import csv,glob,json,urllib.request,random,sys,concurrent.futures as cf
rows=[]
for f in glob.glob(sys.argv[2]+'/s_*.csv'):
    for x in csv.DictReader(open(f,encoding='utf-8-sig')):
        try: ev=float(x['launch_speed'])
        except: continue
        if x['hit_location'] in ('8','9') and float(sys.argv[4])<=ev<float(sys.argv[5]) and x['hc_x']: rows.append(x)
games={}
for r in rows: games.setdefault(r['game_pk'],[]).append(r)
keys=sorted(games); random.seed(11); random.shuffle(keys)
print(len(rows),'rows',len(keys),'games',file=sys.stderr)
def get(u):
    for _ in range(3):
        try: return json.load(urllib.request.urlopen(u,timeout=30))
        except Exception: pass
def scan(pk):
    c=get(f'https://statsapi.mlb.com/api/v1/game/{pk}/content')
    if not c: return []
    hl={}
    for it in c.get('highlights',{}).get('highlights',{}).get('items',[]):
        pid=it.get('guid')
        mp4=[p['url'] for p in it.get('playbacks',[]) if p['url'].endswith('.mp4')]
        if pid and mp4: hl[pid]=(it.get('headline'),mp4[0])
    if not hl: return []
    out=[]
    pbp=get(f'https://statsapi.mlb.com/api/v1/game/{pk}/playByPlay')
    if not pbp: return []
    for r in games[pk]:
        ab=int(r['at_bat_number'])
        for p in pbp['allPlays']:
            if p['atBatIndex']+1==ab:
                for e in p['playEvents']:
                    if e.get('playId') in hl: out.append((r,hl[e['playId']]))
    return out
n=int(sys.argv[1])
with cf.ThreadPoolExecutor(8) as ex: res=list(ex.map(scan,keys[:n]))
w=csv.writer(open(sys.argv[3],'w'))
w.writerow(['game_pk','ab','date','ev','la','hc_x','hc_y','loc','stand','on1','on2','des','headline','url'])
k=0
for lst in res:
    for r,(h,u) in lst:
        w.writerow([r['game_pk'],r['at_bat_number'],r['game_date'],r['launch_speed'],r['launch_angle'],r['hc_x'],r['hc_y'],r['hit_location'],r['stand'],r['on_1b'],r['on_2b'],r['des'],h,u]); k+=1
print(k,'matches',file=sys.stderr)
