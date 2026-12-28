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

# K, BB (with intentional), HBP, 1B, 2B, 3B, HR, AB, SF, IBB, PA, then for each kind of batted ball
# how many, hits that stayed in the park and home runs (issue #831)
COUNTS = 11
KINDS = ("GB", "LD", "FB", "PU")
STATS = COUNTS + 3 * len(KINDS)
WOBA = dict(bb=0.69, hbp=0.72, h1=0.88, h2=1.25, h3=1.58, hr=2.03)  # FanGraphs' usual scale


def line(event):
    """One plate appearance's counts, or None when the event ends none."""
    head = event.split(".")[0]
    basic, *mods = head.split("/")
    r = [0] * STATS
    r[COUNTS - 1] = 1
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
    kind = next((KINDS[i] for m in mods for i, code in enumerate("GLFP") if re.match(code + r"(\d|DP|TP|[+-]|$)", m)), None)
    if kind and r[COUNTS - 1] and not r[0] and not r[1] and not r[2]:
        at = COUNTS + 3 * KINDS.index(kind)
        r[at], r[at + 1], r[at + 2] = 1, sum(r[3:6]), r[6]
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
                c = [int(x) for x in p[4:]]
                out[p[1], p[2], p[3]] = c + [0] * (STATS - len(c))
    return out


def bases(c):
    """What each rate divides by."""
    k, bb, hbp, h1, h2, h3, hr, ab, sf, ibb, pa = c[:COUNTS]
    return dict(K=pa, BB=pa, HR=pa, AVG=ab, BABIP=ab - k - hr + sf, OPS=ab, wOBA=ab + bb - ibb + sf + hbp)


def kind_bases(c):
    n, hr = c[COUNTS::3], c[COUNTS + 2::3]
    return {**{k + "%": sum(n) for k in KINDS}, **{k + " in play%": sum(n) - sum(hr) for k in KINDS},
            **{k + " hit": a - b for k, a, b in zip(KINDS, n, hr)}, "all hit": sum(n) - sum(hr)}


def kind_rates(c):
    """Shares of all batted balls, shares of those that stayed in the park, and hit rates of those."""
    n, h, hr = c[COUNTS::3], c[COUNTS + 1::3], c[COUNTS + 2::3]
    park = [a - b for a, b in zip(n, hr)]
    return {**{k + "%": 100 * a / max(sum(n), 1) for k, a in zip(KINDS, n)},
            **{k + " in play%": 100 * a / max(sum(park), 1) for k, a in zip(KINDS, park)},
            **{k + " hit": a / max(b, 1) for k, a, b in zip(KINDS, h, park)}, "all hit": sum(h) / max(sum(park), 1)}


def rates(c):
    k, bb, hbp, h1, h2, h3, hr, ab, sf, ibb, pa = c[:COUNTS]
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
    both = [m for m in men if m[1][COUNTS - 1] and m[2][COUNTS - 1]]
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


def woba_parts(men):
    """Attribute the matched wOBA gap exactly using each hitter's midpoint rates.

    Each extra strikeout, walk, HBP or homer replaces an ordinary ball in play.
    The remaining term measures changes in value per ball in play, including extra bases.
    """
    def values(c):
        k, bb, hbp, h1, h2, h3, hr, _, _, ibb, _ = c[:COUNTS]
        n, balls = bases(c)["wOBA"], bases(c)["BABIP"]
        shares = [x / n for x in (k, bb - ibb, hbp, hr, balls)]
        hits = WOBA["h1"] * h1 + WOBA["h2"] * h2 + WOBA["h3"] * h3
        return shares, hits / balls if balls else None

    parts = collections.Counter()
    for hand in "LR":
        total, weight = collections.Counter(), 0
        for bats, s, o in men:
            a, b = bases(s)["wOBA"], bases(o)["wOBA"]
            if bats != hand or min(a, b) <= 0:
                continue
            w = a * b / (a + b)
            weight += w
            x, u = values(s)
            y, v = values(o)
            # With no balls on one side use the observed value on both.
            if u is None:
                u = v if v is not None else 0
            if v is None:
                v = u
            for i, key in enumerate(("k", "bb", "hbp", "hr")):
                total[key] += w * (y[i] - x[i]) * (WOBA.get(key, 0) - (u + v) / 2)
            total["bip"] += w * (y[4] + x[4]) / 2 * (v - u)
        if not weight:
            return {}
        for key in total:
            parts[key] += total[key] / (2 * weight)
    assert abs(sum(parts.values()) - gaps(men)[3]["wOBA"]) < 1e-10
    return parts


