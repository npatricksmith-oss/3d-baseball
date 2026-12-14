"""Run from Blender on the saved asset. Changes the in-memory test copy only."""

import bpy, bmesh, numpy as np
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree
from itertools import product

o = bpy.data.objects["Athlete    |    continuous body"]
root = o.parent
bm = bmesh.new()
bm.from_mesh(o.data)
assert len(bm.faces) == 13378 and all(len(p.verts) == 4 for p in bm.faces)
assert all(e.is_manifold and e.is_contiguous for e in bm.edges)
seen = set()
todo = {next(iter(bm.verts))}
while todo:
    v = todo.pop()
    seen.add(v)
    todo.update(e.other_vert(v) for e in v.link_edges if e.other_vert(v) not in seen)
assert len(seen) == len(bm.verts) == 13380
print("PASS connected closed oriented quad body, one UV set")
assert len(o.data.uv_layers) == 1
guides = [g for g in root.children if g.type == "EMPTY"]
assert len(guides) == 105
for c in bpy.data.collections:
    if c.name.startswith("02"):
        c.hide_viewport = False
import sys

if "--render-density" in sys.argv:
    o.modifiers[0].levels = o.modifiers[0].render_levels
    print("Checking render subdivision")
mirror = None
# (height cm, musculature, adiposity, leg balance cm, upper arm, forearm)
cases = [
    (188, .52, .32, 0, 0, 0),
    (197, .24, .05, 4, 2.6, 2.5),
    (177, .20, .08, 3.5, .2, 1),
    (197, .68, .95, -2, 1.4, .4),
    (177, .52, .95, -2, -1, -1.5),
    (188, .95, .27, 0, 2, -1),
    *[(h,m,w,l,u,a) for (h,m,w),(l,u,a) in product(
      product((177,197),(0,1),(0,1)),
      ((-5,-3,-3),(-5,3,3),(5,-3,3),(5,3,-3)))],
    (188, .52, .32, -5, 0, 0),
    (188, .52, .32, 5, 0, 0),
    (188, .52, .32, 0, -3, 0),
    (188, .52, .32, 0, 3, 0),
    (188, .52, .32, 0, 0, -3),
    (188, .52, .32, 0, 0, 3),
]
if "--render-density" in sys.argv:
    cases = cases[:6]
measured = {}
for idx, (h, m, w, l, u, a) in enumerate(cases):
    fullness = (-.0,-.65,-.65,1.,1.,0.)[idx] if idx<6 else ((-1 if idx%2 else 1) if idx<38 else 0)
    root["Trunk fullness"] = fullness
    controls = ("Height cm","Muscularity","Adiposity","Leg balance cm","Upper arm length cm","Forearm length cm")
    for k,v in zip(controls,(h,m,w,l,u,a)):
        root[k] = float(v)
    root.update_tag()
    bpy.context.view_layer.update()
    ob = o.evaluated_get(bpy.context.evaluated_depsgraph_get())
    assert max(abs(v - 1) for v in ob.matrix_world.to_scale()) < 1e-6
    for key, value in zip(["Muscularity", "Adiposity"], [m, w]):
        assert abs(o.data.shape_keys.key_blocks[key].value - value) < 1e-5
    p = np.empty(3 * len(ob.data.vertices), dtype=np.float32)
    ob.data.vertices.foreach_get("co", p)
    p = p.reshape(-1, 3) * ob.matrix_world[0][0] * 1000
    assert np.isfinite(p).all() and abs(p[:, 2].min()) < 0.25 and abs(p[:, 2].max() - 10 * h) < 0.25
    if mirror is None:
        kd = KDTree(len(p))
        for i, v in enumerate(p):
            kd.insert(v, i)
        kd.balance()
        mirror = [kd.find(v)[1] for v in p * [-1, 1, 1]]
        fs = [tuple(poly.vertices) for poly in ob.data.polygons]
    err = np.linalg.norm(p[mirror] - p * [-1, 1, 1], axis=1).max()
    assert err < 0.1, err
    tree = BVHTree.FromPolygons(p, fs)
    collisions = [(i, j) for i, j in tree.overlap(tree) if i < j and not set(fs[i]) & set(fs[j])]
    assert not collisions, collisions[:5]
    dep = bpy.context.evaluated_depsgraph_get()
    gpts = {g.name: g.evaluated_get(dep).matrix_world.translation.copy() for g in guides}
    shoulder, elbow, wrist = [gpts[k] for k in ("upperarm_l","lowerarm_l","hand_l")]
    measured[(h,m,w,l,u,a)] = np.array([gpts["pelvis"].z,(shoulder-elbow).length,(elbow-wrist).length])
    for g in guides:
        assert g.parent == root
        pt = gpts[g.name] * 1000
        if g.name.endswith("_l"):
            other = gpts[g.name[:-1] + "r"].copy()
            other.x *= -1
            assert (other - gpts[g.name]).length < 0.0001, g.name
        if g.name.startswith("eye_"):
            continue  # eyeballs occupy their own sockets
        nearest, n, i, d = tree.find_nearest(pt)
        assert (pt - nearest).dot(n) <= 0, (g.name, d)
    print(
        f"PASS {h} cm M {m:.2f} A {w:.2f} leg {l:+g} upper {u:+g} lower {a:+g} trunk {fullness:+g}; height {np.ptp(p[:, 2]):.3f} mm  max mirror error {err:.4f} mm  no nonadjacent overlaps  guides OK",
        flush=True,
    )
print("PASS all", len(cases), "configurations")

if "--render-density" not in sys.argv:
    get = lambda l,u,a: measured[(188,.52,.32,l,u,a)]
    for i, low, high, delta in [(0,(-5,0,0),(5,0,0),.10),
        (1,(0,-3,0),(0,3,0),.06),(2,(0,0,-3),(0,0,3),.06)]:
        diff = get(*high)-get(*low)
        assert abs(diff[i]-delta)<.001, diff
        assert np.max(np.abs(np.delete(diff,i)))<.001, diff
    print("PASS independent segment measurements; 188 cm retained")
