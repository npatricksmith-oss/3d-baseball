# Dirt pace laws against Brosnan 2007 Table 5 (Beaver Field skinned infield); note docs/calibration/2026-12-07-dirt-pace-speed.md §3.
import math
def rigid(v,a,e_ref=0.5,ks=0.03,mu=0.55):
    vn=v*math.sin(a); vt=v*math.cos(a)
    e=e_ref/(1+ks*vn)
    dvt=min(mu*(1+e)*vn, 2/7*vt)
    return vt-dvt, e*vn, vn
# Beaver field skinned infield, Table 5 means (actual Vi)
pts=[(0.44,30.73,0.549),(0.44,37.53,0.610),(0.61,31.10,0.471),(0.61,38.70,0.518)]
def pace(form,P,v,a):
    vt,vnp,vn=rigid(v,a)
    if form=='lin': vt*=max(0,1-P*vn)
    elif form=='const': vt=max(0,vt-P)
    elif form=='invn': vt=max(0,vt-P/vn)
    elif form=='frac': vt*=P
    return math.hypot(vt,vnp)/v
for form in ['lin','const','invn','frac']:
    best=None
    for i in range(1,4000):
        P={'lin':i*1e-5,'const':i*0.002,'invn':i*0.05,'frac':i/4000}[form]
        err=sum((pace(form,P,v,a)-m)**2 for a,v,m in pts)
        if best is None or err<best[0]: best=(err,P)
    err,P=best
    print(form, f"P={P:.4g} rms={math.sqrt(err/4):.4f}", [f"{pace(form,P,v,a):.3f}/{m}" for a,v,m in pts])
    # ratio test
    r=lambda vv:0.5*(pace(form,P,vv,0.44)+pace(form,P,vv,0.61))
    print("   speed ratio 40.2/31:", round(r(40.2)/r(31.0),3), " angle ratio .61/.44 @40.2:", round(pace(form,P,40.2,0.61)/pace(form,P,40.2,0.44),3))
print("rigid", [f"{pace('frac',1,v,a):.3f}" for a,v,m in pts])
print("--- fit to survey 0.562 at 40.2/0.44")
for form,grid in [('const',[i*0.001 for i in range(1,20000)]),('invn',[i*0.01 for i in range(1,20000)]),('lin',[i*1e-6 for i in range(1,20000)])]:
    P=min(grid,key=lambda P:abs(pace(form,P,40.2,0.44)-0.562))
    r=lambda vv:0.5*(pace(form,P,vv,0.44)+pace(form,P,vv,0.61))
    print(form,round(P,4),"speed ratio",round(r(40.2)/r(31),3),"angle",round(pace(form,P,40.2,0.61)/pace(form,P,40.2,0.44),3),
      " pace at 36/24deg", round(pace(form,P,36,math.radians(24)),3)," 26/24",round(pace(form,P,26,math.radians(24)),3), " 36/45",round(pace(form,P,36,math.radians(45)),3), " 20/5deg", round(pace(form,P,20,math.radians(5)),3))
