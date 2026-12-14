"""Recover the project's detailed kip glove in the wrist coordinate frame."""
import bpy,numpy as np
from mathutils import Matrix
c=next(c for c in bpy.data.collections if 'Oiled kip leather' in c.name)
gm=np.array(Matrix.Rotation(-.198,3,'Z')@Matrix.Rotation(.235,3,'X')@Matrix.Rotation(-.269,3,'Y'))
verts=[];faces=[];names={};off=0
for o in c.objects:
 if o.type=='CURVE':o.data.resolution_u=2;o.data.bevel_resolution=1
 for mod in o.modifiers:
  if mod.type=='SUBSURF':mod.levels=min(1,mod.levels)
deps=bpy.context.evaluated_depsgraph_get()
for o in c.objects:
 if o.type not in ['CURVE','MESH']:continue
 obj=o.evaluated_get(deps);me=obj.to_mesh();me.calc_loop_triangles()
 v=np.empty(len(me.vertices)*3,'f');n=v.copy();f=np.empty(len(me.loop_triangles)*3,'i')
 me.vertices.foreach_get('co',v);me.vertices.foreach_get('normal',n);me.loop_triangles.foreach_get('vertices',f)
 m=np.array(obj.matrix_world)
 v=(v.reshape(-1,3)@m[:3,:3].T+m[:3,3]-[-.518,.068,1.489])@gm
 n=n.reshape(-1,3)@np.linalg.inv(m[:3,:3])@gm
 label=o.active_material.name if o.active_material else 'leather'
 idx=names.setdefault(label,len(names))
 verts.append(np.column_stack((v,n,np.full(len(v),idx))));faces.append(f.reshape(-1,3)+off);off+=len(v)
 obj.to_mesh_clear()
V=np.vstack(verts).astype('f')
print(names,len(V),V[:,:3].min(0),V[:,:3].max(0))
np.savez_compressed('mitt.npz',v=V,f=np.vstack(faces).astype('i'),names=list(names))
