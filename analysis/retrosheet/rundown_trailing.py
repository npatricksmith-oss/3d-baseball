"""What the other runners do while a runner is run down on a ball in play (issue #134).

Usage: python3 -I rundown_trailing.py [-v] <dir with *.EVA/*.EVN> [more dirs]
Event files: Chadwick mirror, raw.githubusercontent.com/chadwickbureau/retrosheet/master/seasons/<year>/.
A rundown out: a fielder is named twice in a runner's putout sequence. One that the man with the
ball ends himself, or after one throw, does not show. Trailing runner: on the bases behind the
man put out (the batter counts, unless he is out on the play). Two outs before the play are kept
apart: the out ends the inning, and nothing is written about the other runners then.
Compare with sim/crates/bb_game/examples/rundown_probe.rs. `-v` prints each play.
"""
import collections
import glob
import re
import sys

BASE = {"B": 0, "1": 1, "2": 2, "3": 3, "H": 4}


def parse_play(event, on):
    """{start: (end, out, fielders)} for every runner and the batter, and whether it is a ball in play."""
    basic, _, advances = event.partition(".")
    head = basic.split("/")[0]
    res = {}
    for a in advances.split(";"):
        m = re.match(r"([B123])([-X])([123H])(.*)", a)
        if not m:
            continue
        parens = re.findall(r"\(([^)]*)\)", m.group(4))
        fielders = next((p.split("/")[0] for p in parens if re.match(r"\d", p)), "")
        out = m.group(2) == "X" and not any(re.match(r"\d*E\d", p) for p in parens)
        res[BASE[m.group(1)]] = (BASE[m.group(3)], out, fielders)
    batted = bool(re.match(r"(\d|[SDT]\d*$|DGR|FC|E\d)", head))
    # A runner out in the head: 54(1)3 and so on. The sequence before each mark is his.
    marks = re.findall(r"(\d+)\(([B123])\)", head)
    for seq, who in marks:
        res.setdefault(BASE[who], (None, True, seq))
    if 0 not in res:
        if head.startswith("DGR") or re.match(r"D\d*$", head):
            res[0] = (2, False, "")
        elif re.match(r"T\d*$", head):
            res[0] = (3, False, "")
        elif re.match(r"(S\d*$|FC|E\d)", head):
            res[0] = (1, False, "")
        elif batted:
            tail = re.search(r"(\d+)$", head)
            only_force = bool(marks) and not tail
            res[0] = (1, False, "") if only_force else (None, True, tail.group(1) if tail else "")
        elif head.startswith(("W", "IW", "I", "HP", "C")) and not head.startswith("CS"):
            res[0] = (1, False, "")
        else:
            res[0] = (None, True, "") if head.startswith("K") else (0, False, "")
    for target in re.findall(r"SB([23H])", head):
        res.setdefault(BASE[target] - 1, (BASE[target], False, ""))
    for target, who in re.findall(r"CS([23H])\(([^)]*)\)", head):
        res.setdefault(BASE[target] - 1, (BASE[target], "E" not in who, who))
    for start, who in re.findall(r"(?<!\w)PO([123])\(([^)]*)\)", head):
        res.setdefault(BASE[start], (BASE[start], "E" not in who, who))
    for b in on:
        res.setdefault(b, (b, False, ""))
    return res, batted


def main():
    args = sys.argv[1:]
    verbose = "-v" in args
    games, plays = 0, 0
    ends, by_caught = collections.Counter(), collections.Counter()
    for folder in [a for a in args if a != "-v"]:
        for path in sorted(glob.glob(f"{folder}/*.EV*")):
            game, half, on, outs = "", None, set(), 0
            for line in open(path, encoding="latin1"):
                if line.startswith("id,"):
                    games += 1
                    game, half = line.strip()[3:], None
                if line.startswith("radj,"):
                    on.add(int(line.strip().split(",")[2]))
                if not line.startswith("play,"):
                    continue
                f = line.strip().split(",", 6)
                if (f[1], f[2]) != half:
                    half, on, outs = (f[1], f[2]), set(), 0
                if f[6].startswith("NP"):
                    continue
                res, batted = parse_play(f[6], on)
                caught = [(s, e) for s, (e, out, seq) in res.items() if out and e and len(set(seq)) < len(seq) and len(seq) >= 3]
                if batted and caught:
                    s0, e0 = max(caught)
                    plays += 1
                    behind = {s: r for s, r in res.items() if s < s0}
                    state = "two out" if outs == 2 else "0-1 out"
                    by_caught[state, s0, e0] += 1
                    for s, (e, out, _) in sorted(behind.items()):
                        ends[state, f"caught from {s0} at {e0}", f"trailing from {s}", "out" if out else f"ends on {e}"] += 1
                    if verbose:
                        print(game, f[1], f[2], outs, sorted(on), f[6])
                outs += sum(out for _, out, _ in res.values())
                on = {e for s, (e, out, _) in res.items() if not out and e and 1 <= e <= 3}
    print(games, "games,", plays, "rundown outs on balls in play")
    for key, n in sorted(by_caught.items()):
        print("  caught", *key, n)
    for key, n in sorted(ends.items()):
        print("  ", *key, n)


main()
