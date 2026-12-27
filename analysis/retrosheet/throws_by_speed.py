"""Throws to first and steal attempts by the runner's sprint speed, from Retrosheet and Savant (#886).

Usage: python3 throws_by_speed.py <ids dir> <speeds.csv> <events dir> [<speeds.csv> <events dir>]...
  events dir   *.EVA/*.EVN of one season (Chadwick mirror of Retrosheet)
  speeds.csv   that season's Baseball Savant sprint-speed leaderboard,
               baseballsavant.mlb.com/leaderboard/sprint_speed?min_season=2024&max_season=2024&min=0&csv=true
  ids dir      the Chadwick register's people-*.csv (Retrosheet id to MLBAM id)

A runner on first alone, not at 3-2, by speed (ft/s) and by the throws to this batter so far:
pitches, throws to first for each pitch, pitches on which he went, and the share safe.
"""
import collections
import csv
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from manager_habits import games, moves  # noqa: E402

PITCH, STRIKE = set("SFTOLRXYBCHIPVKMQ"), set("SFTOLCMQK")


def main():
    mlbam = {}
    for path in pathlib.Path(sys.argv[1]).glob("*.csv"):
        for row in csv.DictReader(open(path, encoding="utf-8")):
            if row["key_retro"] and row["key_mlbam"]:
                mlbam[row["key_retro"]] = row["key_mlbam"]
    # Pitches, throws, pitches he went on, safe, out.
    cells = collections.defaultdict(lambda: [0] * 5)
    for speeds, events in zip(sys.argv[2::2], sys.argv[3::2]):
        speed = {}
        for row in csv.reader(open(speeds, encoding="utf-8-sig")):
            if row[1].isdigit():
                speed[row[1]] = float(row[-1])
        for game in games(events):
            half, lineup, bases, outs = None, {}, {}, 0
            for x in game:
                if x[0] in ("start", "sub"):
                    old = lineup.get((x[3], x[4]))
                    lineup[x[3], x[4]] = x[1]
                    if x[0] == "sub" and half:
                        bases = {b: x[1] if who == old else who for b, who in bases.items()}
                    continue
                if x[0] == "radj":
                    bases[int(x[2])] = x[1]
                if x[0] != "play":
                    continue
                if (x[1], x[2]) != half:
                    half, outs = (x[1], x[2]), 0
                    bases = {2: None} if int(x[1]) > 9 else {}
                if x[6] == "NP":
                    continue
                head, res = moves(x[6])
                v = speed.get(mlbam.get(bases.get(1))) if set(bases) == {1} else None
                row = None if v is None else min(max(int((v - 24.5) // 1), 0), 5)
                new = x[5].rfind(".") + 1
                balls = strikes = throws = 0
                going, last = False, None
                for i, p in enumerate(x[5]):
                    if p == ">":
                        going = True
                    elif p == "1":
                        if i >= new and row is not None:
                            cells[row, min(throws, 2)][1] += 1
                        throws += 1
                    elif p in PITCH:
                        if i >= new and row is not None and (balls, strikes) != (3, 2):
                            key = (row, min(throws, 2))
                            cells[key][0] += 1
                            cells[key][2] += going
                            last = key if going else last
                        going = False
                        if p in "BIPV":
                            balls += 1
                        elif p in STRIKE:
                            strikes = min(strikes + 1, 2)
                if last and "PO" not in head:
                    cells[last][3] += "SB2" in head
                    cells[last][4] += "CS2" in head
                after = {}
                for b in (0, 1, 2, 3):
                    if b and b not in bases:
                        continue
                    to = res.get(b, b)
                    if to is None:
                        outs += 1
                    elif to and to != 4:
                        after[to] = x[3] if b == 0 else bases[b]
                bases = after
    print("ft/s   throws so far  pitches  throws/pitch  goes/pitch  safe")
    for (row, throws), (n, t, go, sb, cs) in sorted(cells.items()):
        print(f"{24.5 + row:.1f}+  {throws}              {n:>7}  {100 * t / n:>5.1f}%        {100 * go / n:>5.2f}%      {100 * sb / max(sb + cs, 1):.0f}% of {sb + cs}")


if __name__ == "__main__":
    main()
