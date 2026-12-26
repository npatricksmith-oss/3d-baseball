# A hitter's swing changes with the count (2026-12-26)

**In short.** In MLB a hitter with two strikes swings slower and flatter, and lets the ball come deeper. When he is ahead 2-0, 3-0 or 3-1 he swings harder and meets the ball farther out in front. In our game every count had the same swing. Now the swing changes as it does in MLB. Home runs and runs go up a little. One thing stays open: with two strikes our hitters still miss almost as often as before, and in MLB they miss much less.

## 1. What MLB hitters do

**The data.** 43 days of Statcast, from 2025-04-01 to 2025-09-24, about one day in four: 74,440 swings with a bat speed above 50 mph.

**The method.** Pitchers throw other pitches when the count changes, and to other places. So each swing is compared only with swings of the same hitter, at the same kind of pitch (fastball or other), in the same part of the zone.

| | Two strikes, less all other counts | Two strikes, less the even counts | Ahead, less the even counts |
| --- | ---: | ---: | ---: |
| Bat speed, mph | -1.63 | -1.54 | +1.31 |
| Contact depth, in (+ is farther in front) | -1.81 | -1.60 | +2.53 |
| Attack angle, degrees | -2.19 | -1.97 | +2.70 |
| Whiffs, points of 100 swings | -5.30 | -5.37 | -0.75 |

"Ahead" is 2-0, 3-0 and 3-1. "Even" is every count that is neither ahead nor at two strikes.

MLB's own number for the bat speed agrees. In 2024 hitters swung [1.6 mph slower with two strikes](https://www.mlb.com/news/mlb-hitters-have-a-two-strike-approach-at-the-plate) than before two strikes.

## 2. The change (`bb_agents::count_swing`)

Each count adds a fixed amount to the hitter's own swing. It is the same amount for every hitter.

| | Speed | Out in front | Attack angle |
| --- | ---: | ---: | ---: |
| Two strikes | -0.50 m/s | -3.4 cm | -1.6° |
| Ahead | +0.82 m/s | +7.6 cm | +3.3° |
| Even | +0.23 m/s | +1.2 cm | +0.6° |

- The steps from "even" to the other two rows are the MLB steps of §1. For two strikes we used the first column.
- With MLB's mix of counts the three rows cancel out, so the average swing stays where it was.
- The hitter knows this swing. He plans his contact at the new depth.
- His eyes, his aim and his errors do not change. The rules by which he decides to swing do not change either.

## 3. What it does

### Pitch by pitch

`count_swing_probe`, 24,000 plate appearances of average men, pitches in the same place:

| | Two strikes: before | Now | MLB | Ahead: before | Now | MLB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Bat speed, mph | -0.05 | -1.73 | -1.63 | +0.26 | +1.66 | +1.31 |
| Contact depth, in | +0.23 | -1.86 | -1.81 | -0.30 | +2.70 | +2.53 |
| Attack angle, degrees | +0.32 | -1.91 | -2.19 | -0.20 | +2.61 | +2.70 |
| Whiffs, points | +1.15 | -0.69 | -5.30 | +2.11 | +4.99 | -0.75 |

- The game's numbers are less the even counts. MLB's two-strike numbers here are less all other counts. Less the even counts they are up to 0.2 smaller (§1).
- The probe does not keep fastballs and other pitches apart, and the MLB numbers do. This matters in MLB, where 78% of the swings of a hitter who is ahead are at fastballs, against 57% in the even counts. Without that step MLB's hitters who are ahead meet the ball only 0.35 in farther in front. We ran the probe once with the two kinds apart: speed, depth and angle moved by less than 0.1. So the table is a fair comparison for the swing.
- Whiffs are less certain. A second seed with the kinds apart gave numbers about one point away.

### Whole games

300 games from seed 0, and in brackets 300 from seed 1000:

| | Before | Now |
| --- | ---: | ---: |
| Runs, a team and game | 4.53 [4.70] | 4.72 [4.75] |
| Strikeouts, % of plate appearances | 20.9 [20.6] | 20.3 [20.0] |
| Walks, % | 12.1 [12.6] | 12.5 [12.4] |
| Home runs, % | 2.32 [2.48] | 2.62 [2.73] |
| Fouls, a game | 33.2 [33.8] | 33.9 [33.4] |
| Ground balls, % of balls in play | 54.4 [54.4] | 54.4 [54.4] |

- There were no rules warnings.
- Home runs go up in both sets by more than luck (about 0.14 for one difference). Runs go up by 0.19 and 0.05, about the size of luck (0.18). An earlier test, before the other changes of the same week, gave 0.32 and 0.23.
- Part of the reason is the mix of counts. In our game 9.0% of the swings come when the hitter is ahead, and in MLB 5.4%. With two strikes it is 30.6% against 37.8%. So the average swing in our games is now a little harder (0.1 mph) and a little steeper (0.2°) than before.

## 4. What is left

- **Whiffs with two strikes fall much less than in MLB**: by 0.7 points against 5.3. The slower and deeper swing is in, but it buys little contact. So the shorter swing explains only a small part of MLB's drop in our model. What gives the rest is not known. One candidate is a hitter who aims to touch the ball and not to drive it.
- **Whiffs when ahead go the wrong way.** They were 2.1 points above the even counts and are now 5.0 above. In MLB they are 0.8 below.
- The amounts are the same for every hitter. In MLB some men change their swing more than others.
- Too few of our swings come with two strikes, and too many when the hitter is ahead (§3).

## 5. How to repeat

```
python3 -I analysis/statcast/count_swing.py <folder with sc_*.csv>
cd sim
cargo run --release -p bb_game --example count_swing_probe -- 6000 3
cargo run --release -p bb_cli -- games --n 300 --seed 0
cargo run --release -p bb_cli -- games --n 300 --seed 1000
```

The days are 2025-04-01 and every fourth day after it to 2025-09-24, without 2025-07-14 and 2025-07-18 (the All-Star break). How to fetch a day is in [the folder's README](../../analysis/statcast/README.md).
