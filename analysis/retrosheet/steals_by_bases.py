"""Steals of second and third by the bases taken and the outs, from Retrosheet.

Usage: python3 steals_by_bases.py <dir with *.EVA/*.EVN>...
For each state: pitches, pitches on which a runner went, and steals (SB), caught (CS, runners
picked off on the way left out), indifference (DI) and steals of home, all and for each team-game.
"""
import collections
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from manager_habits import games, moves  # noqa: E402

PITCH = set("SFTOLRXYBCHIPVKMQ")
EVENTS = ("SB2", "CS2", "SB3", "CS3", "SBH", "CSH", "DI")


def main():
    n = collections.Counter()
    sides = 0
    for path in sys.argv[1:]:
        for game in games(path):
            half, bases, outs = None, {}, 0
            sides += 2
            for x in game:
                if x[0] == "radj":
                    bases[int(x[2])] = True
                if x[0] != "play":
                    continue
                if (x[1], x[2]) != half:
                    half, outs = (x[1], x[2]), 0
                    bases = {2: True} if int(x[1]) > 9 else {}
                if x[6] == "NP":
                    continue
                _, res = moves(x[6])
                state = "".join(str(b) if bases.get(b) else "-" for b in (1, 2, 3)), outs
                going = False
                for i, p in enumerate(x[5]):
                    if p == ">":
                        going = True
                    elif p in PITCH:
                        if i > x[5].rfind("."):
                            n[state, "pitches"] += 1
                            n[state, "goes"] += going
                        going = False
                for event in EVENTS:
                    n[state, event] += len(re.findall(rf"(?<!PO){event}", x[6].split(".")[0]))
                after = {}
                for b in (0, 1, 2, 3):
                    if b and not bases.get(b):
                        continue
                    to = res.get(b, b)
                    if to is None:
                        outs += 1
                    elif to and to != 4:
                        after[to] = True
                bases = after
    print(f"{sides} team-games")
    print("bases outs  pitches   goes " + "".join(f"{e:>14}" for e in EVENTS))
    for on in ("1--", "12-", "-2-", "1-3", "123"):
        for outs in range(3):
            c = {k: n[(on, outs), k] for k in ("pitches", "goes", *EVENTS)}
            cells = "".join(f"{c[e]:>6} ({c[e] / sides:.3f})" for e in EVENTS)
            print(f"{on}   {outs}  {c['pitches']:>8} {100 * c['goes'] / c['pitches']:>5.1f}% {cells}")


if __name__ == "__main__":
    main()
