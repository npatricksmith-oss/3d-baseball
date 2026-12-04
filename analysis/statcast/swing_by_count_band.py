"""Swing rate by count and attack band (sim probe's band rule) from Savant type=details day CSVs.
Bands use the plate crossing (plate_x, plate_z), the batter's sz_top/sz_bot and a 17 in plate,
widened by the ball's radius (1.44 in), as bb_game/examples/chase_band_probe.rs: heart > 8.5 cm inside,
shadow 0-8.5 cm inside/outside, chase 8.5-25.5 cm outside, waste beyond. Shadow is also split by
Statcast's own `zone` field (1-9 in, 11-14 out). Z-/O-Swing use the `zone` field.
Bunts, pitchouts, intentional and automatic balls/strikes are left out.
Usage: python3 -I swing_by_count_band.py <folder of day CSVs>"""
import csv,glob,sys,math
rows=[]
for f in sorted(glob.glob(sys.argv[1]+'/*.csv')): rows+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
SW={'swinging_strike','swinging_strike_blocked','foul','foul_tip','hit_into_play'}
TK={'ball','called_strike','blocked_ball'}
BR=1.44/12; HW=17/24+BR; IN=0.085/0.3048; OUT2=0.255/0.3048
data=[]
for r in rows:
    if r['game_type']!='R' or r['plate_x'] in('','NA') or r['sz_top'] in('','NA'): continue
    d=r['description']
    if d not in SW|TK: continue
    if d=='hit_into_play' and 'bunt' in r['des'].lower(): continue
    x=float(r['plate_x']); z=float(r['plate_z']); top=float(r['sz_top'])+BR; bot=float(r['sz_bot'])-BR
    out=math.hypot(max(abs(x)-HW,0),max(z-top,bot-z,0)); ins=min(HW-abs(x),z-bot,top-z)
    if out>0: k='chase' if IN<out<=OUT2 else ('waste' if out>OUT2 else 'shadow')
    else: k='heart' if ins>IN else 'shadow'
    zin=r['zone'] not in('','NA') and int(r['zone'])<=9
    if k=='shadow': k='shadow in' if zin else 'shadow out'
    data.append((r['balls']+'-'+r['strikes'],k,zin,d in SW))
B=['heart','shadow in','shadow out','chase','waste']
C=[f'{b}-{s}' for s in range(3) for b in range(4)]
def rate(sel):
    n=len(sel); return (100*sum(s for *_,s in sel)/n if n else float('nan')),n
print(f'pitches {len(data)}')
hdr='count  '+' '.join(f'{b:>14}' for b in B)+'   Z-Swing   O-Swing  Zone%   n'
print(hdr)
for c in C+['all']:
    S=[t for t in data if c=='all' or t[0]==c]
    cells=[]
    for b in B:
        v,n=rate([t for t in S if t[1]==b]); cells.append(f'{v:6.1f} ({n:5d})')
    z,_=rate([t for t in S if t[2]]); o,_=rate([t for t in S if not t[2]])
    print(f'{c:6} '+' '.join(f'{x:>14}' for x in cells)+f'   {z:6.1f}   {o:6.1f}  {100*sum(t[2] for t in S)/len(S):5.1f} {len(S)}')
for name,cs in [('0 strikes',['0-0','1-0','2-0','3-0']),('1 strike',['0-1','1-1','2-1','3-1']),('2 strikes',['0-2','1-2','2-2','3-2'])]:
    S=[t for t in data if t[0] in cs]
    z,_=rate([t for t in S if t[2]]); o,_=rate([t for t in S if not t[2]]); h,n=rate([t for t in S if t[1]=='heart'])
    print(f'{name}: heart {h:.1f} (n={n}), Z-Swing {z:.1f}, O-Swing {o:.1f}, n={len(S)}')
