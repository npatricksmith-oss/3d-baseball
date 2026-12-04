"""Heart and Z-Swing swing % by strikes and pitch-type group, and at 0 strikes by balls, from Savant
type=details day CSVs. Band rule as swing_by_count_band.py (heart > 8.5 cm inside the ball-widened zone).
Usage: python3 -I swing_by_pitch_group.py <folder of day CSVs>"""
import csv,glob,sys,math
rows=[]
for f in sorted(glob.glob(sys.argv[1]+'/*.csv')): rows+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
SW={'swinging_strike','swinging_strike_blocked','foul','foul_tip','hit_into_play'}
TK={'ball','called_strike','blocked_ball'}
G={'FF':'FF+SI','SI':'FF+SI','FC':'FC','SL':'SL+ST','ST':'SL+ST','CU':'CU','KC':'CU','SV':'CU','CH':'CH+FS','FS':'CH+FS','FO':'CH+FS'}
BR=1.44/12; HW=17/24+BR; IN=0.085/0.3048
data=[]
for r in rows:
    if r['game_type']!='R' or r['plate_x'] in('','NA') or r['sz_top'] in('','NA'): continue
    d=r['description']
    if d not in SW|TK or (d=='hit_into_play' and 'bunt' in r['des'].lower()): continue
    x=float(r['plate_x']); z=float(r['plate_z']); top=float(r['sz_top'])+BR; bot=float(r['sz_bot'])-BR
    heart=min(HW-abs(x),z-bot,top-z)>IN
    zin=r['zone'] not in('','NA') and int(r['zone'])<=9
    data.append((G.get(r['pitch_type'],'other'),int(r['balls']),int(r['strikes']),heart,zin,d in SW))
def cell(sel):
    n=len(sel); return f'{100*sum(t[5] for t in sel)/n:5.1f} ({n:4d})' if n else '   -  (   0)'
groups=['FF+SI','FC','SL+ST','CU','CH+FS','all']
for name,idx in [('Heart',3),('Z-Swing',4)]:
    print(f'{name} swing % by strikes')
    for g in groups:
        S=[t for t in data if t[idx] and (g=='all' or t[0]==g)]
        print(f'  {g:6} '+'  '.join(cell([t for t in S if t[2]==s]) for s in range(3)))
    print(f'{name} swing % at 0 strikes by balls 0/1/2/3')
    for g in groups:
        S=[t for t in data if t[idx] and t[2]==0 and (g=='all' or t[0]==g)]
        print(f'  {g:6} '+'  '.join(cell([t for t in S if t[1]==b]) for b in range(4)))
S0=[t for t in data if t[2]==0]
print('pitch mix at 0 strikes:',{g:round(100*sum(t[0]==g for t in S0)/len(S0),1) for g in groups[:-1]})
