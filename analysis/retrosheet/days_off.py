"""How often big-league clubs rest their regulars, from Retrosheet game logs (#964, 2026-12-26).

Usage: python3 days_off.py gl2022.txt gl2023.txt ...
Game logs: https://www.retrosheet.org/gamelogs/ (one row for each game, with both starting nines).

A regular is a man in a spell with his club of 20 or more games, of which he starts 75% (a catcher
60%). A spell ends when he is away for three or more club games in a row: such a man is hurt, or was
sent down. So what is left, one or two games, is taken as rest. Prints:
  a  the share of games a regular sits out: by position, by his place in the batting order, and in a
     day game after a night game;
  b  how many regulars of a club rest in one game;
  c  for each season, how many men start 100, 140, 155, 160 and 162 games, and the starts of each
     club's first catcher.
"""
import collections
import csv
import datetime
import statistics
import sys

POSITIONS = {2: "C", 3: "1B", 4: "2B", 5: "3B", 6: "SS", 7: "LF", 8: "CF", 9: "RF", 10: "DH"}
# (the club's column, the column of its first batter) of the away and the home club
SIDES = ((3, 105), (6, 132))


def club_games(path):
    """Each club's games in order: (date, day or night, {man: (position, place in the order)})."""
    clubs = collections.defaultdict(list)
    with open(path) as file:
        for row in csv.reader(file):
            date = datetime.datetime.strptime(row[0], "%Y%m%d").date()
            for club, first in SIDES:
                nine = {row[first + 3 * i]: (int(row[first + 2 + 3 * i]), i + 1) for i in range(9)}
                clubs[row[club]].append((date, int(row[1]), row[12], nine))
    for games in clubs.values():
        games.sort(key=lambda g: g[:2])
    return clubs


def spells(played):
    """Split the numbers of the games a man started where he is away for three or more."""
    out = [[played[0]]]
    for before, now in zip(played, played[1:]):
        if now - before > 3:
            out.append([])
        out[-1].append(now)
    return out


def regulars(clubs):
    """One row for each game of each regular: position, place, started, day after night, game."""
    for club, games in clubs.items():
        starts = collections.defaultdict(list)
        for i, game in enumerate(games):
            for man in game[3]:
                starts[man].append(i)
        for man, played in starts.items():
            for spell in spells(played):
                span = spell[-1] - spell[0] + 1
                where = collections.Counter(games[i][3][man][0] for i in spell).most_common(1)[0][0]
                if span < 20 or len(spell) / span < (0.6 if where == 2 else 0.75):
                    continue
                place = sorted(games[i][3][man][1] for i in spell)[len(spell) // 2]
                for i in range(spell[0], spell[-1] + 1):
                    now, last = games[i], games[i - 1]
                    after_night = i > 0 and (now[2], last[2], (now[0] - last[0]).days) == ("D", "N", 1)
                    yield POSITIONS[where], place, i in set(spell), after_night, (club, i)


def sits(rows):
    rows = list(rows)
    return f"{100 * sum(not r[2] for r in rows) / max(1, len(rows)):5.1f}% of {len(rows):6}"


def main():
    rows = []
    for path in sys.argv[1:]:
        clubs = club_games(path)
        rows += [(*r[:4], (path, *r[4])) for r in regulars(clubs)]
        starts, catchers = collections.Counter(), []
        for games in clubs.values():
            starts.update(man for g in games for man in g[3])
            behind = collections.Counter(m for g in games for m, at in g[3].items() if at[0] == 2)
            catchers.append(behind.most_common(1)[0][1])
        most = ", ".join(f"{n}+: {sum(v >= n for v in starts.values())}" for n in (100, 140, 155, 160, 162))
        ten = statistics.mean(sorted(catchers)[-10:])
        print(f"{path}: men by starts {most}; first catcher {statistics.mean(catchers):.0f}, ten busiest {ten:.0f}")
    others = [r for r in rows if r[0] != "C"]
    catchers = [r for r in rows if r[0] == "C"]
    for name, group in (("not a catcher", others), ("catcher", catchers)):
        print(f"{name}: sits {sits(group)}; day after night {sits(r for r in group if r[3])}; "
              f"other games {sits(r for r in group if not r[3])}")
    for place in POSITIONS.values():
        print(f"{place:>2}: {sits(r for r in rows if r[0] == place)}")
    for place in range(1, 10):
        print(f"place {place}: {sits(r for r in others if r[1] == place)}; "
              f"catcher {sits(r for r in catchers if r[1] == place)}")
    resting = collections.Counter()
    for r in rows:
        resting[r[4]] += not r[2]
    share = collections.Counter(resting.values())
    print("regulars who rest in one game:",
          {k: f"{100 * n / len(resting):.1f}%" for k, n in sorted(share.items())},
          f"mean {statistics.mean(resting.values()):.2f}")


if __name__ == "__main__":
    main()
