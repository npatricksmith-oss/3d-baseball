# Double plays by first fielder, MLB 2024 (2026-12-08, docs/calibration/2026-12-08-double-plays.md).
# Input: weekly ground-ball CSVs gb_<from>.csv as in pitcher_gb_by_speed.py. Usage: python3 -I analysis/statcast/dp_by_fielder.py <dir>
import csv,glob,sys,collections
rows=[]
for f in sorted(glob.glob(sys.argv[1]+'/gb_*.csv')): rows+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
rows=[r for r in rows if r['events'] and 'bunt' not in r['des'].lower() and r['on_1b'] and r['outs_when_up'] in('0','1')]
P={'1':'P','2':'C','3':'1B','4':'2B','5':'3B','6':'SS'}
def dp(r): return r['events'] in('grounded_into_double_play','double_play','triple_play')
print('R1 <2 out non-bunt GB',len(rows),'DP',sum(map(dp,rows)),'%.1f%%'%(100*sum(map(dp,rows))/len(rows)))
by=collections.defaultdict(list)
for r in rows: by[P.get(r['hit_location'],'OF/none')].append(r)
for k in ['P','C','1B','2B','3B','SS','OF/none']:
    S=by[k]; print(f'{k:7} share {100*len(S)/len(rows):5.1f}% DP {100*sum(map(dp,S))/max(1,len(S)):5.1f}% n={len(S)}')
print('by EV, DP% (all IF | P | 1B)')
for lo,hi in [(0,60),(60,70),(70,80),(80,90),(90,100),(100,130)]:
    def f(S):
        S=[r for r in S if r['launch_speed'] and lo<=float(r['launch_speed'])<hi]; return '%5.1f%% n=%4d'%(100*sum(map(dp,S))/max(1,len(S)),len(S))
    IF=[r for k in['P','1B','2B','3B','SS'] for r in by[k]]
    print(f'{lo:3}-{hi:3}',f(IF),'|',f(by['P']),'|',f(by['1B']))
# runners: R1 only vs more
for k in ['P','1B']:
    S=by[k]; c=collections.Counter(r['events'] for r in S); print(k,c.most_common(8))
