import sys
sys.argv.append('movie')
from review import *
sheet=Image.new('RGB',(1440,1280))
for k,(i,ang,id) in enumerate([(-230,-75,13),(-84,0,13),(-53,-110,13),(-30,-75,25),(-22,-140,25),(-16,-55,25),(-3,-120,25),(0,-102,25),(8,65,13),(12,0,13),(20,-45,13),(60,-50,13)]):
 center=j[i+230,id,:3]*[.01,-.01,.01]
 im=render(i,ang,3.2,center).crop((100,0,1180,720)).resize((480,320))
 ImageDraw.Draw(im).text((8,8),str(i),fill='white')
 sheet.paste(im,(k%3*480,k//3*320))
sheet.save(d/'gloves.jpg',quality=95)
