# Denver gets normal walls

**Denver's walls go from 29.5 ft all around to 13, 12 and 14 ft, as first designed. Scoring there stays the same. Home runs nearly double, and there are fewer doubles and triples. With league players, Denver scores 1.31 ± 0.06 times normal; Coors Field is at 1.25.**

> Corrected the same day: with more games and the newer main, Denver scored 1.40 ± 0.04 times normal, which is too high. One cause was the outfielders' depth. See [outfielders stand deeper in Denver](2026-12-26-outfield-depth-by-park.md).

## Why

The walls were 29.5 ft for one reason: to keep Denver's scoring under a limit of 1.20 times normal ([note of 2026-12-17](2026-12-17-park-factors.md)). Nathan removed that limit on 2026-12-26. The limit also gave Denver more foul ground than its first design. That goes back too.

| | Distance L/C/R | Wall L/C/R | Back/side | Side walls start to close in |
| :--- | :--- | :--- | :--- | :--- |
| Before | 341/425/341 | 29.5/29.5/29.5 | 80/65 | 270 ft down the line |
| Now | 341/425/341 | 13/12/14 | 78/64 | 100 ft down the line, as in all parks |

All in feet. For comparison, Coors Field is [347/415/350](https://statsapi.mlb.com/api/v1/venues/19?hydrate=fieldInfo), with walls of [8 to 16.5 ft](https://www.mlb.com/news/coors-field-outfield-walls-being-raised-c165840326).

## Result

300 games in each field, seeds 0 to 299, average players, calm and dry 70 °F air, on main at `8d799608`. Counts are for both teams in a game. No rules warnings.

| Field | Runs | Times normal | Home runs | Doubles | Triples |
| :--- | ---: | ---: | ---: | ---: | ---: |
| Cedar Hollow (normal) | 9.00 | 1.00 | 1.79 | 3.53 | 0.21 |
| Denver before | 13.22 | 1.47 ± 0.05 | 1.34 | 5.65 | 2.66 |
| **Denver now** | **13.32** | **1.48 ± 0.05** | **2.47** | **4.56** | **2.26** |
| Trial: Coors Field's size and walls | 13.85 | 1.54 ± 0.05 | 2.97 | 5.16 | 1.38 |

Against the walls before, game by game: runs +0.10 ± 0.22, home runs +1.13 ± 0.08, doubles −1.09 ± 0.10, triples −0.40 ± 0.08. Each ± is one standard error.

## Is Denver's scoring too high? The first test said no

The table above compares Denver with one other field, and all players are average. Baseball Savant's figure for Coors Field compares it with all major league parks, with real players in real weather. So the same clubs (one new league, 12 clubs, 220 pairs of games) played each game once in Denver and once in one of the other 29 parks in turn, each in its own weather. Outfielders already threw as in the [note on hard throws](2026-12-26-hard-throw-on-triples.md).

| Times normal | Runs | Singles | Doubles | Triples | Home runs | Strikeouts |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| Denver | **1.31 ± 0.06** | 1.03 ± 0.03 | 1.54 ± 0.08 | 4.0 ± 0.6 | 1.16 ± 0.08 | 0.97 ± 0.02 |
| Coors Field, [2023 to 2025](https://baseballsavant.mlb.com/leaderboard/statcast-park-factors?type=year&year=2025&batSide=&stat=index_wOBA&condition=All&rolling=3) | **1.25** | 1.16 | 1.20 | 2.01 | 1.05 | 0.90 |

- **Runs agree with Coors Field** inside the error of the test. The [full season of 2026-12-26](2026-12-26-full-season.md) gave 1.18 for one season, before the hard throws. So 1.48 says more about the test than about Denver. Which part of the test makes it higher (average players, the one field, or the calm air) is not measured.
- **The thin air is right.** The game carries a fly ball of 98.5 mph and 28° 22.5 ft farther at 5,190 ft than at 450 ft. Savant gives 23.5 ft for the height of Coors Field in 2025.
- **Triples rose from about 0.3 to about 2 a game in Denver on 2026-12-24**, when outfielders began to lob the ball in (PR #761). The note on hard throws corrects a part of that.

## What is still not like the major leagues

- Denver has too many doubles and triples and too few singles. Two causes are possible and not tested: how deep outfielders stand in Denver (the game uses the major league average spots in every park), and the shape of the field.
- The game uses the same ball in every park, so it needs no humidor. Since 2002 the Rockies keep their baseballs in one, which makes them a little less lively. Coors Field gave 1.53 times normal runs before it and 1.30 in the five years after ([ESPN](https://www.espn.com/fantasy/baseball/story/_/id/22542055)). The drug tests that began in 2003 can be a part of that fall. The runs above give no reason to add one now.

## To measure again

From `sim/`: `cargo run --release -p bb_game --example park_factors -- 300 27`. The 1,000-game table of all parks in the [note of 2026-12-20](2026-12-20-club-parks.md) was not run again.
