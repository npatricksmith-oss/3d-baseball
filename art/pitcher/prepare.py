"""Build one fitted skin, sharing weights across garment seams. Distances in cm."""

import numpy as np, json
from pathlib import Path
from PIL import Image
from combine import merge

out = Path("../../out/pitcher")
out.mkdir(exist_ok=True, parents=True)
v, f = merge()
# The shirt covers deltoid and upper chest even at full arm elevation.
sx, sy, sz = v[:, :3].T
inside = (
    (v[:, 7] == 0)
    & (sz < 1.595)
    & (abs(sx) < 0.345)
    & ((abs(sx) - 0.198) * 0.68 + (1.51 - sz) * 0.733 < 0.136)
)
f = f[~inside[f].all(1)]
used, fi = np.unique(f.ravel(), return_inverse=True)
v = v[used]
f = fi.reshape(-1, 3).astype("i")
g = json.loads(Path("../player-master-05/player.json").read_text())["guides"]
guides = {k: np.array(p) * [0.1, -0.1, 0.1] for k, p in g.items()}
names = ["root", "pelvis"] + ["spine_%02d" % i for i in range(1, 6)] + ["neck_01", "neck_02", "head"]
guides["root"] = np.zeros(3)
parents = [-1] + list(range(9))
for s in ["_l", "_r"]:
    b = len(names)
    for name, parent in zip(
        [
            "clavicle",
            "upperarm",
            "lowerarm",
            "hand",
            "thigh",
            "calf",
            "foot",
            "elbow",
            "knee",
            "grip",
            "curl",
            "thumb",
        ],
        [6, b, b + 1, b + 2, 1, b + 4, b + 5, b + 1, b + 4, b + 3, b + 9, b + 3],
    ):
        names.append(name + s)
        parents.append(parent)
    for helper, k in zip(
        ["elbow", "knee", "grip", "curl", "thumb"],
        ["lowerarm", "calf", "middle_01", "middle_02", "thumb_01"],
    ):
        guides[helper + s] = guides[k + s]
bind = np.stack([guides[k] for k in names])
P = v[:, :3] * [100, -100, 100]
x, y, z = P.T
a = abs(x)
W = np.zeros((len(v), len(names)), np.float32)


def ramp(l, h, u):
    t = np.clip((u - l) / (h - l), 0, 1)
    return t * t * (3 - 2 * t)


def chain(ids, amount, steps):
    for i, t in zip(ids, steps):
        W[:, i] += amount * (1 - t)
        amount = amount * t
    W[:, ids[-1]] += amount


def dist(i, j):
    d = bind[j] - bind[i]
    return (P - bind[i]) @ (d / np.linalg.norm(d))


# Isolate arms before measuring pelvis falloff. Keep torso trim on the chest.
# All seam copies receive identical weights, including piping and inner faces.
top = ramp(133, 158, z)
arm = ramp(19 - 8 * top, 27 + top, a) * np.maximum(ramp(100, 116, z), ramp(26, 34, a))
arm = np.where((z > 155) & (v[:, 7] < 3), 0, arm)
# Allow the thigh to pivot under the seat while the waistband stays on the pelvis.
leg = (1 - arm) * (1 - ramp(95, 101.3, z)) * (1 - ramp(79.5, 104.0, z - 1.6 * np.tanh((y - 5) / 7)))
core = 1 - arm - leg
# Cubic basis across the abdomen. Each row has at most four influences.
knots = np.array([107] * 4 + [122, 134] + [149] * 4, dtype=float)
from scipy.interpolate import BSpline

