import json, sys, collections
d=json.load(open(sys.argv[1])); g=d['games']; c=d['counts']
def sel(f):
    t=collections.Counter()
    for k,v in c.items():
        typ,io,s,fr,o,res=k.split('|')
        if f(typ,io,int(s),fr,int(o)): t[res]+=v
    return t
def show(name,f):
    t=sel(f); n=sum(t.values())
    print(f'{name}: chances/600 {n*600/g:.0f}', {k: f'{v/n:.3f} ({v*600/g:.1f})' for k,v in sorted(t.items())})
show('2nd, 1st open, 0-1 out, IF GB', lambda typ,io,s,fr,o: typ=='GB' and io.startswith('IF') and s==2 and fr=='free' and o<=1)
show('2nd, 1st open, 2 out, IF GB', lambda typ,io,s,fr,o: typ=='GB' and io.startswith('IF') and s==2 and fr=='free' and o==2)
show('3rd, not forced, 0-1 out, IF GB', lambda typ,io,s,fr,o: typ=='GB' and io.startswith('IF') and s==3 and fr=='free' and o<=1)
show('1st (forced), IF GB', lambda typ,io,s,fr,o: typ=='GB' and io.startswith('IF') and s==1)
show('2nd forced, IF GB', lambda typ,io,s,fr,o: typ=='GB' and io.startswith('IF') and s==2 and fr=='forced')
show('any runner, OF GB (single)', lambda typ,io,s,fr,o: typ=='GB' and io=='OF')
t=collections.Counter()
for k,v in c.items():
    typ,io,s,fr,o,res=k.split('|')
    if res=='out_back' and typ=='GB': t[(io[:2],s,fr)]+=v
print('GB out_back per 600 total', round(sum(t.values())*600/g,1), {str(k): round(v*600/g,1) for k,v in t.items()})
