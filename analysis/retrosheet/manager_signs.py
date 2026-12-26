"""How often big-league managers' signs show, from Retrosheet event files (issue #776, 2026-12-26).

Usage: python3 manager_signs.py <dir with 2024*.EVA/*.EVN>
Event files: Chadwick mirror, raw.githubusercontent.com/chadwickbureau/retrosheet/master/seasons/2024/.

Four counts, the same ones as `sim/crates/bb_league/examples/manager_signs.rs`:
  a, b, c  with a runner on first only and fewer than two out: pitches with him going (Retrosheet
           marks the pitch '>'), and what the batter did with them;
  d        steal tries for each 100 plate appearances with a base to steal, by inning and lead;
  e        walks that were not intentional, by bases and outs (and with first base open and two
           out, by inning and lead);
  f        defensive indifference.
"""
import collections
import pathlib
import re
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

    for game in games(sys.argv[1]):
        sides += 2
        half, bases, outs, score = None, {}, 0, [0, 0]
        for x in game:
            if x[0] == "radj":
                bases[int(x[2])] = True
            if x[0] != "play":
                continue
            inning, batting = int(x[1]), int(x[2])
            if (inning, batting) != half:
                half, outs, bases = (inning, batting), 0, {2: True} if inning > 9 else {}
            if x[6] == "NP":
                continue
            head, res = moves(x[6])
            lead = score[batting] - score[1 - batting]
            on = "".join(str(b) if bases.get(b) else "-" for b in (1, 2, 3))
            innings = "1-3" if inning < 4 else "4-6" if inning < 7 else "7-8" if inning < 9 else "9+"
            # The pitches of a plate appearance are given again after each play during it.
            pitches = x[5]
            new = pitches.rfind(".") + 1
            balls = strikes = 0
            going = False
            for i, p in enumerate(pitches):
                if p == ">":
                    going = True
                elif p in SWING | TAKE | STRIKE:
                    if i >= new and on == "1--" and outs < 2 and p in SWING | TAKE:
                        full = (balls, strikes) == (3, 2)
                        if not full:
                            count(f"a going, {balls}-{strikes}", going)
                            count("a going, all but 3-2", going)
                        if going:
                            kind = "3-2" if full else "all but 3-2"
                            count(f"b swings when going, {kind}", p in SWING)
                            if not full:
                                count(f"b swings when going, {balls}-{strikes}", p in SWING)
                                count("c in play when going, all but 3-2", p in "XY")
                        elif not full:
                            count(f"b swings when not going, {balls}-{strikes}", p in SWING)
                    going = False
                    if p in "BIPV":
                        balls += 1
                    elif p in STRIKE:
                        strikes = min(strikes + 1, 2)
            over = 0 in res
            if on in ("1--", "-2-", "12-"):
                key = f"d steal tries, {innings}, lead {max(-5, min(5, lead)):+}"
                n[key][0] += bool(re.search(r"(?:SB|CS)[23]", head))
                n[key][1] += over
            if on == "1--" and inning >= 9 and lead <= -3:
                n["f indifference, 9+, 3 or more behind"][0] += "DI" in head
                n["f indifference, 9+, 3 or more behind"][1] += over
            if over:
                walk = bool(re.match(r"^W", head))
                count(f"e walks, {on} {outs} out", walk)
                if on in ("-2-", "--3", "-23") and outs == 2:
                    count(f"e walks, first open 2 out, {innings}, lead {max(-4, min(4, -lead)):+}", walk)
            after = {}
            for b in (0, 1, 2, 3):
                if b and not bases.get(b):
                    continue
                to = res.get(b, b)
                if to is None:
                    outs += 1
                elif to == 4:
                    score[batting] += 1
                elif to:
                    after[to] = True
            bases = after
    print(f"{sides} team-games; a side's share of a game in the last column")
    for key, (a, b) in sorted(n.items()):
        print(f"{key:<46}{a:>6} of {b:>6}{100 * a / max(b, 1):>7.1f}%{a / sides:>9.3f}")


if __name__ == "__main__":
    main()
