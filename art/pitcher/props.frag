in vec3 N,C; out vec4 color;
void main(){
 vec3 n=normalize(N);
 float k=max(0.,dot(n,normalize(vec3(-.78,.92,.68))));
 float s=pow(max(0.,dot(n,normalize(vec3(-.35,.45,.82)))),23.);
 float rim=pow(max(0.,dot(n,normalize(vec3(.93,.65,-.41)))),3.);
 color=vec4(sqrt(C*C*(vec3(.22,.27,.36)+vec3(1.06,.97,.85)*k)+.044*s+rim*vec3(.34,.48,.6)),1.);
}
