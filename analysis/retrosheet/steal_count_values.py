"""What a steal of second is worth by count, and the chance of another pitch, from Retrosheet (#886).

Usage: python3 steal_count_values.py <dir with *.EVA/*.EVN>...
Event files: Chadwick mirror, raw.githubusercontent.com/chadwickbureau/retrosheet/master/seasons/2024/.

For a runner on first alone, by count:
  gain, loss   runs to the end of the half-inning at the same count and outs with a runner on second
               less with him on first, and with him on first less with nobody on and one more out;
               summed over the three outs with weights of the pitches seen, against the same sum
               without regard to count;
  again        the chance that he is there, alone on first, for another pitch in this half-inning
               when he does not go on this one, by outs.
Half-innings from the ninth on are left out of the runs (they can end early).
"""
import collections
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from manager_habits import games, moves  # noqa: E402

PITCH, STRIKE = set("SFTOLRXYBCHIPVKMQ"), set("SFTOLCMQK")
COUNTS = [(b, s) for b in range(4) for s in range(3)]


def main():
    runs = collections.defaultdict(lambda: [0, 0])
    again = collections.defaultdict(lambda: [0, 0])

    for path in sys.argv[1:]:
        for game in games(path):
            half, seen, waits, scored = None, [], [], 0

            def close():
                for key, before in seen:
                    runs[key][0] += scored - before
                    runs[key][1] += 1

            for x in game:
                if x[0] == "radj":
                    bases[int(x[2])] = True
                if x[0] != "play":
                    continue
                inning, batting = int(x[1]), int(x[2])
                if (inning, batting) != half:
                    if half and half[0] < 9:
                        close()
                    for key in waits:
                        again[key][1] += 1
                    half, outs, seen, waits, scored = (inning, batting), 0, [], [], 0
                    bases = {2: True} if inning > 9 else {}
                if x[6] == "NP":
                    continue
                head, res = moves(x[6])
                on = "".join(str(b) if bases.get(b) else "-" for b in (1, 2, 3))
                new = x[5].rfind(".") + 1
                balls = strikes = 0
                going = False
                for i, p in enumerate(x[5]):
                    if p == ">":
                        going = True
                    elif p in PITCH:
                        if i >= new:
                            seen.append(((on, outs, balls, strikes), scored))
                            if on == "1--":
                                for key in waits:
                                    again[key][0] += 1
                                    again[key][1] += 1
                                waits = [] if going else [(outs, balls, strikes)]
                        going = False
                        if p in "BIPV":
                            balls += 1
                        elif p in STRIKE:
                            strikes = min(strikes + 1, 2)
                after = {}
                for b in (0, 1, 2, 3):
                    if b and not bases.get(b):
                        continue
                    to = res.get(b, b)
                    if to is None:
                        outs += 1
                    elif to == 4:
                        scored += 1
                    elif to:
                        after[to] = True
                # Another man on first is another runner.
                if not (bases.get(1) and res.get(1, 1) == 1):
                    for key in waits:
                        again[key][1] += 1
                    waits = []
                bases = after

    def mean(on, outs, balls=None, strikes=None):
        if outs == 3:
            return 0.0
        cells = [runs[on, outs, b, s] for b, s in COUNTS if balls is None or (b, s) == (balls, strikes)]
        return sum(c[0] for c in cells) / sum(c[1] for c in cells)

    weight = [sum(runs["1--", o, b, s][1] for b, s in COUNTS) for o in range(3)]

    def gain_loss(b=None, s=None):
        gain = sum(w * (mean("-2-", o, b, s) - mean("1--", o, b, s)) for o, w in enumerate(weight))
        loss = sum(w * (mean("1--", o, b, s) - mean("---", o + 1, b, s)) for o, w in enumerate(weight))
        return gain, loss

    gain0, loss0 = gain_loss()
    print("count   gain  loss  break-even | another pitch, 0 / 1 / 2 out | pitches")
    for b, s in COUNTS:
        g, k = gain_loss(b, s)
        more = " ".join(f"{again[o, b, s][0] / again[o, b, s][1]:.3f}" for o in range(3))
        n = sum(runs["1--", o, b, s][1] for o in range(3))
        print(f"{b}-{s}    {g / gain0:.2f}  {k / loss0:.2f}  {k / (g + k):.3f}      | {more}            | {n}")
    for o in range(3):
        a = [sum(again[o, b, s][i] for b, s in COUNTS) for i in range(2)]
        print(f"{o} out, all counts: another pitch {a[0] / a[1]:.3f}")


if __name__ == "__main__":
    main()
