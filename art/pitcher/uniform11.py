import argparse
import json
import random
import sys
from bisect import bisect_right
from math import atan2, cos, exp, pi, radians, sin, sqrt
from pathlib import Path
from random import choice as pick
from random import random as rand
from random import uniform as ran

import bmesh
import bpy
from mathutils import Matrix
from mathutils import Vector as V
from mathutils.bvhtree import BVHTree
from mathutils.geometry import interpolate_bezier, tessellate_polygon

random.seed(622)
TAU = 2 * pi
X, Y, Z = V((1, 0, 0)), V((0, 1, 0)), V((0, 0, 1))
zero = V((0, 0, 0))
scene = bpy.context.scene
scene.name = "CEDAR HOLLOW   /   01    The lift"
root = scene.collection


def section(name):
    global col
    col = bpy.data.collections.new(name)
    root.children.link(col)


def link(n, d):
    o = bpy.data.objects.new(n, d)
    col.objects.link(o)
    return o


def srgb(s):
    if not isinstance(s, str):
        return tuple(s[:3]) + (1,)
    return tuple(((int(s[i : i + 2], 16) / 255 + 0.055) / 1.055) ** 2.4 for i in (0, 2, 4)) + (1,)


def shader(name):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m.node_tree.nodes.clear()
    return m


def node(m, t, x, y, **kw):
    a = m.node_tree.nodes.new(t)
    a.location = x, y
    for k, v in kw.items():
        a.inputs[k.replace("_", " ")].default_value = v
    return a


def wire(m, a, k, b, j):
    m.node_tree.links.new(a.outputs[k], b.inputs[j])


def mat(n, c, r=0.65, met=0, noise=0, other=None, bumps=0, depth=0.0004, sheen=0, emit=0):
    m = shader(n)
    m.diffuse_color = srgb(c)
    p = node(
        m,
        "ShaderNodeBsdfPrincipled",
        250,
        300,
        Base_Color=srgb(c),
        Roughness=r,
        Metallic=met,
        Sheen_Weight=sheen,
    )
    if emit:
        p.inputs["Emission Color"].default_value = srgb(c)
        p.inputs["Emission Strength"].default_value = emit
    wire(m, p, 0, node(m, "ShaderNodeOutputMaterial", 610, 300), 0)
    if noise or bumps:
        t = node(m, "ShaderNodeTexCoord", -970, 330)
        if noise:
            a = node(m, "ShaderNodeTexNoise", -690, 360, Scale=noise, Detail=4.2, Roughness=0.62)
            wire(m, t, "Object", a, 0)
            l = node(m, "ShaderNodeValToRGB", -280, 390)
            l.color_ramp.elements[0].position = 0.27
            l.color_ramp.elements[0].color = srgb(c)
            l.color_ramp.elements[1].position = 0.73
            l.color_ramp.elements[1].color = srgb(other)
            wire(m, a, 0, l, 0)
            wire(m, l, 0, p, "Base Color")
        if bumps:
            a = node(m, "ShaderNodeTexNoise", -660, -20, Scale=bumps, Detail=2.2, Roughness=0.59)
            wire(m, t, "Object", a, 0)
            b = node(m, "ShaderNodeBump", -210, -5, Strength=0.48, Distance=depth)
            wire(m, a, 0, b, "Height")
            wire(m, b, 0, p, "Normal")
    return m


def finish(o, m=None, sm=False, sub=0, bev=0):
    if m:
        o.data.materials.append(m)
    if sm:
        for p in o.data.polygons:
            p.use_smooth = True
    if bev:
        b = o.modifiers.new("Rolled edges", "BEVEL")
        b.width = bev
        b.segments = 3
        b.harden_normals = True
    if sub:
        b = o.modifiers.new("Tailoring", "SUBSURF")
        b.levels = b.render_levels = sub
    return o


def mesh(n, v, f, m=None, sm=False, sub=0, bev=0):
    d = bpy.data.meshes.new(n)
    d.from_pydata(v, [], f)
    d.update()
    return finish(link(n, d), m, sm, sub, bev)


def rot(a=0):
    return Matrix.Rotation(a, 3, "Z")


def basis(x, y, z):
    return Matrix((x, y, z)).transposed()


def box(n, p, d, m, bev=0, M=None):
    dx, dy, dz = [q / 2 for q in d]
    pts = [V((x, y, z)) for z in [-dz, dz] for x, y in [(-dx, -dy), (dx, -dy), (dx, dy), (-dx, dy)]]
    o = mesh(
        n,
        [V(p) + (M @ v if M else v) for v in pts],
        [(0, 3, 2, 1), (4, 5, 6, 7)] + [(i, (i + 1) % 4, (i + 1) % 4 + 4, i + 4) for i in range(4)],
        m,
        False,
        0,
        bev,
    )
    return o


def skin(n, rows, m, sub=1, cap=True, closed=True, rev=False, smooth=True):
    h, w = len(rows), len(rows[0])
    ps = [p for row in rows for p in row]
    fs = [
        (i * w + j, i * w + (j + 1) % w, (i + 1) * w + (j + 1) % w, (i + 1) * w + j)
        for i in range(h - 1)
        for j in range(w if closed else w - 1)
    ]
    if cap:
        fs += [tuple(reversed(range(w))), tuple(range((h - 1) * w, h * w))]
    if rev:
        fs = [tuple(reversed(f)) for f in fs]
    return mesh(n, ps, fs, m, smooth, sub)


def ball(n, p, d, m, M=None, s=18, h=11, sub=0):
    a, b, c = d
    p = V(p)

    def pt(t, j):
        v = V((a * cos(t) * cos(j), b * sin(t) * cos(j), c * sin(j)))
        return p + (M @ v if M else v)

    return skin(
        n, [[pt(TAU * i / s, pi * (k / h - 0.5) * 0.994) for i in range(s)] for k in range(h + 1)], m, sub
    )


def line(n, ps, r, m, loop=False, soft=False, res=2):
    d = bpy.data.curves.new(n, "CURVE")
    d.dimensions = "3D"
    d.resolution_u = 5
    d.bevel_depth = r
    d.bevel_resolution = res
    d.use_fill_caps = True
    s = d.splines.new("BEZIER" if soft else "POLY")
    if soft:
        s.bezier_points.add(len(ps) - 1)
        for a, v in zip(s.bezier_points, ps):
            a.co = v
            a.handle_left_type = a.handle_right_type = "AUTO"
    else:
        s.points.add(len(ps) - 1)
        for a, v in zip(s.points, ps):
            a.co = (*v, 1)
    s.use_cyclic_u = loop
    d.materials.append(m)
    return link(n, d)


def circle(n, c, u, v, r, m, count=48):
    return line(
        n, [V(c) + u * cos(TAU * i / count) + v * sin(TAU * i / count) for i in range(count)], r, m, True
    )


def rod(n, a, b, r, m, r1=None, N=12):
    a = V(a)
    b = V(b)
    z = (b - a).normalized()
    x = z.orthogonal().normalized()
    y = z.cross(x)
    return skin(
        n,
        [
            [c + rad * (cos(t * TAU / N) * x + sin(t * TAU / N) * y) for t in range(N)]
            for c, rad in [(a, r), (b, r1 or r)]
        ],
        m,
        0,
    )


def tube(n, path, side, m, sub=2, N=24, ripple=None):
    rows = []
    prev = V(side).normalized()
    for i, (p, r, s) in enumerate(path):
        t = (V(path[min(i + 1, len(path) - 1)][0]) - V(path[max(0, i - 1)][0])).normalized()
        v = t.cross(prev).normalized()
        u = v.cross(t)
        prev = u

        def point(a):
            fac = ripple(i, a) if ripple else 1
            return V(p) + (u * (cos(a) * r) + v * (sin(a) * s)) * fac

        rows.append([point(j * TAU / N) for j in range(N)])
    skin(n, rows, m, sub)
    return rows


