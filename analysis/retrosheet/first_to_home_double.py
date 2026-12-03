"""First to home on doubles (by outs, fielder, type, depth, second base occupied), from the same parser as first_to_third.py.
First to third (and second to home) on singles from Retrosheet event files, by fielder,
batted-ball type and depth code. Standard library only; a quick base-state tracker, not
Chadwick's cwevent. Checked against Baseball-Reference 2024: first to third 30.9% (B-R 31.7%),
put out 1.1% (B-R 1.1%), second to home 61.5% (B-R 61.7%).

Usage: python3 -I analysis/retrosheet/first_to_home_double.py <dir with *.EVA/*.EVN>
Event files: https://raw.githubusercontent.com/chadwickbureau/retrosheet/master/seasons/2024/2024NYA.EVA
(one per home team; AL .EVA, NL .EVN). retrosheet.org itself is blocked in cloud sessions.
"""
import sys,glob,re
from collections import defaultdict
def parse_adv(tok):
    m=re.match(r'([B123])([-X])([123H])(.*)',tok)
    if not m: return None
    src,sep,dst,par=m.groups()
    out = sep=='X' and 'E' not in par
    if sep=='-' and re.search(r'\(\d*E?\d*\)',par) is None: pass
    return src,dst,out
res=defaultdict(lambda:[0,0,0])  # key -> opp, taken, out
res2=defaultdict(lambda:[0,0,0])
r3=defaultdict(lambda:[0,0,0])
sgl=[0,0,0]
emp=[[0,0],[0,0],[0,0]]
nplays=0
for fn in sorted(glob.glob(sys.argv[1]+'/*.EV*')):
    half=None; bases={1:False,2:False,3:False}
    for line in open(fn,encoding='latin1'):
        f=line.rstrip('\n').split(',')
        if f[0]=='id': half=None
        if f[0]!='play': continue
        key=(f[1],f[2])
        if key!=half: half=key; bases={1:False,2:False,3:False}; cur_outs=0
        ev=f[6]
        if ev=='NP': continue
        nplays+=1
        main,_,advs=ev.partition('.')
        parts=main.split('/'); basic=parts[0]; mods=parts[1:]
        expl={}
        for t in advs.split(';') if advs else []:
            a=parse_adv(t)
            if a: expl[a[0]]=a
        moves={}  # src -> dst or 'O'
        # batter
        b=None
        bb=basic.split('+')[0]
        if re.match(r'^S\d*$',bb) or (bb.startswith('S') and not bb.startswith('SB')): b='1'
        elif bb.startswith('DGR') or (bb.startswith('D') and not bb.startswith('DI')): b='2'
        elif bb.startswith('T'): b='3'
        elif bb.startswith('HR') or (bb.startswith('H') and not bb.startswith('HP')): b='H'
        elif bb.startswith(('W','IW','I','HP','E','C','FC')) and not bb.startswith('CS'): b='1'
        elif re.match(r'^\d',bb) or bb.startswith('K'): b='O'
        # runner outs in parentheses in fielding sequence
        for r in re.findall(r'\(([123])\)',bb):
            moves[r]='O'
        if re.match(r'^\d',bb) and re.search(r'\(B\)',bb): b='O'
        # steals etc (possibly with K+ / W+)
        for piece in basic.split('+')+[basic]:
            for t in piece.split(';'):
                m=re.match(r'^SB([23H])',t)
                if m: d=m.group(1); moves[{'2':'1','3':'2','H':'3'}[d]]=d
                m=re.match(r'^(PO)?CS([23H])(\(.*\))?',t)
                if m:
                    d=m.group(2); src={'2':'1','3':'2','H':'3'}[d]
                    moves[src]= d if (m.group(3) and 'E' in m.group(3)) else 'O'
                m=re.match(r'^PO([123])(\(.*\))?$',t)
                if m and not (m.group(2) and 'E' in m.group(2)): moves[m.group(1)]='O'
        if b: moves['B']=b
        for s,(src,dst,out) in expl.items(): moves[s]='O' if out else dst
        # forced on walks/HBP/IW/interference
        if bb.startswith(('W','IW','I','HP','C')) and not bb.startswith('CS') and 'B' not in expl or (bb.startswith(('W','IW','I','HP')) and not bb.startswith('CS')):
            if bases[1] and '1' not in expl:
                moves['1']='2'
                if bases[2] and '2' not in expl:
                    moves['2']='3'
                    if bases[3] and '3' not in expl: moves['3']='H'
        # count first-to-third on singles
        is_single = bb.startswith('S') and not bb.startswith('SB') and re.match(r'^S\d?',bb)
        if is_single and bases[1]:
            sgl[cur_outs]+=1
            loc=re.match(r'^S(\d)',bb)
            fld=loc.group(1) if loc else '?'
            typ='?'; depth=''
            for md in mods:
                m=re.match(r'^(BG|BP|G|L|F|P|BL)(.*)',md)
                if m: typ=m.group(1); fld = fld if fld!='?' else (m.group(2)[:1] or '?'); depth=m.group(2); break
            dst=moves.get('1','1')
            dep='D' if depth.endswith(('D','XD')) or 'D' in depth[-2:] else ('S' if depth.endswith('S') else ('M' if depth.endswith('M') else 'n'))
            k=(fld if fld in '789' else 'IF', typ+dep)
            res[k][0]+=1; res[k][1]+= dst in ('3','H'); res[k][2]+= dst=='O'
        if is_single and bases[2]:
            loc=re.match(r'^S(\d)',bb); fld=loc.group(1) if loc else '?'
            dst=moves.get('2','2'); k=fld if fld in '789' else 'IF'
            res2[k][0]+=1; res2[k][1]+= dst=='H'; res2[k][2]+= dst=='O'
        is_double = bb.startswith('D') and not bb.startswith(('DI','DGR')) and re.match(r'^D\d?',bb)
        if is_double and bases[1]:
            loc=re.match(r'^D(\d)',bb); fld=loc.group(1) if loc else '?'
            typ='?'; depth=''
            for md in mods:
                m=re.match(r'^(BG|BP|G|L|F|P|BL)(.*)',md)
                if m: typ=m.group(1); depth=m.group(2); fld = fld if fld!='?' else (depth[:1] or '?'); break
            dst=moves.get('1','1')
            outs=cur_outs
            dl='line' if re.search(r'(^|/)(7L|9L|5L|3L)',ev) or 'L' in depth[1:2] or depth.startswith(('7L','9L')) else ('gap' if re.match(r'^(78|89)',depth) else 'other')
            for kk in [('outs',outs),('fld',fld),('typ',typ),('loc',dl),('on2',bases[2]),('outs-fld',(outs,fld)),('all',0)]:
                r3[kk][0]+=1; r3[kk][1]+= dst=='H'; r3[kk][2]+= dst=='O'
        if not any(bases.values()):
            if is_single: emp[cur_outs][0]+=1
            if is_double: emp[cur_outs][1]+=1
        # apply
        nb={1:False,2:False,3:False}
        for src in ['3','2','1']:
            if bases[int(src)]:
                d=moves.get(src,src)
                if d in '123': nb[int(d)]=True
        d=moves.get('B')
        if d and d in '123': nb[int(d)]=True
        bases=nb
        cur_outs += sum(1 for s,d in moves.items() if d=='O')
