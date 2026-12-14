import bpy, numpy as np
from pathlib import Path

out = Path("../../out/pitcher").resolve()
m = np.load(out / "skin.npz")
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.context.scene.unit_settings.scale_length = 0.01
bpy.ops.import_scene.fbx(filepath=str(out / "BASE05.fbx"), use_anim=False)
a = next(o for o in bpy.context.scene.objects if o.type == "ARMATURE")
obj = next(o for o in bpy.context.scene.objects if o.type == "MESH")
print(a.name, obj.name, a.matrix_world, flush=True)
errors = []
for name, p in zip(m["names"], m["bind"]):
    xyz = np.array(a.matrix_world @ a.data.bones[str(name)].head_local)
    errors.append(np.linalg.norm(xyz - p * [1, -1, 1]))
print("BIND", len(a.data.bones), max(errors))
print("MESH", len(obj.data.vertices), len(obj.data.polygons), len(obj.data.uv_layers))
assert max(errors) < 0.01 and len(obj.data.vertices) == len(m["v"])
assert obj.find_armature() == a and len(obj.data.uv_layers) > 0
assert all(
    1 <= len(v.groups) <= 4 and abs(sum(g.weight for g in v.groups) - 1) < 0.0001
    for v in obj.data.vertices
)
print("PASS FBX")
