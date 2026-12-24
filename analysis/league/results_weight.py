#!/usr/bin/env python3
"""How far do a player's results differ from what his exact grades promise?

Reads the rows of `sim/crates/bb_league/examples/results_weight.rs`: one season of one
league played several times, the same players with the same grades and other luck.

A player's difference (his results less what his grades promise) has two parts. Luck is new
in every copy. The rest comes back in every copy. So the mean product of one player's
differences in two copies is the variance of the part that comes back, with no luck in it.
Club-mates share a park and a defense: the part that a whole club has is taken out.

    python3 analysis/league/results_weight.py rows.csv [more.csv ...]
"""
import csv
import random
import sys
from collections import defaultdict

FULL = {"hitters": 650.0, "starters": 600.0, "relievers": 600.0}


def group(role):
    return {"SP": "starters", "RP": "relievers"}.get(role, "hitters")


def runs(r):
    """Runs above average as `League::stat_evidence` counts them."""
    if r["role"] in ("SP", "RP"):
        return 0.5 * (float(r["by_runs"]) + float(r["by_fip"]))
    return float(r["batting"]) + float(r["running"]) + float(r["fielding"])


def load(paths):
    rows = []
    for league, path in enumerate(paths):
        for r in csv.DictReader(open(path)):
            rows.append({"league": league, "copy": (league, int(r["copy"])), "id": (league, r["player"]),
                         "club": (league, r["club"]), "role": r["role"], "group": group(r["role"]),
                         "x": float(r["value"]), "n": float(r["n"]), "y": runs(r) / float(r["n"]),
                         "noise": float(r["noise"])})
    return rows


def center(rows, key, field, into):
    """Take the mean of `field`, by playing time, out of each group of rows."""
    total = defaultdict(lambda: [0.0, 0.0])
    for r in rows:
        total[key(r)][0] += r["n"] * r[field]
        total[key(r)][1] += r["n"]
    for r in rows:
        a, b = total[key(r)]
        r[into] = r[field] - a / b


def returning(by, least):
    """Sum of weight x product and of weight, over every pair of copies of one player."""
    top = bottom = 0.0
    for rs in by.values():
        for i, a in enumerate(rs):
            for b in rs[:i]:
                if min(a["n"], b["n"]) >= least:
                    w = a["n"] * b["n"] / (a["n"] + b["n"])
                    top += w * a["d"] * b["d"]
                    bottom += w
    return top, bottom


def measure(rows, name, least, club):
    full = FULL[name]
    rows = [dict(r) for r in rows if r["group"] == name]
    center(rows, lambda r: (r["copy"], r["role"]), "y", "dy")
    center(rows, lambda r: (r["copy"], r["role"]), "x", "dx")
    slope = sum(r["n"] * r["dx"] * r["dy"] for r in rows) / sum(r["n"] * r["dx"] ** 2 for r in rows)
    per_run = max(slope, 1 / full)
    share = slope / per_run
    for r in rows:
        r["d"] = (r["dy"] - slope * r["dx"]) / per_run
    if club:
        center(rows, lambda r: (r["copy"], r["club"]), "d", "d")
    by = defaultdict(list)
    for r in rows:
        by[r["id"]].append(r)
    top, bottom = returning(by, least)
    var = top / bottom if bottom else float("nan")
    # The error of that: players drawn again.
    parts = [returning({k: v}, least) for k, v in by.items()]
    parts = [p for p in parts if p[1] > 0]
    rng = random.Random(1)
    draws = []
    for _ in range(400):
        pick = [parts[rng.randrange(len(parts))] for _ in parts]
        draws.append(sum(p[0] for p in pick) / sum(p[1] for p in pick))
    mean = sum(draws) / len(draws)
    error = (sum((d - mean) ** 2 for d in draws) / len(draws)) ** 0.5
    # Luck: what is left of the spread, against what the formula takes it to be.
    regular = [r for r in rows if r["n"] >= least]
    left = sum(r["n"] * (r["d"] ** 2 - var) for r in regular)
    said = sum(r["n"] * r["noise"] / per_run**2 for r in regular)
    unit = sum(r["noise"] * r["n"] ** 2 for r in regular) / sum(r["n"] for r in regular) / per_run**2 / full
    print(f"{name:10} {'club out' if club else 'all':8} players {len(parts):4}  runs per Value run {slope * full:5.2f}  "
          f"comes back: variance {var / share**2:6.1f} +- {error / share**2:4.1f}, sd {max(var, 0) ** 0.5 / share:4.2f}  "
          f"luck in a full season: variance {unit:6.1f} (measured / formula {left / said:4.2f})")
    return var / share**2, error / share**2


def main():
    rows = load(sys.argv[1:])
    copies = len({r["copy"] for r in rows})
    print(f"{copies} seasons of {len({r['league'] for r in rows})} league(s)")
    for club in (False, True):
        for name, least in (("hitters", 200), ("starters", 200), ("relievers", 60)):
            measure(rows, name, least, club)


if __name__ == "__main__":
    main()
