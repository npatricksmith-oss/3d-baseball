import csv,glob,math,statistics as st,sys
rows=[]
for f in glob.glob(sys.argv[1]+'/*.csv'): rows+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
rows=[r for r in rows if r['game_type']=='R' and r['attack_direction'] not in('','NA')]
def spray(r):  # + = pull side, deg
  x=float(r['hc_x'])-125.42; y=198.27-float(r['hc_y']); a=math.degrees(math.atan2(x,y))
  return -a if r['stand']=='R' else a
def ad(r):  # raw
  return float(r['attack_direction'])
for st_ in 'RL':
  fair=[r for r in rows if r['stand']==st_ and r['description']=='hit_into_play' and r['hc_x'] not in('','NA') and r['launch_angle'] and -30<=float(r['launch_angle'])<10 and 'foul territory' not in r['des'] and 'bunt' not in r['des'].lower()]
  xs=[ad(r) for r in fair]; ys=[spray(r) for r in fair]
  mx,my=st.mean(xs),st.mean(ys); b=sum((x-mx)*(y-my) for x,y in zip(xs,ys))/sum((x-mx)**2 for x in xs)
  res=st.pstdev([y-(my+b*(x-mx)) for x,y in zip(xs,ys)])
  print(f'{st_}HB fair LA -30..10: n={len(fair)} spray(+pull)= {my:.1f} + {b:.2f}*(AD-{mx:.1f}); resid SD {res:.1f}; AD mean {mx:.1f}')
  for lo,hi in [(-90,-30),(-30,-10),(-10,10)]:
    fl=[r for r in rows if r['stand']==st_ and r['description']=='foul' and r['launch_angle'] not in('','NA') and lo<=float(r['launch_angle'])<hi]
    fr=[r for r in rows if r['stand']==st_ and r['description']=='hit_into_play' and r['launch_angle'] not in('','NA') and lo<=float(r['launch_angle'])<hi]
    pred=[my+b*(ad(r)-mx) for r in fl]
    pf=[my+b*(ad(r)-mx) for r in fr]
    q=lambda v:sorted(v)[len(v)//2]
    print(f'  LA {lo}..{hi}: fouls n={len(fl)} AD mean {st.mean(ad(r) for r in fl):.1f} SD {st.pstdev([ad(r) for r in fl]):.1f}; fair AD mean {st.mean(ad(r) for r in fr):.1f} SD {st.pstdev([ad(r) for r in fr]):.1f}; fouls with predicted spray >+35 (pull) {sum(p>35 for p in pred)/len(pred):.2f}, < -35 (oppo) {sum(p<-35 for p in pred)/len(pred):.2f}')
print('side split estimate (normal resid around linear fit, foul lines at +-45):')
from statistics import NormalDist
N=NormalDist()
for st_ in 'RL':
  fair=[r for r in rows if r['stand']==st_ and r['description']=='hit_into_play' and r['hc_x'] not in('','NA') and r['launch_angle'] and -30<=float(r['launch_angle'])<10 and 'foul territory' not in r['des'] and 'bunt' not in r['des'].lower()]
  xs=[ad(r) for r in fair]; ys=[spray(r) for r in fair]
  mx,my=st.mean(xs),st.mean(ys); b=sum((x-mx)*(y-my) for x,y in zip(xs,ys))/sum((x-mx)**2 for x in xs)
  s=st.pstdev([y-(my+b*(x-mx)) for x,y in zip(xs,ys)])
  out=[]
  for lo,hi in [(-90,-30),(-30,-10),(-10,10),(10,25),(25,40),(40,90)]:
    fl=[r for r in rows if r['stand']==st_ and r['description']=='foul' and r['launch_angle'] not in('','NA') and lo<=float(r['launch_angle'])<hi]
    pp=po=0
    for r in fl:
      p=my+b*(ad(r)-mx); a=1-N.cdf((45-p)/s); c=N.cdf((-45-p)/s)
      if a+c>0: pp+=a/(a+c); po+=c/(a+c)
    out.append(f'{lo}..{hi}: pull {pp/(pp+po):.2f} (n={len(fl)})')
  print(st_, '; '.join(out))