spine = BSpline(knots, np.eye(6), 3)(np.clip(z, 107, 149))
W[:, 1:7] = spine * core[:, None]
neck = W[:, 6].copy()
W[:, 6] = 0
# A horizontal weight gradient cuts the tip of the chin in half. Follow
# the underside of the mandible from the throat up toward the ears. The
# whole projecting chin, including its lowest row, travels with the skull.
jaw_height = z + 3.8 * ramp(4, 12, y)
chain([6, 7, 8, 9], neck, [ramp(158, 162, z), ramp(159, 164, jaw_height), ramp(161, 167, jaw_height)])
for side, b in enumerate([10, 22]):
    sign = 1 - 2 * side
    share = ramp(-3.5, 3.5, sign * x)
    d = dist(b + 2, b + 3)
    h = dist(b + 3, b + 9)
    thumb = ramp(1, 2.6, 64 - a) * ramp(11, 14, y) * ramp(109, 105, z)

    # Quadratic weights share the arc continuously through the hinge.
    def bend(t):
        return [t * (2 - t), t / (2 - t)]

    chain(
        [b, b + 1, b + 7, b + 2, b + 3],
        arm * share,
        [
            ramp(-3, 13, dist(b + 1, b + 2)),
            *bend(ramp(-10, 10, d)),
            ramp(-7, 4, dist(b + 2, b + 3) - np.linalg.norm(bind[b + 3] - bind[b + 2])),
        ],
    )
    hand = W[:, b + 3].copy()
    W[:, b + 11] = hand * thumb
    finger = hand * (1 - thumb) * ramp(105, 100, z)
    W[:, b + 3] -= hand * thumb + finger
    chain([b + 9, b + 10], finger, [ramp(100, 96, z)])
    chain([b + 4, b + 8, b + 5, b + 6], leg * share, [*bend(ramp(65.5, 40, z)), ramp(16, 9, z)])
# Keep the cleat and hard cap rigid regardless of shell thickness.
for side, b in enumerate([10, 22]):
    shoe = (x * (1 - 2 * side) > 0) & (z < 11.5) & (v[:, 7] != 11)
    W[shoe] = 0
    W[shoe, b + 6] = 1
ids = np.argsort(-W, axis=1)[:, :4].copy().astype("i")
w = np.take_along_axis(W, ids, axis=1)
w = w / w.sum(1)[:, None]
assert np.isfinite(w).all() and abs(w.sum(1) - 1).max() < 1e-6
assert not np.isin(
    ids[(z < 110)[:, None] & (a < 32)[:, None] & (w > 0)],
    [10, 11, 12, 13, 17, 19, 20, 21, 22, 23, 24, 25, 29, 31, 32, 33],
).any()
# Single atlas with continuous jersey panel coordinates. One material slot.
pal = [
    "c58966",
    "e4e7e6",
    "172431",
    "eae4d5",
    "fff6e4",
    "f7a334",
    "718499",
    "a39f94",
    "192d4e",
    "eae4d5",
    "eae4d5",
    "192d4e",
    "111b29",
    "1b3356",
]
tex = np.zeros((2048, 2048, 3), "u1")
for i, c in enumerate(pal):
    tex[(15 - i) * 128 : (16 - i) * 128] = list(bytes.fromhex(c))
tex[5 * 128 : 7 * 128, 31::64] = [101, 103, 104]
tex[5 * 128 : 7 * 128, 32::64] = [101, 103, 104]
for k, c in [(39.7, 4), (37.45, 5), (35.45, 4)]:
    mid = int((1 - (11.5 + (k - 25) / 60) / 16) * 2048)
    tex[mid - 1 : mid + 1] = list(bytes.fromhex(pal[c]))
Image.fromarray(tex).save(out / "Larks.png")
t = v[:, 7]
uv = np.column_stack(
    (
        np.where((t == 9) | (t == 10), v[:, 6] + 0.5 / 32, 0.5),
        (t + 0.5 + np.where(t == 11, (z - 25) / 60, 0)) / 16,
    )
)
np.savez(
    out / "skin.npz", v=v, f=f, ids=ids, w=w, names=names, parents=parents, bind=bind, uv=uv.astype("f")
)
np.savetxt(out / "bind.txt", bind)
print(len(v), len(f), names, bind.round(2))

# Support points of the two rigid cleats, in their ankle frames. The sampler
# uses the actual stud tips, including the rolled toe, to meet the mound.
from scipy.spatial import ConvexHull

with (out / "soles.txt").open("w") as file:
    for foot in [16, 28]:
        local = P[(ids[:, 0] == foot) & (z < 11.5)] - bind[foot]
        points = local[ConvexHull(local).vertices]
        print(len(points), file=file)
        np.savetxt(file, points)
