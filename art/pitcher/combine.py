import sys, numpy as np


def merge(full=False, kit=True):
    m = np.load("mesh.npz" if full else "athlete.npz")
    v = m["v"]
    f = m["f"]
    if not kit:
        return v, f
    g = np.load("broad-kit.npz" if full else "kit.npz")
    x, y, z = v[:, :3].T
    covered = (
        (z < 1.56)
        & (abs(x) < 0.31)
        & ((abs(x) < 0.224) | ((abs(x) - 0.198) * 0.68 + (1.51 - z) * 0.733 < 0.09))
        & (v[:, 7] == 0)
    )
    covered |= (z < 0.75) & (v[:, 7] == 0)
    f = f[~covered[f].all(1)]
    return np.vstack([v, g["v"]]), np.vstack([f, len(v) + g["f"]])


if __name__ == "__main__":
    v, f = merge("b" in sys.argv, "n" not in sys.argv)
    np.savez("show.npz", v=v, f=f)