def seam(n, rs, j, r, m, off=0):
    pts = []
    for row in rs:
        u = row[j]
        delta = (u - sum(row, zero.copy()) / len(row)).normalized()
        pts.append(u + delta * off)
    return line(n, pts, r, m, False, True)


def stitch(n, points, r, m, step=0.006):
    # Consolidate thread segments into a single curve.
    d = bpy.data.curves.new(n, "CURVE")
    d.dimensions = "3D"
    d.bevel_depth = r
    d.bevel_resolution = 1
    for a, b in zip(points, points[1:]):
        a, b = V(a), V(b)
        k = max(1, round((b - a).length / step))
        for j in range(k):
            s = d.splines.new("POLY")
            s.points.add(1)
            s.points[0].co = (*a.lerp(b, (j + 0.08) / k), 1)
            s.points[1].co = (*a.lerp(b, (j + 0.78) / k), 1)
    d.materials.append(m)
    return link(n, d)


def text(n, txt, p, w, h, m, M=None, bevel=0.0002, font="DejaVuSans-Bold", depth=0.0004, space=1.06):
    d = bpy.data.curves.new(n, "FONT")
    d.body = txt
    d.align_x = "CENTER"
    d.align_y = "CENTER"
    d.space_character = space
    d.resolution_u = 8
    if font:
        f = font + ".ttf"
        d.font = bpy.data.fonts.load(str(opts.font_dir / f), check_existing=True)
    d.extrude = depth
    d.bevel_depth = bevel
    o = link(n, d)
    d.materials.append(m)
    o.location = p
    bpy.context.view_layer.update()
    o.scale = (w / o.dimensions.x, h / o.dimensions.y, min(h * 1.4, w))
    o.rotation_euler = (M or basis(X, Z, -Y)).to_euler()
    return o


def rings(n, params, trans, m, sub=2, N=40, wob=None):
    rows = []
    for k, (z, x, y, w, d) in enumerate(params):
        row = []
        for j in range(N):
            a = TAU * j / N
            f = wob(k, a) if wob else 1
            row.append(trans(x + w * cos(a) * f, y + d * sin(a) * f, z))
        rows.append(row)
    skin(n, rows, m, sub)
    return rows


ivory = mat("01 • Pearl / double knit", "d5d2c9", 0.81, 0, 63, "faf8ef", 780, 0.00041, 0.16)
seamwhite = mat("Piping / cream", "fffae6", 0.61)
navy = mat("02 • Midnight / brushed twill", "0c1733", 0.66, 0, 60, "192c4c", 530, 0.00052, 0.13)
ink = mat("03 • Midnight / tackle twill", "101e37", 0.63, 0, 115, "142648", 620, 0.0004, 0.06)
piping = mat("Braid / indigo", "0e1a31", 0.66)
gold = mat("04 • Antique gold / satin piping", "e0a54a", 0.42, 0.14, bumps=380)
socks = mat("05 • Midnight / rib knit", "0a1831", 0.81, 0, 180, "173056", 690, 0.0008, 0.13)
hide = mat("Calfskin / indigo", "0e1829", 0.35, 0, 60, "1c2738", 390, 0.0005)
rubber = mat("Cleats / charcoal TPU", "0a111b", 0.52, bumps=110)
studs = mat("Studs / tungsten", "75624d", 0.4, 0.75)
luster = mat("Brushed nickel", "aaa796", 0.28, 0.87)
thread = mat("Thread / slate", "465675")
flesh = mat("Sunlit umber", "924a32", 0.53, 0, 30, "b46742", 583, 0.00022)
hair = mat("Soft black curls", "181213", 0.8, 0, 120, "301f19", 320, 0.00086, 0.09)
pitch = mat("Locks / shade", "160e0b", 0.65)
chestnut = mat("Kip / amber", "723115", 0.39, 0, 46, "ab5726", 403, 0.00095)
palmoil = mat("Oil dipped rawhide", "53200d", 0.49, 0, 56, "914522", 300, 0.001)
cord = mat("Rawhide / chestnut lace", "37180c", 0.5, 0, 74, "632911", 320, 0.0007)
tan = mat("Glove welt / new cuts", "ca7d39", 0.6, 0, 45, "ecaa58", 250, 0.00068)
linen = mat("Twisted flax", "ffdda0", 0.75)


def expand(coords, r):
    out = []
    for i, b in enumerate(coords):
        a, c = coords[i - 1], coords[(i + 1) % len(coords)]
        d = (b - a).normalized()
        e = (c - b).normalized()
        u = V((-d.y, d.x, 0))
        v1 = V((-e.y, e.x, 0))
        out.append(b + (u + v1) * (r / max(0.17, 1 + u.dot(v1))))
    return out


def cloth_panel(name, outline, surface, fabric, edge, layer, thickness, res, step):
    vs = []
    fs = []
    lookup = {}

    def get(q):
        key = round(q.x, 7), round(q.y, 7)
        if key not in lookup:
            lookup[key] = len(vs)
            vs.append(surface(q.x, q.y, layer))
        return lookup[key]

    # The three points under the top bar of 7 are collinear.
    # Split the bar at its inner corner to keep every cloth triangle finite.
    if name.startswith("27 ") and len(outline) == 7:
        triangles = [(0, 1, 5), (1, 2, 5), (2, 3, 4), (2, 4, 5), (0, 5, 6)]
    else:
        triangles = tessellate_polygon([outline])
    for tri in triangles:
        a, b, c = [outline[i] for i in tri]
        cells = {}
        for i in range(res + 1):
            for j in range(res - i + 1):
                cells[i, j] = get(a + (b - a) * (i / res) + (c - a) * (j / res))
        for i in range(res):
            for j in range(res - i):
                fs.append([cells[i, j], cells[i + 1, j], cells[i, j + 1]])
                if i + j < res - 1:
                    fs.append([cells[i + 1, j], cells[i + 1, j + 1], cells[i, j + 1]])
    # normal winding relative to the projection direction
    a, b, c = [vs[i] for i in fs[0]]
    q = outline[0]
    if (b - a).cross(c - a).dot(surface(q.x, q.y, 0.002) - surface(q.x, q.y, 0)) < 0:
        fs = [f[::-1] for f in fs]
    obj = mesh(name, vs, fs, fabric, True)
    # Weld near-identical samples along triangle boundaries before adding thickness.
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=list(bm.verts), dist=0.000008)
    bm.normal_update()
    bm.to_mesh(obj.data)
    bm.free()
    mod = obj.modifiers.new("Twill thickness", "SOLIDIFY")
    mod.thickness = thickness
    if edge:
        line1 = []
        corners = expand(outline, -step * 0.5)
        for a, b in zip(corners, corners[1:] + corners[:1]):
            for j in range(max(1, round((a - b).length / step))):
                q = a.lerp(b, j / max(1, round((a - b).length / step)))
                line1.append(surface(q.x, q.y, layer + 0.000105))
        stitch("Lock stitch", line1 + [line1[0]], 0.00017, edge, step * 1.1)


def cloth_cast(ob):
    bpy.context.view_layer.update()
    return BVHTree.FromObject(ob, bpy.context.evaluated_depsgraph_get())


import numpy as np
from types import SimpleNamespace
opts=SimpleNamespace(font_dir=Path('/usr/share/fonts/truetype/dejavu'))
broad='broad' in sys.argv
padding=float(broad)
def v(x,y,z):return V((x,y,z))
section("04    Larks home uniform")
HM=rot(pi)
H=v(0,-.052,1.761)
def head(x,y,z):return H+HM@v(x*.984,y*1.022,z)
# Fit from the scalp, measured along horizontal rays above the ears.
fitbody=cloth_cast(bpy.data.objects["Athlete    |    continuous body"])
def ease(x):
 t=max(0,min(1,x));return t*t*(3-2*t)
def brimz(a):
 # A continuous band arc supports the board. The crown rises gently above the brow.
 front=max(0,sin(a))
 return .0135+.022*front**2.1-.0035*max(0,-sin(a))
