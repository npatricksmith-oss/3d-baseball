# Infield fly calls in Retrosheet event files (2026-12-26, docs/calibration/2026-12-26-infield-fly.md).
# With runners on first and second (or the bases full) and fewer than two out: how many fair flies
# and pop-ups an infielder caught, how many carry the scorer's /IF mark, and where. The mark is in
# the 2005-2019 files only, and not every scorer used it, so the share is a floor; the shares by
# place compare with each other. Quick base-state tracker (the one of doubled_off.py).
# Usage: python3 -I analysis/retrosheet/infield_flies.py <dir with *.EVA/*.EVN> [more dirs]
import collections, glob, re, sys

place = collections.defaultdict(lambda: [0, 0])
by = collections.defaultdict(lambda: [0, 0])
clubs = collections.defaultdict(lambda: [0, 0])
games = marked = out_of_state = 0
for fn in sorted(f for d in sys.argv[1:] for f in glob.glob(d + '/*.EV*')):
    key = None
    for line in open(fn, encoding='latin1'):
        f = line.rstrip('\r\n').split(',')
        if f[0] == 'id':
            games += 1
        if f[0] != 'play' or f[6] == 'NP':
            continue
        if (f[1], f[2]) != key:
            key, outs, bases = (f[1], f[2]), 0, set()
        main, _, advs = f[6].partition('.')
        basic, *mods = main.split('/')
        advs = advs.split(';') if advs else []
        mods = [m.strip('+-#!?') for m in mods]
        mark = 'IF' in mods
        eligible = outs < 2 and {1, 2} <= bases
        if mark:
            marked += 1
            out_of_state += not eligible
        m = re.match(r'^([1-9])$', basic)
        air = [x for x in mods if re.match(r'^[PF]\d', x) or x in ('P', 'F')]
        if eligible and m and air and 'FL' not in mods and not any(x.startswith(('B', 'SH')) for x in mods) and not any('F' in x[1:] for x in air):
            who = 'infielder' if m[1] in '123456' else 'outfielder'
            spot = re.sub(r'^[PF]', '', air[0])
            depth = 'deep' if 'D' in spot and spot[0] in '3456' else 'outfield' if spot[:1] in ('7', '8', '9') else 'short' if 'S' in spot or spot[:1] in ('1', '2') else 'middle' if spot else 'no place given'
            for t in (by[who, air[0][0]], place[who, air[0][0], depth], clubs[fn[-11:]] if who == 'infielder' else [0, 0]):
                t[0] += mark
                t[1] += 1
        # The state after the play.
        moves = {}
        for a in advs:
            mm = re.match(r'([B123])([-X])([123H])(.*)', a)
            if mm:
                moves[mm[1]] = None if mm[2] == 'X' and not re.search(r'\(\d*E', mm[4]) else mm[3]
        b0 = basic.split('+')[0]
        gone = re.findall(r'\(([123B])\)', b0) if re.match(r'^\d', b0) else []
        dead = set(gone)
        batter = None
        if re.match(r'^(S(\d|$)|W(?!P)|IW|I$|HP|E\d|C$|FC)', b0): batter = '1'
        elif re.match(r'^D(\d|$|GR)', b0): batter = '2'
        elif re.match(r'^T(\d|$)', b0): batter = '3'
        elif re.match(r'^HR?(\d|$)', b0): batter = 'H'
        elif re.match(r'^\d+E\d', b0): batter = '1'
        elif re.match(r'^\d', b0) and gone and 'B' not in gone and not re.search(r'\)\d*$', b0) : batter = '1'
        elif re.match(r'^\d+(\([123]\))+$', b0) and 'B' not in gone: batter = '1'
        if re.match(r'^\d', b0) and gone and re.search(r'\)\d+$', b0): dead.add('B')
        elif re.match(r'^\d+$', b0) or b0.startswith('K') and 'B' not in moves: dead.add('B')
        for sb in re.findall(r'SB([23H])', basic): moves.setdefault({'2': '1', '3': '2', 'H': '3'}[sb], sb)
        for cs, rest in re.findall(r'(?:PO)?CS([23H])(\([^)]*\))?', basic):
            r = {'2': '1', '3': '2', 'H': '3'}[cs]
            if 'E' in (rest or ''): moves.setdefault(r, cs)
            else: dead.add(r)
        for r, rest in re.findall(r'PO([123])(\([^)]*\))', basic):
            if 'E' not in rest: dead.add(r)
        if batter and 'B' not in moves and 'B' not in dead: moves['B'] = batter
        new = set()
        for r in list(bases) + ['B']:
            d = moves.get(str(r), str(r) if r != 'B' else None)
            if str(r) in moves and moves[str(r)] is None: outs += 1; continue
            if str(r) in dead and str(r) not in moves: outs += 1; continue
            if d and d not in 'HB': new.add(int(d))
        bases = new
print(f'{games} games, {marked} marked /IF ({marked / games:.3f} a game), {out_of_state} of them outside the rule by this tracker')
for name, t in (('by', by), ('place', place)):
    for k in sorted(t):
        print(name, *k, f'{t[k][0]}/{t[k][1]} {100 * t[k][0] / t[k][1]:.0f}%', f'{t[k][1] / games:.3f} a game')
share = sorted((m / n, n, c) for c, (m, n) in clubs.items() if n >= 8)
top = share[-len(share) // 4:]
print('home parks whose scorers marked most (top quarter):', f'{100 * sum(s * n for s, n, _ in top) / sum(n for _, n, _ in top):.0f}% of', sum(n for _, n, _ in top))
