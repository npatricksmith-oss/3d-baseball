# Blender-only review attachments, after exporting the bare skinned player.
gear = np.load(out / "gear.npz")
mirror = np.diag([1, -1, 1])
poses = gear["wind"]


def prop_matrix(frame, k):
    p = poses[frame - 1, k]
    a = Matrix(mirror @ p[:, :3] @ mirror).to_4x4()
    a.translation = mirror @ p[:, 3] * 100
    return a


def makeprop(k, label, vkey, fkey):
    p = gear[vkey]
    tri = gear[fkey].astype("i")
    geo = bpy.data.meshes.new(label)
    obj = link(label, geo)
    geo.from_pydata(((p[:, :3] @ mirror) * 100).tolist(), [], tri[:, ::-1].tolist())
    geo.update()
    geo.polygons.foreach_set("use_smooth", np.ones(len(tri), bool))
    geo.normals_split_custom_set_from_vertices((p[:, 3:6] @ mirror).tolist())
    vals = p[tri[:, 0], 6].astype(int)
    for col in np.unique(vals):
        rgb = tuple((u / 255) ** 2.2 for u in bytes.fromhex(gear["colors"][col])) + (1.0,)
        mat = bpy.data.materials.new(label + " " + str(col))
        mat.diffuse_color = rgb
        mat.use_nodes = True
        mat.node_tree.nodes.get("Principled BSDF").inputs["Base Color"].default_value = rgb
        geo.materials.append(mat)
    geo.polygons.foreach_set("material_index", np.searchsorted(np.unique(vals), vals).astype("i"))
    return obj


def on_hand(obj, side, k):
    obj.parent = arm
    obj.parent_type = "BONE"
    obj.parent_bone = "hand_" + side
    bpy.context.view_layer.update()
    obj.matrix_world = prop_matrix(214, k)
    bpy.context.view_layer.update()


sc.frame_set(214)
glove = makeprop(0, "Cedar Hollow • Kip", "glove", "gf")
on_hand(glove, "l", 0)
ball = makeprop(1, "Game ball", "ball", "bf")
grip = link("Release socket", None)
grip.empty_display_size = 1
on_hand(grip, "r", 1)
con = ball.constraints.new("COPY_TRANSFORMS")
con.target = grip
for frame, infl in [(231, 1.0), (232, 0.0)]:
    con.influence = infl
    con.keyframe_insert("influence", frame=frame)
ball.rotation_mode = "QUATERNION"
for frame in range(231, 292):
    t = prop_matrix(frame, 1)
    ball.location = t.translation
    ball.rotation_quaternion = t.to_quaternion()
    for key in ["location", "rotation_quaternion"]:
        ball.keyframe_insert(key, frame=frame)
axis = bind[19] - bind[13]
axis /= np.linalg.norm(axis)
mask = (v[:, 0] > 0.5) & ((v[:, :3] * 100 - bind[13]) @ axis > -0.35)
group = ob.vertex_groups.new(name="Under glove")
group.add(np.flatnonzero(mask).tolist(), 1.0, "REPLACE")
hide = ob.modifiers.new("Glove coverage", "MASK")
hide.vertex_group = group.name
hide.invert_vertex_group = True
for frame in [1, 147, 214, 230, 231, 232, 241, 291]:
    sc.frame_set(frame)
    for k, o in enumerate([glove, ball]):
        delta = (o.matrix_world.translation - prop_matrix(frame, k).translation).length
        assert delta < 0.02, (o.name, frame, delta)
print("PASS equipment constraints")
bpy.context.view_layer.objects.active = arm
