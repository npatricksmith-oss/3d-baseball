"""When big-league runners go, from Retrosheet event files (#886, 2026-12-26).

Usage: python3 steal_timing.py <dir with *.EVA/*.EVN>...
Event files: Chadwick mirror, raw.githubusercontent.com/chadwickbureau/retrosheet/master/seasons/2024/.

A runner on first alone, not at 3-2. The same counts as `sim/crates/bb_league/examples/steal_timing.rs`:
  a  pitches with him going (Retrosheet marks the pitch '>'), by count, fewer than two out and two out;
  b  the same by how many pitches he has seen since he came to first;
  c  the same by the throws to first ('1') so far in this plate appearance;
  d  safe share of the tries of second, by those throws;
  e  throws to first for each pitch, by the throws before it;
  f  steals, caught, and runners picked off, for each team and game.
Step-offs are not in the files.
"""
import collections
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from manager_habits import games, moves  # noqa: E402

SWING, TAKE, STRIKE = set("SFTOLRXY"), set("BCHIPV"), set("SFTOLCMQK")


def main():
    n = collections.defaultdict(lambda: [0, 0])
    sides = 0

    def count(key, hit):
        n[key][0] += hit
        n[key][1] += 1

    for path in sys.argv[1:]:
        for game in games(path):
            sides += 2
            half, bases, outs, seen = None, {}, 0, 0
            for x in game:
                if x[0] == "radj":
                    bases[int(x[2])] = True
                if x[0] != "play":
                    continue
                inning, batting = int(x[1]), int(x[2])
                if (inning, batting) != half:
                    half, outs, seen = (inning, batting), 0, 0
                    bases = {2: True} if inning > 9 else {}
                if x[6] == "NP":
                    continue
                head, res = moves(x[6])
                alone = bases.get(1) and not bases.get(2) and not bases.get(3)
                out = "2 out" if outs == 2 else "0-1 out"
                # The pitches of a plate appearance are given again after each play during it.
                new = x[5].rfind(".") + 1
                balls = strikes = throws = 0
                going, last = False, None
                for i, p in enumerate(x[5]):
                    if p == ">":
                        going = True
                    elif p == "1":
                        if i >= new and alone:
                            count(f"e throws to first, after {min(throws, 2)}", True)
                            n[f"e throws to first, after {min(throws, 2)}"][1] -= 1
                        throws += 1
                    elif p in SWING | TAKE | STRIKE:
                        if i >= new and alone:
                            n[f"e throws to first, after {min(throws, 2)}"][1] += 1
                            if (balls, strikes) != (3, 2):
                                count(f"a going, {out}, {balls}-{strikes}", going)
                                count(f"a going, {out}, all", going)
                                count(f"b going, {out}, seen {min(seen, 8)}", going)
                                count(f"c going, {out}, throws {min(throws, 2)}", going)
                                last = min(throws, 2) if going else None
                            seen += 1
                        going = False
                        if p in "BIPV":
                            balls += 1
                        elif p in STRIKE:
                            strikes = min(strikes + 1, 2)
                if last is not None and ("SB2" in head or "CS2" in head) and "PO" not in head:
                    count(f"d safe, throws {last}", "SB2" in head)
                    count("d safe, all", "SB2" in head)
                for key, mark in (("SB2", "SB2"), ("CS2", "CS2"), ("SB3", "SB3"), ("CS3", "CS3")):
                    n[f"f {key}"][0] += mark in head and "PO" not in head
                n["f picked off first"][0] += ("PO1" in head or "POCS2" in head) and "E" not in head
                after = {}
                for b in (0, 1, 2, 3):
                    if b and not bases.get(b):
                        continue
                    to = res.get(b, b)
                    if to is None:
                        outs += 1
                    elif to and to != 4:
                        after[to] = True
                if after.get(1) and res.get(1, 1) != 1 or not bases.get(1):
                    seen = 0
                bases = after
    print(f"{sides} team-games; a side's share of a game in the last column")
    for key, (a, b) in sorted(n.items()):
        print(f"{key:<34}{a:>7} of {b:>7}{100 * a / max(b, 1):>7.1f}%{a / sides:>9.3f}")


if __name__ == "__main__":
    main()
