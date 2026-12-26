#!/usr/bin/env python3
"""How many players reach the Hall of Fame, for different limits on the career score?

A career score needs decades of full seasons, and one full season of real games takes
two hours. So this puts two measurements together:

1. Real games: the rows of `sim/crates/bb_league/examples/results_weight.rs`. They give the
   season score (runs above a spare player) that a Value and a role promise, the luck, and how
   the clubs share the playing time.
2. Many seasons: the rows of `all_cpu_seasons` with `PEOPLE=<folder>`. The clubs, the ages and
   the Value are the league's own, and only the games are made up.

Each player of (2) gets the score that (1) promises, with a part of his own that his grades do
not show (`EvidenceConfig::model_sd`) and new luck each season. The made-up games give a few
relievers far too many outs, so a player gets the playing time of the man of (1) who has the
same rank in it: hitters, starters and relievers each have their own ranks.

    python3 analysis/league/hall_of_fame.py games.csv [more games.csv ...] -- people.csv [more ...]

Compare the result with the real Hall of Fame, by the counts of
https://blogs.fangraphs.com/cooperstown-notebook-insights-from-the-spreadsheets-part-2
"""
import csv
import random
import sys
from collections import defaultdict

FULL = {"hitters": 650.0, "starters": 600.0, "relievers": 600.0}
MODEL_SD = {"hitters": 4.5, "starters": 6.5, "relievers": 2.5}  # EvidenceConfig::model_sd
BARS = (300, 400, 500, 600, 700, 800, 900, 1000)
CLUBS = 30  # Clubs in a league of the real games.
CLUB = 46  # Players of a club.
FIRST = 20  # Who retires before this season had a part of his career before the league began.
DRAWS = 20


def group(role):
    return {"SP": "starters", "RP": "relievers"}.get(role, "hitters")


def fit(paths):
    """For each group: runs of score for each plate appearance or out, as a level for each
    role and a slope on Value, and the variance that luck adds for each of them."""
    rows = defaultdict(list)
    copies = set()  # One file can hold several copies of the league.
    for path in paths:
        for r in csv.DictReader(open(path)):
            copies.add((path, r["copy"]))
            if float(r["sample"]) > 0:
                rows[group(r["role"])].append((r["role"], float(r["value"]), float(r["sample"]), float(r["score"])))
    out = {}
    for name, rs in rows.items():
        mean = {}
        for role in {r[0] for r in rs}:
            mine = [r for r in rs if r[0] == role]
            n = sum(r[2] for r in mine)
            mean[role] = (sum(r[1] * r[2] for r in mine) / n, sum(r[3] for r in mine) / n)
        up = sum(n * (v - mean[role][0]) * (s / n - mean[role][1]) for role, v, n, s in rs)
        slope = up / sum(n * (v - mean[role][0]) ** 2 for role, v, n, s in rs)
        level = {role: y - slope * x for role, (x, y) in mean.items()}
        own = (slope * MODEL_SD[name]) ** 2
        n = sum(r[2] for r in rs)
        spread = sum((s - n1 * (level[role] + slope * v)) ** 2 / n1 for role, v, n1, s in rs) / len(rs)
        luck = max(spread - own * n / len(rs), 0.0)
        out[name] = (level, slope, luck)
        full = FULL[name]
        typical = ", ".join(f"{role} {full * y:.0f}" for role, (x, y) in sorted(mean.items()))
        print(f"{name}: {len(rs)} players, {slope * full:.2f} runs for a Value run; luck in a full season "
              f"{(luck * full) ** 0.5:.0f} runs; the mean player over a full season: {typical}")
    # The playing time of a season of 162 games by rank. A club gets 27 outs in a game.
    outs = sum(r[2] for name in ("starters", "relievers") for r in rows[name])
    season = 162 * 27 * CLUBS / outs * len(copies)
    time = {name: sorted((r[2] * season for r in rs), reverse=True) for name, rs in rows.items()}
    return out, {name: (len(copies) * CLUBS, ns) for name, ns in time.items()}


def careers(path, time):
    """Each player's big-league seasons, his last season on a club, and the number of clubs."""
    seasons, last, ranks = defaultdict(list), {}, defaultdict(list)
    for r in csv.DictReader(open(path)):
        who, season, role = r["player"], int(r["season"]), r["role"]
        last[who] = season
        n = int(r["pa"] if group(role) == "hitters" else r["outs"])
        ranks[season, group(role)].append((n, float(r["value"]), who, role))
    clubs = round(sum(len(ranks[1, name]) for name in FULL) / CLUB)
    for (season, name), men in sorted(ranks.items()):
        real, ns = time[name]
        for i, (_, value, who, role) in enumerate(sorted(men, reverse=True)):
            rank = int((i + 0.5) * real / clubs)
            if rank < len(ns):
                seasons[who].append((season, role, value, ns[rank]))
    return seasons, last, clubs


def main():
    cut = sys.argv.index("--")
    model, time = fit(sys.argv[1:cut])
    rng = random.Random(1)
    clubs_seasons = players = ten = 0
    into, length, by_group = defaultdict(int), defaultdict(int), defaultdict(int)
    tops, best_seasons = [], []
    for path in sys.argv[cut + 1:]:
        seasons, last, clubs = careers(path, time)
        end = max(last.values())
        done = [p for p in seasons if FIRST <= last[p] < end]
        clubs_seasons += clubs * (end - FIRST)
        players += len(done)
        ten += sum(len(seasons[p]) >= 10 for p in done)
        for _ in range(DRAWS):
            scores, best = [], defaultdict(float)
            for p in done:
                total, own = 0.0, rng.gauss(0, 1)
                for season, role, value, n in seasons[p]:
                    name = group(role)
                    level, slope, luck = model[name]
                    score = n * (level[role] + slope * (value + own * MODEL_SD[name])) + rng.gauss(0, (n * luck) ** 0.5)
                    total += score
                    best[season] = max(best[season], score)
                scores.append(total)
                for bar in BARS:
                    if total >= bar:
                        into[bar] += 1
                        length[bar] += len(seasons[p])
                        by_group[bar, name] += 1
            tops += [sorted(scores)[-1]]
            best_seasons += [b for s, b in best.items() if FIRST - 5 <= s < end - 10]
        print(f"{path}: {clubs} clubs, {end} seasons, {len(done)} careers that ended in seasons {FIRST} to {end - 1}")
    print(f"best season score in a league: {sum(best_seasons) / max(1, len(best_seasons)):.0f}; best career: {sum(tops) / len(tops):.0f}")
    print("bar | in a decade, 30 clubs | on each club | of all players | of ten-year players | hitters, starters, relievers")
    for bar in BARS:
        n = into[bar] / DRAWS
        share = [100 * by_group[bar, g] / max(1, into[bar]) for g in FULL]
        print(f"{bar:4} | {n / clubs_seasons * 300:6.1f} | {length[bar] / DRAWS / clubs_seasons:5.2f} | {100 * n / players:5.2f}% | "
              f"{100 * n / ten:5.1f}% | {share[0]:.0f}%, {share[1]:.0f}%, {share[2]:.0f}%")


if __name__ == "__main__":
    main()
