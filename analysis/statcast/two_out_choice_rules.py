# Two-out choice (2026-12-07): offline rules on the sim's decide-moment tables (examples/two_out_choice_dump.rs), fitted to the Statcast 2024 shares by fielder. Usage: python3 -I two_out_choice_rules.py dump*.jsonl
import json,math,collections,sys
L=[]
for f in sys.argv[1:]: L+=[json.loads(l) for l in open(f)]
L=[o for o in L if o['action']=='decide']
def opts(o):
  r={}
  for b in (1,2):
    c=[x for x in (o[f't{b}'],o[f'c{b}']) if x]
    if c: r[b]=max(c,key=lambda x:x['runner_at']-x['ball_at'])
  return r
MLB={1:1,3:1,4:15,5:35,6:55}
N={1:362,3:588,4:1210,5:1014,6:1181}
def choose(o,X,SAFE):
  r=opts(o)
  if 1 not in r or 2 not in r: return o['took']
  m={b:r[b]['runner_at']-r[b]['ball_at'] for b in r}
  # existing: carry that is sure wins
  for b in (1,2):
    c=o[f'c{b}']
    if c and c['runner_at']-c['ball_at']>=0.25 and not (o[f'c{3-b}']): return b
  if m[2]>=SAFE and m[1]>=0.25 and r[2]['ball_at']+X<r[1]['ball_at']: return 2
  if m[2]>=SAFE and m[1]<0.25: return 2 if m[2]>m[1] else 1
  return max(r,key=lambda b:m[b])
def run(X,SAFE):
  T=collections.defaultdict(lambda:[0,0])
  for o in L:
    t=choose(o,X,SAFE)
    if t in (1,2): T[o['pos']][t-1]+=1
  return {p:(round(100*b/(a+b)),a+b) for p,(a,b) in T.items() if p in MLB}
best=[]
for X in [i/20 for i in range(0,15)]:
  for S in [0.25+i/20 for i in range(0,10)]:
    R=run(X,S)
    err=sum(((R[p][0]-MLB[p])/100)**2/( (MLB[p]/100*(1-MLB[p]/100)+0.01)/R[p][1]) for p in R)
    best.append((err,X,S,R))
best.sort(key=lambda z:z[0])
for b in best[:8]: print(round(b[0],1),b[1],b[2],{p:v[0] for p,v in b[3].items()})
def ang(o): return math.degrees(math.atan2(o['x'],o['y']))
for p,bins in ((4,lambda o:int(ang(o)//5)*5),(6,lambda o:int(o['ev']*2.237//10)*10),(5,lambda o:int(o['ev']*2.237//10)*10),(6,lambda o:int(math.hypot(o['x'],o['y'])//5)*5)):
  T=collections.defaultdict(lambda:[0,0])
  for o in L:
    if o['pos']!=p: continue
    t=choose(o,0.3,0.5)
    if t in (1,2): T[bins(o)][t-1]+=1
  print(p,[(k,a+b,f"{100*b/(a+b):.0f}") for k,(a,b) in sorted(T.items()) if a+b>=5])
