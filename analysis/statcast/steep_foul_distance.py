"""Distance and exit speed of steep contact (launch angle < -10 deg), fouls vs fair, from Savant day CSVs.
Usage: python3 -I steep_foul_distance.py <folder of type=details day CSVs>"""
import csv,glob,sys
rows=[]
for f in sorted(glob.glob(sys.argv[1]+'/*.csv')): rows+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
rows=[r for r in rows if r['game_type']=='R']
def q(v,p):
    v=sorted(v); return v[min(len(v)-1,int(p*(len(v)-1)+0.5))] if v else float('nan')
def num(r,k):
    return None if r[k] in('','NA') else float(r[k])
for st in 'RL':
    R=[r for r in rows if r['stand']==st]
    fl=[r for r in R if r['description'] in('foul','foul_tip')]
    nola=[r for r in fl if num(r,'launch_angle') is None]
    print(f'{st}HB fouls {len(fl)}, no launch data {len(nola)} ({len(nola)/len(fl):.1%}; tips {sum(r["description"]=="foul_tip" for r in nola)})')
    for lo,hi,name in [(-90,-30,'< -30'),(-30,-10,'-30..-10')]:
        for kind,sel in [('foul',[r for r in fl]),('fair',[r for r in R if r['description']=='hit_into_play' and 'bunt' not in r['des'].lower() and 'foul territory' not in r['des'].lower()])]:
            s=[r for r in sel if num(r,'launch_angle') is not None and lo<=num(r,'launch_angle')<hi]
            for k in ('hit_distance_sc','launch_speed'):
                v=[num(r,k) for r in s if num(r,k) is not None]
                print(f'  {name:9}{kind} {k:16} n={len(v):4} '+' '.join(f'{q(v,p):6.1f}' for p in (.1,.25,.5,.75,.9)))
            d=[num(r,'hit_distance_sc') for r in s if num(r,'hit_distance_sc') is not None]
            if d: print(f'  {name:9}{kind} share distance <= 5 ft {sum(x<=5 for x in d)/len(d):.2f}, <= 10 ft {sum(x<=10 for x in d)/len(d):.2f}')
