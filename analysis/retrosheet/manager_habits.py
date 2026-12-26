"""How much big-league managers differ, from Retrosheet event files (issue #198, 2026-12-24).

Usage: python3 -I manager_habits.py <dir with 2024*.EVA/*.EVN>
Event files: Chadwick mirror, raw.githubusercontent.com/chadwickbureau/retrosheet/master/seasons/2024/.

For each club and habit: the mean, the spread between clubs, and the spread that is left when the
luck of single games is taken out (the covariance of each club's odd and even games). Then where
intentional walks are given: by inning, lead, bases and outs.
"""
import collections
import glob
import re
import statistics as st
import sys

BASE = {"B": 0, "1": 1, "2": 2, "3": 3, "H": 4}
PITCH = set("ABCFHIKLMOPQRSTUVXYZ")
HABITS = ["starter pitches", "starter batters", "pitchers a game", "pinch hitters", "pinch runners",
          "late glove changes", "intentional walks", "steal tries", "sacrifice bunts"]


def moves(event):
    """Each runner's end: base -> (new base, or None when out). The batter is 0."""
    basic, _, adv = event.partition(".")
    head = basic.split("/")[0]
    res = {}
    for a in filter(None, adv.split(";")):
        m = re.match(r"([B123])([-X])([123H])(.*)", a)
        if m:
            out = m[2] == "X" and not re.search(r"\(\d*E\d", m[4])
            res[BASE[m[1]]] = None if out else BASE[m[3]]
    for part in re.split(r"[+;]", head):
        for r in re.findall(r"\(([B123])\)", part):
            if re.match(r"^\d", part):
                res.setdefault(BASE[r], None)
        for b in re.findall(r"SB([23H])", part):
            res.setdefault(BASE[b] - 1, BASE[b])
        for b, how in re.findall(r"CS([23H])(\([^)]*\))?", part):
            res.setdefault(BASE[b] - 1, BASE[b] if "E" in how else None)
        for b, how in re.findall(r"PO([123])(\([^)]*\))?", part):
            if "E" not in how:
                res.setdefault(BASE[b], None)
    if 0 not in res:
        if re.match(r"^(SB|CS|POCS|PO|PB|WP|BK|DI|OA|FLE|NP)", head):
            pass
        elif re.match(r"^(HR|H$|H\d)", head):
            res[0] = 4
        elif re.match(r"^(S|W|IW|I|HP|C|E|FC)", head):
            res[0] = 1
        elif head[0] in "DT":
            res[0] = 2 if head[0] == "D" else 3
        elif head.startswith("K"):
            res[0] = None
        elif re.match(r"^\d", head):
            only_runner = re.search(r"\([123]\)$", head)
            res[0] = 1 if only_runner else None
    return head, res


def games(path):
    for f in sorted(glob.glob(path + "/*.EV*")):
        game = []
        for line in open(f, encoding="latin1"):
            if line.startswith("id,") and game:
                yield game
                game = []
            game.append(line.strip().split(","))
        yield game


