# Hard liners at an outfielder (2026-12-05, docs/calibration/2026-12-05-hard-liners-at-of.md): of_catch_near_fielder.py split also by
# exit speed (85-95 / 95-105 mph). Usage: python3 -I analysis/statcast/of_catch_near_fielder_ev.py <savant csv dir>
import csv, sys, math, collections
import os; exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'of_catch_by_distance.py')).read().split('m=mlb')[0])
m=mlb(sys.argv[1])
t=collections.defaultdict(lambda:[0,0,0,0])
for r in m:
    if not (15<=r['la']<35 and 85<=r['ev']<105 and 60<=r['dist']<125) or r['hit']==4: continue
    ang=math.atan2(r['x'], r['y']); x=r['dist']*math.sin(ang); y=r['dist']*math.cos(ang)
    if abs(math.degrees(ang))>45: continue
    i=min(range(3), key=lambda i: math.hypot(x-OF[i][0], y-OF[i][1]))
    ox,oy=OF[i]; R=math.hypot(ox,oy); ux,uy=ox/R,oy/R
    dep=(x*ux+y*uy)-R; lat=abs(-x*uy+y*ux)
    if math.hypot(dep,lat)>15: continue
    k=('behind' if dep>3 else 'front' if dep<-3 else 'level', 'side>6' if lat>6 else 'side<6', '95-105' if r['ev']>=95 else '85-95')
    t[k][0]+=1; t[k][1]+=r['hit']==0; t[k][2]+=r['hit']==2; t[k][3]+=r['la']
for k,v in sorted(t.items()): print('%-7s %-7s %-7s caught %4d of %4d = %.2f  2B %.2f  mean LA %.1f'%(*k, v[1], v[0], v[1]/v[0], v[2]/v[0], v[3]/v[0]))
