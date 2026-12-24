# Managers with their own styles

**In short.** Every club in a league now has a manager with one of seven styles (#198). He changes
his starter sooner or later, uses his bench more or less, walks dangerous hitters or not, brings his
infield in early or late, and sends his runners more or less boldly. The styles differ about as much
as the 30 big-league clubs of 2024 do. Exhibitions, farm clubs and seed-only games have no club's
manager and play exactly as before.

## How much big-league managers differ

`analysis/retrosheet/manager_habits.py` on the 2024 event files of
[Retrosheet](https://www.retrosheet.org/) ([Chadwick mirror](https://github.com/chadwickbureau/retrosheet)):
2,429 games, 4.39 runs a team-game. All rows are for one team-game. "Real spread" is the standard
deviation between clubs without the luck of single games.

| Habit | Mean | Real spread | Lowest and highest club |
|:---|:---|:---|:---|
| Pitches by the starter | 85.4 | 3.7 | 75.1 to 91.9 |
| Batters he faces | 22.0 | 0.95 | 19.2 to 23.4 |
| Pitchers used | 4.26 | 0.13 | 3.97 to 4.68 |
| Pinch hitters | 0.79 | 0.20 | 0.36 to 1.19 |
| Pinch runners | 0.19 | 0.07 | 0.08 to 0.40 |
| Late changes in the field | 0.56 | 0.15 | 0.28 to 0.89 |
| Intentional walks | 0.10 | 0.04 | 0.01 to 0.21 |
| Steal tries | 0.93 | 0.32 | 0.52 to 1.80 |
| Sacrifice bunts | 0.09 | 0.04 | |

A club's numbers also come from its players, so a style should not go past the lowest or the highest
club.

When they walk a batter on purpose (509 in 2024): 44% in the ninth or later, 18% in the eighth and
14% in the seventh; with none, one and two outs 50, 183 and 276; mostly from three runs behind to one
ahead. Late in a game with first base open and a runner in scoring position, about one batter in ten
is walked with the score tied and 4% to 6% otherwise. Earlier, with two outs, it is one in a hundred.
The rule in `bb_game::manager` follows this.

## What the styles do

MEASURED

## What is not built

- Bunts, steal signs, the hit and run and the other instructions a person can give
  ([tactics](2026-12-24-manager-tactics.md)).
- A bullpen that the computer must warm up: its relievers enter ready.
- Pinch hitters and relievers chosen for the hand of the opponent.
- Managers who move to another club or are dismissed.
