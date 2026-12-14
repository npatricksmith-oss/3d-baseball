in vec3 pos,nor,tint;
out vec3 N,C;
uniform mat4 model;
uniform mat3 view;
uniform vec3 center;
uniform vec2 fit;
void main(){
 vec3 q=view*((model*vec4(pos,1.)).xyz-center);
 gl_Position=vec4(q.xy*fit,-q.z*.23,1.);
 N=view*mat3(model)*nor; C=tint;
}
