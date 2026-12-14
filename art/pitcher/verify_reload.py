import bpy
from pathlib import Path
import numpy as np
from mathutils.bvhtree import BVHTree

a = bpy.data.objects["Armature"]
sc = bpy.context.scene
ball = bpy.data.objects["Game ball"]
mit = bpy.data.objects["Cedar Hollow • Kip"]
# The first pass checks only prop transforms. Avoid evaluating the full
# player mesh for every glove query. Re-enable skinning for the surface tests.
skin = bpy.data.objects["BASE05"]
coverage = skin.modifiers["Glove coverage"]
coverage.show_viewport = False
skin.modifiers["Delivery"].show_viewport = False
for n, start in [("Windup", 1), ("Stretch", 91)]:
    a.animation_data.action = bpy.data.actions[n]
    for f in [start, 147, 185, 214, 227, 231, 232, 246, 291]:
        sc.frame_set(f)
        s = [
            (p.matrix_world.translation - a.pose.bones[b].matrix.translation).length
            for p, b in [(mit, "hand_l"), (ball, "hand_r")]
        ]
        assert abs(s[0] - 2.2) < 0.01, s
        if f <= 231:
            assert 11 < s[1] < 12, s
        if f >= 232:
            assert s[1] > 20, s
    print(n, "PASS prop anchors and release")
# Use the reloaded geometry and actual Blender parent transforms to test
# minimum sphere-to-leather clearance throughout the approach and separation.
tree = BVHTree.FromPolygons(
    [v.co for v in mit.data.vertices], [p.vertices[:] for p in mit.data.polygons], all_triangles=True
)
for n, start in [("Windup", 1), ("Stretch", 91)]:
    a.animation_data.action = bpy.data.actions[n]
    gaps = []
    for f in range(start, 201):
        sc.frame_set(f)
        local = mit.matrix_world.inverted() @ ball.matrix_world.translation
        gaps.append(tree.find_nearest(local)[3] - 3.67)
    print(n, "minimum ball clearance in cm", min(gaps), "at", start + gaps.index(min(gaps)))
    assert min(gaps) > -0.01 and max(gaps[: 174 - start]) < 0.25

# Check the actual triangles on the baked skin, including sleeve flex and
# weight quantization. The mask hides the hand inside the mitt. Disable it
# during these tests so vertex indices continue to match the bind mesh.
skin.modifiers["Delivery"].show_viewport = True
mesh = np.load(Path("../../out/pitcher/skin.npz"))
vertices = mesh["v"]
faces = mesh["f"]
x, y, z = (vertices[:, :3] * [100, -100, 100]).T
bare = vertices[:, 7] == 0


def surface(mask):
    tri = faces[mask[faces].all(1)]
    indices, order = np.unique(tri.ravel(), return_inverse=True)
    local_faces = order.reshape(-1, 3).tolist()

    def at(points):
        return BVHTree.FromPolygons(points[indices].tolist(), local_faces, all_triangles=True)

    return at


throwing = surface((x < -36) & (z < 137) & bare)
glove_arm = surface((x > 36) & (x < 57) & (z < 137) & bare)
torso = (abs(x) < 19.8) & (z > 76) & (z < 149)
legs = (abs(x) < 32) & (z > 20) & (z < 101)
body = surface(torso | legs)
coords = np.empty((len(vertices), 3), dtype="f")
# Include both approaches. Once the knee tops out, the actions share
# the same motion. Check the entire break and closest pass after release.
for name, frames in [
    ("Stretch", [91, 119, 138]),
    (
        "Windup",
        [
            1,
            37,
            63,
            85,
            103,
            126,
            140,
            147,
            155,
            162,
            170,
            *range(175, 190),
            195,
            205,
            214,
            222,
            228,
            230,
            231,
            232,
            241,
            *range(245, 259),
            *range(259, 282),
            286,
            291,
        ],
    ),
]:
    a.animation_data.action = bpy.data.actions[name]
    for frame in frames:
        sc.frame_set(frame)
        obj = skin.evaluated_get(bpy.context.evaluated_depsgraph_get())
        obj.data.vertices.foreach_get("co", coords.ravel())
        right = throwing(coords)
        trunk = body(coords)
        assert not right.overlap(trunk), (name, frame, "throwing forearm vs body")
        assert not glove_arm(coords).overlap(trunk), (name, frame, "glove forearm vs body")
        inv = mit.matrix_world.inverted()
        hand_local = throwing(coords @ np.array(inv.to_3x3()).T + np.array(inv.translation))
        assert not hand_local.overlap(tree), (name, frame, "throwing hand vs glove")
        gap = right.find_nearest(ball.matrix_world.translation)[3] - 3.67
        if frame <= 231:
            assert -0.01 < gap < 0.05, (name, frame, "grip", gap)
        else:
            assert gap > 10, (name, frame, "release", gap)
    print(name, "PASS forearm, torso, leg, grip and glove surfaces at", len(frames), "poses", flush=True)
coverage.show_viewport = True