def crown(a,f):
 u=sin(f*pi/2)
 z0=1.761+brimz(a)
 z=z0+(1.889-z0)*u
 cz=z-.009*u**2
 d=v(-.079*cos(a),-.104*sin(a),0).normalized()
 def profile(h):
  c=v(0,-.054,h)
  p=fitbody.ray_cast(c,d)[0]
  return (p.xy-c.xy).length if p else 0
 rr=profile(cz)
 root=profile(z0)
 front=max(0,sin(a))
 # The two reinforced front panels share a convex, nearly upright face.
 # The temple transition and the rear keep the close, measured fit.
 stiff=ease((front-.17)/.63)
 base=(abs(d.x/.080)**2.38+abs(d.y/.116)**2.38)**(-1/2.38)
 r=max(rr+.0032+.0025*u,(root+.0032)*(1-u*u)**.505)
 t=(1-u**3.85)**.415
 panel=base*t
 soft=.0016
 r+=stiff*.5*(panel-r+sqrt((panel-r)**2+soft**2))
 shoulder=ease((front+.30)/.64)*ease(u/.24)
 structured=.081*(1-.032*u)*(1-u**5.75)**.405
 r+=shoulder*max(0,structured*base/.080-r)
 if u>.852:
  r=mixhat(r,(.121+.023*front)*sqrt(max(0,1-u*u)),ease((u-.852)/.148))
 return v(0,-.054,z)+d*r
def mixhat(x,y,t):return x+(y-x)*t


caprows = [
    [crown(i * TAU / 96, f) for i in range(96)]
    for f in [0, 0.008, 0.035, 0.09, 0.15, 0.22, 0.32, 0.43, 0.56, 0.65, 0.76, 0.85, 0.91, 0.94, 0.97, 0.99, 0.999]
]
hood = skin("Cap   /   fitted crown", caprows, navy, 1, False)
hood.modifiers.new("Buckram", "SOLIDIFY").thickness = 0.0022
# Conform the panel seams and embroidery to the finished cap surface.
capBVH=cloth_cast(hood)
def sewn(a,f,off=.00010):
 p=crown(a,f)
 origin=v(0,-.054,1.768)
 d=(p-origin).normalized()
 q,n,_,_=capBVH.ray_cast(origin+d*.21,-d)
 return q+n*off if q else p
for i in range(6):
    a = i * pi / 3 + pi / 6
    line("Crown seam", [sewn(a, .008+k*.01165,0) for k in range(83)], 0.00050, navy, False, False, 1)
    for u in [-1, 1]:
        stitch("Panel stitch", [sewn(a+u*.025,.015+k*.013) for k in range(69)], 0.000226, thread, 0.0032)
    pos = sewn(a + pi / 6, 0.493)
    n = capBVH.find_nearest(pos)[1].normalized()
    s1 = n.cross(Z).normalized()
    s2 = n.cross(s1)
    circle("Eyelet", pos, s1 * 0.0021, s2 * 0.0021, 0.00048, navy, 20)
    ball("Eyelet vent", pos, (0.0017,) * 3, pitch, s=10, h=6)
for h, rad, m in [(0, 0.00067, navy), (0.014, 0.00027, thread)]:
    line("Sweat band", [crown(k * TAU / 96, h) for k in range(96)], rad, m, True)
ball("Top button", v(0,-.054,1.889), (0.008, 0.008, 0.004), navy, HM)


# Folded lower edge meets skull along the whole back and sides.
band=[[crown(a,0).lerp(v(0,-.054,crown(a,0).z),dr)+Z*h for a in np.arange(96)*TAU/96] for dr,h in [(0,.002),(0,0),(.01,-.00035),(.055,-.00025),(.065,.0015)]]
skin('Inside sweatband',band,navy,1,False)
# Cut the inner curve of the bill from the actual band.
arc=np.array([tuple(crown(a,0)) for a in np.linspace(0,pi,211)])
def bill(u,t):
 x=.072*u
 xb=-.984*x
 start=(-np.interp(xb,arc[:,0],arc[:,1])-.052)/1.022-.0011
 ht=np.interp(xb,arc[:,0],arc[:,2])-1.761
 xt=x*(1+.022*t)
 depth=.182-.013*u*u-.057*(1-sqrt(max(0,1-u*u)))
 y=mixcap(start,depth,t)
 # The visor has one cylindrical cross-curve and a gently pitched board.
 plane=.0356-.0208*(xt/.0735)**2-.077*(y-.116)
 z=plane+(ht+.00024-(.0356-.0208*(x/.0735)**2-.077*(start-.116)))*(1-ease(t/.60))
 return head(xt,y,z)
def mixcap(a,b,t):return a+(b-a)*t
us=[-cos(pi*j/84) for j in range(85)]
billrows=[[bill(u,k/22) for u in us] for k in range(23)]
visor=skin("Visor   /   wrapped board",billrows,navy,1,False,False)
board=visor.modifiers.new('Visor board','SOLIDIFY');board.thickness=.0036;board.offset=0
mod=visor.modifiers.new('Turned edge','BEVEL');mod.width=.00084;mod.segments=3
# Parallel topstitching wraps the front and returns to the temple on each side.
surface=cloth_cast(visor)
for j in range(6):
 inset=.003+.0035*j
 points=[]
 for u in us:
  x=(.07355-inset)*u
  y=.112+(.070-inset)*sqrt(max(0,1-u*u))+.012*u*u*(1-.65*u*u)
  r=surface.ray_cast(head(x,y,.06),-Z)[0]
  if r:points.append(r+Z*.00014)
 line('Visor seam',points,.000194,thread,False,False,1)
for i in range(3):
    line(
        "Wing   /   thread",
        [
            sewn(pi + u, 0.155 + i * 0.029 + 0.008 * sin(9 * u))
            for u in [x * 0.017 for x in range(-13, 7 + i * 3)]
        ],
        0.00125,
        gold,
        False,
        False,
    )

cap_cast = cloth_cast(hood)


def crownface(x, z, off):
    p, n, _, _ = cap_cast.ray_cast(head(-x, 0.17, z), -(HM @ Y))
    return p + n * off


logo = [
    V(((x + 0.18 * z - 3.19) * 0.00785, 0.0503 + z * 0.0053, 0))
    for x, z in [
        (0, 10),
        (3.8, 10),
        (3.8, 8.9),
        (2.8, 8.9),
        (2.8, 1.5),
        (4.8, 1.5),
        (5, 3.1),
        (6, 3.1),
        (6, 0),
        (0, 0),
        (0, 1.3),
        (0.94, 1.3),
        (0.94, 8.9),
        (0, 8.9),
    ]
]
cloth_panel("Cap   /   chainstitch", logo, crownface, seamwhite, linen, 0.00112, 0.00116, 22, 0.0014)


