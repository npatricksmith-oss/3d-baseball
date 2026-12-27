"""How much of the clubs' strength on paper comes back in runs and wins (#966).

    python3 analysis/league/paper_strength.py games.csv

Reads the rows of the `bb_league` example `paper_strength`. For each arm: the games, side A's
advantage on paper in runs a game, what it really had (one standard error), the share of the
paper that came back, and its share of games won next to what the paper promises (at the
league's runs for a win). Then one run of each part of the paper, over all games together.
"""

import csv
import sys
from math import sqrt

import numpy as np

RUNS_A_WIN = 9.5
PARTS = ("bat", "glove", "sp", "rp")

rows = list(csv.DictReader(open(sys.argv[1])))
paper = np.array([[float(r[f"{p}_a"]) - float(r[f"{p}_b"]) for p in PARTS] for r in rows])
runs = np.array([float(r["runs_a"]) - float(r["runs_b"]) for r in rows])
won = np.array([1.0 if x > 0 else 0.0 for x in runs])
arms = np.array([r["arm"] for r in rows])

print(f"{'arm':14} games  paper   real           share          won            promised")
for arm in dict.fromkeys(arms):
    at = arms == arm
    n, p, d = at.sum(), paper[at].sum(1).mean(), runs[at]
    se, w = d.std(ddof=1) / sqrt(n), won[at].mean()
    print(
        f"{arm:14} {n:5} {p:6.2f} {d.mean():6.2f} ± {se:.2f}  {d.mean() / p:6.2f} ± {se / p:.2f}"
        f"  {w:6.3f} ± {sqrt(w * (1 - w) / n):.3f}  {0.5 + p / RUNS_A_WIN:6.3f}"
    )


def fit(name, at):
    """Runs on the field for one run on paper of each part, with no constant."""
    x, y = paper[at], runs[at]
    use = [i for i in range(4) if np.abs(x[:, i]).max() > 1e-9]
    x = x[:, use]
    b, *_ = np.linalg.lstsq(x, y, rcond=None)
    left = y - x @ b
    se = np.sqrt(np.diag(np.linalg.inv(x.T @ x)) * (left @ left) / (len(y) - len(use)))
    print(name, "  ".join(f"{PARTS[i]} {v:.2f} ± {s:.2f}" for i, v, s in zip(use, b, se)))


clubs = np.isin(arms, ("strong-weak", "strong-middle", "middle-weak"))
if clubs.any():
    fit("real clubs:  ", clubs)
fit("all games:   ", np.ones(len(rows), bool))
