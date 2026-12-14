from source import *
from scipy.spatial.transform import Rotation
from scipy.spatial import ConvexHull, cKDTree
from numpy.linalg import norm
import json

b = vs.copy()


def delta(s):
    vs[:] = b
    morph(s, 1)
    return vs - b


M = delta("maxaverage")
F = delta("averagemax")
N = 13380


def unit(x):
    return x / norm(x)


def smooth(t):
    u = np.clip(t, 0, 1)
    return u * u * (3 - 2 * u)


def j(s):
    return joints["joint-l-" + s]


S, E, W, H, K, A = map(j, ["shoulder", "elbow", "hand", "upper-leg", "knee", "ankle"])
su = unit(E - S)
fu = unit(W - E)


def align(a, b):
    n = np.cross(a, b)
    return Rotation.from_rotvec(unit(n) * np.arccos(a @ b)).as_matrix().T


u = unit([0.68, -0.733, 0])
f = unit([0.68, -0.733, 0.19])
R = align(su, u)
T = align(fu, f)
shoulder = np.array([198, 1510, 26])
elbow = shoulder + u * 299
wrist = elbow + f * 266


def transform(q, ref, m=0, w=0):
    x, y, z = ref.T
    sign = np.where(x >= 0, 1, -1)
    q = q.copy()
    q[:, 0] *= sign
    r = ref.copy()
    r[:, 0] *= sign
    x = abs(x)
    arm = (
        smooth((x - 1.54 - 0.75 * smooth((4.98 - y) / 1.45)) / 0.64)
        * smooth((6.88 - y) / 0.7)
        * smooth((y - 0.25) / 0.92)
    )
    # map ankle, knee, hip and skull
    out = q * 106
    out[:, 1] = np.interp(
        q[:, 1], [-8.18416, A[1], K[1], H[1], 6.016, 7.08, 9.54958], [0, 77, 528, 976, 1510, 1623, 1880]
    )
    leg = smooth((2.6 - y) / 1.29)
    cx = np.interp(y, [A[1], K[1], H[1]], [A[0], K[0], H[0]])
    dx = np.interp(y, [A[1], K[1], H[1]], [185, 144, 106])
    out[:, 0] += leg * (dx - cx * 106) * smooth(x / 0.55)
    foot = smooth((-6.26 - y) / 1.13)
    out[:, 2] += foot * (q[:, 2] - A[2]) * 1
    # neutral arm, length corrections and hinge
    v = q - S
    a = shoulder + v @ R * 106 + np.outer((v @ su) * (299 / norm(E - S) - 106), u)
    v = q - E
    c = elbow + v @ T * 106 + np.outer(np.minimum(v @ fu, norm(W - E)) * (266 / norm(W - E) - 106), f)
    blend = smooth(((r - E) @ unit(su + fu) + 0.8) / 1.6)
    arms = a + (c - a) * blend[:, None]
    # Reshape around the joint lines, retaining wrist and fingertip positions.
    d = (arms - shoulder) @ u
    t = (arms - elbow) @ f
    upaxis = shoulder + d[:, None] * u
    foreaxis = elbow + t[:, None] * f
    arms += (arms - upaxis) * (
        (0.075 + 0.125 * m + 0.05 * w) * smooth((d + 70) / 175) * smooth((300 - d) / 105)
    )[:, None]
    arms += (arms - foreaxis) * (
        (0.135 + 0.10 * m + 0.035 * w) * smooth((t + 25) / 92) * smooth((310 - t) / 150)
    )[:, None]
    arms -= (arms - wrist) * (0.069 * smooth((t - 239) / 52))[:, None]
    # Glute, rib and abdominal volumes
    bell = lambda h, width: np.exp(-(((y - h) / width) ** 2))
    torso = smooth((y - 0.1) / 1.35) * smooth((7.02 - y) / 1.35)
    out[:, 0] *= 1 + torso * (0.047 + 0.046 * m + 0.055 * w)
    out[:, 2] -= (out[:, 2] - 32) * (-torso * (0.105 + 0.065 * m + 0.14 * w + 0.045 * bell(2.9, 1.3)))
    out[:, 2] -= (5 + 8 * m + 7 * w) * bell(0.73, 0.86) * smooth((0.02 - z) / 0.84)
    hipblend = smooth((1.48 - y) / 1.6) * smooth((y + 3.3) / 1.9)
    calfblend = bell(-4.56, 1.25)
    center = np.interp(y, [A[1], K[1], H[1]], [0.187, 0.312, -0.039]) * 106
    gain = hipblend * (0.08 + 0.115 * m + 0.07 * w) + calfblend * (0.004 + 0.085 * m + 0.04 * w)
    out[:, 0] += (out[:, 0] - dx) * gain * smooth(x / 0.44)
    out[:, 2] += (out[:, 2] - center) * (gain + 0.04 * hipblend)
    out[:, 2] += foot * (q[:, 2] - A[2]) * 1.1
    out[:, 0] += foot * (out[:, 0] - 185) * 0.012

    out += (arms - out) * arm[:, None]
    out[:, 0] *= sign
    return out


