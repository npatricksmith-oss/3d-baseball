# MLB 2024 doubles by fielded depth (hit coordinates, 2.5 ft a unit): type mix, share near the lines, carry, EV.
# Note docs/calibration/2026-12-07-short-doubles.md.
import csv,glob,math,collections
def ang(x,y): return math.degrees(math.atan2(x-125.42,198.27-y))
R=[]
for f in sorted(glob.glob('/tmp/bip/bip_*.csv')):
    for r in csv.DictReader(open(f,encoding='utf-8-sig')):
        if r['events'] not in ('single','double'): continue
        try: x=float(r['hc_x']);y=float(r['hc_y']);la=float(r['launch_angle']);ev=float(r['launch_speed'])
        except: continue
        fd=2.5*math.hypot(x-125.42,198.27-y)*0.3048
        try: car=float(r['hit_distance_sc'])*0.3048
        except: car=float('nan')
        R.append((r['events'],fd,ang(x,y),la,ev,car,r['stand']))
D=[r for r in R if r[0]=='double']
print('MLB doubles',len(D))
def typ(la): return 'GB' if la<10 else 'LD' if la<25 else 'FB' if la<50 else 'PU'
for lo,hi in [(0,80),(80,95),(95,115),(115,200)]:
    s=[r for r in D if lo<=r[1]<hi]
    c=collections.Counter(typ(r[3]) for r in s)
    # pull side: RHB negative angle
    line=sum(1 for r in s if abs(r[2])>=30)
    print(f'fielded {lo}-{hi} m: share {len(s)/len(D):.2f}  type '+' '.join(f'{k} {c[k]/len(s):.2f}' for k in ('GB','LD','FB','PU'))+f'  >=30deg from CF {line/len(s):.2f}  med carry {sorted(r[5] for r in s if r[5]==r[5])[len(s)//2]:.0f} m  med EV {sorted(r[4] for r in s)[len(s)//2]:.0f}')
c=collections.Counter(typ(r[3]) for r in D); print('all doubles type',{k:round(v/len(D),2) for k,v in c.items()})
