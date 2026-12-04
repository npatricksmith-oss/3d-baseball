"""What each swing outcome is worth by count and attack band, from Savant type=details day CSVs:
mean `delta_run_exp` (runs for the batting side over the pitch, relative to the count before it)
of takes, of whiffs, of fouls and of balls in play, the swing rate, and the foul share of contact.
Compare with the batter's believed values in bb_agents::batter::values (count_value, bip_value,
FOUL_SHARE, contact_value). Bands as swing_take_value_by_band.py.
Bunts, pitchouts, intentional and automatic balls/strikes are left out.
Usage: python3 -I contact_value_by_count.py <folder of day CSVs>"""
import csv, glob, sys, math
WH = {'swinging_strike', 'swinging_strike_blocked'}
FO = {'foul', 'foul_tip'}
IP = {'hit_into_play'}
TK = {'ball', 'called_strike', 'blocked_ball'}
BR = 1.44 / 12; HW = 17 / 24 + BR; IN = 0.085 / 0.3048; OUT2 = 0.255 / 0.3048
B = ['heart', 'shadow in', 'shadow out', 'chase', 'waste']
acc = {}
for f in sorted(glob.glob(sys.argv[1] + '/*.csv')):
    for r in csv.DictReader(open(f, encoding='utf-8-sig')):
        if r['game_type'] != 'R' or r['plate_x'] in ('', 'NA') or r['sz_top'] in ('', 'NA') or r['delta_run_exp'] in ('', 'NA'): continue
        d = r['description']
        if d not in WH | FO | IP | TK or (d in IP and 'bunt' in r['des'].lower()): continue
        x = float(r['plate_x']); z = float(r['plate_z']); top = float(r['sz_top']) + BR; bot = float(r['sz_bot']) - BR
        out = math.hypot(max(abs(x) - HW, 0), max(z - top, bot - z, 0)); ins = min(HW - abs(x), z - bot, top - z)
        if out > 0: k = 'chase' if IN < out <= OUT2 else ('waste' if out > OUT2 else 'shadow')
        else: k = 'heart' if ins > IN else 'shadow'
        if k == 'shadow': k = 'shadow in' if (r['zone'] not in ('', 'NA') and int(r['zone']) <= 9) else 'shadow out'
        o = 'take' if d in TK else ('whiff' if d in WH else ('foul' if d in FO else 'bip'))
        a = acc.setdefault((r['balls'] + '-' + r['strikes'], k, o), [0, 0.0])
        a[0] += 1; a[1] += float(r['delta_run_exp'])
counts = [f'{b}-{s}' for s in range(3) for b in range(4)]
print('count band        n    swing%  RV_take  RV_whiff  RV_foul   RV_bip  foul/contact  RV_swing  swing-take')
for c in counts:
    for k in B:
        g = {o: acc.get((c, k, o), [0, 0.0]) for o in ('take', 'whiff', 'foul', 'bip')}
        n = sum(v[0] for v in g.values())
        if not n: continue
        mv = {o: (v[1] / v[0] if v[0] else float('nan')) for o, v in g.items()}
        ns = n - g['take'][0]
        rs = sum(g[o][1] for o in ('whiff', 'foul', 'bip')) / ns if ns else float('nan')
        nc = g['foul'][0] + g['bip'][0]
        fs = g['foul'][0] / nc if nc else float('nan')
        print(f'{c:5} {k:11} {n:6d} {100 * ns / n:7.1f} {mv["take"]:+8.4f} {mv["whiff"]:+9.4f} {mv["foul"]:+8.4f} {mv["bip"]:+8.4f} {fs:13.3f} {rs:+9.4f} {rs - mv["take"]:+11.4f}')
