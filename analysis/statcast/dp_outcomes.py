# Outcome mix (DP, force only, batter only, other) by first fielder and exit speed, MLB 2024; and sim from dp_probe DP_ROWS output (sim_dp_outcomes.py).
# Usage: python3 -I analysis/statcast/dp_outcomes.py <dir>
import csv,glob,sys,collections
rows=[]
for f in sorted(glob.glob(sys.argv[1]+'/gb_*.csv')): rows+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
rows=[r for r in rows if r['events'] and 'bunt' not in r['des'].lower() and r['on_1b'] and r['outs_when_up'] in('0','1')]
def cat(r):
    e=r['events']
    if e in('grounded_into_double_play','double_play','triple_play'): return 'DP'
    if e=='force_out': return 'force'
    if e=='field_out': return 'bat1'
    if e=='fielders_choice_out': return 'other_out'
    return 'none'
for pos,name in [('1','P'),('3','1B'),('6','SS'),('4','2B'),('5','3B')]:
    print(name)
    for lo,hi in [(0,70),(70,85),(85,95),(95,130)]:
        S=[r for r in rows if r['hit_location']==pos and r['launch_speed'] and lo<=float(r['launch_speed'])<hi]
        c=collections.Counter(map(cat,S)); n=len(S)
        print(f'  {lo}-{hi} n={n:4} '+' '.join(f'{k} {100*c[k]/n:4.1f}' for k in['DP','force','bat1','other_out','none']))
# only R1 (no R2): 
