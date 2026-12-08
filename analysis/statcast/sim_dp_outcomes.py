# Sim side of dp_outcomes.py: DP_ROWS=1 dp_probe <games> <seed> > f; python3 analysis/statcast/sim_dp_outcomes.py f...
import sys,collections,ast
R=[]
for f in sys.argv[1:]:
    for l in open(f):
        if l.startswith('ROW'):
            q=l.split(None,10); R.append(dict(f=q[3],ev=float(q[4]),outs=ast.literal_eval(q[10].strip().replace("true","True").replace("false","False"))))
def cat(o):
    if len(o)>=2: return 'DP'
    if len(o)==1: return 'bat1' if o[0][1] else ('force' if o[0][0]==2 else 'other_out')
    return 'none'
for name in ['P','1B','SS','2B','3B']:
    print(name)
    for lo,hi in [(0,70),(70,85),(85,95),(95,130)]:
        S=[r for r in R if r['f']==name and lo<=r['ev']<hi]
        c=collections.Counter(cat(r['outs']) for r in S); n=len(S)
        print(f'  {lo}-{hi} n={n:4} '+' '.join(f'{k} {100*c[k]/n:4.1f}' for k in['DP','force','bat1','other_out','none']))
