# Retrosheet 2024: runner on second (first and third open), 0-1 out, infield ground ball (2026-12-06).
# What the defense did and what the runner did, by the fielder who first played the ball.
# Usage: python3 -I runner_on_second_grounders.py <dir with *.EVA/*.EVN>
# Classes: out1_adv (batter out at first, runner reached third), out1_held (batter out at first,
# runner stayed), throw3_out (runner put out at third), throw3_safe (fielder's choice, runner safe
# at third), out_back (runner out at or near second), hit_adv / hit_held (infield hit), err, other.
import sys, glob, re, collections
C = collections.Counter(); ex = collections.defaultdict(list)
for f in sorted(glob.glob(sys.argv[1] + '/*.EV*')):
    key = None
    for line in open(f, encoding='latin1'):
        if not line.startswith('play,'): continue
        p = line.strip().split(',')
        if (p[1], p[2]) != key:
            key = (p[1], p[2]); bases = [False] * 4; outs = 0
        ev = p[6]
        if ev == 'NP': continue
        basic, _, adv = ev.partition('.')
        head = basic.split('/')[0]; mods = basic.split('/')[1:]
        advs = [x for x in adv.split(';') if x]
        st = (bases[1], bases[2], bases[3], outs)
        # --- crude base/out update (enough to track R2-only states) ---
        moves = {}
        for a in advs:
            m = re.match(r'([B123])([-X])([123H])(.*)', a)
            if m:
                out = m.group(2) == 'X' and not re.search(r'E\d', m.group(4))
                moves[m.group(1)] = (m.group(3), out)
        for r in re.findall(r'\(([B123])\)', head):
            moves.setdefault(r, ('', True))
        nonbip = re.match(r'^(SB|CS|POCS|PO|PB|WP|BK|DI|OA|OBS|NP|K|W|IW|I$|HP)', head)
        if 'B' not in moves:
            if re.match(r'^(S|E\d|FC|W|IW|I$|HP|C/)', head): moves['B'] = ('1', False)
            elif head.startswith('D'): moves['B'] = ('2', False)
            elif head.startswith('T'): moves['B'] = ('3', False)
            elif head.startswith('HR') or head == 'H': moves['B'] = ('H', False)
            elif re.match(r'^\d', head):
                moves['B'] = ('1', False) if re.search(r'\([123]\)$', head) else ('', True)
            elif head.startswith('K'): moves['B'] = ('', True)
        for sb in re.findall(r'SB([23H])', head): moves.setdefault(str(int({'2':2,'3':3,'H':4}[sb]) - 1), (sb, False))
        for cs in re.findall(r'(?:PO)?CS([23H])(\([^)]*\))?', head):
            moves.setdefault(str({'2':2,'3':3,'H':4}[cs[0]] - 1), ('', 'E' not in cs[1]))
        for po in re.findall(r'PO([123])(\([^)]*\))?', head):
            if 'E' not in po[1]: moves.setdefault(po[0], ('', True))
        # --- classify ---
        gb = any(re.match(r'^G', m) for m in mods) and not any(m[:2] in ('BG', 'BP') for m in mods)
        if st == (False, True, False, st[3]) and st[3] <= 1 and gb and not nonbip:
            fd = re.search(r'\d', head)
            ff = int(fd.group()) if fd else 0
            if head[:1] in 'SDTE' or head.startswith('FC'):
                ff = 0
                for m in mods:
                    mm = re.match(r'^G(\d)', m)
                    if mm: ff = int(mm.group(1)); break
                if ff == 0:
                    mm = re.search(r'\d', head); ff = int(mm.group()) if mm else 0
            if 1 <= ff <= 6:
                d2, o2 = moves.get('2', ('2', False))
                bd, bo = moves.get('B', ('', True))
                if re.match(r'^E\d', head) or re.search(r'E\d', adv): c = 'err'
                elif o2 and d2 in ('', '3') and (d2 == '3' or '(2)' in head and re.search(r'5\(2\)|[0-9]5$|\(2\)', head) and not re.search(r'[46]\(2\)', head)):
                    c = 'throw3_out'
                elif o2: c = 'out_back'
                elif head.startswith('S'): c = 'hit_adv' if d2 in ('3', 'H') else 'hit_held'
                elif head.startswith('FC') and bd == '1' and d2 in ('3', 'H'): c = 'throw3_safe' if '(' not in head else 'other'
                elif bo: c = 'out1_adv' if d2 in ('3', 'H') else 'out1_held'
                else: c = 'other'
                C[(ff, c)] += 1
                if len(ex[(ff, c)]) < 3: ex[(ff, c)].append(ev)
        # --- apply ---
        nb = [False] * 4
        for s, b in (('B', True), ('1', bases[1]), ('2', bases[2]), ('3', bases[3])):
            if not b: continue
            d, o = moves.get(s, (s, False)) if s != 'B' else moves.get('B', ('', False))
            if o: outs += 1; continue
            if d in ('1', '2', '3'): nb[int(d)] = True
        if nonbip and head.startswith(('K', 'W', 'IW', 'HP')) and 'B' not in moves: pass
        bases = nb
classes = ['out1_adv', 'out1_held', 'throw3_out', 'throw3_safe', 'out_back', 'hit_adv', 'hit_held', 'err', 'other']
print('fielder n ' + ' '.join(classes))
for ff in range(1, 7):
    n = sum(C[(ff, c)] for c in classes)
    print(ff, n, ' '.join('%5.1f' % (100 * C[(ff, c)] / max(n, 1)) for c in classes))
n = sum(C.values()); print('all', n, ' '.join('%5.1f' % (100 * sum(C[(f, c)] for f in range(1, 7)) / n) for c in classes))
for k in sorted(ex):
    if k[1] in ('throw3_out', 'throw3_safe', 'out_back', 'other'): print(k, ex[k])
