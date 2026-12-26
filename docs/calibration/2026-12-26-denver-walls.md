# Denver gets normal walls

**Denver's walls go from 29.5 ft all around to 13, 12 and 14 ft, as first designed. Scoring there stays the same. Home runs nearly double, and there are fewer doubles and triples.**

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

## What is still not like the major leagues

- **Scoring in Denver is too high, with the old walls too.** The test of 2026-12-20 gave 1.23. Main now gives 1.47 with the same walls. The change came from work merged since then. Which work is not traced.
- Coors Field from 2023 to 2025: runs 1.25, home runs 1.05, doubles 1.20, triples 2.01 times normal ([Baseball Savant](https://baseballsavant.mlb.com/leaderboard/statcast-park-factors?type=year&year=2025&batSide=&stat=index_wOBA&condition=All&rolling=3)). Ours now: 1.48, 1.38, 1.29 and about 11. The triples are far off.
- **One likely cause is the humidor.** Since 2002 the Rockies keep their baseballs in one, which makes them a little less lively. Before it, Coors Field gave 1.53 times normal runs, and 1.30 in the five years after ([ESPN](https://www.espn.com/fantasy/baseball/story/_/id/22542055)). The drug tests that began in 2003 can be a part of that fall. Our game has no humidor. This is not tested here.
- The triples need their own check: how deep the outfielders stand in a large park, and how they play a ball that goes past them.

## To measure again

From `sim/`: `cargo run --release -p bb_game --example park_factors -- 300 27`. The 1,000-game table of all parks in the [note of 2026-12-20](2026-12-20-club-parks.md) was not run again.
