# multi.py clip out.png t0 "start:step:n[:crop w,h,x,y]" ...   times printed relative to t0 (contact)
import sys,subprocess,io
from PIL import Image,ImageDraw,ImageFont
clip,out,t0=sys.argv[1],sys.argv[2],float(sys.argv[3])
rows=[]
W=1568
for spec in sys.argv[4:]:
    p=spec.split(':'); s,st,n=float(p[0]),float(p[1]),int(p[2]); cr=p[3] if len(p)>3 else None
    tw=W//n
    row=[]
    for k in range(n):
        t=t0+s+k*st
        vf='crop='+cr.replace(',',':') if cr else 'null'
        png=subprocess.run(['ffmpeg','-v','error','-ss',f'{t:.4f}','-i',clip,'-frames:v','1','-vf',vf,'-f','image2pipe','-vcodec','png','-'],capture_output=True).stdout
        try:
            im=Image.open(io.BytesIO(png)); im=im.resize((tw,int(im.height*tw/im.width)))
        except Exception: im=Image.new('RGB',(tw,int(tw*9/16)) if not cr else (tw,int(tw*int(cr.split(',')[1])/int(cr.split(',')[0]))))
        d=ImageDraw.Draw(im); d.rectangle([0,0,70,18],fill='black'); d.text((3,2),f'{s+k*st:+.2f}',fill='yellow',font=ImageFont.load_default(16))
        row.append(im)
    rows.append(row)
H=sum(r[0].height for r in rows)
img=Image.new('RGB',(W,H)); y=0
for r in rows:
    x=0
    for im in r: img.paste(im,(x,y)); x+=im.width
    y+=r[0].height
img.save(out)
