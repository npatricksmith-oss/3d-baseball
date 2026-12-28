# Managers with their own styles

**In short.** Every club in a league now has a manager with one of seven styles (#198). He changes
his starter sooner or later, uses his bench more or less, walks dangerous hitters or not, brings his
infield in more or less often, and sends his runners more or less boldly. The styles differ about as much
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

`cargo run --release --locked -p bb_league --example manager_styles -- 60 2` plays the same 60 games
between twelve clubs of one new league with both managers of each style (120 team-games a row).
"No club" is a game without a club's manager.

| Style | Starter's pitches | Pitchers | Pinch hitters | Pinch runners | Late field changes | Intentional walks | Steal tries | Runs |
|:---|:---|:---|:---|:---|:---|:---|:---|:---|
| No club | 85.6 | 4.47 | 0.59 | 0.20 | 0.42 | 0 | 0.62 | 3.83 |
| Balanced | 85.6 | 4.51 | 0.62 | 0.21 | 0.45 | 0.06 | 0.63 | 3.82 |
| Quick hook | 78.6 | 4.52 | 0.57 | 0.22 | 0.37 | 0.11 | 0.62 | 3.96 |
| Trusts his starters | 90.4 | 4.35 | 0.67 | 0.26 | 0.38 | 0.09 | 0.68 | 4.01 |
| Uses his bench | 85.5 | 4.51 | 1.13 | 0.16 | 0.47 | 0.09 | 0.63 | 3.93 |
| Bold on the bases | 85.5 | 4.38 | 0.66 | 0.17 | 0.39 | 0.05 | 0.81 | 3.95 |
| By the numbers | 83.9 | 4.52 | 0.68 | 0.19 | 0.38 | 0 | 0.57 | 3.93 |
| Old school | 87.8 | 4.33 | 0.47 | 0.19 | 0.33 | 0.20 | 0.62 | 3.86 |

- **Starters, pinch hitters and intentional walks** cover most of the distance between the lowest and
  the highest big-league club and do not go past it. The seven styles together give 0.09 intentional
  walks, MLB 0.10.
- **Relievers.** A quick hook does not use many more pitchers. Each does more: 24% of his relievers
  face six batters or more, against 16% for the one who trusts his starters.
- **Players decide too.** In another league (80 games, seed 5) the Balanced manager walked 0.12 and
  had 0.99 steal tries.
- **The bench manager** sends up almost twice as many pinch hitters. His pinch runners and field
  changes do not differ by more than the luck of 120 team-games.
- **Runs** differ by less than that luck too. A style is a taste, not an advantage.

The sizes in `Style::habits` are [E], set so that this table fits the one above. Games without a
club's manager are the same as before the change: `sim-cli games` gives the same report on both
builds.

## What is not built

- Bunts. (Signs, pitching around a hitter and a deep outfield came on 2026-12-26:
  [signs note](2026-12-26-manager-signs.md). The table above is from before them.)
- ~~A bullpen that the computer must warm up.~~ Built 2026-12-25
  ([note](2026-12-25-computer-warm-ups.md), which measures the table above again).
- Pinch hitters and relievers chosen for the hand of the opponent.
- Managers who move to another club or are dismissed.
