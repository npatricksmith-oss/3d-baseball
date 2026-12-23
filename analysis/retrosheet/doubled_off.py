# Runners doubled off on caught air balls with 0-1 out, Retrosheet event files (2026-12-13,
# docs/calibration/2026-12-13-last-moment-catches.md). Split by the scorer's ball type (L = liner,
# else fly/pop), fielder (infield 1-6, outfield 7-9) and whether a runner went on the pitch ('>'
# just before the final X in the pitch string: hit-and-run, steal). Counts runners on base ('n')
# and those doubled off ('do': out in the fielding string after the catch, or rXr in the
# advances). Quick base-state tracker (rough on walks and odd plays), standard library only.
# The rows headed 'infield liners' split the L plays by fielder, the runner's base and the bases
# occupied, runners not going on the pitch (2026-12-23, docs/calibration/2026-12-23-liner-freeze.md);
# several directories are pooled.
# Usage: python3 -I analysis/retrosheet/doubled_off.py <dir with *.EVA/*.EVN> [more dirs]
# Event files: https://raw.githubusercontent.com/chadwickbureau/retrosheet/master/seasons/2024/2024NYA.EVA
import sys,glob,re,collections
C=collections.Counter()
B=collections.defaultdict(lambda:[0,0])
games=0
for fn in sorted(f for d in sys.argv[1:] for f in glob.glob(d+'/*.EV*')):
    key=None
    for line in open(fn,encoding='latin1'):
        f=line.rstrip('\n').split(',')
        if f[0]=='id': games+=1
        if f[0]!='play': continue
        k=(f[1],f[2])
        if k!=key: key=k; outs=0; bases={1:0,2:0,3:0}
        ev=f[6]; pitches=f[5]
        main,_,advs=ev.partition('.')
        parts=main.split('/'); basic=parts[0]; mods=parts[1:]
        # caught air ball by a fielder with 0-1 out
        m=re.match(r'^([1-9])(\(|$)',basic)
        air=any(x.startswith(('L','F','P')) for x in mods) and not any(x.startswith(('G','B','SH','SF')) and not x.startswith('FL') for x in mods if not x.startswith(('FDP','LDP','F','L','P')))
        typ='LD' if any(x.startswith('L') for x in mods) else 'FLY'
        if m and air and outs<2 and not any(x in ('SH','BG','BP','BL') for x in mods):
            fld='OF' if m.group(1) in '789' else 'IF'
            went='>' in pitches.rstrip('X')[-1:] if pitches.endswith('X') else False
            # runners doubled off: (r) in basic, or rXr in advances
            outr=set(re.findall(r'\(([123])\)',basic))
            for a in advs.split(';') if advs else []:
                mm=re.match(r'([123])X([123H])(.*)',a)
                if mm and mm.group(1)==mm.group(2) and 'E' not in mm.group(3): outr.add(mm.group(1))
            for r in (1,2,3):
                if bases[r]:
                    k2=(typ,fld,'went' if went else 'still')
                    C[k2+('n',)]+=1
                    if str(r) in outr: C[k2+('do',)]+=1
                    if typ=='LD' and fld=='IF' and not went:
                        on=''.join(str(b) for b in (1,2,3) if bases[b])
                        for occ in (on,'any'):
                            B[m.group(1),r,occ][1]+=1
                            B[m.group(1),r,occ][0]+=str(r) in outr
        # base tracking: crude, reuse simple state from following parser lines is complex; use runner info from 'radj'? skip
        # update outs and bases crudely
        # simplest: bases from next line not available; approximate with advances
        newb={1:0,2:0,3:0}
        bb=basic.split('+')[0]
        moves={}
        for a in advs.split(';') if advs else []:
            mm=re.match(r'([B123])([-X])([123H])(.*)',a)
            if mm:
                out=mm.group(2)=='X' and not re.search(r'\(\d*E',mm.group(4))
                moves[mm.group(1)]=None if out else mm.group(3)
        for r in re.findall(r'\(([123B])\)',bb): moves.setdefault(r,None); moves[r]=None if r not in [x for x in moves if moves[x]] else moves[r]
        bat=None
        if re.match(r'^(S\d|S$|S/)',bb) or (bb.startswith('S') and not bb.startswith('SB')): bat='1'
        elif bb.startswith('D') and not bb.startswith('DI'): bat='2'
        elif bb.startswith('T'): bat='3'
        elif bb.startswith('HR') or (bb.startswith('H') and not bb.startswith('HP')): bat='H'
        elif bb.startswith(('W','IW','I','HP','E','C','FC')) and not bb.startswith('CS'): bat='1'
        if 'B' not in moves and bat: moves['B']=bat
        for r in (1,2,3):
            if bases[r]:
                d=moves.get(str(r),'keep')
                if d=='keep':
                    if bb.startswith(('W','IW','I','HP')) : d=str(r)  # handled roughly
                    else: d=str(r)
                if d and d!='H': newb[int(d)]=1
        if moves.get('B') and moves['B']!='H': newb[int(moves['B'])]=1
        # outs
        no=len(re.findall(r'X',advs))-len(re.findall(r'X[123H]\([^)]*E',advs))
        if re.match(r'^\d',bb) or bb.startswith('K'):
            no+= 1 if '(B)' not in bb and not re.search(r'\(B\)',bb) else 0
            no+= len(re.findall(r'\(([123B])\)',bb))
            if bb.startswith('K') and 'B' in moves: no-=1
        if re.match(r'^(CS|POCS|PO)',bb) and 'E' not in bb: no+=1
        outs+=no
        if outs>=3: outs=0; newb={1:0,2:0,3:0}
        bases=newb
for k in sorted(C): print(k,C[k])
print('games',games)
print('infield liners: fielder, runner on, bases occupied, doubled off/runners')
for k in sorted(B): print(*k,f'{B[k][0]}/{B[k][1]} {100*B[k][0]/B[k][1]:.0f}%')
