"""Repeatable checks for the review clips and the client rig contract.

    python3 audit.py                 # the preview (out/pitcher/wind.bin, set.bin from sample.py)
    python3 audit.py --game LOG...   # what the game drew: a -BbBasePitcher -BbPitchStrip log

The game and the preview pose BASE 05 with the same code (BbBaseRetarget.inl: DeliveryHands,
Mirror, Retarget, GripOffset). --game reads the joints the game set on the skin and the ball
where it drew it, then skins the mesh here (grip.py) and checks the ball in the fingers.
"""

import sys
import numpy as np, re
from pathlib import Path
from scipy.spatial.transform import Rotation

d = Path("../../out/pitcher")
m = np.load(d / "skin.npz")
B = m["bind"]
idx = m["ids"]
w = m["w"]
v = m["v"]
f = m["f"]
src = Path("../../client/Source/BaseballClient/BbBasePitcher.cpp").read_text()
assert re.findall(r'TEXT\("([a-z_0-9]+)"\)', src.split("static_assert")[0]) == m["names"].tolist()
assert abs(w.sum(1) - 1).max() < 1e-6 and w.min() >= 0
assert (idx[v[:, 2] > 1.68, 0] == 9).all() and (w[v[:, 2] > 1.68, 0] == 1).all()
belt = (v[:, 2] > 1.014) & (v[:, 2] < 1.069) & (abs(v[:, 0]) < 0.25)
assert (idx[belt, 0] == 1).all() and (w[belt, 0] == 1).all()
print("Cap and belt rigid. Normalized weights and engine names OK.")
# Match all coincident vertices across the torso/sleeve material boundary.
a, b = [np.flatnonzero(v[:, 7] == k) for k in (9, 10)]
from scipy.spatial import cKDTree

dist, nearest = cKDTree(v[b, :3]).query(v[a, :3])
pair = dist < 0.000001
u = a[pair]
s = b[nearest[pair]]
assert len(u) > 50


def dense(k):
    x = np.zeros((len(k), len(B)))
    np.put_along_axis(x, idx[k], w[k], axis=1)
    return x


assert np.max(abs(dense(s) - dense(u))) < 1e-4
print(len(u), "coincident seam vertices verified")
# A forearm must not inherit any torso transforms during the windup.
for sign, b in [(1, 10), (-1, 22)]:
    region = (v[:, 7] == 0) & (sign * v[:, 0] > 0.33) & (v[:, 2] < 1.32) & (v[:, 2] > 1.10)
    assert region.sum() > 100
    assert np.isin(idx[region][w[region] > 0], [b + 1, b + 2, b + 3, b + 7]).all()
print("PASS forearms isolated from spine")

# The front of the jaw must be rigid all the way down to the point of
# the chin. A cap-only check missed the single row stretched by the neck.
x, y, z = (v[:, :3] * [100, -100, 100]).T
jaw = (v[:, 7] == 0) & (y >= 12) & (z >= 164) & (z < 168)
assert jaw.sum() > 100 and (idx[jaw, 0] == 9).all() and (w[jaw, 0] == 1).all()
print(f"PASS chin, {jaw.sum()} rigid vertices")


def dot(a, b):
    return (a * b).sum(axis=-1)


def unit(a):
    return a / np.linalg.norm(a, axis=-1, keepdims=True)


def angle(a, b):
    return np.degrees(np.arccos(np.clip(dot(unit(a), unit(b)), -1, 1)))


def motion_checks(name, j, rot):
    pos = j[:, :, :3]
    t = np.arange(61 - len(j), 61)
    neck = angle(rot[:, 9, :, 1], rot[:, 6, :, 1])
    assert neck.max() < 85

    # Express the elbow plane in chest space. Transport forward from
    # the hanging arm to get a reference independent of trunk rotation.
    def segment(k):
        return unit(np.einsum("nji,nj->ni", rot[:, 6], pos[:, k + 1] - pos[:, k]))

    upper, fore = segment(23), segment(24)
    reference = [0, 1, 0] - (upper - [0, 0, 1]) * upper[:, 1:2] / (1 - upper[:, 2:3])
    external = np.degrees(np.arctan2(-dot(np.cross(reference, fore), upper), dot(reference, fore)))
    bend = angle(upper, fore)
    circle = (t >= -41) & (t <= -17)
    turn = np.diff(external[circle])
    assert turn.min() > 0 and turn.max() < 12 and bend[circle].min() > 25
    assert 75 < bend[t == -17].item() < 105 and 20 < bend[t == 0].item() < 45
    assert -7 <= t[external.argmax()] <= -2 and external.max() < 175
    assert np.linalg.norm(np.diff(pos[(t >= -46) & (t <= -17), 24], axis=0), axis=1).max() < 7
    for wrist in (13, 25):
        fingers = rot[:, wrist] @ (B[wrist + 6] - B[wrist])
        assert angle(fingers, pos[:, wrist] - pos[:, wrist - 1]).max() < 65
    # At 100 Hz, one cm per sample equals one metre per second. Check
    # the held ball, before the illustrative flight takes over.
    ball = np.load(d / "gear.npz")[name][:, 1, :, 3] * 100
    velocity = ball[-61] - ball[-62]
    assert velocity[1] > 32 and np.linalg.norm(velocity[[0, 2]]) < 8
    print(
        name,
        "peak neck turn",
        round(neck.max(), 2),
        "arm rotation at plant",
        round(external[t == -17].item(), 1),
        "release m/s",
        velocity.round(2),
    )
    # Test against the actual 1-in-12 review mound and the cleat hull.
    with (d / "soles.txt").open() as file:
        for foot in (16, 28):
            points = np.loadtxt(file, max_rows=int(file.readline()))
            world = np.einsum("nij,kj->nki", rot[:, foot], points) + pos[:, foot, None]
            gap = (world[:, :, 2] + np.maximum(0, world[:, :, 1] - 15) / 12).min(1)
            supported = (t >= -17) & (t <= 20) if foot == 16 else t <= 0
            assert gap.min() > -0.01 and abs(gap[supported]).max() < 0.1
    print(name, "PASS arm circle, release and planted cleats")