# Low-cut cleat on a curved asymmetric last. Dimensions in mm.
def shoe(j):
 def P(x,f,h):return v(j*(187+x+.041*(f-15))*.001,-f*.001,h*.001)
 lasts=np.array([ # station, center, half-width, topline
 [-50,0,2,54],[-48,0,13,69],[-44,0,22,79],[-39,0,28,86],[-32,0,33,90],[-21,0,37,91],[-8,0,39,89],[15,0,40,87],[36,1,42,99],
[52,2,43,112],[66,3,43.5,109],[81,3,45,102],[96,3,47,93],[112,2,51,84],[129,1,55,73],[147,0,58,65],[164,-1,59,61],[179,-2,58,58],[195,-4,56,56],[209,-6,51,54],[222,-9,43,53],[233,-12,34,51],[241,-14,25,48],[246,-15,15,43],[248,-16,3,38]])
 def sectionat(f):return [float(np.interp(f,lasts[:,0],col)) for col in lasts.T[1:]]
 def floor(f):return 12+15*max(0,(f-171)/77)**2+8*exp(-((f-68)/43)**2)+5*max(0,(-f-32)/30)**2
 def mid(f):return floor(f)+11+7*exp(-((f+18)/68)**2)+3*exp(-((f-227)/28)**2)
 def point(f,w,z):
  c,r,h=sectionat(f)
  return P(c+r*w,f,z)
 fs=lasts[:,0]
 # Sole sections run across the arch. Thin flex plate and tapered foam wedge.
 def sole(name,mat,st):
  skin(name,[[point(f,s,mid(f)*t+(1-t)*floor(f)+z) for s,t,z in st] for f in fs],mat,1,True,True,j<0)
 sole("Spike plate",rubber,[(-.98,0,5),(-1.015,0,3),(-.995,0,1),(-.94,0,0),(-.72,0,0),(0,0,.2),(.72,0,0),(.94,0,0),(.995,0,1),(1.015,0,3),(.98,0,5),(.87,0,6),(-.87,0,6)])
 sole("Foam wedge",seamwhite,[(-.94,1,2),(-1,1,0),(-1.022,1,-2),(-1.018,0,5),(-.99,0,4),(-.83,0,3.5),(.83,0,3.5),(.99,0,4),(1.018,0,5),(1.022,1,-2),(1,1,0),(.94,1,2),(.65,1,2),(-.65,1,2)])
 # Convex toe box rolling into a sloped instep.
 def upper(f,a,d=0):
  c,r,h=sectionat(f);b=mid(f)-2
  return P(c+(r*.985+d)*sin(a),f+6*max(0,cos(a))**2*ease((-f-15)/32),b+(h-b+d)*max(0,cos(a))**(.72-.36*ease((63-f)/50)))
 def upperrow(f):
  return [upper(f,a) for a in np.linspace(pi/2,-pi/2,35)]+[point(f,w,mid(f)-4) for w in [-.93,-.65,0,.65,.93]]
 skin("Synthetic leather upper",[upperrow(f) for f in fs],hide,1,True,True,j<0)
 # Side panels, counters, lace stays and piping conform to the last.
 for s in [-1,1]:
  def quarter(f,t):
   a=.53+.23*exp(-((f-5)/30)**2)+.81*max(0,(f-81)/74)**1.32
   return upper(f,s*(a*(1-t)+t*1.54),1.45)
  rangef=np.linspace(-44,153,53)
  skin("Quarter overlay",[[quarter(f,t) for t in np.linspace(0,1,11)] for f in rangef],navy,1,False,False,s*j>0)
  for t in [.046,.92]:
   line("Double stitch",[quarter(f,t) for f in rangef],.00052,thread,False,False,1)
  # Gold wing inlay with a tapered point toward the forefoot
  def wing(f,t):
   u=(f+32)/174
   a=1.32-.44*sin(pi*u)+.105*u+.22*(1-u)**.7*t
   return upper(f,a*s,2.22)
  skin("Wing inlay",[[wing(f,t) for t in [0,.1,.9,1]] for f in np.linspace(-32,142,38)],gold,1,False,False,s*j>0)
  for f in [65,80,95,110,125,140]:
   pos=upper(f,s*.49,1.7)
   ball("Grommet",pos,(.004,.004,.002),thread,s=12,h=6)
   ball("Lace hole",pos+Z*.001,(.0026,.0026,.0018),rubber,s=10,h=5)
  for f in [161,171,181,191]:
   for a in [.34,.49,.64]:
    ball("Perforation",upper(f,s*a,1.1),(.0012,)*3,rubber,s=8,h=5)
 for f in [151,154,209]:
  line("Toe seam",[upper(f,a,1.1) for a in np.linspace(-1.52,1.52,59)],.00058,thread,False,False,1)
 skin("Tongue",[[upper(f,a,4+5*exp(-((f-51)/13)**2)) for a in np.linspace(.39,-.39,19)] for f in np.linspace(44,148,31)],navy,1,False,False,j<0)
 for k in range(5):
  for s in [-1,1]:
   path=[upper(65+15*(k+t),s*(.49-.98*t),3.0+(4.8+1.9*s)*sin(pi*t)**.55) for t in np.linspace(0,1,24)]
   line("Cotton laces",path,.00192,seamwhite,False,False,2)
 line("Laces",[upper(140,a,3+4*cos(3*a)) for a in np.linspace(-.49,.49,25)],.0019,seamwhite)
 # Continuous bound opening follows the ankle and sinks into the leather at the counter.
 def collar(a,t):
  h=80-5*cos(2*a)+6*sin(a)
  return P((33+2.4*cos(t))*cos(a),17+(44+2.6*cos(t))*sin(a),h+3*sin(t))
 skin("Top binding",[[collar(a,t) for a in np.arange(60)*TAU/60] for t in np.arange(13)*TAU/12],navy,1,False,True,j>0)
 # Tapered traction blades in offset heel and forefoot clusters
 for f,x,tilt in [(-27,-17,-24),(-23,18,33),(10,-24,18),(15,24,-22),(121,-32,-26),(135,36,43),(165,-40,5),(181,34,-20),(205,-32,45),(219,8,-45),(156,0,90)]:
  a=radians(tilt)
  def cleatrow(h,l,w):
   def point(t):
    u=l*cos(t);v=w*sin(t)
    return P(x+u*cos(a)-v*sin(a),f+v*cos(a)+u*sin(a),h)
   return [point(i*TAU/16) for i in range(16)]
  z=floor(f)
  skin("TPU boss",[cleatrow(z+dz,l,w) for dz,l,w in [(-4,10,5),(-3,12,6),(-.3,15,8),(2,15,8)]],navy,1,True,True,j>0)
  b=max(0,z-13)
  skin("Traction blade",[cleatrow(h,l,w) for h,l,w in [(b,7,2.1),(b+.7,8,2.4),(z-3,10,3.3),(z-1,11,4)]],studs,1,True,True,j>0)
for j in [-1,1]:shoe(j)


def ellipse(name,z,a,b,y,r,m):
 line(name,[v(a*cos(i*TAU/72),y+b*sin(i*TAU/72),z) for i in range(72)],r,m,True)
# Sew front, back and sleeve panels on shared armhole loops.
def smooth(t):
 t=min(1,max(0,t));return t*t*(3-2*t)
def mix(p,q,t):return p+(q-p)*t
def curve(p,q,r,s,t):return p*(1-t)**3+q*3*t*(1-t)**2+r*3*t*t*(1-t)+s*t**3
def mm(x,y,z):return v(x*.001,y*.001,z*.001)
def seamline(name,pts,rad,material,loop=False):
 line(name,pts,rad,material,loop,False,1)
# Waist cross sections from the actual body. A tensioned strap bridges grooves.
W=166+padding*13;D=132+padding*13
stationZ=[1008,1022,1036,1048,1062,1072,1084]
ns=192
angles0=np.arange(ns)*TAU/ns
dir2=np.stack([np.cos(angles0),np.sin(angles0)],axis=1)
rays=dir2*[W,D]
rays/=np.linalg.norm(rays,axis=1)[:,None]
dot2=np.maximum(rays@dir2.T,.00001)
def section_at(z):
 center=v(0,-.029,z*.001)
 samples=[fitbody.ray_cast(center,v(x,y,0))[0] for x,y in rays]
 verts=np.array([tuple(p-center)[:2] for p in samples])*1000
 # Support lines give the convex contour. Smooth over short ranges to model stiff cloth.
 support=np.max(verts@dir2.T,axis=0)
 support=(support+support[::-1][np.arange(ns)-1])*.5
 smoothsup=sum(np.roll(support,k)*(9-abs(k)) for k in range(-8,9))/81
 return np.min((smoothsup+1.5)/dot2,axis=1)
radii=np.array([section_at(z) for z in stationZ])
def drop(a):
 return 7*sin(a)+1.4*cos(2*a)