def read(game):
    club = [next(x[2] for x in game if x[:2] == ["info", k]) for k in ("visteam", "hometeam")]
    n = [collections.Counter() for _ in range(2)]
    pitcher, starter = [None, None], [None, None]
    key, bases, outs, score = None, {}, 0, [0, 0]
    batting, inning, seen, walks = 0, 0, "", []
    for x in game:
        if x[0] in ("start", "sub"):
            who, side, pos = x[1], int(x[3]), int(x[5])
            if pos == 1:
                n[side]["pitchers a game"] += pitcher[side] != who
                pitcher[side] = who
                starter[side] = starter[side] or who
            elif x[0] == "sub":
                late = inning >= 7 and side != batting and score[side] > score[1 - side]
                n[side]["pinch hitters"] += pos == 11
                n[side]["pinch runners"] += pos == 12
                n[side]["late glove changes"] += pos < 10 and late
        elif x[0] == "radj":
            bases[int(x[2])] = True
        elif x[0] == "play":
            inning, batting = int(x[1]), int(x[2])
            field = 1 - batting
            if (inning, batting) != key:
                key, outs, bases, seen = (inning, batting), 0, {}, ""
                if inning > 9:
                    bases = {2: True}
            if x[6] == "NP":
                continue
            head, res = moves(x[6])
            on = tuple(bool(bases.get(b)) for b in (1, 2, 3))
            if 0 in res:
                state = (min(inning, 9), score[field] - score[batting], on, outs)
                iw = bool(re.match(r"^(IW|I$|I\+)", head))
                walks.append((state, iw))
                n[field]["intentional walks"] += iw
                if pitcher[field] == starter[field]:
                    n[field]["starter batters"] += 1
                    n[field]["starter pitches"] += sum(c in PITCH for c in x[5])
            n[batting]["steal tries"] += len(re.findall(r"(?:SB|CS)[23]", head))
            n[batting]["sacrifice bunts"] += "/SH" in x[6]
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
    final = [score[0], score[1]]
    return club, n, walks, final


def main():
    per = collections.defaultdict(list)
    walks = []
    runs = 0
    count = 0
    for g in games(sys.argv[1]):
        club, n, w, final = read(g)
        count += 1
        runs += sum(final)
        walks += w
        for c, k in zip(club, n):
            per[c].append(k)
    print(f"{count} games, {runs / count / 2:.2f} runs a team-game (check: 4.39)")
    print(f"{'a team-game':<20}{'mean':>8}{'SD':>8}{'real SD':>9}{'low':>8}{'high':>8}")
    table = {}
    for h in HABITS:
        full = {c: st.mean(k[h] for k in ks) for c, ks in per.items()}
        half = [[st.mean(k[h] for k in ks[i::2]) for ks in per.values()] for i in (0, 1)]
        real = max(0.0, st.covariance(*half)) ** 0.5
        table[h] = full
        print(f"{h:<20}{st.mean(full.values()):8.2f}{st.stdev(full.values()):8.2f}{real:9.2f}{min(full.values()):8.2f}{max(full.values()):8.2f}")
    print("\ncorrelation between clubs")
    for a, b in [("starter pitches", "pinch hitters"), ("steal tries", "sacrifice bunts"), ("intentional walks", "sacrifice bunts")]:
        print(f"  {a} / {b}: {st.correlation(list(table[a].values()), list(table[b].values())):.2f}")

    total = sum(iw for _, iw in walks)
    print(f"\n{total} intentional walks in {len(walks)} plate appearances")

    def show(name, key):
        c = collections.defaultdict(lambda: [0, 0])
        for s, iw in walks:
            k = key(s)
            if k is not None:
                c[k][0] += iw
                c[k][1] += 1
        print(f"by {name}: " + ", ".join(f"{k}: {a} ({100 * a / b:.1f}%)" for k, (a, b) in sorted(c.items()) if a))

    show("inning", lambda s: s[0])
    show("lead of the side in the field", lambda s: max(-5, min(4, s[1])))
    show("bases", lambda s: "".join("123"[i] if b else "-" for i, b in enumerate(s[2])))
    show("outs", lambda s: s[3])
    spot = lambda s: s[2][0] is False and (s[2][1] or s[2][2])
    show("inning, first open and a runner beyond", lambda s: s[0] if spot(s) else None)
    show("lead, the same, seventh on", lambda s: max(-5, min(4, s[1])) if spot(s) and s[0] >= 7 else None)
    show("outs, the same, seventh on, lead -2 to 0", lambda s: (s[3], "".join("123"[i] if b else "-" for i, b in enumerate(s[2]))) if spot(s) and s[0] >= 7 and -2 <= s[1] <= 0 else None)
    show("outs, the same, before the seventh", lambda s: s[3] if spot(s) and s[0] < 7 else None)


if __name__ == "__main__":
    main()
