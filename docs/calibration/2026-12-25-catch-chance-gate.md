# Catches by how hard they are, and by the way the outfielder runs (2026-12-25, #141)

Measured on main with PR #810 (fielders' reach for low balls) and PR #815, before and after this change.

## 1. Result

- **The old gate was too easy.** A fly was "routine" when a formula said the outfielder got there with a second to spare. The game caught 99.7% of those (713 of 715), so the gate said nothing about the hard ones.
- **The new gate is MLB's own record.** Statcast gives each ball a chance of a catch. The game's outfielders now play MLB's own balls of 2024, each with the run MLB's man had to make.
- **They showed one large fault.** Runs to the side were right. Runs straight in, and above all straight back, were much too easy: of the balls straight back that MLB caught 33% of the time, the game caught 98%.
- **The cause.** A ball hit straight at a man shows him only whether to go in or back, not how far, so he does not run flat out to a known spot (§4). The game's outfielder did.
- **Now** he runs slower straight in and straight back under a ball in the air (`FielderAttrs::in_slow`, `back_slow`). The game then agrees with MLB in every group of all balls to within 3 points (§5). Fly balls fall for hits .109 of the time, before .076 (MLB .129), and runs are 4.42 a team-game, before 4.05 (MLB about 4.4).

## 2. Data

- **MLB.** Savant's Outs Above Average plays, all 30 teams, 2024: 36,234 balls with an outfielder responsible. Each has his start (15 ft squares), the feet to where the ball came down, Savant's chance of a catch and the result. The [ground-ball note](2026-12-23-ground-ball-hits.md) found this source; the [going-back note](2026-12-13-going-back-catches.md) did not have it. 34,006 are matched to the season's balls in play for the launch. An error is not a catch (63 of these balls; they counted as catches until PR #828 was merged, which made MLB's shares up to 0.3 points too high, and 0.8 in 2023).
- **Time.** Savant does not give it. It is read back from the chance and the distance with Savant's catch-rate grid. Check: it is a median 0.43 s longer than the flight the game gives the same launch, which is the pitch's own flight (0.41 s).
- **The distance is to the landing spot, also for a catch.** Checked on runs to the side: against the game's flight of the same launch, the caught balls were not measured shorter than the dropped ones (+2 ft against +1 ft). So the numbers by direction do not come from measuring caught balls to the glove.
- **Game.** `examples/of_chance_replay.rs`: the launch is moved until the game's typical ball comes down at the same time and distance from home, and the outfielder starts the same run away from it. 8,345 of 9,903 balls have such a launch. Balls that an infielder of the game catches are left out.
- **Script.** `analysis/statcast/outfield_chances.py`; its header has the commands. Fetching takes about 2 minutes and playing the balls 1.

## 3. MLB by direction

The handicap is the feet to add to every run so that Savant's grid gives the catches seen. 0 is the average run, + is harder.

| Way he runs (0° = straight in) | Balls | MLB | Game before | Game now |
| --- | --- | --- | --- | --- |
| 0–30° in | 815 | +2.7 | −6.4 | +2.4 |
| 30–60° | 989 | +0.3 | −4.8 | +0.5 |
| 60–90° | 1,024 | −1.5 | −3.0 | −2.5 |
| 90–120° | 1,485 | −3.5 | −3.3 | −2.8 |
| 120–150° | 1,576 | −2.8 | −7.2 | −2.3 |
| 150–165° | 599 | +7.0 | −9.9 | +7.2 |
| 165–180° back | 429 | +9.6 | −11.4 | +7.3 |

- The rise toward straight in and straight back is smooth in 5° to 15° steps, and it is there with the game's flight times in place of Savant's.
- It is not the wall. Balls straight back that come down 20–35 ft and 35–60 ft short of the fence fall behind Savant's chance as much as those at the fence.
- Statcast's 2017 study found only going back different, by 1 ft/s ([Petriello, MLB.com](https://www.mlb.com/news/catch-probability-updated-to-include-direction-c232532408)). These balls show more, on top of Savant's own allowance.

