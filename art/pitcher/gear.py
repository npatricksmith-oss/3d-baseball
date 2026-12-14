"""Inspection props. The client supplies its live mitt and simulation ball."""

import numpy as np
from pathlib import Path
from scipy.spatial.transform import Rotation as Rot
from math import pi

d = Path("../../out/pitcher")
m = np.load("mitt.npz")
v = m["v"]
B = np.load(d / "skin.npz")["bind"]
colors = [
    "612f1b",
    "a95326",
    "42211b",
    "efcf99",
    "d89756",
    "582b19",
    "8c4121",
    "1c2945",
    "da9943",
    "fffaf0",
    "c52432",
]


def unit(a):
    return a / np.linalg.norm(a)


def basis(z, x):
    z = unit(z)
    y = unit(np.cross(z, x))
    return np.column_stack((np.cross(y, z), y, z))


def grid(p, n, code):
    h, w, _ = p.shape
    f = []
    for i in range(h - 1):
        for k in range(w):
            a = i * w + k
            b = i * w + (k + 1) % w
            f += [[a, b, a + w], [b, b + w, a + w]]
    return np.column_stack((p.reshape(-1, 3), n.reshape(-1, 3), np.full(h * w, code))), np.array(f)


def ball():
    a, t = np.meshgrid(np.arange(80) * 2 * pi / 80, np.linspace(-pi / 2, pi / 2, 45))
    N = np.stack([np.cos(t) * np.cos(a), np.cos(t) * np.sin(a), np.sin(t)], -1)
    p, f = grid(0.0367 * N, N, 9)

    def seam(u):
        a = 0.375 * pi
        return np.array(
            [
                np.cos(u) * np.cos(a) + np.cos(3 * u) * np.sin(a),
                np.sin(u) * np.cos(a) - np.sin(3 * u) * np.sin(a),
                np.sin(2 * u) * np.sin(2 * a),
            ]
        ).T

    for u in np.arange(108) * 2 * pi / 108:
        z = unit(seam(u))
        x = unit(seam(u + 0.001) - seam(u - 0.001))
        y = np.cross(z, x)
        for k in [-1, 1]:
            axis = unit(k * y + 0.44 * x)
            theta = np.arange(6) * 2 * pi / 6
            n = z * np.sin(theta[:, None]) + np.cross(axis, z) * np.cos(theta[:, None])
            pts = np.array([0.03675 * z + t * axis + 0.00047 * n for t in [0, 0.0027]])
            q, g = grid(pts, np.array([n, n]), 10)
            f = np.vstack((f, g + len(p)))
            p = np.vstack((p, q))
    return p, f


bv, bf = ball()
# Thumb side is forward and toward the hand centerline. Local +Y is the inside of the pocket.
v[:, [1, 4]] *= -1
# Compact pitcher pattern, with the wrist opening centered on the hand.
size = np.array([0.73, 0.75, 0.86])
v[:, :3] *= size
v[:, 3:6] /= size
v[:, 3:6] /= np.linalg.norm(v[:, 3:6], axis=1)[:, None]
Z = B[19] - B[13]
X = B[21] - B[13]
frame = basis(Z, X)
offset = np.loadtxt(d / "grip.txt")


def tracks(j):
    out = []
    for r in j:
        G = Rot.from_quat(r[13, 3:]).as_matrix() @ frame
        H = Rot.from_quat(r[25, 3:]).as_matrix()
        grip = H @ offset + r[25, :3]
        out.append(
            [np.column_stack((G, r[13, :3] * 0.01 - G[:, 2] * 0.022)), np.column_stack((H, grip * 0.01))]
        )
    out = np.array(out)
    # Local illustrative fastball leaving the grip on exactly the release frame.
    start = out[-61, 1].copy()
    for k in range(1, 61):
        t = k / 100
        out[-61 + k, 1, :, :3] = Rot.from_rotvec([-2 * pi * 36 * t, 0, 0]).as_matrix() @ start[:, :3]
        out[-61 + k, 1, :, 3] = start[:, 3] + np.array(
            [0.95 * t, 41 * t - 3.2 * t * t, -1.65 * t - 4.905 * t * t]
        )
    return out


np.savez(
    d / "gear.npz",
    glove=v,
    gf=m["f"],
    ball=bv,
    bf=bf.astype("i"),
    colors=colors,
    **{p: tracks(np.fromfile(d / (p + ".bin")).reshape(-1, 34, 7)) for p in ["wind", "set"]}
)