def fitted(a,z,extra=0):
 zz=z+drop(a)
 i=a*ns/TAU%ns;j=int(i)
 idx=max(1,min(len(stationZ)-1,np.searchsorted(stationZ,zz)))
 s=(zz-stationZ[idx-1])/(stationZ[idx]-stationZ[idx-1])
 def one(k):return mix(radii[k,j%ns],radii[k,(j+1)%ns],i-j)
 r=mix(one(idx-1),one(idx),s)+extra
 d=v(W*cos(a),D*sin(a),0).normalized()
 return mm(d.x*r,-29+d.y*r,zz)
def beltpoint(a,z,dr=0):
 return fitted(a,z,5.7+dr*.78)


# The tucked-in hem stays inside the leather. Ease starts above the belt.
profile=np.array([
 [1037,W-14,D-15,-24],[1067,W-12,D-13,-24],[1073,W-9,D-9,-24],
 [1082,W+2,D-2,-25],[1094,W+4,D+1,-28],[1111,W-3,D-8,-32],
 [1134,174+18*padding,138+16*padding,-37],[1180,171+18*padding,133+17*padding,-39],
 [1240,175+17*padding,135+16*padding,-41],[1290,186+14*padding,143+12*padding,-40],
 [1330,196+11*padding,149+9*padding,-38]])
N=36;K=10;M=26
# Width stations lead to the neckline or shoulder. The outer edge is the scye.
def low(i,z,sign):
 a=i*pi/(2*N);c=cos(a);s=sin(a)
 w,r,y=[np.interp(z,profile[:,0],q) for q in profile.T[1:]]
 # Ease the tucked panel out from the last measured body section.
 # Stagger the slack at the side seams instead of a circumferential roll.
 ang=atan2(sign*c,s)
 base=fitted(ang,min(1071,z),-2)
 if z<=1071:return base
 h=z-1071
 slope=drop(ang)
 # Cubic transition from the waistband to the straighter midriff.
 end=mm((171+18*padding)*s,-39+sign*(133+17*padding)*c,1180)
 if z<1180:
  u=h/109
  p=curve(base,base+mm(s*5,sign*c*5,34),end-mm(2*s,sign*1.5*c-1,37),end,u)
 else:p=mm(w*s,y+sign*r*c,z)
 side=abs(s)
 slack=(.35+.65*side)*exp(-((h-52)/68)**2)
 k=slack*(2.2*sin(11*a+.008*z+sign*.65)+1.25*cos(17*a-.018*z))
 for t,sg,amp in [(.71,1.,3.6),(-.88,-1.,3.0),(1.35,-1.,2.3)]:
  d=a-t
  k+=amp*exp(-(d/.36)**2)*sin((h+sg*38*d-21)/9)*exp(-((h+sg*38*d-37)/26)**2)
 return p+mm(s,sign*c,0)*k*smooth(h/26)
def neck(i,sign):
 a=i*pi/(2*K);u=abs(i/K)
 x=87*sin(a)
 if sign==1:return mm(x,-11+53*cos(a),1614-8*cos(a))
 return mm(x,-11-108*cos(a)**1.08,1614-69*cos(a)**1.75-23*(1-u)**6)
def top(i,sg):
 if abs(i)<=K:return neck(i,sg)
 u=(abs(i)-K)/(N-K)
 return mm((1 if i>0 else -1)*(87+(144+padding*6)*u),-11-12*u*u,1614-45*u-6*u**4+padding*u)
def upper(i,j,sg):
 t=j/M;th=t*pi;k=.5-.5*cos(th);a=i*pi/(2*N);u=abs(sin(a))
 P=low(i,1330,sg);Q=top(i,sg)
 blend=mix(t,k,u**3)
 z=mix(P.z,Q.z,blend)
 x=mix(P.x,Q.x,blend)+.004*sin(a)*sin(th)**2
 y0=mix(-.038,-.011-.012*max(0,(abs(i)-K)/(N-K))**2,blend)
 d=(.149+.009*padding)*cos(a)
 r=(.089+.005*padding)*sin(th)
 end=abs(Q.y+.011) if abs(i)<=K else 0
 # Front chest eases towards the placket. Rear panel follows the shoulder blades.
 depth=curve(d,d+.014,max((.105 if sg>0 else .093)*cos(a),end+.013),end,t)
 depth=(depth**2+(u**2*r)**2)**.5
 y=y0+sg*depth
 y+=sg*(.0023*sin(85*z-44*abs(x)+.6)*exp(-((z-1.406)/.09)**2)*exp(-((abs(x)-.16)/.064)**2)+.0014*sin(73*x+sg*17*z))*sin(th)**1.4
 p=v(x,y,z)
 if j==M:return Q
 # Respect the trapezius and shoulder blades without modifying the body underneath.
 if z>1.41 and abs(x)<.228:
  q,n,_,_=fitbody.find_nearest(p)
  delta=(p-q).dot(n)
  amount=.0034*smooth((z-1.41)/.09)
  if delta<amount:
   p+=n*(amount-delta)*smooth((z-1.41)/.045)*smooth((.228-abs(x))/.038)
 return p


verts=[];faces=[];tex=[];tags=[];look={}
def idx(p):
 key=tuple(round(a,6) for a in p)
 if key not in look:look[key]=len(verts);verts.append(p)
 return look[key]
def panel(rows,tag,reverse=False,loop=False):
 last=None
 for row in rows:
  now=[idx(p) for p in row]
  if last:
   for j in range(0 if loop else 1,len(row)):
    f=(last[j-1],last[j],now[j],now[j-1])
    if tag==0:
     def u(k,i,side):
      x=verts[k].x
      return x/.032+((i-N)/N)**5*(8.5-verts[side[-1]].x/.032)
     uv=[(u(k,i,side),verts[k].z) for k,i,side in zip(f,[j-1,j,j,j-1],[last,last,now,now])]
    else:
     uv=[((j+dd)*20/(2*M),verts[k].z) for k,dd in zip(f,[-1,0,0,-1])]
    tex.extend(uv[::-1] if reverse else uv)
    faces.append(f[::-1] if reverse else f);tags.append(tag)
  last=now
for sg in [-1,1]:
 rows=[[low(i,z,sg) for i in range(-N,N+1)] for z in np.r_[np.arange(1037,1140,3),np.arange(1140,1330,8)]]
 rows+=[[upper(i,j,sg) for i in range(-N,N+1)] for j in range(M+1)]
 panel(rows,0,sg>0)
# An actual open barrel and turned-back hem. The stripe change is at the seam.
for side in [-1,1]:
 cap=[]

 for h in range(2*M):
  j=min(h,2*M-h);sg=-1 if h<=M else 1
  cap.append(upper(N*side,j,sg))
 def sleeve(h,t):
  phi=pi*h/M;c=-cos(phi);s=-sin(phi)
  start=cap[h]
  # The opening hangs slightly lower at the underside, with a shallow fold near the armpit.
  radius=76+padding*4-3*c+2*sin(5*phi+.6)+1.3*cos(8*phi)
  end=mm(side*(323+.733*radius*c),-23+s*(radius+3),1365+.68*radius*c)
  centerline=mm(side*(263+62*c),-25+s*(90+padding*4),1440+79*c)
  b=start*.58+centerline*.42
  b.z+=.005+.013*max(0,c);b.x+=side*.015
  d=end*.57+centerline*.43;d.z+=.004
  p=curve(start,b,d,end,t)
  p.y+=.003*s*sin(pi*t)*sin(5*phi+3*t)
  p.z+=.003*sin(2*pi*t+phi)*sin(pi*t)*(1-c)
  return p
 def sleeveRow(t):return [sleeve(h,t) for h in range(2*M)]
 for k in range(36):
  tag=1 if k<30 or k==31 or k==35 else 3 if k==30 else 2
  panel([sleeveRow(k/36),sleeveRow((k+1)/36)],tag,side>0,True)
 for a in [0.013,.974]:
  seamline('Flat sleeve seam',sleeveRow(a),.00058,seamwhite,True)
