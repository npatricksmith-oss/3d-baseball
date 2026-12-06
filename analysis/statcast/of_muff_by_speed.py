# Glove muffs (2026-12-05, docs/calibration/2026-12-05-glove-muffs.md): MLB 2024 outfield muffs on flies and liners, and infield
# fielding errors on grounders, by exit speed. Inputs: err.csv (all field_error events 2024) and bip_*.csv / gb_*.csv (fly+liner and
# ground-ball details, half-month requests). Usage: python3 -I analysis/statcast/of_muff_by_speed.py <dir>
import csv,glob,collections,sys
d=sys.argv[1]
rows=[]
for f in sorted(glob.glob(d+'/bip_*.csv')):
    rows+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
err=list(csv.DictReader(open(d+'/err.csv',encoding='utf-8-sig')))
OFN=('left fielder','center fielder','right fielder')
def is_of_err(x): return any(('error by '+n) in x['des'] for n in OFN)
print('all errors',len(err),'OF-charged',sum(map(is_of_err,err)),'with hit_location 7-9',sum(x['hit_location'] in('7','8','9') for x in err))
print('OF errs by bb_type',collections.Counter(x['bb_type'] for x in err if is_of_err(x)))
outs=[x for x in rows if x['events'] in('field_out','sac_fly','double_play','sac_fly_double_play','fielders_choice_out','triple_play') and x['hit_location'] in('7','8','9')]
errs=[x for x in err if is_of_err(x) and x['bb_type'] in('line_drive','fly_ball')]
print('OF catches',len(outs),'OF muffs',len(errs),'rate %.2f%%'%(100*len(errs)/(len(outs)+len(errs))))
def b(x):
    try: v=float(x['launch_speed'])
    except: return None
    return 'lt80' if v<80 else '80-90' if v<90 else '90-100' if v<100 else '100+'
for bt in ('line_drive','fly_ball'):
  t=collections.defaultdict(lambda:[0,0])
  for x in outs:
    if x['bb_type']==bt and b(x): t[b(x)][0]+=1
  for x in errs:
    if x['bb_type']==bt and b(x): t[b(x)][1]+=1
  for k in ('lt80','80-90','90-100','100+'):
    o,e=t[k]; print(bt,k,'catches',o,'muffs',e,'rate %.2f%%'%(100*e/max(1,o+e)))
# Infield ground balls: fielding errors (not throwing) charged to an infielder, by exit speed.
gb=[]
for f in sorted(glob.glob(d+'/gb_*.csv')): gb+=list(csv.DictReader(open(f,encoding='utf-8-sig')))
IFN={'1':'pitcher','3':'first baseman','4':'second baseman','5':'third baseman','6':'shortstop'}
ifo=[x for x in gb if x['events'] in('field_out','force_out','grounded_into_double_play','double_play','fielders_choice_out','fielders_choice','sac_bunt') and x['hit_location'] in IFN]
iferr=[x for x in err if x['bb_type']=='ground_ball' and any(('fielding error by '+n) in x['des'] for n in IFN.values())]
ifthrow=[x for x in err if x['bb_type']=='ground_ball' and any(('throwing error by '+n) in x['des'] for n in IFN.values())]
print('IF grounder outs',len(ifo),'fielding errors',len(iferr),'throwing errors',len(ifthrow),'fielding rate %.2f%%'%(100*len(iferr)/(len(ifo)+len(iferr))))
t=collections.defaultdict(lambda:[0,0])
for x in ifo:
    if b(x): t[b(x)][0]+=1
for x in iferr:
    if b(x): t[b(x)][1]+=1
for k in ('lt80','80-90','90-100','100+'):
    o,e=t[k]; print('IF GB',k,'outs',o,'fielding errors',e,'rate %.2f%%'%(100*e/max(1,o+e)))
