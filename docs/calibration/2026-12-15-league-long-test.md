# Long all-computer league test (2026-12-15)

Branch `claude/league-long-test`, from main after M6 bullpens (PR 29). Nathan's request: run the league with every club managed by the computer for at least one full 162-game season, and two or more with the off-season, save and load between them, and look for anything off or impossible.

## What was run

- `sim-cli league new --seed 20261215` (30 clubs, 162 games, 2,430 games over 185 days), then `sim-cli league advance --days 45` called again and again. **Every call reopens the save file**, so the save was loaded about 15 times, including in the middle of each season and right after each off-season. The off-season (development, retirement, the draft, contracts, free agency, cuts, trades) ran twice in full, between seasons 1 to 2 and 2 to 3, and season 3 was played to day 45.
- Checker: `cargo run --release -p bb_league --example long_test -- <save.bbl>` (new, `sim/crates/bb_league/examples/long_test.rs`). It opens a save read-only and prints the tables below. It decodes every regular-season box score and adds them up against the season totals.
- The numbers are from the saves taken at the end of each season (after the playoffs, before the off-season). MLB figures are 2024 and **recalled, not rechecked** (the same caveat as the [M6 note](2026-12-15-m6-bullpens.md)).
- Machine: 4 cores, 16 GB.

## Time

| | Season 1 | Season 2 |
|---|---|---|
| Wall time, regular season, playoffs and 900 farm games | about 20 min | about 22 min |
| Games played (league, playoff, farm) | 2,430 / 29 / 900 | 2,430 / 35 / 900 |
| Time a game on one core | about 1.3 s (1.26 s in the middle, 2.0 s on the short playoff day) | the same |
| Save file | 209 MB at the end of season 1; 417 MB after season 2 (logs 1.1 GB raw, 2.7 to 1 compressed) | |
| `league verify` | good, 18 s then 26 s | |

No hang and no crash in 2 seasons, 2 off-seasons and part of a third. The biggest game log is 2.0 to 2.2 times the median (a 21-inning game in season 1), so no game was far slower than the rest by that measure. Individual game times are not recorded anywhere; log size is the stand-in.

## Farm bullpen rerun (2026-12-16)

**Both seasons passed.** All 3,600 farm sides finished with at least one unused pitcher. Across 57,515 outings in 6,730 games, one pitcher reached 120 (player 10946 in farm game 250753) and none went over. Both season-end saves passed `league verify` and `long_test` reported zero problems.

| Regular season | Earlier season 1 | Rerun 1 | Earlier season 2 | Rerun 2 |
|---|---:|---:|---:|---:|
| Runs per team-game | 3.82 | 3.76 | 3.91 | 3.81 |
| Home runs per team-game | 1.36 | 1.37 | 1.41 | 1.38 |

Each season had 2,430 regular games (4,860 team-games). Both teams together averaged 7.51 runs and 2.73 home runs in season 1 (18,250 runs, 6,639 homers), then 7.63 and 2.76 in season 2 (18,536 and 6,713). Scoring is still low and home runs high against the comparison below. The two runs used different versions of main, so the differences cannot be attributed to the bullpen alone.

| Check | Rerun 1 | Rerun 2 |
|---|---:|---:|
| Regular / playoff / farm games | 2,430 / 37 / 900 | 2,430 / 33 / 900 |
| Most pitches in one outing, same order | 107 / 104 / 107 | 107 / 102 / 120 |
| Farm sides with exactly one unused pitcher | 10 | 11 |
| Farm sides with none left | 0 | 0 |

Same seed and 45-day steps as above, four threads, all clubs computer-managed. At each season end run the checker above and `cargo run --release -p bb_league --example farm_outings -- <save.bbl>` from `sim/`. The latter compares each game's pitching lines with its own starting roster, including the bullpen. It checks every saved season. A later trade or call-up cannot change that count.

An early rerun used every pitcher in a 19-inning game (150433). Holding back the last spare only for routine changes still left that club empty in games 150433 and 150448. The manager now lets spare starters work long relief and saves the last one for a vacant mound or a pitch limit. At 120 he checks before the next pitch even during an at-bat, subject to the minimum batters rule. A tired regular reliever still comes before any spare. The workload tradeoff remains worth watching. One reliever worked five consecutive days in season 1.

