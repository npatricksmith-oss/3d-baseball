# A hitter's swing changes with the runners and the outs (2026-12-26)

**In short.** With a runner on second and nobody out, coaches tell a hitter to hit a ground ball to the right side, so that the runner goes to third. MLB's right-handed hitters do this: they swing easier and flatter, let the ball come deeper and turn the bat toward right field. They do almost the same with a runner on third and fewer than two outs. In our game a hitter did not look at the bases. Now he does. More of these balls go to the right side, and the game as a whole stays the same.

## 1. What coaches teach

- [Little League, Situational Hitting 101](https://www.littleleague.org/university/articles/situational-hitting-101/): with a runner on second and no outs, hit a ground ball to the middle or the right side.

## 2. What MLB hitters do

**The data.** 43 days of Statcast, from 2025-04-01 to 2025-09-24, about one day in four; swings with a bat speed above 50 mph.

**The method.** Each swing is compared with swings of the same hitter with the bases empty, at the same kind of pitch (fastball or other), in the same part of the zone, in the same kind of count (two strikes, ahead, other). The number in brackets is the standard error.

Right-handed hitters (23,808 swings with the bases empty):

| Runner, outs | Swings | Bat speed, mph | Contact depth, in | Attack angle, ° | Bat toward right, ° | Ball toward right, ° |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| **Second only, 0** | 719 | -1.09 (0.19) | -1.31 (0.35) | -1.67 (0.37) | +2.62 (0.59) | +3.67 (2.08) |
| **Second only, 1** | 1,073 | -0.36 (0.16) | -0.96 (0.28) | -1.06 (0.30) | +1.34 (0.48) | +2.15 (1.84) |
| Second only, 2 | 1,389 | -0.11 (0.14) | -0.60 (0.25) | -0.79 (0.26) | +0.79 (0.42) | +2.32 (1.60) |
| First and second, 0 | 542 | -0.01 (0.21) | -0.97 (0.38) | -0.68 (0.41) | +1.57 (0.65) | -3.44 (2.32) |
| **First only, 0** | 2,168 | -0.35 (0.11) | -0.76 (0.20) | -0.79 (0.22) | +1.52 (0.35) | +1.76 (1.25) |
| First only, 1 | 2,715 | -0.08 (0.10) | -0.69 (0.18) | -0.37 (0.19) | +0.77 (0.31) | +7.01 (1.14) |
| First only, 2 | 2,788 | -0.25 (0.10) | -0.25 (0.18) | -0.15 (0.19) | +0.04 (0.31) | +0.21 (1.16) |
| **Third, 0 or 1** | 2,062 | -0.64 (0.11) | -1.75 (0.21) | -1.76 (0.22) | +2.85 (0.35) | +2.25 (1.32) |
| Third, 2 | 1,925 | -0.32 (0.12) | -0.97 (0.22) | -0.84 (0.23) | +1.19 (0.37) | -1.55 (1.39) |

Left-handed hitters change less: with a runner on second and nobody out the bat is 0.35 (0.20) mph slower and the ball goes no farther to the right side. They pull the ball to that side anyway. With a runner on third and fewer than two outs their numbers are about a third of the right-handed hitters'.

## 3. The change (`bb_agents::runners_swing`)

- The four rows in bold are in the game, with the measured numbers. They have fewer than two outs, and at least three of the four swing numbers are more than two standard errors from zero.
- The change is added to the hitter's swing for the count.
- "Third" means a runner on third, with or without others.
- Left-handed hitters and all other situations keep their swing. That leaves out some small, real changes (§5).
- The hitter knows this swing. He plans his contact at the new depth and direction. His eyes, his errors and his rules for the swing decision do not change.

## 4. What it does

### Pitch by pitch

`runners_swing_probe`, 6,000 pitches to an average right-handed hitter, the same pitches in each column. Each column is the change from the bases empty:

| | Second, 0 out | Second, 1 out | Third, 0-1 out | First, 0 out |
| --- | ---: | ---: | ---: | ---: |
| Bat speed, mph | -1.12 | -0.39 | -0.67 | -0.37 |
| Contact depth, in | -1.21 | -0.96 | -1.60 | -0.66 |
| Attack angle, ° | -1.47 | -0.98 | -1.51 | -0.64 |
| Bat toward right, ° | +2.43 | +1.30 | +2.60 | +1.35 |
| Ball toward right, ° | +1.68 | +0.97 | +1.56 | +0.45 |
| Balls to the right side, points | +3.5 | +2.1 | +3.4 | +1.2 |
| Ground balls, points | +3.8 | +1.5 | +4.5 | +1.0 |
| Whiffs, points | -0.3 | -0.2 | -0.4 | -0.2 |

In MLB, 5.8 (3.3) points more balls go to the right side with a runner on second and nobody out, and 1.5 (3.3) points more are ground balls. So our numbers are inside the error of MLB's.

### Whole games

300 games from seed 0, and in brackets 300 from seed 1000, on the version of PR 980:

| | Before | Now |
| --- | ---: | ---: |
| Runs, a team and game | 4.76 [4.70] | 4.73 [4.77] |
| Strikeouts, % of plate appearances | 20.4 [20.1] | 20.5 [20.0] |
| Walks, % | 12.6 [12.6] | 12.5 [12.3] |
| Home runs, % | 2.63 [2.55] | 2.48 [2.67] |
| Fouls, a game | 33.9 [33.3] | 34.2 [33.2] |
| Ground balls, % of balls in play | 54.3 [54.5] | 54.6 [54.7] |

- Runs go down in one set and up in the other, by less than luck (about 0.18). There is no clear change.
- There were no rules warnings.
- We did not count how often the runner on second gets to third: 600 games have too few of these plays for a clear answer.

## 5. What is left

- **MLB hitters swing more often with a runner on third and fewer than two outs** (4 to 6 points more pitches). Ours do not. This was counted without the pitch and the place kept equal.
- With a runner on first and one out, MLB's right-handed hitters hit the ball 7 degrees farther to right, although the bat turns only 0.8 degrees. One possible reason is the hole that the first baseman leaves when he holds the runner. We did not look into it.
- The small changes of left-handed hitters and with two outs are not in the game.
- All hitters do it by the same amount. In MLB a club may leave its best hitter alone.

## 6. How to repeat

```
python3 -I analysis/statcast/situation_swing.py <folder with sc_*.csv>
cd sim
cargo run --release -p bb_game --example runners_swing_probe -- 250 3
cargo run --release -p bb_cli -- games --n 300 --seed 0
cargo run --release -p bb_cli -- games --n 300 --seed 1000
```

The days are those of [the note on the swing for the count](2026-12-26-count-swing.md).