print('plays',nplays)
tot=[0,0,0]
for k in sorted(res): 
    v=res[k]; tot=[a+b for a,b in zip(tot,v)]
print('first to third on singles: all %d/%d = %.1f%%, out %.1f%%'%(tot[1],tot[0],100*tot[1]/tot[0],100*tot[2]/tot[0]))
agg=defaultdict(lambda:[0,0,0])
for (fl,ty),v in res.items():
    for kk in [(fl,'*'),('*',ty)]:
        agg[kk]=[a+b for a,b in zip(agg[kk],v)]
for k in sorted(agg): v=agg[k]; print(k, v, '%.1f%%'%(100*v[1]/v[0]))
for k in sorted(res):
    v=res[k]
    if v[0]>30: print(k,v,'%.1f%%'%(100*v[1]/v[0]))
t2=[sum(v[i] for v in res2.values()) for i in range(3)]
print('second to home on singles %.1f%%'%(100*t2[1]/t2[0]), {k:'%.1f%%'%(100*v[1]/v[0]) for k,v in res2.items()})
print('first to home on doubles (opp, scored, out):')
for k in sorted(r3, key=str):
    v=r3[k]; print(k, v, '%.1f%%'%(100*v[1]/v[0]) if v[0] else '')
print('singles w/ runner on first by outs', sgl, 'doubles/singles', [round(r3[('outs',o)][0]/sgl[o],3) for o in range(3)])
print('bases empty 1B,2B by outs',emp,[round(b/a,3) for a,b in emp])