**Second offseason and first 45 days of season 3.** The first pass exposed a reliever starting another inning at 113 pitches in farm game 350110. He owed three more batters and reached 125. The manager now replaces a reliever at 100 or more before he starts another inning. No reliever in either full season reached 100 (the high was 97), so this change could first apply in season 3. The replay started from the verified season 2 save. The reliever left at 113 in game 350110. The final save verified (digest `eb5f69a479be590a`). In the additional 607 regular and 225 farm games the highs were 106 and 120 pitches respectively. Across all 7,562 games no pitcher exceeded 120 and every side in all 2,025 farm games had at least one unused pitcher.

`cd sim && cargo test --workspace --release` passed 863 tests with 0 failures and 5 ignored. The rest of this note records the earlier run.

## The league against MLB

| | Season 1 | Season 2 | MLB 2024 (recalled, not rechecked) |
|---|---|---|---|
| Runs per team-game | 3.82 | 3.91 | 4.39 |
| AVG / OBP / SLG | .241 / .302 / .403 | .243 / .302 / .410 | .243 / .312 / .399 |
| K% / BB% | 21.2 / 7.8 | 20.9 / 7.6 | 22.6 / 8.3 |
| HR per team-game | 1.36 | 1.41 | 1.12 |
| Doubles per team-game | 1.38 | 1.41 | about 1.6 |
| Runs allowed per 9 (earned runs wait for the scorer's errors, so this is not ERA) | 3.82 | 3.91 | 4.39 (ERA 4.07) |
| K/9, BB/9 | 7.89, 2.89 | 7.78, 2.84 | 8.6, 3.1 |
| Pitchers per team-game | 4.22 | 4.23 | about 4.4 |
| Starter innings per start | 5.76 | 5.76 | 5.2 |
| Starter pitches per start (most in a start) | 83.5 (107) | 83.3 (107) | about 86 |
| Starts of under 3 innings / of 7 or more | 4.7% / 15.8% | 4.6% / 15.9% | |
| Reliever innings per appearance | 1.00 | 1.00 | about 1.0 |
| Complete games / shutouts | 9 / 1 | 10 / 3 | about 30 / 20 |
| Saves (holds) | 1,311 (2,284) | 1,282 (2,199) | about 1,200 saves |
| One-run games | 32.8% | 30.6% | about 28% |
| Extra-inning games | 10.3% | 9.8% | about 8 to 9% |
| Pitches per PA | 3.54 | 3.53 | 3.9 |
| Best and worst record | 101-61, 61-101 | 106-56, 61-101 | |
| Spread of win percentage (standard deviation) | .069 | .073 | about .065 |
| Teams of 100+ wins / 100+ losses | 3 / 1 | 3 / 2 | |

Read: scoring is low by about 0.5 runs a team-game (the same gap the M6 note flagged), made of a low walk rate, fewer doubles, and a home-run rate 20 to 25% above MLB. Pitching lines are close. Starters work a little too long (5.76 against 5.2 innings), which is why relief work is a bit short and complete games a little rare (a top starter never goes past 107 pitches). The standings spread is realistic: luck alone gives .039, MLB about .065, and the league gives .07. Blown saves are **not recorded** by the scorer, so none can be reported.

## Rest and use

| | Season 1 (before the fix) | Season 2 |
|---|---|---|
| Days between a pitcher's starts | mostly 5 and 6; 4 days: 18, 3 days: 3, 2 days: 1, 1 day: 6 | 5 and 6 and 7; 4 days: 2; nothing shorter |
| Starters who started on back-to-back days | **6** | 0 |
| Relievers' days in a row (appearances ending a run of 1, 2, 3, 4 days) | 8,515 / 3,572 / 1,535 / 7 | 7,903 / 3,416 / 1,581 / 5 |
| Most days in a row by a reliever | 4 | 4 |
| Most appearances by one reliever in a season | **114** | **102** |
| Mean appearances by a reliever | 50.5 | 51.8 |

No reliever ever pitched on 5 days in a row. 114 appearances is more than MLB's busiest relievers (about 80); the load model does not forbid it.

## Impossible things looked for

| Check | Result |
|---|---|
| Box scores against season totals (every batter and pitcher, PA through pitches) | all agree, both seasons |
| Linescores against the final score; the game record against the box score | all agree |
| Wins equal losses; runs scored equal runs allowed equal batters' runs; 162 games a club | agree |
| Games that ended level, a game with no starter, or two starters on a side | none |
| A side that made fewer than 24 outs | none |
| A player on two clubs, a free agent on a club, a rostered player with no record | none |
| Club size 46 and active roster 26 for every club (after each off-season too) | yes |
| Pitchers on the active 26 | 11 to 15 in season 1, 12 to 14 in season 2 |
| Mean age on clubs; oldest | 28.3 and 39 in season 1; 27.8 and 40 in season 2 |
| A save that fails to load | none; `verify` good on both seasons |
| Injuries | **not modelled** (D18, league-spec §2.4, still later); nothing to check |
| A pitcher in two games on one day | none |

## Bug found and fixed

**Starters on back-to-back days (6 in season 1; two more on three days' rest).** A club's starter was `rotation[turn mod 5]` with no look at rest. The rotation is rebuilt as rosters change (44 trades in season 1), so the order moves under the turn counter and the pitcher who started yesterday can come up again. Examples: a starter of 101 pitches on day 77 starting again on day 78; a starter traded from MIA on day 133 to CHG starting again on day 136. Fix (`season.rs`, `lineup.rs`): the pitcher in turn is skipped if he pitched within the last three days (`MIN_STARTER_GAP` = 4); if nobody is rested the one in turn starts. Test: `season::tests::a_starter_on_short_rest_is_skipped`. Season 2, which had only 9 trades, shows none, which fits the cause. 

## Open problems, ranked

1. **Resolved in the rerun above.** Farm-league pitchers were worked to 134 to 170 pitches (six outings in season 1, all in farm games; the big-league games top out at 107). Farm games do not seem to take their pitchers out, and these outings go into the same load record as big-league outings, so a pitcher who comes up carries a false load. Needs a look at how farm sides are built and managed.
2. **Scoring is 0.5 runs a team-game low (3.8 to 3.9 against 4.4)** with home runs 20 to 25% high (1.36 to 1.41 against 1.12), walks low (7.6 to 7.8% against 8.3) and doubles low. The M6 note already had runs 0.17 higher than before M6 without a cause. Probably a calibration job on the league's hitters, or plate discipline (TASKS has the open discipline note).
3. **Relievers are overused at the top** (102 to 114 appearances for one man) while starters go too long (5.76 against 5.2 innings). The AI manager's choice of reliever and the starter hook want a second look (M6 policy and calibration).
4. **Blown saves and holds are not in the league lines** (the saves are in the box scores; blown saves are not computed anywhere), so this report can't count blown saves.
5. **Save size: 200 MB a season** (400 MB after two). Fine for now, but a 20-season save is 4 GB.
6. **Injuries are not modelled** (D18), so tired pitchers are never rested by injury and no one misses time.
7. Per-game time is not recorded; only log size stands in for it.
8. Traded or re-ranked rotations: the fix above skips a tired starter but does not re-order the rotation, so a skipped man waits a whole turn. A proper five-day plan (the manager picking the best rested starter) belongs with M6 policy.

## Check of the fix

Same seed, first 110 league days, new binary: before the fix the same 110 days had 4 back-to-back starts and 7 starts on three days' rest or less; after, **0 and 0** (gaps of 4 days: 29, 5 days: 918, 6 days: 1,593). Box scores still agree with the season totals; league rates are unchanged (3.80 runs a team-game). The first check of this run used a binary built before the fix and showed the old problem; it was rebuilt and rerun.

## Tests

`cargo test --release --workspace` in `sim/` after the fix: 850 passed, 0 failed, 5 ignored (65 test binaries; 18 minutes).
