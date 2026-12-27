# Checked swings that stop late (2026-12-26, #824)

**In short.** An MLB hitter often sees too late that a pitch is bad. He tries to stop, the bat comes out near the plate, and sometimes the umpire rules it a swing. Our hitters stopped only very early, about once a game, and none was ever ruled a swing. Now a hitter can try to stop until the bat is at the ball. A real time to react and a bat that needs time to slow down decide how far it goes. He tries 5.6 times a game (MLB 4.6).

## 1. What is known

| | Number | Source |
| --- | --- | --- |
| Checked swings, both clubs | 1.6% of pitches, 4.6 a game (2012); five of six at pitches outside the zone | Inside Edge, in [Baseball Prospectus](https://www.baseballprospectus.com/news/article/20741/overthinking-it-bill-james-base-umpires-and-the-sabermetric-significance-of-checked-swings/) |
| Missed swings with a slow bat | under 50 mph 2.7 a game, under 40 mph 1.6 | our count, 570 games of 2025 Statcast (43 days) |
| Time to stop a movement that is timed to a target | 226 ms, 36 adults | [Hall et al. 2022](https://pmc.ncbi.nlm.nih.gov/articles/PMC9587965/) |
| The same in a batting simulator | about 212 ms | Gray 2009, read in [a 2025 paper](https://pmc.ncbi.nlm.nih.gov/articles/PMC12614604/), not in the original |
| Last moment at which a stop works | all with 380 ms left, half near 280 ms, none under 240 ms; one hitter, 77 stop lights | [Petrich & Clark 2018](https://jpetrich.github.io/CheckedSwings/) |

Notes:

- Most slow missed swings are probably checked swings that were ruled a swing. Statcast does not say it. 88% of them are at pitches outside the zone, against 50% of the other misses.
- [MLB's rules do not say how far is too far](https://www.mlbtraderumors.com/2026/03/mlb-to-test-check-swing-rule-changes-in). The 2026 minor-league test uses 45 degrees past the handle. Our umpire still uses the bat square to the line from the pitcher to home.

## 2. What was wrong

- A hitter could decide to stop only until 0.28 s before contact, and the bat stopped in 0.04 s at any speed. So the bat always stopped behind him.
- The 0.28 s from Petrich & Clark is the result of the reaction and the bat's way. The game used it as a limit and then added a reaction of 0.15 s.

## 3. The change

- **When.** He asks himself after every look if the swing is still worth it, until his looks no longer reach the bat (0.15 s before contact).
- **Reaction.** The bat begins to slow 0.226 s later, with a spread of 0.030 s (`STOP_REACTION_S`). If the bat is then already at the ball, he swings on.
- **The bat's weight.** His hands slow the bat by 700 rad/s² (`BRAKE_TURN`), about as quickly as they bring it up to speed. A full-speed bat needs 0.05 s, a slow one 0.04 s as before.
- **How sure he must be.** He stops when the swing looks 0.07 runs worse than the take. It was 0.03. No source gives this number. It is set so that he tries as often as MLB hitters:

| Runs | Tries a game | Held | Ruled a swing | Met the ball |
| ---: | ---: | ---: | ---: | ---: |
| 0.03 | 11.9 | 6.2 | 3.0 | 2.6 |
| 0.05 | 7.9 | 4.1 | 2.0 | 1.8 |
| 0.07 | 4.9 | 2.6 | 1.4 | 1.0 |
| 0.10 | 3.1 | 1.7 | 0.8 | 0.7 |
| **0.07, with the last point below** | **5.6** | **3.0** | **1.4** | **1.2** |

(80 games each, `checked_swing_probe`. Tries is all swings that he tried to stop, both clubs.)
- **He knows that he can still stop.** As he decides to swing, the chance to stop later is worth a little to him, so he starts a few more swings (`STOP_OPTION_RUNS`, 0.005 runs). The number is measured in our game: at pitches where swing and take look equally good, a stop holds about 5% of the swings, and each is worth about 0.1 runs. Without it, walks went up by 0.9 points, because he stopped more and started no more.

The stop-light test of Petrich & Clark is now a unit test. Of our average hitter's stops, all work with 340 ms left and half with 247 ms. Theirs were half at 280 ms, so ours stop a little later than that one hitter.

## 4. What it does

Two sets of 300 full games, before and after:

| | Seed 0 before | Seed 0 after | Seed 1000 before | Seed 1000 after |
| --- | ---: | ---: | ---: | ---: |
| Runs per team | 4.79 | 5.04 | 4.82 | 4.86 |
| Strikeouts (% of plate appearances) | 20.3 | 19.4 | 20.1 | 19.8 |
| Walks (%) | 12.6 | 13.1 | 12.3 | 12.9 |
| Home runs (%) | 2.60 | 2.69 | 2.67 | 2.64 |

40,000 plate appearances with the same pitcher and hitter (`swing_result_probe 10000 77`):

| | Before | After |
| --- | ---: | ---: |
| Strikeouts (%) | 19.43 | 18.79 |
| Walks (%) | 12.12 | 12.70 |
| Swings (% of pitches) | 40.57 | 42.06 |
| Swings that he tried to stop (%) | 0.53 | 4.32 |
| Pull / middle / opposite (%) | 29.5 / 44.3 / 26.2 | 29.5 / 44.3 / 26.2 |

So strikeouts fall by about 0.6 points and walks rise by about 0.6. The walks were already too many (MLB about 8.5), and this makes that a little worse. Runs go up in both sets; the two sets do not agree on how much.

## 5. What is left

- **Too few are ruled a swing:** 1.4 a game, against up to 2.7 in MLB. The umpire's line and his errors are not in this change.
- **Hitters chase too little.** The swing share at pitches 9 to 26 cm off the plate was already about 12% with no stops at all (MLB 23). With the late stops it is about 11%.
- The slowed bat meets the ball about once a game. In Statcast fouls and balls in play with a bat under 50 mph come to 1.5 a game.

## 6. How to repeat

```
cd sim
cargo run --release -p bb_game --example checked_swing_probe -- 80 1000
cargo run --release -p bb_game --example swing_result_probe -- 10000 77
cargo run --release -p bb_cli -- games --n 300 --seed 0
cargo run --release -p bb_cli -- games --n 300 --seed 1000
```
