"""Rebuild the neutral roster asset in Blender background mode."""

import bpy, json, sys
from mathutils import Vector
from pathlib import Path
import numpy as np

assert bpy.app.background
home = Path(__file__).resolve().parent
sys.path.insert(0,str(home))
from proportions import offsets, PROPORTIONS
dest = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
dest.mkdir(exist_ok=True, parents=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.unit_settings.system = "METRIC"


def group(n):
    c = bpy.data.collections.new(n)
    scene.collection.children.link(c)
    return c


asset = group("01    Player master")
land = group("02    Joint guides   •   enable monitor in Outliner")
studio = group("03    Orthographic studio")


def add(n, d, c):
    o = bpy.data.objects.new(n, d)
    c.objects.link(o)
    return o


def material(name, col):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m.diffuse_color = (*col, 1)
    p = m.node_tree.nodes.get("Principled BSDF")
    p.inputs[0].default_value = m.diffuse_color
    p.inputs["Roughness"].default_value = 0.64
    return m


data = json.loads(Path(sys.argv[sys.argv.index("--") + 2]).read_text())
root = add("PLAYER    |    Body controls", None, asset)
root.empty_display_size = 0.15
params = {
    "Height cm": (188.0, 177.0, 197.0),
    "Muscularity": (0.52, 0.0, 1.0),
    "Adiposity": (0.32, 0.0, 1.0),
    **PROPORTIONS,
}
for k, (v, lo, hi) in params.items():
    root[k] = v
    root.id_properties_ui(k).update(min=lo, max=hi, default=v, precision=2)


def driver(o, key, prop, i=None):
    c = o.driver_add(key) if i is None else o.driver_add(key, i)
    d = c.driver
    var = d.variables.new()
    var.name = "setting"
    var.type = "SINGLE_PROP"
    var.targets[0].id = root
    var.targets[0].data_path = '["' + prop + '"]'
    d.expression = "setting/188.0" if i is not None else "setting"


mesh = bpy.data.meshes.new("HM08   |   symmetric quad cage")
body = add("Athlete    |    continuous body", mesh, asset)
body.parent = root
base = np.array(data["points"]) / 1000
mesh.from_pydata(base.tolist(), [], data["faces"])
mesh.update()
uv = mesh.uv_layers.new(name="Body UV")
uv.data.foreach_set("uv", np.asarray(data["uv"], dtype=np.float32).flatten())
for poly in mesh.polygons:
    poly.use_smooth = True
clay = material("Porcelain   |   slate", (0.34, 0.49, 0.58))
mesh.materials.append(clay)
bare = material("Porcelain   |   extremities", (0.34, 0.49, 0.58))
mesh.materials.append(bare)
for p in mesh.polygons:
    if abs(p.center.x) > 0.37:
        p.material_index = 1
# Embedded colour band for modest studio presentation. No clothing geometry.
nodes = clay.node_tree.nodes


def node(t):
    return nodes.new("ShaderNode" + t)


def connect(a, b):
    clay.node_tree.links.new(a, b)


coord = node("TexCoord")
sep = node("SeparateXYZ")
connect(coord.outputs["Generated"], sep.inputs[0])
r = node("ValToRGB")
r.color_ramp.interpolation = "CONSTANT"
r.color_ramp.elements.remove(r.color_ramp.elements[1])
navy = (0.019, 0.048, 0.093, 1)
gold = (0.79, 0.42, 0.12, 1)
r.color_ramp.elements[0].color = clay.diffuse_color
for z, color in [
    (0.366, navy),
    (0.371, gold),
    (0.373, navy),
    (0.54, gold),
    (0.543, navy),
    (0.559, clay.diffuse_color),
]:
    r.color_ramp.elements.new(z).color = color
connect(sep.outputs[2], r.inputs[0])
connect(r.outputs[0], nodes.get("Principled BSDF").inputs[0])
coord.location = (-950, 300)
sep.location = (-750, 300)
r.location = (-550, 300)
body.shape_key_add(name="Basis")
for prop in ["Muscularity", "Adiposity"]:
    key = body.shape_key_add(name=prop, from_mix=False)
    key.data.foreach_set(
        "co",
        np.asarray(
            base + np.array(data["muscle" if prop == "Muscularity" else "adiposity"]) / 1000,
            dtype=np.float32,
        ).flatten(),
    )
    driver(key, "value", prop)
prop_names = ["Height cm", *PROPORTIONS]
for prop, delta in offsets(base, data["guides"]).items():
    unit = 10 if prop == "Height cm" else (1 if prop == "Trunk fullness" else 5)
    key = body.shape_key_add(name=prop, from_mix=False)
    key.slider_min, key.slider_max = -2, 2
    key.data.foreach_set("co", np.asarray(base + unit*delta, dtype=np.float32).flatten())
    driver(key, "value", prop)
    fcurve = key.id_data.animation_data.drivers.find(key.path_from_id("value"))
    fcurve.driver.expression = "(setting-188)/10" if prop == "Height cm" else ("setting" if prop == "Trunk fullness" else "setting/5")

def drive_point(o, xyz, ref=None):
    vals = offsets(xyz if ref is None else ref, data["guides"])
    for i in range(3):
        active = [(k, float(v[0,i])) for k,v in vals.items() if abs(v[0,i]) > 1e-9]
        if not active: continue
        d = o.driver_add("location",i).driver
        terms = [repr(float(xyz[i]))]
        for j,(k,c) in enumerate(active):
            v = d.variables.new()
            v.name = "p"+str(j)
            v.type = "SINGLE_PROP"
            v.targets[0].id = root
            v.targets[0].data_path = '["'+k+'"]'
            terms.append(f"({v.name}{'-188' if k == 'Height cm' else ''})*{c:.12g}")
        d.expression = "+".join(terms)

sub = body.modifiers.new("Surface finish", "SUBSURF")
sub.levels = 1
sub.render_levels = 2
for name, xyz in data["guides"].items():
    o = add(name, None, land)
    o.location = Vector(xyz) / 1000
    o.parent = root
    drive_point(o, o.location.copy())
    o.empty_display_type = "SPHERE"
    o.empty_display_size = (
        0.005
        if "-" in name
        or "_" in name
        and name.split("_")[0] in ["thumb", "index", "middle", "ring", "pinky"]
        else 0.012
    )
    o.show_in_front = True
land.hide_render = True
land.hide_viewport = True
dark = material("Graphite", (0.019, 0.039, 0.052))
for side in "lr":
    loc = Vector(data["guides"]["eye_" + side]) / 1000
    for shift, radius, mat in [(0, 0.0156, bare), (-0.0148, 0.0055, dark)]:
        bpy.ops.mesh.primitive_uv_sphere_add(
            segments=32, ring_count=18, radius=radius, location=loc + Vector((0, shift, 0))
        )
        o = bpy.context.object
        o.name = "Eye   " + side
        drive_point(o, o.location.copy(), loc)
        o.parent = root
        o.data.materials.append(mat)
        for c in list(o.users_collection):
            c.objects.unlink(o)
        asset.objects.link(o)
        for p in o.data.polygons:
            p.use_smooth = True
scene.world = bpy.data.worlds.new("Studio atmosphere")
scene.world.color = (0.28, 0.33, 0.4)


def aim(o, pt=(0, 0, 0.96)):
    o.rotation_euler = (Vector(pt) - o.location).to_track_quat("-Z", "Y").to_euler()


for n, loc in [
    ("Front", (0, -6, 0.98)),
    ("Profile", (6, 0, 0.98)),
    ("Back", (0, 6, 0.98)),
    ("Three quarter", (3, -6, 0.98)),
]:
    o = add(n, bpy.data.cameras.new(n), studio)
    o.location = loc
    aim(o, (0, 0, 0.98))
    o.data.type = "ORTHO"
    o.data.ortho_scale = 2.16
scene.camera = bpy.data.objects["Front"]
for n, loc, power, size in [
    ("Key", (-2, -3, 4), 350, 2.1),
    ("Fill", (3, -2, 2), 120, 3),
    ("Edge", (1, 2, 3), 300, 1.7),
]:
    d = bpy.data.lights.new(n, "AREA")
    d.energy = power
    d.shape = "DISK"
    d.size = size
    o = add(n, d, studio)
    o.location = loc
    aim(o)
scene.render.engine = "CYCLES"
scene.cycles.samples = 16
scene.cycles.use_denoising = False
scene.render.resolution_x = 1440
scene.render.resolution_y = 1920
scene.render.resolution_percentage = 100
scene.view_settings.look = "AgX - Medium High Contrast"
scene.render.film_transparent = False
for item in studio.objects:
    item.hide_set(True)
bpy.ops.object.select_all(action="DESELECT")
root.select_set(True)
bpy.context.view_layer.objects.active = root
for area in bpy.context.screen.areas:
    if area.type == "VIEW_3D":
        a = area.spaces.active
        a.region_3d.view_perspective = "CAMERA"
        a.overlay.show_overlays = True
        a.overlay.show_floor = False
        a.overlay.show_axis_x = False
        a.overlay.show_axis_y = False
        a.overlay.show_cursor = False
        a.overlay.show_extras = True
        a.shading.color_type = "MATERIAL"
    if area.type == "PROPERTIES":
        area.spaces.active.context = "OBJECT"
if (home / "README.md").exists():
    bpy.data.texts.new("00   Start here").write((home / "README.md").read_text())
bpy.context.view_layer.update()
bpy.ops.wm.save_as_mainfile(filepath=str(dest / "Player-Master-04.blend"), compress=True)
