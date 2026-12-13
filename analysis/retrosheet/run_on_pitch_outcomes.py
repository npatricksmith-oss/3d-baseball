"""Runner on first going on a 3-2 pitch with 0-1 out (Retrosheet '>' marker): outcomes of
that pitch (strikeout and the throw to second, walk, ball in play), and all steals of second
in the season. Base tracker copied from going_on_the_pitch.py (same checks).

Usage: python3 -I analysis/retrosheet/run_on_pitch_outcomes.py <dir with *.EVA/*.EVN>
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
go=defaultdict(lambda:[0,0])
rop=defaultdict(int); odd=[]; stl=defaultdict(int)  # (outs, bases, count) -> pitches, with the runner going
nplays=0
for fn in sorted(glob.glob(sys.argv[1]+'/*.EV*')):
    half=None; bases={1:False,2:False,3:False}
    for line in open(fn,encoding='latin1'):
        f=line.rstrip('\n').split(',')
        if f[0]=='id': half=None
        if f[0]!='play': continue
        key=(f[1],f[2])
        if key!=half: half=key; bases={1:False,2:False,3:False}; outs=0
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
        # going on the pitch: every pitch of a plate appearance that ends here, runner on first
        if not re.match(r'^(SB|CS|POCS|PO|WP|PB|BK|DI|OA|NP|FLE)',bb) and bases[1] and outs<3:
            occ=('1' if bases[1] else '-')+('2' if bases[2] else '-')+('3' if bases[3] else '-')
            balls=strikes=0; prev=''
            for ch in f[5].split('.')[-1] if False else f[5]:
                if ch in 'BIPVCKSMQTLOFRXYH':
                    cnt='%d-%d'%(balls,strikes)
                    g=go[(outs,occ,cnt)]; g[0]+=1; g[1]+= prev=='>'
                    if ch in 'BIPV': balls+=1
                    elif ch in 'CKSMQTLO': strikes+=1
                    elif ch in 'FR': strikes=min(2,strikes+1)
                prev=ch
        # outcomes of a 3-2 pitch with the runner on first going (R1 alone or 1-3), 0-1 out:
        # the PA's last pitch, if a '>' precedes it and the count before it is 3-2.
        occ=('1' if bases[1] else '-')+('2' if bases[2] else '-')+('3' if bases[3] else '-')
        if bases[1] and not bases[2] and outs<2 and not re.match(r'^(SB|CS|POCS|PO|WP|PB|BK|DI|OA|NP|FLE)',bb):
            ps=f[5]; balls=strikes=0; prev=''; last=None
            for ch in ps:
                if ch in 'BIPVCKSMQTLOFRXYH':
                    last=('%d-%d'%(balls,strikes), prev=='>', ch)
                    if ch in 'BIPV': balls+=1
                    elif ch in 'CKSMQTLO': strikes+=1
                    elif ch in 'FR': strikes=min(2,strikes+1)
                prev=ch
            if last and last[0]=='3-2' and last[1]:
                if bb.startswith('K'):
                    st='SB' if 'SB2' in basic else ('CS' if re.search(r'CS2(\([0-9]*\))?',basic) and not re.search(r'CS2\([0-9]*E',basic) else ('other:'+basic))
                    kind='K'+('called' if last[2]=='C' else 'swing')
                elif bb.startswith(('W','IW','HP')): kind,st='BB',''
                else: kind,st='inplay',''
                rop[(occ,kind,st)]+=1
                if kind[0]=='K' and st.startswith('other'): odd.append((fn,basic,ps))
        # all steals of second by count of the pitch (mid-PA events and K+/W+ forms)
        for m_ in re.finditer(r'(?<![O])(SB2|CS2)(\([0-9E/]*\))?',basic):
            ok = m_.group(1)=='SB2' or (m_.group(2) and 'E' in m_.group(2))
            stl[(occ, ok)]+=1
        # count first-to-third on singles
        is_single = bb.startswith('S') and not bb.startswith('SB') and re.match(r'^S\d?',bb)
        if is_single and bases[1]:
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
        # apply
        nb={1:False,2:False,3:False}
        for src in ['3','2','1']:
            if bases[int(src)]:
                d=moves.get(src,src)
                if d in '123': nb[int(d)]=True
        d=moves.get('B')
        if d and d in '123': nb[int(d)]=True
        bases=nb
        outs+=sum(1 for v in moves.values() if v=='O')

print('games approx', nplays/77)
print('3-2, 0-1 out, runner on first going (1-- and 1-3), outcome of that pitch:')
for k in sorted(rop): print(k, rop[k])
for occ in ['1--','1-3']:
    k=[rop[(occ,kk,st)] for kk in ('Kswing','Kcalled') for st in ('SB','CS')]
    sb=k[0]+k[2]; cs=k[1]+k[3]
    tot=sum(v for (o,_,_),v in rop.items() if o==occ)
    print(occ,'pitches',tot,'K',sum(v for (o,kk,_),v in rop.items() if o==occ and kk[0]=='K'),'K+SB',sb,'K+CS',cs,'CS rate %.1f%%'%(100*cs/max(1,sb+cs)))
print('odd',odd[:10])
s=sum(stl.values()); ok=sum(v for (o,k),v in stl.items() if k)
print('all steals of 2nd: attempts',s,'safe',ok,'%.1f%%'%(100*ok/s))
for k in sorted(stl, key=str): print(k, stl[k])
