# Two-out wall doubles (2026-12-04, docs/calibration/2026-12-04-two-out-wall-doubles.md). Usage: python3 -I analysis/statcast/of_catch_by_distance.py <savant csv dir> <bip_double_probe csv>...
import csv, sys, glob, math, collections
MPH=0.44704; FT=0.3048
def polar(d, a): a=math.radians(a); return (d*FT*math.sin(a), d*FT*math.cos(a))
OF=[polar(290,-30), polar(320,0), polar(290,30)]
def near(x,y): return min(math.hypot(x-a, y-b) for a,b in OF)
def mlb(d):
    out=[]
    for f in sorted(glob.glob(d+'/sc_*.csv')):
        for r in csv.DictReader(open(f, encoding='utf-8-sig')):
            if r['type']!='X' or not r['launch_speed'] or not r['launch_angle'] or not r['hc_x'] or not r['hit_distance_sc']: continue
            ev=r['events']; hit={'single':1,'double':2,'triple':3,'home_run':4}.get(ev,0)
            if ev in ('field_error','') : continue
            x=2.5*(float(r['hc_x'])-125.42)*FT; y=2.5*(198.27-float(r['hc_y']))*FT
            out.append(dict(ev=float(r['launch_speed']), la=float(r['launch_angle']), hit=hit, x=x, y=y, dist=float(r['hit_distance_sc'])*FT, outs=int(r['outs_when_up'])))
    return out
def sim(fs):
    out=[]
    for f in fs:
        for r in csv.DictReader(open(f)):
            if int(r['hit'])<0 or r['land_kind'] in ('none',): continue
            out.append(dict(ev=float(r['ev_mps'])/MPH, la=float(r['la']), hit=int(r['hit']), x=float(r['land_x']), y=float(r['land_y']), dist=float(r['land_m']), hang=float(r['hang_s']), outs=int(r['outs'])))
    return out
m=mlb(sys.argv[1]); s=sim(sys.argv[2:])
# sanity: MLB hc distance vs hit_distance for outs in air
d=[r for r in m if r['hit']==0 and 20<=r['la']<45 and r['dist']>60]
print('MLB caught flies: hc dist - hit_distance median', sorted(math.hypot(r['x'],r['y'])-r['dist'] for r in d)[len(d)//2])
for lab, lo, hi in (('LD/FB 15-35',15,35),('FB 35-50',35,50)):
  print(f'== {lab} deg, EV 85-105, ball lands (or hits wall) 60-125 m: catch rate by distance from nearest OF start spot')
  for name, rows, usehc in (('MLB',m,True),('sim',s,False)):
    t=collections.defaultdict(lambda:[0,0,0])
    for r in rows:
        if not (lo<=r['la']<hi and 85<=r['ev']<105 and 60<=r['dist']<125) or r['hit']==4: continue
        # landing point: MLB use hit_distance along hc direction
        ang=math.atan2(r['x'], r['y']); x=r['dist']*math.sin(ang); y=r['dist']*math.cos(ang)
        if abs(math.degrees(ang))>45: continue
        dd=near(x,y); k=min(int(dd//5)*5,40)
        t[k][0]+=1; t[k][1]+= r['hit']==0; t[k][2]+= r['hit']==2
    print(' ',name, '  '.join(f'{k}-{k+5}m: n{v[0]} out {v[1]/v[0]:.2f} 2B {v[2]/v[0]:.2f}' for k,v in sorted(t.items())))
print('sim hang time median by LA bin, EV 90-100:', {lb: round(sorted(r['hang'] for r in s if lb<=r['la']<lb+5 and 90<=r['ev']<100)[len([1 for r in s if lb<=r['la']<lb+5 and 90<=r['ev']<100])//2],2) for lb in range(10,50,5)})
