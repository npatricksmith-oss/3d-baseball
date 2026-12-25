"""The lefty/righty gap in the major leagues, from Retrosheet event files (issue #818, 2026-12-25).

Usage: python3 -I platoon_gap.py <dir with <year>*.EVA/*.EVN and *.ROS> [more dirs ...]
       python3 -I platoon_gap.py <level> <gap.csv> [more files ...]
The second form reads the simulator's league (`platoon_gap.rs` in bb_league; level `big` or `farm`).
Event files: https://www.retrosheet.org/events/<year>eve.zip (regular season).

Hitters the roster of that season lists as L or R (a man listed as B one year can count in another), no
pitchers at bat (a two-way player who starts as pitcher and designated hitter counts), and no plate
appearance that a man took from his unusual side. A plate appearance goes to the pitcher who finishes it,
also when he inherits the count; Retrosheet's own parsed plays can credit the man he relieved. Rates for the four pairings, then two gaps between
the other hand and the same hand:
- raw: every plate appearance counts once;
- within hitters: each hitter against himself, weighted by n_same * n_other / (n_same + n_other),
  averaged for left-handed and right-handed hitters. `n` is what the rate divides by, so a hitter
  counts for a rate only if he has it against both hands. The last row says how many do.
The error is one standard error from resampling hitters. It holds the pitchers and the league as they
are. With more than one league the last rows give each league, and their mean with the error that
the spread between the leagues gives.
"""
import collections
import glob
import os
import random
import re
import sys

# K, BB (with intentional), HBP, 1B, 2B, 3B, HR, AB, SF, IBB, PA
STATS = 11
WOBA = dict(bb=0.69, hbp=0.72, h1=0.88, h2=1.25, h3=1.58, hr=2.03)  # FanGraphs' usual scale


def line(event):
    """One plate appearance's counts, or None when the event ends none."""
    head = event.split(".")[0]
    basic, *mods = head.split("/")
    r = [0] * STATS
    r[-1] = 1
    if re.match(r"(NP|SB|CS|PO|WP|PB|BK|DI|OA|FLE)", basic):
        return None
    if re.match(r"K", basic):
        r[0] = r[7] = 1
    elif re.match(r"(W|IW|I)(?!P)", basic):
        r[1] = 1
        r[9] = int(basic.startswith("I"))
    elif basic.startswith("HP"):
        r[2] = 1
    elif basic.startswith("HR") or re.match(r"H\d?$", basic):
        r[6] = r[7] = 1
    elif re.match(r"(S|D|T)(\d|$|G)", basic):
        r[{"S": 3, "D": 4, "T": 5}[basic[0]]] = r[7] = 1
    elif basic == "C":
        pass  # interference: a plate appearance and no at-bat
    else:
        sac_fly = any(m.startswith("SF") for m in mods)
        sac_hit = any(m.startswith("SH") for m in mods)
        r[8] = int(sac_fly)
        r[7] = int(not sac_fly and not sac_hit)
    return r


def read(folders):
    """(batter, bats, throws) -> counts."""
    out = collections.defaultdict(lambda: [0] * STATS)
    for folder in folders:
        bats, throws = {}, {}
        for f in glob.glob(os.path.join(folder, "*.ROS")):
            for row in open(f, encoding="latin-1"):
                p = row.strip().split(",")
                if len(p) > 4:
                    bats[p[0]], throws[p[0]] = p[3], p[4]
        for f in glob.glob(os.path.join(folder, "*.EV?")):
            pitcher, at, side = {}, {}, {}
            for row in open(f, encoding="latin-1"):
                p = row.rstrip("\r\n").split(",")
                if p[0] == "id":
                    pitcher, at, side = {}, {}, {}
                elif p[0] == "badj":
                    side[p[1]] = p[2]
                elif p[0] in ("start", "sub"):
                    # A starting pitcher who also bats is listed twice: as pitcher and as DH.
                    at[p[1]] = at.get(p[1], set()) | {p[5]} if p[0] == "start" else {p[5]}
                    if p[5] == "1":
                        pitcher[p[3]] = p[1]
                elif p[0] == "play":
                    r = line(p[6])
                    man = p[3]
                    if r is None:
                        continue
                    odd = side.pop(man, bats.get(man)) != bats.get(man)
                    if odd or at.get(man) == {"1"} or bats.get(man) not in ("L", "R"):
                        continue
                    hand = throws.get(pitcher["1" if p[2] == "0" else "0"])
                    if hand not in ("L", "R"):
                        continue
                    c = out[man, bats[man], hand]
                    for i, x in enumerate(r):
                        c[i] += x
    return out


def read_league(level, files):
    out = {}
    for f in files:
        for row in open(f):
            p = row.strip().split(",")
            if p[0] == level:
                out[p[1], p[2], p[3]] = [int(x) for x in p[4:]]
    return out


def bases(c):
    """What each rate divides by."""
    k, bb, hbp, h1, h2, h3, hr, ab, sf, ibb, pa = c
    return dict(K=pa, BB=pa, HR=pa, AVG=ab, BABIP=ab - k - hr + sf, OPS=ab, wOBA=ab + bb - ibb + sf + hbp)


