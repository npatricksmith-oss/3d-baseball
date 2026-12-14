"""Blender 4.3, from art/pitcher. Export the unanimated bind before adding checks."""

import bpy, numpy as np
from pathlib import Path
from mathutils import Matrix, Vector, Quaternion

out = Path("../../out/pitcher").resolve()
m = np.load(out / "skin.npz")
names = m["names"].tolist()
parents = m["parents"]
bind = m["bind"] * [1, -1, 1]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.context.preferences.filepaths.save_version = 0
sc = bpy.context.scene
sc.unit_settings.system = "METRIC"
sc.unit_settings.scale_length = 0.01
sc.render.fps = 100


def link(label, data):
    o = bpy.data.objects.new(label, data)
    sc.collection.objects.link(o)
    o.select_set(True)
    bpy.context.view_layer.objects.active = o
    return o


arm = link("Armature", bpy.data.armatures.new("BASE 05"))
bpy.ops.object.mode_set(mode="EDIT")
for i, k in enumerate(names):
    b = arm.data.edit_bones.new(k)
    b.head = bind[i]
    successors = [n for n, p in enumerate(parents) if p == i]
    b.tail = bind[successors[0]] if successors and i != 0 else bind[i] + [0, 3, 0]
    if k.startswith("foot"):
        b.tail = bind[i] + [0, -15, -4]
    if k == "head":
        b.tail = bind[i] + [0, 0, 14]
    if k.startswith(("curl", "thumb")):
        b.tail = bind[i] + [0, -1, -4]
    if i:
        b.parent = arm.data.edit_bones[names[parents[i]]]
bpy.ops.object.mode_set(mode="OBJECT")
arm.data.display_type = "STICK"
me = bpy.data.meshes.new("Uniform 12 | Athletic")
ob = link("BASE05", me)
v = m["v"]
f = m["f"]
uv = m["uv"]
me.vertices.add(len(v))
me.vertices.foreach_set("co", (v[:, :3] * 100).astype("f").ravel())
me.loops.add(f.size)
me.loops.foreach_set("vertex_index", f.ravel())
me.polygons.add(len(f))
me.polygons.foreach_set("loop_start", np.arange(0, f.size, 3, dtype="i"))
me.polygons.foreach_set("use_smooth", np.ones(len(f), bool))
me.update(calc_edges=True)
me.uv_layers.new().data.foreach_set("uv", uv[f.ravel()].ravel())
me.normals_split_custom_set_from_vertices(v[:, 3:6].tolist())
mat = bpy.data.materials.new("Larks")
mat.use_nodes = True
nt = mat.node_tree
node = nt.nodes.new("ShaderNodeTexImage")
node.image = bpy.data.images.load(str(out / "Larks.png"))
node.location = (-600, 300)
nt.links.new(node.outputs[0], nt.nodes.get("Principled BSDF").inputs["Base Color"])
me.materials.append(mat)
ids = m["ids"]
weights = np.rint(m["w"] * 1024).astype(int)
weights[:, 0] += 1024 - weights.sum(axis=1)
for i, k in enumerate(names):
    group = ob.vertex_groups.new(name=k)
    idx, a = np.nonzero((ids == i) & (weights > 0))
    w = weights[idx, a]
    order = np.argsort(w)
    for sub in np.split(order, np.nonzero(np.diff(w[order]))[0] + 1):
        if len(sub):
            group.add(idx[sub].tolist(), float(w[sub[0]]) / 1024, "REPLACE")
ob.parent = arm
mod = ob.modifiers.new("Delivery", "ARMATURE")
mod.object = arm
bpy.context.view_layer.objects.active = arm
bpy.ops.export_scene.fbx(
    filepath=str(out / "BASE05.fbx"),
    object_types={"ARMATURE", "MESH"},
    add_leaf_bones=False,
    use_space_transform=False,
    apply_unit_scale=True,
    axis_forward="Y",
    axis_up="Z",
    bake_anim=False,
    path_mode="RELATIVE",
    use_mesh_modifiers=False,
)
node.image.pack()
rest = [arm.data.bones[k].matrix_local.copy() for k in names]
arm.animation_data_create()
for prefix, label in [("set", "Stretch"), ("wind", "Windup")]:
    action = bpy.data.actions.new(label)
    action.use_fake_user = True
    arm.animation_data.action = action
    data = np.fromfile(out / (prefix + ".bin")).reshape(-1, len(names), 7)
    keys = np.zeros((len(data), len(names), 7), "f")
    errors = []
    for frame, row in enumerate(data):
        world = []
        for i, (x, y, z, qx, qy, qz, qw) in enumerate(row):
            r = Quaternion((qw, -qx, qy, -qz)).to_matrix().to_4x4() @ rest[i]
            r.translation = (x, -y, z)
            world.append(r)
            p = parents[i]
            local = rest[i].inverted() @ (rest[p] @ world[p].inverted() @ r if i else r)
            q = local.to_quaternion()
            if frame and np.dot(q, keys[frame - 1, i, 3:]) < 0:
                q.negate()
            keys[frame, i] = [*local.translation, *q]
    for i, name in enumerate(names):
        for k in range(7):
            prop = "location" if k < 3 else "rotation_quaternion"
            fc = action.fcurves.new(
                'pose.bones["' + name + '"].' + prop, index=k if k < 3 else k - 3, action_group=name
            )
            fc.keyframe_points.add(len(data))
            fc.keyframe_points.foreach_set(
                "co",
                np.column_stack((np.arange(292 - len(data), 292), keys[:, i, k])).astype("f").ravel(),
            )
            for pt in fc.keyframe_points:
                pt.interpolation = "LINEAR"
            fc.update()
    for frame, row in enumerate(data, 292 - len(data)):
        sc.frame_set(frame)
        for name, r in zip(names, row):
            errors.append((arm.pose.bones[name].matrix.translation - Vector(r[:3] * [1, -1, 1])).length)
    print("CHECK", label, len(data), max(errors), flush=True)
    assert max(errors) < 0.01
sc.frame_start = 1
sc.frame_end = 291
for t, n in [
    (-230, "Windup"),
    (-140, "Stretch start"),
    (-84, "Lift"),
    (-46, "Break"),
    (-17, "Plant"),
    (-4, "Layback"),
    (0, "Release"),
    (20, "Follow-through"),
    (60, "Recover"),
]:
    sc.timeline_markers.new(n, frame=231 + t)
exec(Path("attach.py").read_text())
sc.frame_set(214)
for area in bpy.context.screen.areas:
    if area.type == "VIEW_3D":
        space = area.spaces.active
        space.shading.color_type = "TEXTURE"
        space.overlay.show_overlays = False
        region = space.region_3d
        region.view_distance = 270
        region.view_location = (-10, -75, 90)
        region.view_rotation = Vector((1, 0.25, -0.09)).to_track_quat("-Z", "Y")
bpy.ops.wm.save_as_mainfile(filepath=str(out / "BASE05-Delivery.blend"), compress=True)
