"""Fit the two-out choice between first and the force at second (#123).

Reads the options that sim infielders weighed (examples/two_out_choice_dump.rs), tries
"take second when both outs are sure and the ball gets there X seconds sooner", and compares
the share to second by fielder with MLB 2024 (two_out_choice_mlb.py, runner on first only).
Usage: python3 -I two_out_choice_rules.py dump*.jsonl
"""
import collections
import json
import sys

MLB = {1: (193, 1), 3: (320, 3), 4: (595, 109), 5: (360, 205), 6: (297, 392)}  # to first, to second
RACE_MIN_P = 0.3


def margin(o):
    return o["runner_at"] - o["ball_at"]


def choose(play, sooner, sure):
    first = [o["ball_at"] for o in (play["t1"], play["c1"]) if o and margin(o) >= 0.25]
    second = [o for o in (play["t2"], play["c2"]) if o and o["p"] > RACE_MIN_P]
    if not first or not second:
        return play["took"]
    easier = any(margin(o) >= sure and o["ball_at"] + sooner <= min(first) for o in second)
    return 2 if easier else 1


plays = [json.loads(line) for f in sys.argv[1:] for line in open(f)]
plays = [p for p in plays if p["bases"] == 1 and p["pos"] in MLB]
fits = []
for sooner in (i / 20 for i in range(17)):
    for sure in (i / 20 for i in range(5, 14)):
        n = collections.Counter((p["pos"], choose(p, sooner, sure)) for p in plays)
        error, share = 0.0, {}
        for pos, (a, b) in MLB.items():
            total, want = n[pos, 1] + n[pos, 2], b / (a + b)
            got = n[pos, 2] / total
            error += (got - want) ** 2 * total / (want * (1 - want) + 0.01)
            share[pos] = f"{100 * got:.0f}%"
        fits.append((error, sooner, sure, share))
print("MLB", {pos: f"{100 * b / (a + b):.0f}%" for pos, (a, b) in MLB.items()}, len(plays), "plays")
for error, sooner, sure, share in sorted(fits, key=lambda f: f[0])[:8]:
    print(f"misfit {error:5.1f}  sooner {sooner:.2f} s  sure {sure:.2f} s  {share}")
