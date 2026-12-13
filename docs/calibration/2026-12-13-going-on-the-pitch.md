# First to third remeasured; runners go with the pitch on a full count with two out (2026-12-13)

Branch `claude/project-thread-mcoqzb`, from main `64f6e2c`. Follows [first-to-third-by-spray §17](2026-12-03-first-to-third-by-spray.md#17-hard-grounders-remeasured-with-a-random-video-sample-2026-12-13).

## 1. Remeasured on main `64f6e2c`

`runner_timing`, 600 games (seeds 0–149, 150–299, 1000–1149, 1150–1299), against Savant 2024 singles (April–September, `analysis/statcast/first_to_third_spray.py`):

| Took third (put out, % of chances) | MLB 2024 | Sim |
|---|---:|---:|
| All outfield singles | 34% (0.8%) | 26% (1.9%) |
| LF / CF / RF | 17 / 37 / 46% | 16 / 24 / 35% |
| 0 / 1 / 2 out | 29 / 31 / 42% | 27 / 24 / 29% |
| CF straight in / RF straight in | 20 / 32% | 1 / 13% |

By outs and kind of ball (MLB without full counts; sim with them):

| | MLB GB / LD / FB | Sim GB / LD / FB |
|---|---|---|
| 0 out | 30 / 25 / 26% | 26 / 31 / 18% |
| 1 out | 32 / 27 / 27% | 18 / 30 / 19% |
| 2 out | 36 / 39 / 59% | 25 / 32 / 46% |

Two things stand out. (1) The sim's runner is put out on 7% of his attempts, MLB's on 2.3%: the sim's runner does not choose too timidly; his race is tighter than MLB's. Straight-in races (sim medians): secure 3.0–3.25 s, exchange 0.87–1.05 s, throw 88–90 mph, ball at third 6.05–6.5 s, runner 6.9–7.0 s; the outfielder charges 15–17 m. The one measured piece is the pickup (random MLB video, §17: about 0.3 s later in MLB). (2) MLB's full-count plays.

## 2. MLB: the full count

Statcast 2024, singles to the outfield with first taken and second open, by count (script in this note's §5):

| Took third | 0 out | 1 out | 2 out |
|---|---:|---:|---:|
| 3-2 count | 46% (105) | 54% (114) | **79%** (118) |
| Other counts | 28% (1,348) | 29% (1,603) | 39% (1,648) |

Retrosheet 2024 pitch strings mark a runner going on the pitch with `>` ([analysis/retrosheet/going_on_the_pitch.py](../../analysis/retrosheet/going_on_the_pitch.py); event files from the Chadwick mirror). Share of pitches with the runner on first going:

| Bases | 0 out at 3-2 | 1 out at 3-2 | 2 out at 3-2 | Any other count |
|---|---:|---:|---:|---:|
| First only | 25% | 28% | **94%** | 0–5% |
| First and second | 0% | 2% | **84%** | |
| First and third | 11% | 23% | 75% | |
| Loaded | 0% | 1% | **80%** | |

The two agree: if a runner who goes takes third about 80% of the time, 94% going gives the 79% seen with two out, and about 27% going gives about 43% with fewer out (seen 46–54%). With two out and a full count a forced runner loses nothing by going: strike three ends the inning, ball four sends him on, a foul sends him back, a ball in play forces him on.

The sim had no runner going on the pitch: every runner shuffled on every pitch (agent-models §6.1).

## 3. Built

`bb_agents::running::on_the_pitch` (a rule, no draw): a forced runner goes with two out and a 3-2 count. Going, he leaves at the shuffle's first step and runs from rest with his ordinary start (`ShuffleParams::go_at`): at a typical contact about 4 m past his primary lead at about 6 m/s, against the shuffle's 1.6 m at 3 m/s. The live play takes him over there; while he reads the contact cue he keeps accelerating instead of coasting. `bb_game::live::pitch_moves` gives each base's choice from the rules state before the pitch; the game passes it to the live play and to the take track. Spec: agent-models §6.1 "Going on the pitch".

Not built: with fewer than two out about a quarter of runners on first go at 3-2 (a manager's choice); strike three then leaves him stealing, and the sim has no catcher's throw to second yet (the steal).

## 4. Result

Same 600 games:

| | Before | After | MLB |
|---|---:|---:|---:|
| First to third, all | 26% | 27% | 34% |
| 2 out | 29% | 30% | 42% |
| 2 out, full count (sim: lead at contact above 7 m) | — | 43% (49) | 79% |

The going runner gains about 0.3–0.4 s; on his plays the race is still the sim's tight one (the 0.5 s gap of §1), so he takes third 43% of the time, not MLB's 79%. Standard run (300 games): runs 3.17 → 3.17 [3.16 → 3.17]; PA/team-game 38.2 → 38.2 [38.0 → 37.9]; K% 19.5 [19.5]; BB% 11.7 [12.1]; HR/PA 2.23 → 2.23% [2.23 → 2.24%]; GB .239, LD .611, FB .062 unchanged at seed 0; no rules warnings.

## 5. What is left

- The race on singles straight in at CF and RF is about 0.5 s too quick for the ball (§1). The pickup's 0.3 s is measured but has no physical source (grass at high speed). The rest is not traced: candidates are how far the outfielder charges (sim 15–17 m), the throw's speed on these plays, and the sim's runner reading his race with more error than MLB's (7% put out per attempt against 2.3%).
- One out on grounders: 18% against MLB 32%, while none out gives 26%: the races are the same (median margin 0.53 vs 0.55 s), so the difference is in the decision's values. Not traced.
- Going with the pitch with fewer than two out needs the steal's catcher throw.

Count script (Statcast, by count and outs): the same reading of `des` as `first_to_third_spray.py`, grouped by `balls`, `strikes`, `outs_when_up`.

## 6. One out on grounders: not a decision fault (2026-12-13, later)

Thread "Fix one-out first-to-third on grounders", main `a6d81fb`. `runner_timing`, 1,200 games (default seeds 0–299 and 1000–1299, plus 2000–2599). Runner on first, ground-ball single to the outfield:

| Outs | Chances | Took third | Went (of eligible) | Put out | Median margin (benchmark) |
|---|---:|---:|---:|---:|---:|
| 0 | 470 | 21.5% | 35% | 6 | 0.48 s |
| 1 | 659 | 19.9% | 32% | 8 | 0.49 s |
| 2 | 646 | 29.7% | 42% | 11 | 0.29 s |
| MLB 2024 (§1) | | 30 / 32 / 36% | | | |

The two 600-game halves give 0/1 out 23.5/20.0% and 19.7/19.8%. The 26 vs 18% of §1 was sampling: with 200–330 chances a cell, one half's 95% interval is about ±5 points. With 1,200 games the sim's 0 and 1 out agree within 1.6 ± 2.5 points, as MLB's do (30 vs 32%).

The run values agree. The runner's table (`RUN_EXPECTANCY`) is Clemens's 2021–24 matrix (FanGraphs, 29 May 2025), checked again today. Break-even chance of being safe for first to third on a single, batter on first: 0 out (1.51 − 0.54)/(1.82 − 0.54) = 0.76; 1 out (0.94 − 0.23)/(1.19 − 0.23) = 0.74; 2 out 0.46/0.51 = 0.90. One out is slightly the easier choice, so there is no reason in the values for the one-out runner to go less often, and he does not.

No game change. The gap is the same at every number of out (sim about 10 points low), so it is the race of §5 (singles straight in at CF and RF about 0.5 s too quick for the ball), not the weighing.
