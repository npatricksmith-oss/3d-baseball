"""What the runner on third does on a ground ball to an infielder, 0-1 out (issues #490, #910).

Usage: python3 -I third_on_grounders.py <dir with *.EVA/*.EVN>
Event files: Chadwick mirror, raw.githubusercontent.com/chadwickbureau/retrosheet/master/seasons/2024/.

By the men on base, the outs and the fielder who first has the ball: how often he scores, stays,
is put out at home, or is put out going back. Bunts are left out. The same counts as
`sim/crates/bb_league/examples/third_on_grounders.rs`.
"""
import collections
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from manager_habits import games, moves  # noqa: E402

ENDS = ["scores", "stays", "out at home", "out at third"]


def main():
    n, sides = collections.Counter(), 0
    for folder in sys.argv[1:]:
        for game in games(folder):
            sides += 2
            key, bases, outs, score = None, {}, 0, [0, 0]
            for x in game:
                if x[0] == "radj":
                    bases[int(x[2])] = True
                if x[0] != "play" or x[6] == "NP":
                    continue
                inning, side = int(x[1]), int(x[2])
                if (inning, side) != key:
                    key, outs, bases = (inning, side), 0, {2: True} if inning > 9 else {}
                head, res = moves(x[6])
                basic, _, adv = x[6].partition(".")
                mods = basic.split("/")[1:]
                # A fielder's choice names nobody: the throw does (`FC/G56.3XH(52)`), or the area.
                first = (re.search(r"\d", head) or re.search(r"X[23H]\((\d)", adv)
                         or re.search(r"\d", basic))
                first = first and int(first[first.lastindex or 0])
                on = "".join(str(b) if bases.get(b) else "-" for b in (1, 2, 3))
                ground = any(re.match(r"G|FG", m) for m in mods) and not any(
                    m.startswith(("BG", "SH", "BP")) for m in mods)
                if on[2] == "3" and outs < 2 and ground and first and 0 in res and first < 7:
                    to = res.get(3, 3)
                    if to is None:
                        end = "out at third" if re.search(r"3X3", adv) else "out at home"
                    else:
                        end = "scores" if to == 4 else "stays"
                    late = "late" if inning >= 7 and abs(score[0] - score[1]) <= 1 else "other"
                    for k in (f"{on} {outs} out", f"{on} by {first}", f"{on} {late}", f"{on} all"):
                        n[k, end] += 1
                after = {}
                for b in (0, 1, 2, 3):
                    if b and not bases.get(b):
                        continue
                    to = res.get(b, b)
                    if to is None:
                        outs += 1
                    elif to == 4:
                        score[side] += 1
                    elif to:
                        after[to] = True
                bases = after
    print(f"{sides} team-games; balls in 100 games, then the share of each end in percent")
    for k in sorted({k for k, _ in n}):
        of = sum(n[k, e] for e in ENDS)
        print(f"{k:16}{200 * of / sides:7.1f}  " + "  ".join(f"{e} {100 * n[k, e] / of:4.1f}" for e in ENDS)
              + f"  ({of})")


if __name__ == "__main__":
    main()
