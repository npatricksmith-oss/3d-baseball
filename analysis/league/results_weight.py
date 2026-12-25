#!/usr/bin/env python3
"""How far do a player's results differ from what his exact grades promise?

Reads the rows of `sim/crates/bb_league/examples/results_weight.rs`: the start of one
season of one league played several times, the same players with the same grades and other luck.

A player's difference (his results less what his grades promise) has two parts. Luck is new
in every copy. The rest comes back in every copy. So the mean product of one player's
differences in two copies is the variance of the part that comes back, with no luck in it.
Club-mates share a park and a defense, which are not the player's own: the mean product of
two club-mates' differences in two copies is that shared part, and it is taken off.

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
    return float(r["batting"]) + float(r["running"]) + float(r["fielding"]) + float(r["throwing"])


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


def products(rows, least):
    """The mean product of the differences in two copies, weighed by playing time: of one
    player with himself, and of two club-mates."""
    own = [0.0, 0.0, 0.0]
    mates = [0.0, 0.0, 0.0]
    clubs = defaultdict(list)
    for r in rows:
        if r["n"] >= least:
            clubs[r["club"]].append(r)
    for rs in clubs.values():
        for i, a in enumerate(rs):
            for b in rs[:i]:
                if a["copy"] != b["copy"]:
                    w = a["n"] * b["n"] / (a["n"] + b["n"])
                    part = own if a["id"] == b["id"] else mates
                    part[0] += w * a["d"] * b["d"]
                    part[1] += w
                    part[2] += w * w / (a["n"] * b["n"])
    return own, mates


def measure(rows, name, least):
    full = FULL[name]
    rows = [dict(r) for r in rows if r["group"] == name]
    center(rows, lambda r: (r["copy"], r["role"]), "y", "dy")
    center(rows, lambda r: (r["copy"], r["role"]), "x", "dx")
    slope = sum(r["n"] * r["dx"] * r["dy"] for r in rows) / sum(r["n"] * r["dx"] ** 2 for r in rows)
    per_run = max(slope, 1 / full)
    share = slope / per_run
    for r in rows:
        r["d"] = (r["dy"] - slope * r["dx"]) / per_run
    # Each club's sums, so that the error can come from drawing the clubs again.
    by = defaultdict(list)
    for r in rows:
        by[r["club"]].append(r)
    parts = [products(rs, least) for rs in by.values()]

    def answer(parts):
        own, mates = [[sum(p[k][j] for p in parts) for j in (0, 1)] for k in (0, 1)]
        shared = mates[0] / mates[1] if mates[1] else 0.0
        return (own[0] / own[1] - shared) / share**2, shared / share**2

    var, shared = answer(parts)
    rng = random.Random(1)
    draws = [answer([rng.choice(parts) for _ in parts])[0] for _ in range(1000)]
    mean = sum(draws) / len(draws)
    error = (sum((d - mean) ** 2 for d in draws) / len(draws)) ** 0.5
    # Luck: what is left of the spread, against what the formula takes it to be.
    regular = [r for r in rows if r["n"] >= least]
    left = sum(r["n"] * (r["d"] ** 2 - (var + shared) * share**2) for r in regular)
    said = sum(r["n"] * r["noise"] / per_run**2 for r in regular)
    unit = sum(r["noise"] * r["n"] ** 2 for r in regular) / sum(r["n"] for r in regular) / per_run**2 / full
    print(f"{name:9} {len({r['id'] for r in regular}):4} players, {slope * full:5.2f} runs for a Value run, "
          f"his own part: variance {var:5.1f} +- {error:4.1f} (sd {max(var, 0) ** 0.5:4.2f}), his club's {shared:4.1f}; "
          f"luck in a full season {unit:5.1f} (measured / formula {left / said:4.2f})")
    # The error that luck alone gives: the weight of this group when groups are put together.
    # (The error above follows the result by chance, so it would favor small results.)
    luck = unit * full / share**2 * sum(p[0][2] for p in parts) ** 0.5 / sum(p[0][1] for p in parts)
    return var, error, luck


def main():
    rows = load(sys.argv[1:])
    copies = len({r["copy"] for r in rows})
    print(f"{copies} seasons of {len({r['league'] for r in rows})} league(s)")
    found = [measure(rows, *g) for g in (("hitters", 50), ("starters", 50), ("relievers", 20))]
    weight = [1 / luck**2 for _, _, luck in found]
    var = sum(w * v for w, (v, _, _) in zip(weight, found)) / sum(weight)
    error = sum((w * e) ** 2 for w, (_, e, _) in zip(weight, found)) ** 0.5 / sum(weight)
    low, high = (max(var + k * error, 0) ** 0.5 for k in (-1, 1))
    print(f"together: variance {var:.1f} +- {error:.1f}, model_sd {max(var, 0) ** 0.5:.1f} ({low:.1f} to {high:.1f})")


if __name__ == "__main__":
    main()
