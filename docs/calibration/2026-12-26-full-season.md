# A full season against MLB (2026-12-26, #874)

**In short.** Thirty clubs played 2,430 games. The league as a whole looks like MLB: walks, strikeouts, on-base percentage, chances for an extra base and the spread of the standings are close. It scores about half a run a club and game more than MLB, mostly from home runs. Three things are not close, and each has an issue: clubs make twice as many errors (#908), the best hitters are much too good (#909), and too few runners are put out on the bases (#910).

## 1. What was played

One league of 30 clubs, seed 2026, season 1: 2,430 regular-season games, 35 playoff games and 900 farm games. The game is main `ed0ab9d` (2026-12-26). The scorer is version 12, from PR #900. `league verify` finds the save good, and the box scores agree with the season totals for every player.

It is one season of one league. A club's record moves by about 6 wins from luck alone, and the leaders change from season to season. The league's totals are steady.

MLB's numbers are from the [MLB Stats API](https://statsapi.mlb.com/api/v1/teams/stats?stats=season&group=hitting&season=2025&sportIds=1), seasons 2023 to 2025, shown as the lowest and highest of the three. Baserunning is from Baseball-Reference, [2024](https://www.baseball-reference.com/leagues/majors/2024-baserunning-batting.shtml) and [2025](https://www.baseball-reference.com/leagues/majors/2025-baserunning-batting.shtml) together.

## 2. The league's totals

| A club and game, or a rate | The league | MLB 2023–2025 |
| --- | ---: | ---: |
| Runs | 4.98 | 4.39–4.62 |
| Hits | 8.76 | 8.20–8.40 |
| Doubles | 1.75 | 1.59–1.69 |
| Triples | 0.26 | 0.13–0.15 |
| Home runs | 1.41 | 1.12–1.21 |
| Batting average | .249 | .243–.248 |
| Slugging | .434 | .399–.414 |
| Strikeouts | 21.8% | 22.2–22.7% |
| Walks | 8.4% | 8.2–8.6% |
| Stolen bases | 0.64 | 0.71–0.75 |
| Caught stealing | 0.18 | 0.18–0.20 |
| Double plays grounded into | 0.67 | 0.64–0.71 |
| ERA | 4.38 | 4.07–4.33 |
| WHIP | 1.34 | 1.27–1.31 |

Triples are almost twice MLB's. The work on the direction of batted balls (#166, #167) and on fast fielders (#801) was not in this build and will move these totals, so nothing is tuned here.

12% of runs are unearned (MLB about 8%), because of the errors in section 5.

## 3. Baserunning

| | Taken | Chances | The league | MLB |
| --- | ---: | ---: | ---: | ---: |
| First to third on a single | 2,651 | 8,425 | 31.5% | 32.0% |
| Second to home on a single | 3,222 | 4,928 | 65.4% | 60.9% |
| First to home on a double | 1,171 | 2,372 | 49.4% | 38.7% |
| All extra bases | 7,044 | 15,725 | 44.8% | 42.2% |

A club has 3.24 chances a game (MLB 3.23). It makes 0.18 outs on the bases (MLB 0.27). So runners go home more often than in MLB and are still put out less often (#910).

## 4. Parks

The league measures each park from its own games, home against road. The test of 2026-12-20 played 1,000 games between average players in each park ([note](2026-12-20-club-parks.md)). The two measurements share no games.

- Over the 30 parks they agree well: correlation 0.76 for runs and 0.83 for home runs.
- The factor that the statistics use after one season (pulled toward 100) misses the park test by 5 points of 100 on average. The raw factor misses by 6. With no factor at all, as before, the miss was 8. (Root mean square; the park test is scaled so that the 30 parks average 1.)
- Denver has the highest raw run factor (118) and San Francisco the lowest (77). They are also the highest and the lowest in the park test.

## 5. Errors

A club makes 169 errors in 162 games (MLB 84). Average players make 95 ([note](2026-12-25-putouts-assists-errors.md)), so most of the extra errors come from the league's own players.

| Errors of one club | The league | MLB |
| --- | ---: | ---: |
| Pitcher | 7 | 11 |
| Catcher | 0.5 | 11 |
| First base | 14 | 7 |
| Second base | 15 | 10 |
| Third base | 48 | 16 |
| Shortstop | 37 | 16 |
| Left field | 11 | 4 |
| Center field | 15 | 4 |
| Right field | 21 | 5 |

## 6. Clubs and players

| | The league | MLB 2023–2025 |
| --- | ---: | ---: |
| Best club, worst club (wins) | 110, 62 | 97–104, 41–50 |
| Spread of winning percentage (standard deviation) | .075 | .071–.080 |
| Qualified hitters | 254 | 129–145 |
| Best batting average | .353 | .331–.354 |
| Men who hit .300 | 18 | 7–9 |
| Spread of batting average | .034 | .022–.025 |
| Most home runs | 78 | 54–60 |
| Men with 40 home runs | 36 | 4–7 |
| Best OPS | 1.167 | 1.066–1.159 |
| Lowest OPS of a qualified hitter | .523 | .582–.613 |
| Spread of OPS | .116 | .079–.086 |
| Best ERA | 2.10 | 1.97–2.38 |
| Most strikeouts by a pitcher | 271 | 228–281 |
| Most wins by a pitcher | 24 | 18–20 |
| Most stolen bases | 99 | 49–73 |

Pitchers and the standings fit. Hitters are too far apart (#909). Clubs also seldom rest a man, so about twice as many hitters qualify.

Pitcher use is near MLB: 4.55 pitchers a club and game, and 5.34 innings a start. The busiest reliever pitched in 110 games, against 70 to 80 for the busiest in MLB.

## 7. The league's own constants

Runs a win 10.5, FIP constant 3.11, wOBA scale 1.18. The run expectancy with the bases empty and nobody out is 0.55 runs, with the bases loaded 2.36.

## 8. How to do it again

In `sim/`, with `FILE` a league file. The season took about 4 hours on 4 cores.

```
cargo run --release -p bb_cli --bin sim-cli -- league new --help
cargo run --release -p bb_cli --bin sim-cli -- stats league --file FILE
cargo run --release -p bb_cli --bin sim-cli -- stats team --file FILE
cargo run --release -p bb_league --example baserunning -- FILE
cargo run --release -p bb_league --example long_test -- FILE
```
