#!/usr/bin/env python3
"""What is ten grade points of each skill worth, in runs a season?

Reads the rows of `sim/crates/bb_league/examples/results_weight.rs` (players with their exact
grades and what they did) and fits the weights of `ValueModel::first`
(sim/crates/bb_league/src/value.rs) by least squares:

- the bat: batting runs for 650 plate appearances, the clubs' parks taken out;
- the legs: stolen-base runs for 650 plate appearances;
- the glove, for each position: range runs (for a catcher, the steals against him too) for
  the balls in play that a regular sees in a season;
- pitchers: runs kept off the board for 600 outs, starters and relievers apart.

Give one file for each league. With two or more, the fit to the other leagues is also tried on
each league in turn, against the weights in use before and against a fit to that league alone.

    python3 analysis/league/value_weights.py league1.csv league2.csv ...
"""
import csv
import sys

import numpy as np

FULL_PA, FULL_OUTS = 650.0, 600.0
BAT = ["BatSpeed", "Vision", "Timing", "Discipline", "BatControl", "QuickHands", "SpinRecognition",
       "Adjustability", "Speed", "Acceleration"]
LEGS = ["Speed", "Acceleration", "JumpRead"]
RANGE = ["Speed", "Acceleration", "Agility", "Reaction", "Hands", "ReadSkill", "Anticipation",
         "ArmStrength", "ArmAccuracy", "Transfer"]
THROW = ["ArmStrength", "ArmAccuracy", "Transfer"]
MOUND = ["ArmSpeed", "Command", "SpinCapacity", "Extension", "DeliveryTime"]
FIELD = ["C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"]
POSITION = {"C": 2, "1B": 3, "2B": 4, "3B": 5, "SS": 6, "LF": 7, "CF": 8, "RF": 9}
GLOVES = [("C",), ("1B",), ("2B", "3B", "SS"), ("LF", "CF", "RF")]
# The skills that count: those the fit to all leagues tells from nothing.
KEEP = {
    "bat": BAT,
    "legs": LEGS,
    ("C",): ["Speed", "Acceleration"],
    ("1B",): ["Speed", "Acceleration", "Agility", "Reaction"],
    ("2B", "3B", "SS"): ["Speed", "Acceleration", "Reaction", "ReadSkill", "Transfer"],
    ("LF", "CF", "RF"): ["Speed", "Acceleration", "Agility", "Reaction", "Hands", "ReadSkill", "ArmStrength"],
    "mound": ["ArmSpeed", "Command", "SpinCapacity", "Extension"],
}
# The weights in use until 2026-12-25.
HITTER = {"BatSpeed": 7.0, "Vision": 6.0, "Timing": 3.0, "Discipline": 3.0, "BatControl": 2.0,
          "QuickHands": 1.5, "SpinRecognition": 1.0, "Adjustability": 1.0, "Speed": 2.0, "Reaction": 1.0,
          "Hands": 1.0, "ReadSkill": 1.0, "ArmStrength": 1.0, "Agility": 0.5, "Acceleration": 0.5}
PITCHER = {"ArmSpeed": 9.0, "Command": 9.0, "SpinCapacity": 2.0, "Extension": 1.5}
BEFORE = {role: HITTER for role in FIELD} | {"SP": PITCHER, "RP": PITCHER}


def load(path, league):
    rows = []
    for r in csv.DictReader(open(path)):
        r = {k: v if k == "role" else float(v) for k, v in r.items()}
        r["league"] = league
        r["g_Discipline"] = min(r["g_Discipline"], 50.0)
        rows.append(r)
    return rows


def grades(rows, names):
    return np.array([[(r["g_" + n] - 50.0) / 10.0 for n in names] for r in rows])


def fit(x, y, w, groups):
    """Weighted least squares with a level for each group. Returns the slopes, their standard
    errors and each group's level."""
    names = sorted(set(groups))
    d = np.array([[float(g == n) for n in names] for g in groups])
    a = np.hstack([x, d])
    s = np.sqrt(w)[:, None]
    inverse = np.linalg.pinv((a * s).T @ (a * s))
    b = inverse @ ((a * s).T @ (y * s[:, 0]))
    left = (y - a @ b) * s[:, 0]
    # Errors that allow for unequal noise.
    meat = (a * s * left[:, None]).T @ (a * s * left[:, None])
    error = np.sqrt(np.diag(inverse @ meat @ inverse))
    k = x.shape[1]
    return b[:k], error[:k], dict(zip(names, b[k:]))


def bat(rows):
    rs = [r for r in rows if r["role"] in POSITION and r["n"] > 0]
    y = np.array([r["batting"] / r["n"] * FULL_PA for r in rs])
    return rs, BAT, y, np.array([r["n"] for r in rs]), [(r["league"], r["club"]) for r in rs]


def legs(rows):
    rs, _, _, w, _ = bat(rows)
    y = np.array([r["running"] / r["n"] * FULL_PA for r in rs])
    return rs, LEGS, y, w, [r["league"] for r in rs]


def season_bip(rows, role):
    """Balls in play that a regular sees at a position in 650 plate appearances."""
    rs = [r for r in rows if r["role"] == role and r["at"] == POSITION[role]]
    return FULL_PA * sum(r["at_bip"] for r in rs) / max(sum(r["n"] for r in rs), 1.0)


