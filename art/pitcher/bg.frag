in vec2 screen;
out vec4 color;
uniform mat3 view;
uniform vec3 center,shoe[2];
uniform vec2 fit;
void main(){
 vec2 p=screen/fit;
 vec3 c=mix(vec3(.038,.068,.108),vec3(.23,.33,.415),exp(-1.35*dot(screen*vec2(1.03,.78)-vec2(0,.16),screen*vec2(1.03,.78)-vec2(0,.16))));
 vec3 ray=transpose(view)*vec3(0,0,1);
 vec3 o=transpose(view)*vec3(p,0)+center;
 vec3 loc=o-ray*((o.z-(o.y+.15)/12.)/max(.01,ray.z-ray.y/12.));
 if(loc.y>-.15)loc=o-ray*(o.z/max(.01,ray.z));
 float d=length((loc.xy+vec2(.15,.69))*vec2(1.15,.85));
 float fade=smoothstep(.01,.055,ray.z);
 float line=1.-smoothstep(.002,.002+max(fwidth(d),.001),abs(d-.99));
 c+=vec3(.11,.15,.17)*fade*(.29*line+.11*(1.-smoothstep(.97,1.,d)));
 for(int i=0;i<2;i++){
 vec2 t=loc.xy-shoe[i].xy;
 float h=max(0.,shoe[i].z-.09-min(0.,(shoe[i].y+.15)/12.));
 c*=1.-fade*(.68*exp(-66.*dot(t,t)-15.*h)+.3*exp(-9.*dot(t,t)-2.*h));}
 color=vec4(c,1.);
}
