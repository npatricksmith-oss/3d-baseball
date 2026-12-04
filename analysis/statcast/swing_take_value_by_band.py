"""Run value of swings and takes by attack band (sim probe's band rule, as swing_by_count_band.py)
and by strikes, from Savant type=details day CSVs: mean `delta_run_exp` (change in the batting
side's run expectancy over the pitch) for swings and for takes, and their difference. Compare with
the batter's believed EV swing and EV take in bb_game/examples/chase_band_probe.rs (same sign:
runs for the batting side, relative to the count before the pitch).
Bunts, pitchouts, intentional and automatic balls/strikes are left out.
Usage: python3 -I swing_take_value_by_band.py <folder of day CSVs>"""
import csv, glob, sys, math
SW = {'swinging_strike', 'swinging_strike_blocked', 'foul', 'foul_tip', 'hit_into_play'}
TK = {'ball', 'called_strike', 'blocked_ball'}
BR = 1.44 / 12; HW = 17 / 24 + BR; IN = 0.085 / 0.3048; OUT2 = 0.255 / 0.3048
B = ['heart', 'shadow in', 'shadow out', 'chase', 'waste']
acc = {}
for f in sorted(glob.glob(sys.argv[1] + '/*.csv')):
    for r in csv.DictReader(open(f, encoding='utf-8-sig')):
        if r['game_type'] != 'R' or r['plate_x'] in ('', 'NA') or r['sz_top'] in ('', 'NA') or r['delta_run_exp'] in ('', 'NA'): continue
        d = r['description']
        if d not in SW | TK or (d == 'hit_into_play' and 'bunt' in r['des'].lower()): continue
        x = float(r['plate_x']); z = float(r['plate_z']); top = float(r['sz_top']) + BR; bot = float(r['sz_bot']) - BR
        out = math.hypot(max(abs(x) - HW, 0), max(z - top, bot - z, 0)); ins = min(HW - abs(x), z - bot, top - z)
        if out > 0: k = 'chase' if IN < out <= OUT2 else ('waste' if out > OUT2 else 'shadow')
        else: k = 'heart' if ins > IN else 'shadow'
        if k == 'shadow': k = 'shadow in' if (r['zone'] not in ('', 'NA') and int(r['zone']) <= 9) else 'shadow out'
        for g in (r['strikes'], 'all'):
            a = acc.setdefault((g, k, d in SW), [0, 0.0])
            a[0] += 1; a[1] += float(r['delta_run_exp'])
print('strikes band          n_swing  RV_swing   n_take  RV_take   swing-take')
for g in ['0', '1', '2', 'all']:
    for k in B:
        s = acc.get((g, k, True), [0, 0.0]); t = acc.get((g, k, False), [0, 0.0])
        ms = s[1] / s[0] if s[0] else float('nan'); mt = t[1] / t[0] if t[0] else float('nan')
        print(f'{g:>7} {k:11} {s[0]:8d} {ms:+9.4f} {t[0]:8d} {mt:+9.4f} {ms - mt:+11.4f}')
