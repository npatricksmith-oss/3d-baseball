# Copy of runners_on_bip.py (2026-12-07) with two tables more: infielder ground balls with a runner on first, by fielder and outs, the first throw (to first, or the force at second) with its errors; and with two out by Retrosheet hit location. Usage: python3 -I throw_choice_two_out.py <dir> <out.json>
# Retrosheet event files: what each runner on base does on a ball in play (2026-12-06).
# Usage: python3 -I runners_on_bip.py <dir with *.EVA/*.EVN> <out.json>
# Event files: Chadwick mirror, raw.githubusercontent.com/chadwickbureau/retrosheet/master/seasons/2024/.
# Key: type (GB, LD, AIR from the location modifier), first fielder (IF1..IF6 or OF), start base,
# forced or free, outs before, result (adv, held, out_ahead, out_back, out_force).
# Notes: runners not named on an inning-ending play show as held. Bunts are left out.
import sys, glob, re, collections
files = sorted(glob.glob(sys.argv[1] + '/*.EV*'))
B = {'B': 0, '1': 1, '2': 2, '3': 3, 'H': 4}
games = 0
C = collections.Counter(); T=collections.Counter(); L=collections.Counter()
def parse_adv(a):
    m = re.match(r'([B123])([-X])([123H])(.*)', a)
    if not m: return None
    r, kind, d, rest = B[m.group(1)], m.group(2), B[m.group(3)], m.group(4)
    out = kind == 'X'
    if out:
        for p in re.findall(r'\(([^)]*)\)', rest):
            if 'E' in p and not re.match(r'^\d*E\d*/?TH', p) or re.search(r'\dE\d', p) or p.startswith('E'):
                out = False
    return r, d, out
