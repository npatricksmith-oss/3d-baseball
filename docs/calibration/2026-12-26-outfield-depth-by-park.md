# Outfielders stand deeper in Denver

**In the game, outfielders stood on the same spots in every park. At Coors Field they stand about 10 ft deeper, because the ball flies farther in thin air. Now they do so in Denver too. Triples there fall by half, and scoring goes from 1.40 to 1.33 ± 0.04 times normal. Coors Field is at 1.25.**

## What was wrong

The [note on Denver's walls](2026-12-26-denver-walls.md) said that Denver does not score too much (1.31 ± 0.06). That was one set of 220 games, before PRs #884 and #887. On main at `2d34892a`, 510 pairs of games gave **1.40 ± 0.04**.

Every ball in play of the Rockies' home and road games from 2023 to 2025 (25,456 balls, [Baseball Savant](https://baseballsavant.mlb.com/statcast_search)) shows where the extra runs came from. Shares of the balls in play:

| | Singles | Doubles | Triples | Home runs | All hits |
| :--- | ---: | ---: | ---: | ---: | ---: |
| MLB, Coors Field | .234 | .073 | .010 | .047 | .365 |
| MLB, the same clubs on the road | .209 | .065 | .006 | .048 | .327 |
| Game, Denver before | .197 | .098 | .021 | .060 | .376 |
| **Game, Denver now** | **.200** | **.095** | **.011** | **.064** | **.370** |
| Game, the other 29 parks | .202 | .071 | .006 | .050 | .328 |

Hits rise by a similar share in both. At Coors Field the extra hits are mostly singles in front of deep outfielders. In the game they were doubles and triples behind them.

## Where outfielders stand

Savant gives the starting spot of each outfielder for each plate appearance ([fielder positioning](https://baseballsavant.mlb.com/visuals/fielder-positioning)). The rows do not name the park. But a club plays half its games at home, so the shift at home is twice the shift of its batters' mean from the league mean. This uses 1,070 batter seasons, 2023 to 2025. In feet, plus is deeper:

| Park | Height | Left | Center | Right | Center in 2023, 2024, 2025 |
| :--- | ---: | ---: | ---: | ---: | :--- |
| **Coors Field** | 5,190 | **+10.0 ± 0.8** | **+10.8 ± 0.7** | **+7.7 ± 0.9** | +10.6, +10.4, +11.6 |
| Arizona | 1,086 | +2.5 | +3.5 | +4.6 | +2.7, +3.6, +4.5 |
| Atlanta | 1,001 | +10.4 | +5.3 | +3.8 | +6.9, +3.9, +5.2 |
| Boston | 21 | −18.0 | −2.8 | +6.3 | −2.1, −4.2, −2.2 |
| Cleveland | 653 | −11.0 | −8.8 | −6.6 | −11.4, −6.7, −8.3 |

Boston is a check of the method: the left fielder stands far in, in front of the Green Monster. Savant's table by club does not show these shifts, because its positions are corrected.

## The change

`FieldCall::place` puts the three outfielders 2.0 ft deeper for each 1,000 ft of the park's height above 500 ft, the mean height of the MLB parks. That is Coors Field's mean shift of 9.5 ft, divided by its height above that mean. Denver's men stand 9.6 ft deeper. The parks between 500 and 1,100 ft get 1.2 ft at most. Parks below 500 ft do not change, so games at Cedar Hollow, and with them the two standard sets, stay the same.

One park gives this number. The other MLB parks are too low to test it: without Coors Field the fit gives 1.5 to 4.2 ft for each 1,000 ft, with an error of 2 to 3 ft.

## Result

The same clubs and seeds, league players, each park's own weather, 495 games in Denver against 495 in the other 29 parks. The other parks were not played again.

| Times normal | Runs | Singles | Doubles | Triples | Home runs | Strikeouts |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| Before | 1.40 ± 0.04 | 1.01 | 1.51 ± 0.05 | 5.0 ± 0.5 | 1.29 ± 0.06 | 0.98 |
| **Now** | **1.33 ± 0.04** | 1.02 | **1.41 ± 0.05** | **2.6 ± 0.3** | 1.33 ± 0.06 | 0.98 |
| Coors Field, [2023 to 2025](https://baseballsavant.mlb.com/leaderboard/statcast-park-factors?type=year&year=2025&batSide=&stat=index_wOBA&condition=All&rolling=3) | 1.25 | 1.16 | 1.20 | 2.01 | 1.05 | 0.90 |

Game by game, runs fall by 0.61 ± 0.23, triples by 0.56 ± 0.05 and doubles by 0.39 ± 0.12.

## What is still not like the major leagues

- **Too many home runs in Denver** (1.33 against 1.05). Not explained. Batted balls leave the bat 0.8 mph faster in Denver than in the other parks; in MLB the two are equal.
- **Strikeouts fall less than in MLB** (0.98 against 0.90), so fewer balls are put in play and fewer become singles. Not explained.
- **In every park, too many hard line drives become doubles** (.283 of line drives; MLB .195).
- **Outfielders do not yet allow for the fence,** as in Boston and Cleveland.

## To measure again

`analysis/statcast/of_depth_by_park.py` (spots) and `analysis/statcast/coors_batted_balls.py` (balls in play). The game side plays the clubs of a new league with `Game::from_spec_park`, once in Denver and once in one of the other 29 parks in turn.
