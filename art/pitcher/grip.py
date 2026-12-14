"""The ball in the throwing hand, measured on the skinned BASE 05 surface. Distances in cm.

Without Blender: the same test as the grip part of verify_reload.py (nearest point of the bare
throwing hand and forearm to the ball's centre, less the 3.67 cm radius), with the skin from
skin.npz deformed here by linear blend skinning.

    python3 grip.py            # preview: right hand (wind.bin, set.bin) and the left-handed mirror
    python3 grip.py FILE.bin   # any 34-joint track (x, y, z, qx, qy, qz, qw per joint)

Run after sample.py (and mirror_test.py for the left-handed preview).
"""

import sys
import numpy as np
from pathlib import Path
from scipy.spatial.transform import Rotation

d = Path(__file__).resolve().parent / "../../out/pitcher"
RADIUS = 3.67
# verify_reload.py's tolerance while the ball is held: touching, at most 0.5 mm in or out.
HELD = (-0.01, 0.05)
# The thumb wraps the ball: its skin within 1 mm of the leather (2.6 cm off with the old axis).
THUMB = 0.1


class Skin:
    def __init__(self):
        m = np.load(d / "skin.npz")
        self.bind = m["bind"]
        self.P = m["v"][:, :3] * [100, -100, 100]
        self.ids, self.w, self.f = m["ids"], m["w"], m["f"]
        x, z = self.P[:, 0], self.P[:, 2]
        bare = m["v"][:, 7] == 0
        # The bare hand and forearm below the sleeve: right (x < -36) or left (x > 36).
        self.hands = {1: (x < -36) & (z < 137) & bare, 0: (x > 36) & (z < 137) & bare}
        self.grip = np.loadtxt(d / "grip.txt")

    def tris(self, side):
        mask = self.hands[side]
        return self.f[mask[self.f].all(1)]

    def pose(self, joints, verts):
        """Skinned positions of verts for one 34-joint pose."""
        R = Rotation.from_quat(joints[:, 3:]).as_matrix()
        out = np.zeros((len(verts), 3))
        for k in range(4):
            j = self.ids[verts, k]
            local = self.P[verts] - self.bind[j]
            out += self.w[verts, k, None] * (np.einsum("nij,nj->ni", R[j], local) + joints[j, :3])
        return out

    def thumb(self, joints, side, ball):
        """The thumb's own skin (mostly on the thumb bone): its nearest distance to the ball,
        less the radius. The whole-hand gap is the palm's; a thumb turned about the wrong axis
        stands off the ball while the palm still touches it."""
        bone = 33 if side == 1 else 21
        v = np.flatnonzero(self.hands[side] & (self.ids[:, 0] == bone) & (self.w[:, 0] > 0.6))
        return (np.linalg.norm(self.pose(joints, v) - ball, axis=1) - RADIUS).min()

    def ball(self, joints, side):
        """Where the ball sits in a hand: the grip point carried by the hand bone."""
        hand = 25 if side == 1 else 13
        g = self.grip if side == 1 else self.grip * [-1, 1, 1]
        return Rotation.from_quat(joints[hand, 3:]).apply(g) + joints[hand, :3]

    def gap(self, joints, side, ball):
        """The hand surface's nearest distance to the ball's centre, less its radius."""
        tri = self.tris(side)
        verts, inv = np.unique(tri.ravel(), return_inverse=True)
        p = self.pose(joints, verts)[inv.reshape(-1, 3)]
        return closest(p[:, 0], p[:, 1], p[:, 2], ball).min() - RADIUS


def closest(a, b, c, x):
    """Distance from x to each triangle (a, b, c) (Ericson, Real-Time Collision Detection 5.1.5)."""
    ab, ac, ax = b - a, c - a, x - a
    d1, d2 = (ab * ax).sum(1), (ac * ax).sum(1)
    bx, cx = x - b, x - c
    d3, d4 = (ab * bx).sum(1), (ac * bx).sum(1)
    d5, d6 = (ab * cx).sum(1), (ac * cx).sum(1)
    va, vb, vc = d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2
    denom = va + vb + vc
    denom[denom == 0] = 1e-30
    v, w = vb / denom, vc / denom
    q = a + ab * v[:, None] + ac * w[:, None]
    with np.errstate(divide="ignore", invalid="ignore"):
        cases = [
            ((d1 <= 0) & (d2 <= 0), a),
            ((d3 >= 0) & (d4 <= d3), b),
            ((d6 >= 0) & (d5 <= d6), c),
            ((vc <= 0) & (d1 >= 0) & (d3 <= 0), a + ab * (d1 / (d1 - d3))[:, None]),
            ((vb <= 0) & (d2 >= 0) & (d6 <= 0), a + ac * (d2 / (d2 - d6))[:, None]),
            ((va <= 0) & (d4 - d3 >= 0) & (d5 - d6 >= 0), b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)))[:, None]),
        ]
    for cond, point in reversed(cases):
        q = np.where(cond[:, None], point, q)
    return np.linalg.norm(x - q, axis=1)


def load(path):
    return np.fromfile(path).reshape(-1, 34, 7)


# verify_reload.py's held frames (Blender frame 1 = first sample; the stretch action starts at 91).
WIND = [1, 37, 63, 85, 103, 126, 140, 147, 155, 162, 170, *range(175, 190), 195, 205, 214, 222, 228, 230, 231]
SET = [91, 119, 138]


def preview(skin):
    worst, thumbs = [], []
    for name, start, frames in [("wind", 1, WIND), ("set", 91, SET)]:
        j = load(d / f"{name}.bin")
        gaps = [skin.gap(j[f - start], 1, skin.ball(j[f - start], 1)) for f in frames]
        print(f"{name}: right hand, {len(frames)} held poses, gap {min(gaps):.4f} to {max(gaps):.4f} cm")
        worst += gaps
        # The left-handed mirror (mirror_test.py), at release: the same gap from the left hand.
        rh, lh = d / f"{name}.rh.bin", d / f"{name}.lh.bin"
        if rh.exists() and lh.exists():
            r, l = load(rh)[-61], load(lh)[-61]
            a = skin.gap(r, 1, skin.ball(r, 1))
            b = skin.gap(l, 0, skin.ball(l, 0))
            ta, tb = skin.thumb(r, 1, skin.ball(r, 1)), skin.thumb(l, 0, skin.ball(l, 0))
            print(f"{name}: release, right hand {a:.4f} cm (thumb {ta:.4f}), left-handed mirror {b:.4f} cm (thumb {tb:.4f})")
            worst += [a, b]
            thumbs += [ta, tb]
    return worst, thumbs


if __name__ == "__main__":
    skin = Skin()
    if len(sys.argv) > 1:
        j = load(sys.argv[1])
        for i, pose in enumerate(j):
            print(i, f"{skin.gap(pose, 1, skin.ball(pose, 1)):.4f}")
        sys.exit()
    gaps, thumbs = preview(skin)
    ok = HELD[0] < min(gaps) and max(gaps) < HELD[1] and len(thumbs) > 0 and max(thumbs) < THUMB
    print("PASS ball held" if ok else "FAIL ball held", f"(hand {HELD[0]} to {HELD[1]} cm, thumb under {THUMB} cm)")
    sys.exit(0 if ok else 1)