## 4. Why

- [McLeod & Dienes 1996](https://didawiki.di.unipi.it/lib/exe/fetch.php/geospatialanalytics/gsa/mcleod_1996_do_fielders_know_where_to_go_to_catch_the_ball_or_only_how_to_get_there.pdf) filmed six skilled fielders on balls hit in line with them. They were still running as they caught the ball, and ran more slowly when a higher ball gave them more time. They kept the ball's rise in their view steady. That brings a man to the ball as it comes down. It does not tell him where that is, so he does not gain time early.
- Expert outfielders do not start later on such balls ([Oudejans, Michaels & Bakker 1997](https://doi.org/10.1080/026404197367029), Table 2: feet 313–368 ms, one false start forward in 180). So a late start is not the cause.
- Going back, he also runs with his head turned to the ball (Statcast's reason for the 1 ft/s).
- **Inference, not measured:** that these two are the whole cost. The studies do not give its size. The size is fitted.

## 5. What is built

`line_loss` in `live.rs` takes a part of an outfielder's top speed while the ball is in the air: 1.1 m/s straight in (full within 40° of the line through home, none past 65°) and 2.9 m/s straight back (full within 10°, none past 38°). Once the ball is down he runs flat out, less the old 1 ft/s going back. His plan counts the slower run too: where he can meet the ball, when he must turn from the wall, and when to call for it.

Share caught:

| Statcast's chance | Balls | MLB | Game before | Game now |
| --- | --- | --- | --- | --- |
| 3–25% | 1,002 | .114 | .252 | .094 |
| 25–50% | 523 | .392 | .733 | .386 |
| 50–75% | 1,078 | .651 | .841 | .655 |
| 75–90% | 1,964 | .859 | .938 | .860 |
| 90–95% | 2,121 | .949 | .975 | .959 |
| 95% and more | 1,409 | .974 | .986 | .983 |

The values were fitted on these same balls (with other random draws), so the table shows the fit. **Separate test: 2023,** which had no part in the fit (33,400 balls matched, 8,057 played):

| 2023 | MLB | Game now |
| --- | --- | --- |
| 3–25% | .093 | .115 |
| 25–50% | .399 | .385 |
| 50–75% | .658 | .641 |
| 75–90% | .876 | .876 |
| 90–95% | .949 | .947 |
| 95% and more | .965 | .975 |

By direction the handicaps of 2023 are +2.2, +1.0, −1.5, −4.3, −2.5, +6.0, +8.7 ft in MLB and +2.9, +0.4, −2.4, −3.1, −1.8, +6.0, +6.7 in the game, from straight in to straight back.

Tried and dropped: a slower build-up of speed in place of a lower top speed. It fell too far below MLB on long flights.

**The gate** (`tests/catch_chance_gate.rs`) plays 915 of the balls. It asks for at least 97% of the routine balls, fewer catches in each harder group, at most 25% of the five-star balls, and a share within 15 points of MLB's for each way of running.

## 6. Games

300 games a set, seed 0 [seed 1000]: runs 4.05 → 4.45 [4.05 → 4.39], fly-ball hits .075 → .113 [.076 → .104], line-drive hits .659 → .695 [.633 → .665], ground-ball hits .262 → .269 [.269 → .270]. K, BB and home runs do not move beyond the noise.

## 7. Limits and leads

- **The jump is now 2 ft short.** Statcast's jump (feet toward the ball in the first 3 s) is 33.5 ft; the game had 33.3 and has 31.5 (120 games). So real outfielders lose less early in the run, and more late, than a lower top speed gives. Building the steering by the ball's rise would show this. An outfielder on an easy fly would then also arrive with the ball and not wait under it.
- Straight in, the game's curve is too steep: under a 50% chance it catches too few (.06 against .21; the same in 2023) and over 75% too many. MLB's fielders differ from each other and the game's average men do not.
- Line-drive hits are now above MLB's .63. MLB's own balls fit, so the cause is which line drives the batters hit.
- Infielders are not measured.
