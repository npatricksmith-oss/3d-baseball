import numpy as np

verts = []
group = {}
joints = {}
for line in open("body.obj"):
    if line.startswith("v "):
        verts.append(list(map(float, line.split()[1:])))
    if line.startswith("g "):
        n = line.split()[1]
        group[n] = []
    if line.startswith("f "):
        group[n].append([int(i.split("/")[0]) - 1 for i in line.split()[1:]])
vs = np.array(verts)


def morph(target, amt):
    for line in open(target + ".target"):
        if line.startswith("#") or not line.strip():
            continue
        idx, *ps = line.split()
        vs[int(idx)] += np.array(ps, dtype=float) * amt


morph("male", 0.62)
morph("second", 0.38)
for k in group:
    if "joint" in k:
        joints[k] = vs[np.unique(group[k])].mean(axis=0)
