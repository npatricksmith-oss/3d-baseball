"""Infielders' start after contact in the sim (2026-12-07): summary of the CSV that
`cargo run --release -p bb_game --example if_start -- 0 200` prints.

The fielder tracks are sampled every 0.1 s, so the times to 2/5/15 cm are coarse; the
distances at 0.5 s and 1.0 s fall on samples and are exact. docs/calibration/2026-12-07-infield-start.md.
Usage: python3 -I analysis/statcast/if_start.py sim/target/codex-probes/if_start.csv
"""
import csv, math, statistics as S, sys


def q(v, p):
    v = sorted(v)
    return v[int(p * (len(v) - 1))]


def summ(name, rows):
    out = f"{name:22s} n={len(rows):5d}"
    for k in ("t2cm", "t5cm", "t15cm"):
        v = [float(x[k]) for x in rows if not math.isnan(float(x[k]))]
        out += f" | {k} p10 {q(v, .1):.3f} med {S.median(v):.3f} p90 {q(v, .9):.3f}"
    pre = [float(x["pre_m"]) for x in rows]
    out += f" | moving at contact {sum(p > 0.02 for p in pre) / len(pre):.3f}"
    out += f" | d0.5 {S.median(float(x['d05_m']) for x in rows):.2f} m d1.0 {S.median(float(x['d10_m']) for x in rows):.2f} m"
    print(out)


r = list(csv.DictReader(open(sys.argv[1])))
gb = [x for x in r if float(x["la_deg"]) < 10]
ld = [x for x in r if 10 <= float(x["la_deg"]) < 25]
summ("GB, man who fields it", [x for x in gb if x["fielded"] == "1"])
summ("GB, the others", [x for x in gb if x["fielded"] == "0"])
summ("LD, man who fields it", [x for x in ld if x["fielded"] == "1"])
for p, n in zip("3456", ("1B", "2B", "3B", "SS")):
    summ(f"GB fielder {n}", [x for x in gb if x["fielded"] == "1" and x["pos"] == p])
