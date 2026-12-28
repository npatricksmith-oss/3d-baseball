"""How far apart MLB clubs would be with equal payrolls (#966).

For each season it takes from the spread of winning percentage the part that payroll explains
(a straight line, season by season). Input: the Lahman database's Teams.csv and Salaries.csv
(github.com/cbwinslow/baseballdatabank, core/ and contrib/). Salaries end in 2016.

    python3 analysis/league/payroll_spread.py Teams.csv Salaries.csv
"""

import collections
import csv
import statistics
import sys

FIRST, LAST = 1998, 2016  # 30 clubs since 1998


def rows(path):
    with open(path, newline="") as f:
        return [r for r in csv.DictReader(f) if FIRST <= int(r["yearID"]) <= LAST]


def main(teams, salaries):
    pay = collections.Counter()
    for r in rows(salaries):
        pay[r["yearID"], r["teamID"]] += float(r["salary"])
    seasons = collections.defaultdict(list)
    for r in rows(teams):
        games = int(r["G"])
        scored, allowed = int(r["R"]) / games, int(r["RA"]) / games
        seasons[r["yearID"]].append(
            (pay[r["yearID"], r["teamID"]], int(r["W"]) / games, scored - allowed, scored, allowed)
        )

    def mean_spread(values):
        return statistics.mean(v * v for v in values) ** 0.5

    for name, col in (("winning percentage", 1), ("run difference a game", 2)):
        spread, equal = [], []
        for clubs in seasons.values():
            money, result = [c[0] for c in clubs], [c[col] for c in clubs]
            sd, r = statistics.pstdev(result), statistics.correlation(money, result)
            spread.append(sd)
            equal.append(sd * (1 - r * r) ** 0.5)
        print(
            f"{name}: spread {mean_spread(spread):.3f}, with equal payrolls {mean_spread(equal):.3f}"
            f" (seasons {min(equal):.3f} to {max(equal):.3f})"
        )
    link = [statistics.correlation([c[3] for c in s], [c[4] for c in s]) for s in seasons.values()]
    print(f"runs scored with runs allowed: correlation {statistics.mean(link):+.2f} ({min(link):+.2f} to {max(link):+.2f})")


if __name__ == "__main__":
    main(*sys.argv[1:3])
