import csv,glob,sys,math,collections as C
rows=[]
for f in sorted(glob.glob(sys.argv[1]+'/*.csv')):
  rows+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
rows=[r for r in rows if r['game_type']=='R']
print('pitches',len(rows),'games',len(set(r['game_pk'] for r in rows)))
FOUL={'foul','foul_tip','foul_bunt','bunt_foul_tip','foul_pitchout'}
def band(a):
  a=float(a)
  for lo,hi,n in [(-99,-30,'<-30'),(-30,-10,'-30..-10'),(-10,10,'-10..10'),(10,25,'10..25'),(25,40,'25..40'),(40,99,'40+')]:
    if lo<=a<hi: return n
bands=['<-30','-30..-10','-10..10','10..25','25..40','40+']
# contact = fouls (excl bunts) + in play (excl bunts by des)
for st in 'RL':
  R=[r for r in rows if r['stand']==st]
  fl=[r for r in R if r['description'] in ('foul','foul_tip')]
  ip=[r for r in R if r['description']=='hit_into_play' and 'bunt' not in r['des'].lower()]
  fo=[r for r in ip if 'foul territory' in r['des'].lower()]
  print(f'\n{st}HB: fouls {len(fl)} (tips {sum(r["description"]=="foul_tip" for r in fl)}), in play {len(ip)}, foul outs {len(fo)}; foul share of contact {(len(fl)+len(fo))/(len(fl)+len(ip)):.3f}')
  tr=[r for r in fl if r['launch_angle'] not in('','NA')]
  print(f'  fouls with launch data {len(tr)}/{len(fl)} = {len(tr)/len(fl):.2f}; foul tips with data {sum(r["description"]=="foul_tip" for r in tr)}')
  print('  band     fouls  fair  foulouts  foul%ofTrackedContact')
  for b in bands:
    nf=sum(band(r['launch_angle'])==b for r in tr)
    ni=[r for r in ip if r['launch_angle'] not in('','NA') and band(r['launch_angle'])==b]
    nfo=sum('foul territory' in r['des'].lower() for r in ni)
    print(f'  {b:9}{nf:6}{len(ni)-nfo:6}{nfo:8}   {(nf+nfo)/max(1,nf+len(ni)):.3f}')
  # foul outs: side
  side=C.Counter()
  for r in fo:
    if r['hc_x'] in('','NA'): side['nocoord']+=1;continue
    x=float(r['hc_x'])-125.42; y=198.27-float(r['hc_y'])
    ang=math.degrees(math.atan2(x,y))  # + = 1B side
    pull = (ang<0) if st=='R' else (ang>0)
    d=math.hypot(x,y)*2.5
    if d<60 and abs(ang)>60: k='behind/near plate'
    k = ('pull' if pull else 'oppo') if abs(ang)<=60 or d>=60 else 'behind'
    side[k]+=1
  side2=C.Counter(r['hit_location'] for r in fo)
  print('  foul outs by side (hc):',dict(side),' by fielder:',dict(sorted(side2.items())))
