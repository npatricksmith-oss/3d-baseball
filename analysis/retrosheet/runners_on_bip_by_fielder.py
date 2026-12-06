import json, sys, collections
def load(p):
    if p.endswith('.json'):
        d=json.load(open(p)); return d['games'], d['counts']
    c=collections.Counter(); g=0
    for f in p.split(','):
        for line in open(f):
            if line.startswith('games'): g+=int(line.split()[1]); continue
            k,v=line.split(); c[k]+=int(v)
    return g,c
for name,p in [('MLB',sys.argv[1]),('SIM',sys.argv[2])]:
    g,c=load(p)
    print(name)
    for ff in ['IF1','IF3','IF4','IF5','IF6']:
        t=collections.Counter()
        for k,v in c.items():
            typ,io,s,fr,o,res=k.split('|')
            if typ=='GB' and io==ff and s=='2' and fr=='free' and int(o)<=1: t[res]+=v
        n=sum(t.values())
        if n: print(f'  {ff}: n/600 {n*600/g:.0f}', {k: f'{v/n:.2f}' for k,v in sorted(t.items())})