def rates(c):
    k, bb, hbp, h1, h2, h3, hr, ab, sf, ibb, pa = c
    hits = h1 + h2 + h3 + hr
    balls = ab - k - hr + sf
    # As in bb_stats::rates: an intentional walk is not in wOBA at all, and bunts and interference
    # are in neither wOBA nor on-base percentage.
    woba = (WOBA["bb"] * (bb - ibb) + WOBA["hbp"] * hbp + WOBA["h1"] * h1 + WOBA["h2"] * h2
            + WOBA["h3"] * h3 + WOBA["hr"] * hr) / max(ab + bb - ibb + sf + hbp, 1)
    obp, slg = (hits + bb + hbp) / max(ab + bb + hbp + sf, 1), (h1 + 2 * h2 + 3 * h3 + 4 * hr) / max(ab, 1)
    return dict(K=100 * k / pa, BB=100 * bb / pa, HR=100 * hr / pa, AVG=hits / max(ab, 1),
                BABIP=(hits - hr) / max(balls, 1), OPS=obp + slg, wOBA=woba)


def add(rows):
    return [sum(x) for x in zip(*rows)] if rows else [0] * STATS


def gaps(men):
    """men: [(bats, same, other)] -> raw and within-hitter gap, other hand minus same hand."""
    same, other = rates(add([m[1] for m in men])), rates(add([m[2] for m in men]))
    raw = {k: other[k] - same[k] for k in same}
    both = [m for m in men if m[1][-1] and m[2][-1]]
    side = {}
    for hand in "LR":
        total, weight = collections.Counter(), collections.Counter()
        for _, s, o in (m for m in both if m[0] == hand):
            a, b, n, m = rates(s), rates(o), bases(s), bases(o)
            for k in a:
                if n[k] > 0 and m[k] > 0:
                    w = n[k] * m[k] / (n[k] + m[k])
                    total[k] += w * (b[k] - a[k])
                    weight[k] += w
        side[hand] = {k: total[k] / weight[k] if weight[k] else float("nan") for k in raw}
    return raw, side["L"], side["R"], {k: (side["L"][k] + side["R"][k]) / 2 for k in raw}


def by_hitter(cells):
    who = {(m, b) for m, b, _ in cells}
    none = [0] * STATS
    return [(b, cells.get((m, b, b), none), cells.get((m, b, "R" if b == "L" else "L"), none)) for m, b in sorted(who)]


def main():
    first, *files = sys.argv[1:]
    cells = read_league(first, files) if first in ("big", "farm") else read([first, *files])
    print(f"{'pitcher/hitter':<16}{'PA':>8}" + "".join(f"{k:>8}" for k in ("K", "BB", "HR", "AVG", "BABIP", "OPS", "wOBA")))
    for throws, bats in ("RR", "LL", "RL", "LR"):
        c = add([v for (_, b, t), v in cells.items() if (b, t) == (bats, throws)])
        r = rates(c)
        print(f"{throws + '/' + bats:<16}{c[-1]:>8}" + "".join(f"{r[k]:>8.1f}" if k in ("K", "BB", "HR") else f"{r[k]:>8.3f}" for k in r))
    men = by_hitter(cells)
    rng = random.Random(1)
    real = gaps(men)
    draws = [gaps(rng.choices(men, k=len(men))) for _ in range(200)]
    for i, name in enumerate(("raw", "within, L hitters", "within, R hitters", "within, both")):
        text = ""
        for k in real[i]:
            xs = [d[i][k] for d in draws]
            mean = sum(xs) / len(xs)
            se = (sum((x - mean) ** 2 for x in xs) / (len(xs) - 1)) ** 0.5
            text += f"  {k} {real[i][k]:+.2f}±{se:.2f}" if k in ("K", "BB", "HR") else f"  {k} {real[i][k]:+.3f}±{se:.3f}"
        print(f"{name:<18}{text}")
    count = {k: sum(bases(s)[k] > 0 and bases(o)[k] > 0 for _, s, o in men) for k in real[0]}
    print(f"{'hitters with both':<18}" + "".join(f"  {k} {n}" for k, n in count.items()))
    if first in ("big", "farm") and len(files) > 1:
        each = [gaps(by_hitter(read_league(first, [f])))[3] for f in files]
        shape = lambda k, x: f"{x:+.2f}" if k in ("K", "BB", "HR") else f"{x:+.3f}"
        for f, g in zip(files, each):
            print(f"{os.path.basename(f):<18}" + "".join(f"  {k} {shape(k, x)}" for k, x in g.items()))
        text = ""
        for k in each[0]:
            xs = [g[k] for g in each]
            mean = sum(xs) / len(xs)
            se = (sum((x - mean) ** 2 for x in xs) / (len(xs) - 1) / len(xs)) ** 0.5
            text += f"  {k} {shape(k, mean)}±{shape(k, se)[1:]}"
        print(f"{'mean of leagues':<18}{text}")


if __name__ == "__main__":
    main()