def kind_levels(men):
    """The four kinds against the same hand and the other: each hitter weighted as in `gaps`, left- and
    right-handed hitters equally. Then the BABIP gap split into the mix and the hit rates."""
    level = {}
    mix = rate = 0.0
    for hand in "LR":
        hand_mix = hand_rate = 0.0
        total, weight = collections.defaultdict(lambda: [0.0, 0.0]), collections.Counter()
        for _, s, o in (m for m in men if m[0] == hand):
            a, b, n, m = kind_rates(s), kind_rates(o), kind_bases(s), kind_bases(o)
            for k in a:
                if n[k] > 0 and m[k] > 0:
                    w = n[k] * m[k] / (n[k] + m[k])
                    total[k][0] += w * a[k]
                    total[k][1] += w * b[k]
                    weight[k] += w
            # Decompose before averaging. A player can have no balls of a
            # given kind on one side. In that case assign the whole difference
            # to the mix, since the change in hit rate is unobserved.
            ns, no = n["all hit"], m["all hit"]
            if ns and no:
                w = ns * no / (ns + no)
                for kind in KINDS:
                    share, hit = kind + " in play%", kind + " hit"
                    hs = a[hit] if n[hit] else b[hit]
                    ho = b[hit] if m[hit] else a[hit]
                    hand_mix += w * (b[share] - a[share]) * (hs + ho) / 200
                    hand_rate += w * (a[share] + b[share]) * (ho - hs) / 200
        if weight["all hit"]:
            mix += hand_mix / (2 * weight["all hit"])
            rate += hand_rate / (2 * weight["all hit"])
        level[hand] = {k: [x / weight[k] for x in total[k]] for k in total}
    out = {k: [(level["L"][k][i] + level["R"][k][i]) / 2 for i in (0, 1)] for k in level["L"] if k in level["R"]}
    if "all hit" in out:
        same, other = out["all hit"]
        assert abs(mix + rate - (other - same)) < 1e-10
    return out, {"mix": mix, "rates": rate}


def print_kinds(men, leagues):
    """Same hand, other hand and the gap; the error from the leagues' spread, or from resampling hitters."""
    if not any(sum(m[1][COUNTS:]) for m in men):
        return
    if len(leagues) > 1:
        draws, scale = [kind_levels(x) for x in leagues], len(leagues) ** -0.5
        mid = lambda f: sum(f(d) for d in draws) / len(draws)
    else:
        rng = random.Random(1)
        one, draws, scale = kind_levels(men), [kind_levels(rng.choices(men, k=len(men))) for _ in range(100)], 1.0
        mid = lambda f: f(one)
    def error(f):
        xs = [f(d) for d in draws]
        m = sum(xs) / len(xs)
        return (sum((x - m) ** 2 for x in xs) / (len(xs) - 1)) ** 0.5 * scale
    print(f"\n{'batted balls':<16}{'same':>8}{'other':>8}{'gap':>9}")
    for k in [k + "%" for k in KINDS] + [k + " hit" for k in KINDS] + ["all hit"]:
        if any(k not in d[0] for d in draws):
            continue
        gap = lambda d, k=k: d[0][k][1] - d[0][k][0]
        p = 1 if k.endswith("%") else 3
        print(f"{k:<16}{mid(lambda d, k=k: d[0][k][0]):>8.{p}f}{mid(lambda d, k=k: d[0][k][1]):>8.{p}f}{mid(gap):>+9.{p}f} ±{error(gap):.{p}f}")
    for part in ("mix", "rates"):
        f = lambda d, part=part: d[1][part]
        print(f"{'gap from ' + part:<32}{mid(f):>+9.3f} ±{error(f):.3f}")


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
        print(f"{throws + '/' + bats:<16}{c[COUNTS - 1]:>8}" + "".join(f"{r[k]:>8.1f}" if k in ("K", "BB", "HR") else f"{r[k]:>8.3f}" for k in r))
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
    leagues = [by_hitter(read_league(first, [f])) for f in files] if first in ("big", "farm") else []
    if len(leagues) > 1:
        each = [gaps(x)[3] for x in leagues]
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
    for sample, name in zip(leagues, files):
        parts = woba_parts(sample)
        print(os.path.basename(name), "wOBA gap", *(f"{k} {x:+.5f}" for k, x in parts.items()))
    print_kinds(men, leagues)


if __name__ == "__main__":
    main()