jersey=mesh('Home shirt',verts,faces,ivory,True)
uvs=jersey.data.uv_layers.new(name='Stripes')
for l,uv in zip(uvs.data,tex):l.uv=uv
fabric=ivory.copy();fabric.name='Larks pinstripe jersey'
tc=node(fabric,'ShaderNodeTexCoord',-1060,820)
ch=node(fabric,'ShaderNodeSeparateXYZ',-850,820)
wire(fabric,tc,'UV',ch,0)
fn=node(fabric,'ShaderNodeMath',-640,820);fn.operation='PINGPONG';fn.inputs[1].default_value=.5
wire(fabric,ch,0,fn,0)
ramp=node(fabric,'ShaderNodeValToRGB',-375,820)
for el,t,c in zip(ramp.color_ramp.elements,[.012,.02],['273752','eee9db']):
 el.position=t;el.color=srgb(c)
wire(fabric,fn,0,ramp,0)
wire(fabric,ramp,0,next(n for n in fabric.node_tree.nodes if n.type=='BSDF_PRINCIPLED'),'Base Color')
jersey.data.materials[0]=fabric
for m in [fabric.copy(),navy,gold]:jersey.data.materials.append(m)
for poly,k in zip(jersey.data.polygons,tags):poly.material_index=k
mod=jersey.modifiers.new('Drape','SUBSURF');mod.render_levels=mod.levels=1
mod=jersey.modifiers.new('Turned edges','SOLIDIFY');mod.thickness=.00165;mod.offset=-1;mod.material_offset_rim=2
# Flat neckline and fitted undershirt inset overlap the base of the neck.
path=[neck(i,-1) for i in range(-K,K)]+[neck(i,1) for i in range(K,-K,-1)]
# Facing and underlayer use the same rays as the garment opening.
inner=[]
for p in path:
 origin=v(0,-.011,1.616-.021*max(0,-(p.y+.011)/.108)**1.65)
 d=v(p.x,p.y+.011,0).normalized()
 q=fitbody.ray_cast(origin,d)[0]
 inner.append(q+d*.0017)
def inset(t):
 row=[]
 for p,q in zip(path,inner):
  a=p.lerp(q,t)-Z*(.0016*(1-t)+.0005*sin(pi*t))
  npt,n,_,_=fitbody.find_nearest(a)
  a+=n*max(0,.0015-(a-npt).dot(n))
  row.append(a)
 return row
liner=[inset(t) for t in [-.046,0,.17,.35,.54,.72,.90,.97,1]]
for turn in [.002,.004]:
 row=[]
 for p in liner[8]:
  d=v(p.x,p.y+.011,0).normalized()
  origin=v(0,-.011,p.z-.001)
  q=fitbody.ray_cast(origin,d)[0]
  row.append(q-d*(turn-.0021))
 liner.append(row)
skin("Crew inset",liner,navy,2,False)

tree=cloth_cast(jersey)
def proj(x,z,offset,sign):
 p,n,_,_=tree.ray_cast(v(x,sign*.42,z),-sign*Y)
 if not p:raise ValueError((x,z,sign))
 return p+Y*(offset*sign)
def back(u,z,offset):return proj(-u,z+.035,offset,1)
for j in [-1,1]:
 seamline("Placket",[proj(j*.012,z,.001,-1) for z in np.linspace(1.063,1.532,128)],.00145,navy)
for z in [1.107,1.184,1.261,1.334,1.455,1.501]:
 ball('Pearl',proj(0,z,.0027,-1),(.006,.002,.006),seamwhite)

glyphs = {
    "2": [
        (0, 7),
        (0, 9),
        (1, 10),
        (5, 10),
        (6, 9),
        (6, 5.9),
        (2, 3),
        (2, 2),
        (6, 2),
        (6, 0),
        (0, 0),
        (0, 4),
        (4, 7),
        (4, 8),
        (2, 8),
        (2, 7),
    ],
    "7": [(0, 10), (6, 10), (6, 8), (3, 0), (0.81, 0), (3.8, 8), (0, 8)],
}
for digit, cx in [("2", -0.075), ("7", 0.075)]:
    outline = [V((cx + (u - 3) * 0.0202, 1.192 + t * 0.0238, 0)) for u, t in glyphs[digit]]
    cloth_panel(
        "27   /   gold twill backing",
        expand(outline, 0.0041),
        back,
        gold,
        None,
        0.00135,
        0.00112,
        15,
        0.0036,
    )
    cloth_panel("27   /   navy cloth", outline, back, ink, None, 0.00211, 0.00089, 15, 0.0036)



# Project a curved wordmark, with gold sewn backing
for name,string,zz,w,h,sign in [('Larks','LARKS',1.393,.312,.077,-1),('Name','HOLLOW',1.512,.272,.049,1)]:
 for delta,m,height in [(.0018,gold,.002),(.0,navy,.0035)]:
  txt=bpy.data.curves.new(name,'FONT');txt.body=string;txt.font=bpy.data.fonts.load(str(opts.font_dir/'DejaVuSerif-Bold.ttf'),check_existing=True)
  txt.align_x=txt.align_y='CENTER';txt.space_character=1.12;txt.resolution_u=4
  ob=link(name,txt);txt.materials.append(m)
  bpy.context.view_layer.update()
  txt.offset=delta*ob.dimensions.x/w
  bpy.context.view_layer.update()
  me=bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
  bpy.data.objects.remove(ob,do_unlink=True)
  obj=link(name,me)
  bm=bmesh.new();bm.from_mesh(me)
  xs=[p.co.x for p in bm.verts];zs=[p.co.y for p in bm.verts]
  for p in bm.verts:
   p.co.x=((p.co.x-min(xs))/(max(xs)-min(xs))-.5)*(w+2*delta)
   p.co.y=((p.co.y-min(zs))/(max(zs)-min(zs))-.5)*(h+2*delta)
  bmesh.ops.remove_doubles(bm,verts=list(bm.verts),dist=.000002)
  for k in range(4):
   edges=[e for e in bm.edges if e.calc_length()>.008]
   if edges:bmesh.ops.subdivide_edges(bm,edges=edges,cuts=1,use_grid_fill=True)
  for p in bm.verts:
   x,z=p.co.x,p.co.y;p.co=proj(-sign*x,zz+z-1.28*x*x,height,sign)
  bm.to_mesh(me);bm.free();me.update()
  obj.modifiers.new("Backing","SOLIDIFY").thickness=.001
# Waistband, 38 mm strap, free end and keeper

def strap(name,profile,mat):
 skin(name,[[beltpoint(i*TAU/128,z,d) for i in range(128)] for z,d in profile],mat,1,False)
# Waistband is the continuation of the trouser panels, with a sewn lower edge.
for z in [1019,1022,1070]:
 seamline("Waist topstitch",[fitted(i*TAU/192,z,2.83 if z!=1019 else 3.12) for i in range(192)],.00038,seamwhite,True)
strap("Leather belt",[(1028,-4),(1028,-1),(1028,0),(1029,.4),(1065,.4),(1066,0),(1066,-4)],navy)
for z in [1031,1063]:
 seamline("Saddle stitch",[beltpoint(i*TAU/160,z,.5) for i in range(160)],.00027,thread,True)
def front(x,z,r):
 a=-pi/2+np.arcsin(x/(W+r))
 for _ in range(4):
  p=beltpoint(a,z,r); a+=(x-p.x*1000)/(W*max(.45,-sin(a)))
 return beltpoint(a,z,r)
# Belt end with a rounded tip following the waist.
def endpt(u,t):return front(-14+u*(146-10*t**6),1047+18*t,3.4+.25*(1-t*t))
tab=skin("Leather tongue",[[endpt(u,t) for u in np.linspace(0,1,49)] for t in np.linspace(-1,1,17)],navy,1,False,False)
tab.modifiers.new('Edge','SOLIDIFY').thickness=.0027
for t in [-.86,.86]:seamline("Saddle stitch",[endpt(u,t) for u in np.linspace(0,.975,45)],.00029,thread)
for x in [16,41,66,91,116]:
 pos=front(x,1047,3.8)
 ball("Punch",pos,(.00255,.001,.00255),rubber,rot(np.arcsin(x/W)),s=16,h=7)
