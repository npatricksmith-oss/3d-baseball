# Why clubs made twice MLB's errors (2026-12-26, #908, part of #873)

**In short.** A league club made 169 errors in 162 games, twice MLB's 84 to 88. There were two causes. Good and bad fielders differed far too much, and even average infielders threw too wildly to a first baseman who left the bag, or dropped good throws, too often. Both are corrected against 20,386 real throws. In 200 games between clubs of differing players, a club now makes 76 errors a season; before, 130. The mix is right too: about half are throws, not three in four. Most of what is still missing are throws by pitchers and catchers (MLB 15 a club; the game about one).

## 1. What a real throw to first does

Baseball Savant follows every throw to first by a second baseman, third baseman or shortstop that comes within 8 ft of the bag ([First Base Receiving](https://baseballsavant.mlb.com/leaderboard/first-base-scoops-receiving)). Script: `analysis/statcast/throws_to_first.py`. All 20,386 throws of 2024 that it lists by thrower are used; 2023 (20,844) agrees.

| Throws with 0.2 s or more to spare | Share, 3B | Share, SS | Gives the out |
| --- | --- | --- | --- |
| On target | 79.0% | 79.5% | 99.8% |
| More than 5 ft to the side | 4.4% | 5.5% | 88% |
| Above 7 ft | 6.6% | 6.1% | 93% |
| Low | 3.8% | 3.3% | 95% |
| Scooped or on a bounce | 6.2% | 5.6% | 75 to 77% |

- **To the side.** With time to spare the throws of third basemen and shortstops are spread by 1.17 to 1.20 degrees. The game's 1.2 was right.
- **On close plays** they are spread 1.6 to 1.7 times as wide. The game made a hurried throw off balance three times as wide.
- **Up and down.** They are spread by about 0.6 m at the bag. The game had only the part that comes from speed, about 0.3 m, so no throw ever came in on a hop. The middle throw is 1.23 to 1.30 m up just before the bag; the game's was 1.55 m.
- **From man to man** the spread differs by about 6% (one standard deviation) once the luck of a season is taken out. League players differed by 20%.

Fielding errors differ from man to man by about a quarter at each position, throwing errors by a quarter to 40% ([Stats API](https://statsapi.mlb.com/api/v1/stats?stats=season&group=fielding&season=2024&sportId=1&playerPool=All), 2018 to 2025). In the game, ten points less `Hands` meant six times as many dropped throws.

## 2. What the first baseman did wrong

1. **He left the bag for throws that he could reach from it.** He is poor at seeing how far off a ball is and good at seeing how far to the side it goes. The game mixed the two, so his early looks took him off the bag.
2. **He dropped good throws.** When he stretched toward the thrower, the game counted that as a reach to his side, and made the catch harder. He dropped about 1.5% of good throws (MLB at most 0.24%, [glove-muffs note](2026-12-05-glove-muffs.md) §3.3), and the scorer blamed the thrower.
3. **He did not jump.** He took nothing above 2.4 m. In MLB 99% of the throws at 2.4 to 2.5 m are held, half at 3.0 m.

## 3. What changed

| | Before | Now |
| --- | --- | --- |
| Spread of a hurried throw off balance (`K_RUSH`, `K_OFF`) | 3 times | 1.8 times |
| Throws are also off up and down (`PITCH_PER_YAW`) | no | 0.7 of the spread to the side |
| An infielder's throw to first is meant to arrive | 1.3 m up | 1.05 m up |
| The first baseman leaves the bag | on his doubt about distance as well | only when he believes that the throw passes out of his reach from it |
| A throw in the dirt | a loose ball at once | he keeps his foot on the bag and tries to scoop it (`live/bag_throw.rs`) |
| Highest throw at a base | 2.4 m | 2.75 m |
| The glove on a ball that has just bounced (`K_VIEW`) | 0.7 | 1.3 |
| Ten points of `Hands` or `ArmAccuracy` | 20% | 6% |

`K_VIEW` was fitted before to all balls that a glove missed. MLB counts only the misses that are scored as errors. It is now fitted to those.

Saved leagues keep the stored values and grades of their players. Only what a grade means on the field is new (`game_spec::fielder`).

## 4. After

All numbers here are on top of the batted-ball directions of #166 and the fielders' speed of #801, which reached main just before this.

Throws of average players to first, 1,601 throws, with 0.2 s or more to spare:

| | On target | Wide | High | Low, scoop or bounce |
| --- | --- | --- | --- | --- |
| 3B, the game | 84.4% | 4.4% | 7.4% | 3.8% |
| 3B, MLB | 79.0% | 4.4% | 6.6% | 10.0% |
| SS, the game | 85.9% | 3.1% | 8.0% | 3.0% |
| SS, MLB | 79.5% | 5.5% | 6.1% | 8.9% |
| Gives the out, the game | 99.6% | 85% | 92% | 80% |
| Gives the out, MLB | 99.8% | 88% | 93% | 83% |

Errors a club and 162 games, 200 games between clubs of differing players (`cargo run --release -p bb_league --example exhibition_errors -- 200 200`):

| | Before | Now | MLB 2024 |
| --- | --- | --- | --- |
| Fielding and catching | 36.5 | 38.5 | 45.4 |
| Throwing | 94.0 | 37.3 | 42.2 |
| of these, 3B | 35.6 | 12.6 | 8.2 |
| of these, SS | 27.1 | 6.9 | 8.5 |
| of these, 2B | 11.3 | 1.2 | 4.4 |
| of these, pitcher and catcher | 4.1 | 0.8 | 15.0 |
| Together | 130.4 | 75.7 | 87.6 |

One standard error of the total is about 5 now.

The standard games (average players, 300 games from seed 0 [300 from seed 1000]):

| | Before | Now | MLB |
| --- | --- | --- | --- |
| Runs a team and game | 4.71 [4.66] | 4.72 [4.58] | 4.4 to 4.6 |
| Ground balls that are hits | .257 [.249] | .249 [.243] | .24 |
| Double plays and more, share of ground balls | 6.3% [6.0%] | 6.1% [6.0%] | |
| Strikeouts | 20.7% [20.5%] | 20.9% [20.5%] | |
| Walks | 12.3% [12.3%] | 12.2% [12.5%] | |
| Steals that succeed | 79.0% [80.8%] | 77.2% [80.4%] | |

Runs stay the same: fewer wild throws, more fumbles.

## 5. What is left (#873)

- Pitchers and catchers make almost no throwing errors (MLB 15 a club). Bunts, pickoffs and passed balls are the plays to look at.
- Outfielders make about 14 throwing errors a club (MLB 4), as before. No measured spread of an outfielder's throw was found.
- Fewer throws come in on a hop than in MLB. The game's second basemen hurry fewer throws.
- The table was measured before three later changes to the game went in (#884, #887, #905). With them, the same 200 games give 73.3 errors a club and season (38.5 in the field, 34.8 on throws) and 4.10 runs a team and game.
- The full league season was not played again. The 30-club figure (169) and the two-club figure (130) are not the same measure: the second uses exhibition clubs.
- The [Value weights](2026-12-25-value-weights.md) of `Hands` and `ArmAccuracy` were measured with the old, wider differences. They now count these two skills for too much, and must be measured again.
