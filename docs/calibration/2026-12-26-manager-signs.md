# The signs computer managers give

**In short.** A club's own manager now gives signs before each pitch, through the same instructions
a person has (#776). He keeps his runners still when one run changes little, lets the batter take a
pitch for a runner who goes, pitches around a dangerous hitter when first base is open, plays his
outfield deep to protect a lead of one in the ninth, and, if he is that kind of manager, calls a hit
and run now and then. Exhibitions, farm clubs and seed-only games have no club's manager and play
exactly as before.

## What was counted

- **Big leagues:** `python3 analysis/retrosheet/manager_signs.py <dir>` on the 2024 event files of
  [Retrosheet](https://www.retrosheet.org/)
  ([Chadwick mirror](https://github.com/chadwickbureau/retrosheet)), 4,858 team-games. Retrosheet
  marks each pitch on which a runner was going.
- **Our game:** `cargo run --release --locked -p bb_league --example manager_signs -- 300 2`: 300
  games between twelve clubs of one new league, all seven styles. "Without" is the same games
  with `common`, the calls of a game between no clubs (so without the older calls of #198 too).

| | MLB 2024 | Without | With signs |
|:---|---:|---:|---:|
| Walks (not intentional), first base open and a runner beyond, two out | 11.0% | 8.1% | 11.9% |
| The same, fewer than two out | 9.5% | 8.1% | 9.0% |
| Walks, nobody on | 7.8% | 7.2% | 7.3% |
| Swings with a runner on first going, not at 3-2, a team-game | 0.22 | 0.37 | 0.28 |
| Such a runner goes, a team-game | 0.51 | 0.81 | 0.71 |
| Batter swings at 0-0 and 0-1 when he goes | 25%, 41% | 35%, 58% | 25%, 41% |
| Steal tries for each 100 batters: behind by 4+, innings 4 to 6 | 1.4 | 2.4 | 0 |
| Behind by 3+, seventh and eighth | 1.1 | 2.0 | 0 |
| Behind by 2+, ninth on, with the free bases of the next row | 7 | 24 | 5 |
| Ahead by 5+, seventh on | 2.2 | 8.2 | 0 |
| All other spots | 7.1 | 6.4 | 7.9 |
| Free second bases taken, ninth on, behind by 3+, a team-game | 0.03 | 0.13 | 0.03 |
| Hit and run signs, a team-game | at most 0.06 | 0 | 0.015 |
| Runs, a side | 4.39 | 4.24 | 4.13 |

The difference in runs is within the luck of 300 games (about 0.13 for one mean).

## The rules and where their sizes come from

- **Hold.** The spots are those in which 2024's runners all but stopped: fewer than 2 tries in 100
  batters against 7 elsewhere.
- **Free second base.** Behind by three or more in the ninth the other club does not hold the
  runner. Big leaguers still took second only 157 times in 1,018 such plate appearances. The manager
  keeps his man on first in 80% of them [fitted].
- **Take.** The batter is told to take a quarter of the pitches on which a runner goes, before two
  strikes [fitted to the swing rates in the table].
- **Pitch around.** The manager sees two bats, the batter's and the next one's. The edge he wants
  (1.8 m/s, and 0.4 more with fewer than two out) is fitted to the extra walks. In 2024 those walks
  did not depend on the score or the inning, so neither does the rule.
- **Hit and run.** Nobody publishes a count for each club. In 2024 all swings with a runner going at
  1-0, 1-1 and 2-1 came to 0.06 a team-game, and most of those were steals on which the batter
  swung. [Pete Palmer's study of 2004 to 2011](https://www.baseballprospectus.com/?p=17438) found
  that the play gains nothing on average. So only two styles call it, Bold on the bases and Old
  school, with a hitter who controls his bat at least 1.6 times better than average.
- **Outfield deep** [E]: no public count by score was found. It takes away doubles and triples in
  this game (6.0% to 5.0% of balls in play, [tactics note](2026-12-24-manager-tactics.md)).

| Style | Pitches around | Hit and run | Outfield deep, lead of one |
|:---|:---|:---|:---|
| Most | edge 1.8 m/s | no | from the ninth |
| Bold on the bases | 1.8 | yes | from the ninth |
| By the numbers | 2.3 | no | no |
| Old school | 1.3 | yes | from the eighth |

## What is open

- **Runners go too early in the count.** A runner on first goes on 6% of our first pitches and on
  about 1% at 1-1 and 2-2. In 2024 it was 3% to 5% at every count. That is the runner's own choice
  (agent-models §6.1), not a sign.
- **Zero tries.** Big-league runners still go now and then when a run matters little. Ours never do.
- Not built: bunts, a throw to a base ordered by the computer, guarding the lines, the shift.