GAME = sys.argv[2:] if sys.argv[1:2] == ["--game"] else None


def game_checks(log):
    """The joints and the held ball as the game drew them through one pitch strip."""
    from grip import Skin, HELD, THUMB

    skin = Skin()
    text = Path(log).read_text(errors="replace")
    bind = re.search(r"BB_BASE05 bind ([^\n]+)", text)
    start = re.search(r"BB_PITCHSTRIP start play=\d+ left=(\d)", text)
    assert bind and start, (log, "no BASE 05 pitch strip: run with -BbBasePitcher -BbPitchStrip")
    # The game's bind is the preview's, so skinning its joints here is what it draws.
    bind = np.array(bind.group(1).split(), float).reshape(34, 3)
    assert abs(bind - B).max() < 0.01, ("game bind differs from bind.txt", abs(bind - B).max())
    lefty = int(start.group(1))
    poses = {}
    pattern = r"BB_BASE05 pose t=(\S+) left=(\d) shown=(\S+) ball=(\S+) old_grip=(\S+) j=([^\n]+)"
    for found in re.finditer(pattern, text[start.start() :]):
        t, left, shown, ball, old, joints = found.groups()
        poses[float(t)] = (int(left), float(shown), ball, old, np.array(joints.split(), float).reshape(34, 7))
    times = sorted(poses)
    assert len(times) > 150 and times[0] < -1 and times[-1] > 0.5, (log, "strip incomplete", len(times))
    j = np.array([poses[t][4] for t in times])
    assert np.isfinite(j).all() and abs(np.linalg.norm(j[:, :, 3:], axis=2) - 1).max() < 1e-4
    assert all(poses[t][0] == lefty for t in times), "handedness changed in the strip"
    side = 0 if lefty else 1
    held = [t for t in times if poses[t][2] != "none" and poses[t][1] > 0.99]
    released = [t for t in times if t >= 0 and poses[t][2] == "none"]
    last = max(t for t in held if t < 0)
    assert -0.03 <= last and released and min(released) <= 0.01, ("the ball not in hand up to release", last)

    def ball(t, key=2):
        return np.array(poses[t][key].split(","), float)

    # From the hands' break to release (verify_reload.py's held tolerance; the thumb wraps it).
    gaps = [skin.gap(poses[t][4], side, ball(t)) for t in held if t >= -0.46]
    thumb = skin.thumb(poses[last][4], side, ball(last))
    jump = np.linalg.norm(ball(last) - ball(last, 3))
    hand = "left" if lefty else "right"
    print(
        f"game {hand}-handed: {len(times)} poses, ball held {len(gaps)} from the break; "
        f"gap {min(gaps):.3f} to {max(gaps):.3f} cm, thumb at release {thumb:.3f} cm; "
        f"{jump:.1f} cm from the old figure's grip"
    )
    assert HELD[0] < min(gaps) and max(gaps) < HELD[1], "ball not in the fingers"
    assert thumb < THUMB, "thumb off the ball at release"
    print(f"game {hand}-handed PASS ball in the fingers to release")


if GAME:
    for log in GAME:
        game_checks(log)
    sys.exit()

for name, n in [("wind", 291), ("set", 201)]:
    j = np.fromfile(d / (name + ".bin")).reshape(n, len(B), 7)
    assert np.isfinite(j).all() and np.max(abs(np.linalg.norm(j[:, :, 3:], axis=2) - 1)) < 1e-6
    print(name, len(j))
    r = Rotation.from_quat(j[:, :, 3:].reshape(-1, 4)).as_matrix().reshape(n, len(B), 3, 3)
    assert np.allclose(j[:, [17, 18, 29, 30], :3], j[:, [12, 15, 24, 27], :3])
    turns = 2 * np.rad2deg(np.arccos(np.clip(abs((j[1:, :, 3:] * j[:-1, :, 3:]).sum(2)), 0, 1)))
    assert turns.max() < 60 and turns[:, [16, 28]].max() < 13
    print("peak degrees per 10 ms, all / shoes", turns.max(), turns[:, [16, 28]].max())
    for p in [11, 14, 23, 26]:
        for k in range(p, p + 2):
            length = np.linalg.norm(B[k + 1] - B[k])
            assert abs(np.linalg.norm(j[:, k + 1, :3] - j[:, k, :3], axis=1) - length).max() < 0.001
    # Average stride-foot travel between plant and initial recovery
    print("front ankle drift cm", np.linalg.norm(j[-78:-40, 16, :3] - j[-78, 16, :3], axis=1).max())
    assert np.linalg.norm(j[-78:-40, 16, :3] - j[-78, 16, :3], axis=1).max() < 0.01
    motion_checks(name, j, r)
