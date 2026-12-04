"""Swing % against signed distance from the edge of the ball-widened zone (negative = inside),
2 cm bins from -20 to +40 cm, by strikes, by pitch group, and by direction off the zone, from Savant
type=details day CSVs. Zone and filters as swing_by_count_band.py. Direction: for pitches outside,
the side with the larger excess (x or z); for pitches inside, the nearest edge. Inside/outside are
relative to the batter (RHB stands at -x). Curve summary per column: plateau = swing % at -20..-12 cm,
floor = at 30..40 cm, d50 = distance where the curve crosses halfway (linear interpolation on a
3-bin running mean), width = distance between the 75% and 25% points of the drop.
Usage: python3 -I swing_curve_by_edge_distance.py <folder of day CSVs>"""
import csv,glob,sys,math
rows=[]
for f in sorted(glob.glob(sys.argv[1]+'/*.csv')): rows+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
SW={'swinging_strike','swinging_strike_blocked','foul','foul_tip','hit_into_play'}
TK={'ball','called_strike','blocked_ball'}
G={'FF':'FF+SI','SI':'FF+SI','SL':'SL+ST','ST':'SL+ST','CU':'CU','KC':'CU','SV':'CU','CH':'CH+FS','FS':'CH+FS','FO':'CH+FS'}
BR=1.44/12; HW=17/24+BR; FT=30.48
data=[]
for r in rows:
    if r['game_type']!='R' or r['plate_x'] in('','NA') or r['sz_top'] in('','NA'): continue
    d=r['description']
    if d not in SW|TK or (d=='hit_into_play' and 'bunt' in r['des'].lower()): continue
    x=float(r['plate_x']); z=float(r['plate_z']); top=float(r['sz_top'])+BR; bot=float(r['sz_bot'])-BR
    ex=abs(x)-HW; ez=max(z-top,bot-z)
    if ex>0 or ez>0:
        dist=math.hypot(max(ex,0),max(ez,0))*FT
        horiz=ex>=ez
    else:
        dist=-min(-ex,-ez)*FT
        horiz=-ex<=-ez
    if horiz:
        bat_side = (x<0) if r['stand']=='R' else (x>0)
        dirn='inside' if bat_side else 'outside'
    else:
        dirn='above' if z>(top+bot)/2 else 'below'
    data.append((dist,int(r['strikes']),G.get(r['pitch_type'],'other'),dirn,d in SW))
cols=[('0 str',lambda t:t[1]==0),('1 str',lambda t:t[1]==1),('2 str',lambda t:t[1]==2),
      ('FF+SI',lambda t:t[2]=='FF+SI'),('SL+ST',lambda t:t[2]=='SL+ST'),('CU',lambda t:t[2]=='CU'),('CH+FS',lambda t:t[2]=='CH+FS'),
      ('below',lambda t:t[3]=='below'),('above',lambda t:t[3]=='above'),('inside',lambda t:t[3]=='inside'),('outside',lambda t:t[3]=='outside'),('all',lambda t:True)]
edges=list(range(-20,41,2))
print('bin_cm '+' '.join(f'{c:>12}' for c,_ in cols))
curves={c:[] for c,_ in cols}
for lo in edges[:-1]:
    out=[]
    for c,fn in cols:
        s=[t for t in data if lo<=t[0]<lo+2 and fn(t)]
        v=100*sum(t[4] for t in s)/len(s) if s else float('nan'); curves[c].append((lo+1,v,len(s)))
        out.append(f'{v:5.1f} ({len(s):4d})' if s else '     -      ')
    print(f'{lo:+4d}..{lo+2:+d} '+' '.join(f'{o:>12}' for o in out))
print('\nsummary: plateau(-20..-12) floor(30..40) d50_cm width25-75_cm')
for c,fn in cols:
    def mean(a,b):
        s=[t for t in data if a<=t[0]<b and fn(t)]; return 100*sum(t[4] for t in s)/len(s)
    P,F=mean(-20,-12),mean(30,40)
    cv=curves[c]; sm=[(cv[i][0],sum(cv[j][1] for j in range(max(0,i-1),min(len(cv),i+2)))/len(range(max(0,i-1),min(len(cv),i+2)))) for i in range(len(cv))]
    def cross(level):
        for (d1,v1),(d2,v2) in zip(sm,sm[1:]):
            if v1>=level>v2: return d1+(v1-level)/(v1-v2)*(d2-d1)
        return float('nan')
    d50=cross(F+0.5*(P-F)); w=cross(F+0.25*(P-F))-cross(F+0.75*(P-F))
    print(f'  {c:8} {P:5.1f} {F:5.1f} {d50:+6.1f} {w:5.1f}  n={sum(1 for t in data if fn(t))}')