def apply(m, w):
    factor = smooth((7.6 - b[:, 1]) / 0.9)
    q = b + (0.52 * m * M + 0.72 * w * F) * factor[:, None]
    return transform(q, b, m, w)


names = {k: transform(v[None], v[None])[0] for k, v in joints.items()}
faces = np.array(group["body"])
edges = np.unique(np.sort(np.vstack([faces[:, [i, (i + 1) % 4]] for i in range(4)]), axis=1), axis=0)


def cut(p, pt, axis, rad=999):
    axis = unit(np.array(axis))
    d = (p - pt) @ axis
    # Follow only the connected section through the selected body part.
    graph = {}
    for face in faces:
        hits = [
            tuple(sorted((i, k))) for i, k in zip(face, (*face[1:], face[0])) if (d[i] > 0) != (d[k] > 0)
        ]
        for h in hits:
            graph.setdefault(h, set()).update(hits)
    i, k = np.array(list(graph)).T
    a = p[i] + (p[k] - p[i]) * (d[i] / (d[i] - d[k]))[:, None] - pt
    todo = {list(graph)[np.argmin(norm(a, axis=1))]}
    keep = set()
    while todo:
        h = todo.pop()
        keep.add(h)
        todo.update(graph[h] - keep)
    a = a[[h in keep for h in graph]]
    side = unit(np.cross(axis, [0, 0, 1]))
    a = a @ np.stack([side, np.cross(axis, side)]).T
    return np.round([ConvexHull(a).area, *np.ptp(a, axis=0)], 1)


def checks(p):
    p = p[:N]
    print("extent", p.min(0), p.max(0))
    for y in [920, 976, 1150, 1190, 1350, 1390, 1590, 1640, 1770]:
        print(y, cut(p, [0, y, 40], [0, 1, 0], 245 if y < 1500 else 190))
    for a, c, ts, rad in [
        (shoulder, elbow, [0.51, 0.65], 88),
        (elbow, wrist, [0.22, 0.38, 0.92], 77),
        (np.array([106, 976, -4]), np.array([144, 528, 33]), [0.34, 0.55, 0.85], 130),
        (np.array([144, 528, 33]), np.array([185, 77, 20]), [0.34, 0.46, 0.86], 130),
    ]:
        print([cut(p, a + (c - a) * t, c - a, rad).tolist() for t in ts])
    foot = p[(p[:, 1] < 112) & (p[:, 0] > 0)]
    print("foot", np.ptp(foot, 0))
    hand = p[(p[:, 0] > 440) & ((p - wrist) @ f > 0)]
    print("hand", norm(hand - wrist, axis=1).max())
    print("chin", 1880 - p[(p[:, 1] > 1600) & (p[:, 2] > 115) & (abs(p[:, 0]) < 15), 1].min())


if __name__ == "__main__":
    for m, w in [(0, 0), (0.52, 0.32), (1, 0.8)]:
        checks(apply(m, w))
    for n in ["shoulder", "elbow", "hand", "upper-leg", "knee", "ankle"]:
        print(n, names["joint-l-" + n])