# Folded loops are tacked above and below the leather. More ease at the doubled section.
for a in [-.44,.44,1.17,-1.17,2.14,-2.14,pi]:
 def looppt(x,z,r):
  return beltpoint(a-pi/2+x/W,z,r+3.65*(a==.44)*smooth((z-1017)/11)*smooth((1075-z)/9))
 prof=[(1014,-7),(1015,-3),(1018,-2.4),(1021,-2.4),(1026,1),(1029,2.5),(1065,2.5),(1068,1.7),(1071,-1.7),(1073,-2.4),(1076,-5.5)]
 ob=skin("Folded loop",[[looppt(x,z,r) for x in [-8.5,-7.8,0,7.8,8.5]] for z,r in prof],ivory,1,False,False)
 ob.modifiers.new("Backing","SOLIDIFY").thickness=.0016
 for x in [-6,6]:
  seamline("Loop seam",[looppt(x,z,r-.02) for z,r in prof[2:-2]],.00037,seamwhite)
 for z,r in [(1019,-2.2),(1072,-1.9)]:seamline("Lockstitch",[looppt(x,z,r+.1) for x in [-7.5,0,7.5]],.00065,seamwhite)
# Hardware formed around the belt, keeper and captured prong
for x in [49]:
 ob=skin("Keeper",[[front(x+i,z,r) for i in [-5,-4,4,5]] for z,r in [(1026,-1),(1026,4),(1028,6),(1066,6),(1068,4),(1068,-1)]],navy,1,False,False)
 ob.modifiers.new("Leather","SOLIDIFY").thickness=.002
pts=[]
for x,z,a in [(17,1062,0),(-17,1062,90),(-17,1032,180),(17,1032,270)]:
 for t in np.linspace(a,a+90,10):
  pts.append(front(x+6*cos(radians(t)),z+6*sin(radians(t)),7))
line("Brushed D frame",pts,.00255,studs,True,False,3)
line("Pivot pin",[front(x,1047,r) for x,r in [(-24,6),(-18,7),(10,6),(16,4)]],.00185,studs,False,True,3)

# Uniform 07. Millimeter pattern stations for socks, knickers and belt.
body=bpy.data.objects["Athlete    |    continuous body"]
def interp(rows,z):
 a=np.asarray(rows)
 return [float(np.interp(z,a[:,0],col)) for col in a.T[1:]]
# One stocking per leg. All three stripe colors share the same surface.
def calfpt(j,a,z,dr=0):
 cx,cy,w,d=interp([(42,188,-18,25,33),(55,188,-17,28,36),(72,187,-17,30,39),(85,187,-17,32,42),(119,187,-14,33,43),(149,186,-10,32,44),(195,182,-5,35,46),(245,175,-1,42,50),(300,169,1,55,59),(346,166,2,61,65),(389,164,2,64,68),(421,163,0,63,67),(452,160,-4,61,65),(487,155,-10,60,65)],z)
 r=dr+padding*3*smooth((z-75)/55)+(.7*sin(5*a+z*.084)+.45*sin(3*a-z*.16))*exp(-((z-130)/54)**2)
 return mm(j*(cx+(w+r)*cos(a)),cy+(d+r)*sin(a),z)
for j in [-1,1]:
 sock=skin('Knit stocking',[[calfpt(j,i*TAU/64,z) for i in range(64)] for z in list(range(42,485,5))+[487]],socks,0,False,True,j<0)
 # The bands are dyed into the knit.
 for m in [seamwhite,gold]:sock.data.materials.append(m)
 for f in sock.data.polygons:
  z=f.center.z*1000
  f.material_index=1 if 392<z<402 or 352<z<357 else 2 if 372<z<377 else 0
# Continuous split trouser pattern. Side stripes are textile panels.
vv=[];ff=[];tags=[];lut={}
def vertex(p):
 k=tuple(round(x,6) for x in p)
 if k not in lut:lut[k]=len(vv);vv.append(p)
 return lut[k]
def connect(row,old,j,ang):
 if old is None:return
 for i in range(1,len(row)):
  face=[old[i-1],old[i],row[i],row[i-1]]
  if len(set(face))<4:continue
  ff.append(face if j>0 else face[::-1])
  c=abs((ang[i]+ang[i-1])/2)
  tags.append(1 if c<.044 else 2 if .067<c<.087 else 0)
def leg(j,a,z):
 # Turned elastic edge closes underneath the bunched shell.
 if z<453:
  d=np.interp(z,[422,426,431,432,434,439,443,447,452],[-4,-3,0,2,3,3.3,3.4,3.5,4])
  return calfpt(j,a,z if z>=431 else 431+(431-z)*.43,d)
 x,y,w,d=interp([(452,160,-4,65,69),(458,160,-5,66,70),(467,159,-6,70,74),(481,155,-9,72,76),(502,149,-17,74,79),(530,140,-25,77,83),(555,136,-32,77,84),(580,132,-34,77,86),(625,126,-37,86,95),(695,116,-43,97,106),(749,110,-43,102,116),(782,108,-40,104,119),(832,105,-35,105,124)],z)
 t=smooth((z-452)/26)
 r=padding*(3+4*smooth((z-535)/193))
 # Leave the front of the knee under tension. Ease collects behind the bend.
 rear=max(0,sin(a))
 fold=z-489+12*cos(a)
 k=t*(.62*sin(6*a+.012*z)+(.42+1.8*rear)*exp(-(fold/27)**2)*sin(fold*.107)
      +1.2*rear*exp(-((z-556)/48)**2)*sin(.075*z-3*a)
      +.8*exp(-((z-737)/62)**2)*cos(.044*z+5*a))
 p=mm(j*(x+padding*5*smooth((z-470)/170)+(w+k+r)*cos(a)),y+(d+k+r)*sin(a),z)
 A=min(abs(a),pi/2);f=1 if a>0 else -1
 # Join legs through a common saddle, with ease over the front and back rise.
 if z>707:
  rad=213+10*padding
  if abs(a)<=pi/2:
   u=cos(a)
   q=mm(j*rad*u,-37+f*(129+8*padding)*sin(A)**.84,832)
  else:
   l=(abs(a)-pi/2)/(pi/2)
   q=mm(0,-37+f*(129+8*padding)*(1-l),832-36*sin(l*pi/2))
  g=smooth((z-707)/125)**2
  p.x=mix(p.x,q.x,g);p.y=mix(p.y,q.y,g);p.z+=(q.z-.832)*g
 return p
def hip(j,a,z):
 x,cy,d=interp([(832,213,-37,129),(854,211,-33,137),(895,204,-26,148),(930,198,-21,153),(967,190,-21,150),(996,181,-23,148),(1010,175,-24,147),(1025,174,-24,147),(1043,174,-24,147)],z)
 u=smooth((z-832)/185)
 s=sin(a);c=cos(a)
 k=(1-smooth((z-964)/48))*smooth((z-832)/44)*(1.6*sin(8*a+z*.037)+2.7*cos(.091*z+6*a)*exp(-((z-879)/60)**2))
 xx=(x+padding*(10+8*u)+k)*c
 d+=padding*(8+9*u)
 yy=cy+(1 if a>0 else -1)*(d+k)*abs(s)**mix(.84,.94,u)
 # Center rise, subtle stitched seam rather than individual muscle contours.
 p=mm(j*xx,yy,z)
 if z<907:return p
 angle=a if j>0 else pi-a
 # Blend the hip to a single fitted band, with the turnback tucked into the inside.
 allowance=np.interp(z,[907,970,998,1009,1018,1020,1022,1071,1073,1075,1076,1077],[26,14,8,5,2.9,2.4,2.65,2.65,2.5,1.6,-1,-5])
 target=fitted(angle,max(990,min(z,1075)),allowance)
 if z<990:target.z-=(990-z)*.001
 if z>1075:target.z-=(z-1075)*.0009
 return p.lerp(target,smooth((z-907)/113))