key = None
for f in files:
    for line in open(f, encoding='latin1'):
        if line.startswith('id,'): games += 1
        if not line.startswith('play,'): continue
        p = line.strip().split(',')
        k = (p[1], p[2])
        if k != key:
            key = k; bases = {1: False, 2: False, 3: False}; outs = 0
        ev = p[6]
        if ev == 'NP': continue
        basic, _, adv = ev.partition('.')
        advs = [x for x in adv.split(';') if x]
        head = basic.split('/')[0]
        mods = basic.split('/')[1:]
        bip = bool(re.match(r'^(\d|S\d|D\d|T\d|S$|D$|T$|E\d|FC|DGR|H$|HR|FLE)', head)) and not head.startswith('FLE')
        gb = any(m.startswith('G') and not m.startswith('GDP') or m.startswith('GDP') or m == 'G' for m in mods) or any(m.startswith('BG') for m in mods)
        gb = gb or any(re.match(r'^G[0-9]*', m) for m in mods)
        bunt = any(m.startswith('B') and m[:2] in ('BG', 'BP', 'BL') for m in mods)
        fd = re.search(r'\d', head)
        first_f = int(fd.group()) if fd else 0
        if head.startswith(('S', 'D', 'T')) and len(head) > 1 and head[1].isdigit(): first_f = int(head[1])
        if head.startswith('FC') and len(head) > 2 and head[2].isdigit(): first_f = int(head[2])
        if first_f == 0 or head.startswith(('S', 'D', 'T', 'E', 'FC')):
            for m in mods:
                mm = re.match(r'^[GLFP]+(\d)', m)
                if mm and first_f == 0: first_f = int(mm.group(1))
        before = dict(bases); outs_before = outs
        # explicit moves
        res = {}  # start -> (dest, out)
        for a in advs:
            pa = parse_adv(a)
            if pa: res[pa[0]] = (pa[1], pa[2])
        # runners out in the basic play, (1) (2) (3) (B)
        for r in re.findall(r'\(([B123])\)', head):
            if B[r] not in res: res[B[r]] = (None, True)
        # batter
        nonbip = bool(re.match(r'^(SB|CS|POCS|PO|PB|WP|BK|DI|OA|FLE|OBS|NP)', head))
        if 0 not in res and not nonbip:
            if re.match(r'^(S|E\d|FC|W|IW|I$|HP|C/)', head) or head.startswith('E'): res[0] = (1, False)
            elif head.startswith('D'): res[0] = (2, False)
            elif head.startswith('T'): res[0] = (3, False)
            elif head.startswith('HR') or head == 'H': res[0] = (4, False)
            elif re.match(r'^\d', head):
                # fielded out: batter out unless a (x) runner out and no batter out digit run end
                if re.search(r'\([123]\)$', head) and not re.search(r'\([123]\)\d', head):
                    res[0] = (1, False)  # force on a runner, batter safe
                else:
                    res[0] = (None, True)
            elif head.startswith('K'):
                res[0] = (None, True)
        # stolen bases etc.
        for sb in re.findall(r'SB([23H])', head):
            d = B[sb]; s = d - 1
            if s not in res: res[s] = (d, False)
        for cs in re.findall(r'(?:PO)?CS([23H])(\([^)]*\))?', head):
            d = B[cs[0]]; s = d - 1
            if s not in res: res[s] = (None, 'E' not in (cs[1] or ''))
        for po in re.findall(r'PO([123])(\([^)]*\))?', head):
            s = B[po[0]]
            if s not in res and 'E' not in (po[1] or ''): res[s] = (None, True)
        # classify
        if bip and not bunt:
            typ = 'GB' if gb else ('LD' if any(m.startswith('L') for m in mods) else 'AIR')
            inf = 1 <= first_f <= 6
            for s in (1, 2, 3):
                if not before[s]: continue
                forced = all(before[b] for b in range(1, s))
                dest, out = res.get(s, (s, False))
                if out:
                    o = 'out_back' if dest is not None and dest <= s else 'out_ahead'
                    if dest is None: o = 'out_force' if forced else 'out_play'
                else:
                    o = 'held' if dest == s else 'adv'
                C[(typ, ('IF%d' % first_f) if inf else 'OF', s, 'forced' if forced else 'free', min(outs_before, 2), o)] += 1
        if bip and not bunt and gb and before[1] and first_f in (4,5,6):
            p=str(first_f); ob=min(outs_before,2)
            if re.match(rf'^{p}3$',head): k='first_ok'
            elif re.match(rf'^E{p}$',head) and 'TH' in mods: k='first_err'
            elif head=='E3': k='first_err_catch'
            elif re.match(r'^\d\d?\(1\)',head): k='second_ok'
            elif head.startswith('FC') and re.search(r'1-2\((\d)?E[46]|1X2\((\d)?E[46]',adv): k='second_err'
            elif head.startswith('FC'): k='fc_other'
            else: k='other:'+head[:3]
            T[(p,ob,k)]+=1
            loc=next((m for m in mods if re.match(r'^G[0-9]',m)),'G?')
            L[(p,ob,loc,k)]+=1
        # update state
        nb = {1: False, 2: False, 3: False}
        for s in (0, 1, 2, 3):
            if s > 0 and not before[s]: continue
            dest, out = res.get(s, (s, False)) if s > 0 else res.get(0, (None, False))
            if out: outs += 1; continue
            if dest is None:
                continue
            if 1 <= dest <= 3: nb[dest] = True
        bases = nb

for p in '456':
  for ob in (0,1,2):
    row={k[2]:v for k,v in T.items() if k[0]==p and k[1]==ob}
    n=sum(row.values()); fo=row.get('first_ok',0); fe=row.get('first_err',0)+row.get('first_err_catch',0); so=row.get('second_ok',0); se=row.get('second_err',0)
    print(p,ob,'n',n,'first ok %d err %d (%.2f%%)'%(fo,fe,100*fe/max(1,fo+fe)),'second ok %d err %d (%.2f%%)'%(so,se,100*se/max(1,so+se)),'fc_other',row.get('fc_other',0))

for p in '456':
  locs=sorted({k[2] for k in L if k[0]==p and k[1]==2})
  for loc in locs:
    row={k[3]:v for k,v in L.items() if k[0]==p and k[1]==2 and k[2]==loc}
    f=row.get('first_ok',0)+row.get('first_err',0)+row.get('first_err_catch',0); s2=row.get('second_ok',0)+row.get('second_err',0)
    if f+s2>=15: print('2out',p,loc,'first',f,'second',s2,'share2 %.2f'%(s2/(f+s2)))
print('games', games)
import json
out = {'games': games, 'counts': {'|'.join(map(str, k)): v for k, v in C.items()}}
json.dump(out, open(sys.argv[2], 'w'))