def glove(rows, roles, names=RANGE, what="at_runs"):
    rs = [r for r in rows if r["role"] in roles and r["at"] == POSITION[r["role"]] and r["at_bip"] > 0]
    full = {role: season_bip(rows, role) for role in roles}
    y = np.array([r[what] / r["at_bip"] * full[r["role"]] for r in rs])
    return rs, names, y, np.array([r["at_bip"] for r in rs]), [(r["league"], r["role"]) for r in rs]


def mound(rows, role):
    rs = [r for r in rows if r["role"] == role and r["n"] > 0]
    y = np.array([0.5 * (r["by_runs"] + r["by_fip"]) / r["n"] * FULL_OUTS for r in rs])
    return rs, MOUND, y, np.array([r["n"] for r in rs]), [(r["league"], r["club"]) for r in rs]


def show(title, part):
    rs, names, y, w, groups = part
    b, e, _ = fit(grades(rs, names), y, w, groups)
    print(f"{title} ({len({(r['league'], r['player']) for r in rs})} players)")
    for n, k, s in zip(names, b, e):
        print(f"    {n:16} {k:6.2f} +- {s:4.2f}")


def slopes(part, keep):
    """The fitted runs of the skills that are kept; one below zero counts as nothing."""
    rs, _, y, w, groups = part
    names = list(keep)
    while names:
        b, _, _ = fit(grades(rs, names), y, w, groups)
        if min(b) >= 0:
            return dict(zip(names, b))
        names.remove(names[int(np.argmin(b))])
    return {}


def weights(rows):
    """The weights of each role: {role: {skill: runs for ten grade points}}, and the bat's."""
    at_bat, running = slopes(bat(rows), KEEP["bat"]), slopes(legs(rows), KEEP["legs"])
    found = {}
    for roles in GLOVES:
        gloves = [slopes(glove(rows, roles), KEEP[roles])]
        if roles == ("C",):
            gloves.append(slopes(glove(rows, roles, what="throwing"), THROW))
        for role in roles:
            total = {}
            for part in [at_bat, running] + gloves:
                for n, k in part.items():
                    total[n] = total.get(n, 0.0) + k
            found[role] = total
    for role in ("SP", "RP"):
        found[role] = slopes(mound(rows, role), KEEP["mound"])
    return found, at_bat


def promised(r, found):
    return sum(k * (r["g_" + n] - 50.0) / 10.0 for n, k in found[r["role"]].items())


def results(r):
    """Runs a season above average, as `League::stat_evidence` counts them."""
    if r["role"] in POSITION:
        return (r["batting"] + r["running"] + r["fielding"] + r["throwing"]) / r["n"] * FULL_PA
    return 0.5 * (r["by_runs"] + r["by_fip"]) / r["n"] * FULL_OUTS


def explained(rows, roles, found):
    """How much of the spread between players of one role these weights explain (R squared,
    with one scale for all of them), and that scale: runs on the field for a run of Value."""
    rs = [r for r in rows if r["role"] in roles and r["n"] >= (50 if "RP" not in roles else 20)]
    y, x = np.array([results(r) for r in rs]), np.array([promised(r, found) for r in rs])
    w = np.array([r["n"] for r in rs])
    for key in {(r["league"], r["copy"], r["role"]) for r in rs}:
        at = np.array([(r["league"], r["copy"], r["role"]) == key for r in rs])
        y[at] -= np.average(y[at], weights=w[at])
        x[at] -= np.average(x[at], weights=w[at])
    scale = (w * x * y).sum() / (w * x * x).sum()
    return 1 - (w * (y - scale * x) ** 2).sum() / (w * y * y).sum(), scale


def main():
    leagues = [load(p, i) for i, p in enumerate(sys.argv[1:])]
    rows = [r for l in leagues for r in l]
    show("bat", bat(rows))
    show("legs", legs(rows))
    for role in FIELD:
        print(f"{role}: a regular sees {season_bip(rows, role):.0f} balls in play")
        show(f"glove {role}", glove(rows, [role]))
    show("throwing C", glove(rows, ["C"], THROW, "throwing"))
    show("glove 2B 3B SS", glove(rows, ["2B", "3B", "SS"]))
    show("glove LF CF RF", glove(rows, ["LF", "CF", "RF"]))
    show("mound SP", mound(rows, "SP"))
    show("mound RP", mound(rows, "RP"))
    found, at_bat = weights(rows)
    print("\nWeights:\n  bat", {n: float(round(k, 1)) for n, k in at_bat.items()})
    for role, w in found.items():
        print(f"  {role}", {n: float(round(k, 1)) for n, k in w.items()})
    if len(leagues) > 1:
        print("\nExplained in a league that the weights have not seen (R squared, runs for a Value run):")
        for name, roles in (("hitters", FIELD), ("starters", ["SP"]), ("relievers", ["RP"])):
            for i, league in enumerate(leagues):
                others = weights([r for l in leagues if l is not league for r in l])[0]
                alone = weights(leagues[(i + 1) % len(leagues)])[0]
                print(f"  {name:9} {sys.argv[i + 1]}: ", ", ".join(
                    f"{what} {r2:.2f} ({scale:.2f})" for what, (r2, scale) in (
                        ("before", explained(league, roles, BEFORE)),
                        ("measured in the others", explained(league, roles, others)),
                        ("measured in one other", explained(league, roles, alone)))))


if __name__ == "__main__":
    main()