angles=sorted(set(list(np.arange(-32,33)*pi/32)+[-.086,-.068,-.044,0,.044,.068,.086]))
for j in [-1,1]:
 last=None
 for z in [422,426,431,432,434,439,443,447,452,456]+list(range(458,600,4))+list(range(604,832,6))+[832]:
  row=[vertex(leg(j,a,z)) for a in angles]
  connect(row,last,j,angles);last=row
 subset=[i for i,a in enumerate(angles) if abs(a)<=pi/2]
 last=[last[i] for i in subset];ang=[angles[i] for i in subset]
 for z in list(range(835,1016,5))+[1018,1020,1022,1025,1028,1036,1047,1057,1065,1069,1071,1073,1075,1076,1077]:
  row=[vertex(hip(j,a,z)) for a in ang]
  connect(row,last,j,ang);last=row
  if z>1022:tags[-(len(row)-1):]=[0]*(len(row)-1)
pants=mesh("Game knickers",vv,ff,ivory,True)
for m in [navy,gold]:pants.data.materials.append(m)
for f,k in zip(pants.data.polygons,tags):f.material_index=k
# Ease the change of curvature from thigh to seat across the joined pattern.
orig=[p.co.copy() for p in pants.data.vertices]
bm=bmesh.new();bm.from_mesh(pants.data)
bm.verts.ensure_lookup_table()
for i in range(22):
 bmesh.ops.smooth_vert(bm,verts=[p for p in bm.verts if .59<p.co.z<1.02],factor=.54,use_axis_x=True,use_axis_y=True,use_axis_z=True)
for p in bm.verts:
 q=orig[p.index];z=q.z
 wt=smooth((z-.638)/.146)*smooth((1.-z)/.116)
 p.co=q.lerp(p.co,wt)
bm.normal_update();bm.to_mesh(pants.data);bm.free()
mod=pants.modifiers.new("Drape","SUBSURF");mod.render_levels=mod.levels=1

cast=cloth_cast(pants)
def onpant(x,z,layer=0,sg=1):
 p,n,_,_=cast.ray_cast(mm(x,420*sg,z),-sg*Y)
 return p+Y*(sg*.001*layer)
for j in [-1,1]:
 def welt(t,h):return onpant(j*(43+104*t),970-12*t+h,1.4)
 ob=skin("Inset pocket welt",[[welt(t,h) for t in np.linspace(0,1,27)] for h in [-9,-8,-1,0]],ivory,1,False,False,j>0)
 ob.modifiers.new('Facing','SOLIDIFY').thickness=.0013
 seamline("Pocket opening",[welt(t,1) for t in np.linspace(0,1,27)],.00117,thread)
 seamline("Welt topstitch",[welt(t,-7) for t in np.linspace(0,1,27)],.00048,seamwhite)
 for t in [0,1]:seamline("Bartack",[welt(t,h) for h in [-9,0,1]],.0008,seamwhite)
seamline("Center seam",[onpant(0,z,.25) for z in range(838,1015,3)],.00063,ivory)
seamline("Fly",[onpant(1,z,.3,-1) for z in range(882,1021,3)],.00087,ivory)
seamline("Fly stitch",[onpant(2+21*smooth((z-878)/28),z,.2,-1) for z in range(878,1021,3)],.00056,seamwhite)


bpy.context.view_layer.update()
dg=bpy.context.evaluated_depsgraph_get()
verts=[];faces=[];offset=0
for ob in col.objects:
 ob2=ob.evaluated_get(dg)
 data=ob2.to_mesh()
 if not data or not len(data.polygons):continue
 mat=data.materials[0].original
 tag=3 if mat==ivory else 4 if mat==seamwhite or mat==linen else 5 if mat==gold else 6 if mat==thread else 7 if mat==studs else 8
 if ob.name.startswith("Home shirt"):tag=9
 if ob.name.startswith("Raglan"):tag=10
 data.calc_loop_triangles()
 ps=np.array([ob2.matrix_world@p.co for p in data.vertices])
 ns=np.array([ob2.matrix_world.to_3x3()@p.normal for p in data.vertices])
 fs=np.array([t.vertices[:] for t in data.loop_triangles])
 codes=np.full(len(ps),tag)
 if ob.name.startswith('Knit stocking'):codes[:]=11
 if mat==rubber:codes[:]=12
 if mat==hide:codes[:]=13
 if ob==pants:
  labels=np.array([3,8,5])[[t.material_index for t in data.loop_triangles]]
  for lbl in np.unique(labels):
   tri=fs[labels==lbl]
   ix,re=np.unique(tri.ravel(),return_inverse=True)
   verts.append(np.c_[ps[ix],ns[ix],np.full(len(ix),.98),np.full(len(ix),lbl)])
   faces.append(re.reshape(-1,3)+offset);offset+=len(ix)
  ob2.to_mesh_clear()
  continue
 if ob==jersey:
  # Split shared seam vertices only at a fabric change in the display buffer.
  labels=np.array([9,10,8,5])[[t.material_index for t in data.loop_triangles]]
  coords=np.array([l.uv.x for l in data.uv_layers.active.data])
  loops=np.array([t.loops[:] for t in data.loop_triangles])
  for lbl in np.unique(labels):
   tri=fs[labels==lbl]
   u=coords[loops[labels==lbl]].ravel()
   keys,remap=np.unique(np.c_[tri.ravel(),np.round(u*2000).astype(int)],axis=0,return_inverse=True)
   index=keys[:,0].astype(int)
   stripe=keys[:,1]/64000. if lbl>=9 else np.full(len(index),.98)
   verts.append(np.c_[ps[index],ns[index],stripe,np.full(len(index),lbl)])
   faces.append(remap.reshape(-1,3)+offset);offset+=len(index)
  ob2.to_mesh_clear()
  continue
 verts.append(np.c_[ps,ns,np.full(len(ps),.98),codes])
 faces.append(fs+offset);offset+=len(ps)
 ob2.to_mesh_clear()
print(offset,flush=True)
np.savez('broad-kit.npz' if broad else 'kit.npz',v=np.vstack(verts).astype('f'),f=np.vstack(faces).astype('u4'))
if not broad:
 control=body.parent
 control["Uniform"]=True
 control.id_properties_ui("Uniform").update(description="Larks home whites for the 188 cm athletic preset")
 def toggle(ob,key,inv=False):
  dr=ob.driver_add(key).driver
  var=dr.variables.new();var.name="dressed";var.type="SINGLE_PROP";var.targets[0].id=control;var.targets[0].data_path='["Uniform"]'
  dr.expression="1-dressed" if inv else "dressed"
 for item in col.objects:
  toggle(item,'hide_render',True);toggle(item,'hide_viewport',True)

 visible=body.vertex_groups.new(name='Outside uniform')
 for p in body.data.vertices:
  x,y,z=p.co
  if z>1.561 or (z>.75 and abs(x)>.224 and (abs(x)-.198)*.68+(1.51-z)*.733>.093):
   visible.add([p.index],1,"REPLACE")
 mask=body.modifiers.new('Coverage under uniform','MASK')
 mask.vertex_group=visible.name
 mask.threshold=.1
 toggle(mask,'show_render');toggle(mask,'show_viewport')
 bpy.context.view_layer.update()
 scene.name="BASE 05 • Neutral"
 for font in bpy.data.fonts:
  if font.filepath and font.filepath!='<builtin>' and not font.packed_file:font.pack()
 bpy.ops.wm.save_as_mainfile(filepath=str(Path('out/BASE-05.blend').resolve()),compress=True)
