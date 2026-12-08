import math,sys
g=9.80665;B=4.75;vmax=8.2;tau=0.76;DT=1/60;BL=27.432
A0=float(sys.argv[1]); A1=float(sys.argv[2])
def bend(rad):
    if rad==math.inf: return 1e9
    k=1/rad;b=A1*g/vmax
    return min(vmax,(-b+math.sqrt(b*b+4*k*A0*g))/(2*k))
def build(r,Rs,carry):
    # list of (length, radius) segments along path from home to third
    a=r/math.sqrt(2);h=r-a
    phi=math.acos(1-h/(2*Rs));LS=2*Rs*math.sin(phi);arc=Rs*phi
    segs=[]
    segs.append((BL-a-LS,math.inf));segs+= [(arc,Rs),(arc,Rs)]
    q=r*math.pi/2
    segs.append((q,r))
    if carry:
        segs.append((BL-2*a,math.inf))
    else:
        segs+=[(arc,Rs),(arc,Rs),(BL-2*a-2*LS,math.inf),(arc,Rs),(arc,Rs)]
    segs.append((q,r))
    # to third: from offset h, along 2-3, distance BL-a with lateral h -> diagonal
    d=BL-a; segs.append((math.hypot(d,h),math.inf))
    return segs,LS
def run(segs):
    starts=[];x=0
    for L,R in segs: starts.append((x,x+L,bend(R)));x+=L
    tot=x
    def cap(l):
        c=1e9
        for s0,s1,v in starts:
            if l<s1: c=min(c,math.sqrt(v*v+2*B*max(0,s0-l)))
        return c
    l=0;v=0;t=0
    while l<tot:
        nv=v+(vmax-v)*DT/tau; c=cap(l)
        if nv>c: nv=min(nv,max(c,v-B*DT))
        if l+nv*DT>=tot: t+=DT*(tot-l)/(nv*DT); break
        l+=nv*DT;v=nv;t+=DT
    return t
def through_first():
    l=0;v=0;t=0
    while True:
        nv=v+(vmax-v)*DT/tau
        if l+nv*DT>=BL: return t+DT*(BL-l)/(nv*DT)
        l+=nv*DT;v=nv;t+=DT
tf=through_first()
print("straight", run([(3*BL,math.inf)])-tf)
for carry in (False,True):
  for r in (3,5,7,9,12):
    for Rs in (10,20,40):
      segs,LS=build(r,Rs,carry)
      if not carry and r/math.sqrt(2)+LS>BL/2: continue
      print(carry,r,Rs,round(run(segs)-tf,3), "bend v", round(bend(r),2), round(bend(Rs),2), "swing len",round(LS,1),"out",round(r-r/math.sqrt(2),2))
