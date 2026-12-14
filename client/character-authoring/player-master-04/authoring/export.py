from form import *


def pos(p):
    return np.round(p[..., [0, 2, 1]] * [1, -1, 1], 4)


uv = []
idx = []
for l in open("body.obj"):
    if l.startswith("vt "):
        uv.append(list(map(float, l.split()[1:3])))
    if l.startswith("f ") and len(idx) < len(faces):
        idx.append([int(w.split("/")[1]) - 1 for w in l.split()[1:]])
assert len(idx) == len(faces)
root = apply(0, 0)[:N]
muscle = apply(1, 0)[:N] - root
fat = apply(0, 1)[:N] - root
# Ease inward expansion at the adductors while preserving lateral volume.
atten = 1 - 0.39 * smooth((55 - abs(root[:, 0])) / 45) * smooth((900 - root[:, 1]) / 60) * smooth(
    (root[:, 1] - 620) / 100
)
for d in (muscle, fat):
    d[:, 0] *= atten
# Compensate for Catmull-Clark shrinkage at the soles and crown.
root[:, 1] += 0.94 * smooth((root[:, 1] - 1810) / 60) - 0.78 * smooth((70 - root[:, 1]) / 60)
guides = {}
for side in "lr":
    for k, p in names.items():
        if k.startswith("joint-" + side + "-"):
            label = k[8:]
            if label in [
                "clavicle",
                "shoulder",
                "elbow",
                "hand",
                "ankle",
                "upper-leg",
                "knee",
                "foot-1",
                "eye",
            ] or label.startswith(("finger-", "toe-")):
                name = {
                    "upper-leg": "thigh",
                    "knee": "calf",
                    "shoulder": "upperarm",
                    "elbow": "lowerarm",
                    "hand": "hand",
                    "ankle": "foot",
                    "foot-1": "ball",
                }.get(label, label)
                if label.startswith("finger-"):
                    _, i, n = label.split("-")
                    name = (
                        ["thumb", "index", "middle", "ring", "pinky"][int(i) - 1]
                        + "_"
                        + ("tip" if n == "4" else "0" + n)
                    )
                if label in ["shoulder", "elbow", "hand", "upper-leg", "knee", "ankle"]:
                    p = dict(
                        zip(
                            ["shoulder", "elbow", "hand", "upper-leg", "knee", "ankle"],
                            [shoulder, elbow, wrist, [106, 976, -4], [144, 528, 33], [185, 77, 20]],
                        )
                    )[label]
                    p = np.array(p) * ([1, 1, 1] if side == "l" else [-1, 1, 1])
                guides[name + "_" + side] = pos(np.array(p)).tolist()
    guides["ball_" + side] = [189 if side == "l" else -189, -171, 30]
# Recess distal end markers from the smoothed skin.
for key, point in list(guides.items()):
    stem, side = key.rsplit("_", 1)
    if stem.endswith("_tip"):
        prev = stem[:-3] + "03"
    elif stem == "toe-1-3" or (stem.startswith("toe-") and stem.endswith("-4")):
        prev = stem[:-1] + str(int(stem[-1]) - 1)
    else:
        continue
    guides[key] = (point + 4 * unit(np.array(guides[prev + "_" + side]) - point)).round(4).tolist()
for name, y, z in [
    ("pelvis", 976, -4),
    ("spine_01", 1065, -20),
    ("spine_02", 1160, -23),
    ("spine_03", 1260, -18),
    ("spine_04", 1370, -22),
    ("spine_05", 1480, -14),
    ("neck_01", 1580, 10),
    ("neck_02", 1640, 23),
    ("head", 1727, 46),
]:
    guides[name] = [0, -z, y]
json.dump(
    dict(
        points=pos(root).tolist(),
        muscle=pos(muscle).tolist(),
        adiposity=pos(fat).tolist(),
        faces=faces.tolist(),
        uv=np.array(uv)[idx].round(6).tolist(),
        guides=guides,
    ),
    open("player.json", "w"),
    separators=(",", ":"),
)
print(len(guides))
checks(root + 0.52 * muscle + 0.32 * fat)
