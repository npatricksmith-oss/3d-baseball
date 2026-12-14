in vec3 norm,world;
in vec2 info;
out vec4 color;
uniform float clay;
void main(){
 vec3 n=normalize(norm);
 float h=world.z;
 vec3 base=vec3(.69,.8,.86);
 float shine=.075;
 if(h>.688&&h<1.051&&abs(world.x)<.36){
 base=vec3(.12,.23,.35);
 if(abs(h-.699)<.003||abs(h-1.018)<.004)base=vec3(.98,.61,.23);}
 if(info.y>1.5)base=vec3(.07,.13,.17);
 else if(info.y>.5)base=vec3(.84,.87,.87);
 if(clay>0.5 && info.y<.5 && (h>1.051||h<.688||abs(world.x)>.36))base=vec3(.85,.78,.71);
 vec3 key=normalize(vec3(-.8,.94,.63));
 if(info.y>2.5){
  if(!gl_FrontFacing)n=-n;
  float t=info.y;
  if(t>12.5){
   base=vec3(.105,.19,.307);
   base*=.96+.035*cos(world.z*1520.)*sin(world.y*1590.);
  }else if(t>11.5){
   base=vec3(.062,.101,.151);
  }else if(t>10.5){
   float x=abs(world.x)-.186+.084*(h-.127);
   float a=atan(world.y+.012*max(0.,1.-(h-.11)/.13),x);
   float drift=.0005*sin(3.*a);
   vec3 q=vec3(.102,.177,.291);
   float px=max(.00025,fwidth(h)*.54);
   vec2 b=abs(h+drift-vec2(.397,.3545))-vec2(.005,.0025);
   base=mix(q,vec3(.95,.934,.873),1.-smoothstep(-px,px,min(b.x,b.y)));
   base=mix(base,vec3(.96,.619,.196),1.-smoothstep(-px,px,abs(h+drift-.3745)-.0025));
   base*=.975+.047*cos(120.*a)*clamp(1.-abs(fwidth(a))*39.,0.,1.)+.018*sin(h*2150.)*cos(a*242.);
   base*=.71+.29*smoothstep(.088,.139,h);
   base*=1.-.30*smoothstep(.407,.434,h);
  }else if(t<3.5||t>8.5){
   base=vec3(.89,.876,.835);
   float phase;
   if(t>8.5){
    phase=info.x*32.;
   }else{
    float u=abs(world.x)-.14+.08*(h-.53);
    phase=(abs(world.x)+.078*(h-.53)*smoothstep(.03,.1,abs(world.x)))/.038;
   }
   float px=max(.01,fwidth(phase));
   float stripe=1.-smoothstep(.013-px*.5,.018+px*.5,abs(fract(phase+.5)-.5));
   base*=1.-step(8.5,t)*stripe*.56*min(1.,.046/px);
   base*=.97+.025*sin(h*1000.)*cos(world.y*941.);
  }else if(t<4.5)base=vec3(.99,.966,.9);
  else if(t<5.5)base=vec3(.99,.664,.237);
  else if(t<6.5)base=vec3(.41,.48,.56);
  else if(t<7.5)base=vec3(.56,.56,.52);
  else base=vec3(.103,.176,.295);
  shine=.034;
  if(h>1.759 && t>7.5 && t<8.5){
    float weave=(world.x+.55*world.y+h*.62)*2400.;
    base*=1.+.038*sin(weave)*(1.-smoothstep(.65,3.0,fwidth(weave)));
    shine=.016;
  }
  if(h>1.78 && t<4.5){
    float thread=(h-.24*world.x)*4100.;
    base*=.966+.034*sin(thread)*(1.-smoothstep(.6,3.,fwidth(thread)));
  }
 }

 float k=max(0.,(dot(n,key)+.20)/1.2);
 float bounce=max(0.,dot(n,normalize(vec3(.8,.32,.4))));
 float rim=pow(max(0.,dot(n,normalize(vec3(.93,.65,-.41)))),3.);
 float edge=pow(1.-max(0.,n.z),3.);
 vec3 light=vec3(.15,.195,.25)+vec3(1.14,1.04,.9)*k+vec3(.14,.19,.25)*bounce;
 float spec=shine*pow(max(0.,dot(n,normalize(key+vec3(0,0,1)))),23.);
 vec3 c=base*base*light+spec+vec3(.39,.58,.71)*rim+edge*vec3(.12,.17,.2);
 color=vec4(sqrt(c)*pow(info.y>8.5?.98:info.x,.69),1.);
}
