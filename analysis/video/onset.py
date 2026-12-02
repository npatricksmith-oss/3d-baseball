# print top transient onsets (high-pass energy jump) in first N seconds
import subprocess,sys,array,math
f=sys.argv[1]; N=float(sys.argv[2]) if len(sys.argv)>2 else 8
raw=subprocess.run(['ffmpeg','-v','error','-t',str(N),'-i',f,'-ac','1','-ar','16000','-af','highpass=f=2000','-f','s16le','-'],capture_output=True).stdout
a=array.array('h',raw); w=80  # 5 ms windows
e=[sum(x*x for x in a[i:i+w])/w for i in range(0,len(a)-w,w)]
sc=[]
for i in range(20,len(e)):
    prev=sum(e[i-20:i-2])/18+1
    sc.append((e[i]/prev,i*w/16000,e[i]))
sc.sort(reverse=True)
out=[]
for r,t,en in sc:
    if all(abs(t-o)>0.3 for o,_,_ in out): out.append((t,r,en))
    if len(out)>=5: break
for t,r,en in out: print(f'{t:.3f}s ratio {r:.0f} energy {en:.0f}')
