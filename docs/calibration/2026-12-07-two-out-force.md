# Two-out force at second: the infielder's choice (2026-12-07)

Thread "Fix too few two-out forces at second"; branch `claude/project-thread-2mtnkd` from main `782a888`. Owner question Q119.

## 1. Result

With two out and a runner on first, sim infielders took the force at second on about 1–5% of ground balls they fielded; MLB fielders took it on about 24% (shortstops 55%). The cause is the fielder's choice, not the race: at the moment he can first let the ball go, both outs are sure on most plays, and the near-tie went to the out with more time in hand, which is nearly always the batter at first. Built (Q119 option A, pending the owner): with the batter's out at first sure, a force elsewhere is taken only when it is clearly the easier out (0.5 s in hand there and the ball there 0.3 s sooner, both fitted to Statcast 2024), and the choice holds while he gets set. Two-out choice by fielder, 1,000 games, before → after (MLB 2024): pitcher 0 → 0% (1), first baseman 0 → 2% (1), second baseman 1–12 → 36% (15), third baseman 0 → 32% (35), shortstop 1–9 → 61% (55). The second baseman's excess comes from where the sim's grounders go (§4). Standard run: runs 3.80 → 3.79 [3.70 → 3.69]; no other measure moved.

## 2. MLB data

Statcast search, 2024 regular season, ground balls with two out (`hfBBT=ground_ball|&hfOuts=2|`, one month a call, about 3,000 rows each, seconds per call). Kept: a runner on first only, fielded by P, 1B, 2B, 3B or SS, ended as an out at first or at second by the play's description. The fielded spot is `hc_x`, `hc_y` (converted to metres from home); exit speed is `launch_speed`. Script: `analysis/statcast/two_out_choice_mlb.py`.

| Fielder | To first | Force at second | Share to second |
|---|---|---|---|
| Pitcher | 357 | 5 | 1% |
| First baseman | 583 | 5 | 1% |
| Second baseman | 1,030 | 180 | 15% |
| Third baseman | 690 | 324 | 32% |
| Shortstop | 527 | 654 | 55% |

These agree with Retrosheet 2024 (runner-race note §7). With two out, MLB force tries at second almost never fail except by an error (shortstop: 460 force outs, about 3 fielder's choices with nobody out and no error), so MLB fielders also choose between two sure outs.

By spot and speed: second basemen take second 45–68% of the time up the middle (0–10° from the line to centre field) and 0–6% toward first (25° and more); shortstops and third basemen take it more often on harder-hit balls (shortstop 23% under 60 mph, 61–83% over 90; third baseman 12% to 47%).

## 3. Cause in the sim

`examples/two_out_choice_dump.rs` writes one line per two-out play with a runner on first only: the fielder's spot, the ball's exit speed, his options for both outs (believed ball time, runner time, distance) as he weighs them at the first tick he could let the ball go (a "decide" record in the choice trace, diagnostic only), and the base he threw or carried to. On main, at that moment both outs are sure (margin at least `SAFE_MARGIN_S` = 0.25 s) on 297 of 349 shortstop plays, 266 of 419 third-baseman plays and 229 of 313 second-baseman plays (1,000 games, throws only). Value p²·w saturates for both; the tie went to the larger margin, which is first (the batter is the farther runner from his base).

## 4. The rule and its fit

Offline rules on the decide-moment tables (`analysis/statcast/two_out_choice_rules.py`, 1,000 games):

- "The out whose ball gets there sooner": shortstop 85%, second baseman 54%, third baseman 58%, pitcher 29%, first baseman 45% to second. Overshoots everywhere.
- "The shorter throw": shortstop 86%, second baseman 68%, third baseman 63%.
- "First unless second is clearly easier": second only with at least S in hand there and the ball there at least X sooner. Best fit X = 0.3–0.55 s with S = 0.5 s (first fit, on part of the data: X 0.3); with X 0.3: shortstop 51%, third baseman 29%, second baseman 15–24%, pitcher 0%, first baseman 2–9% (carry plays counted or not). Judged on the set-up (no hurry) times instead, no X and S fit (second baseman about 40%, third baseman about 11%).

The form is the coaching rule: "your choice of 1st or 2nd whichever you determine is the easiest throw. Most coaches will have you go to first since it is a more routine throw" (S. Gelfius, *Situation Baseball*, 2012). The two numbers have no source other than this fit.

**The choice holds while he gets set.** Built with the rule alone, the fielder weighed his options again every tick while he got set; the margins change as he waits (the runner from first nears second), so third basemen who chose second switched to first (32% → 11% in games). A real fielder decides as he fields the ball. So the choice made at the first tick he could let the ball go is kept (`two_out_pick`) while it is still a play.

**Checks not fitted** (1,000 games, after): by where the fielder takes the ball, sim against MLB, share to second:

| Fielder, angle from the line to centre field | Sim | MLB |
|---|---|---|
| Third baseman −45° / −40° / −35° / −30° / −25° | 17 / 40 / 49 / 46 / 30% | 28 / 44 / 46 / 30 / 24% |
| Shortstop −25° / −20° / −15° / −10° | 79 / 54 / 64 / 62% | 52 / 63 / 66 / 56% |
| Second baseman 0° / 5° / 10° / 15° / 20° / 25° | 85 / 81 / 38 / 12 / 0 / 0% | 45 / 68 / 47 / 31 / 14 / 6% |

The sim's second basemen take 55% of their two-out grounders within 10° of the middle and 8% beyond 25°; MLB's 14% and 54%. Weighted to MLB's spread of spots, the sim's second basemen take second on 14% (MLB 15%), shortstops 60% (55%), third basemen 37% (35%). The spread of grounders is the batting gap already recorded (pull-side grounders 32% against MLB's 52%; pitcher ground-ball note §7), not this change.

## 5. Games

Standard run (300 games, seeds 0 [1000]), `782a888` → `9062d48`: runs 3.80 → 3.79 [3.70 → 3.69]; K% 19.2 → 19.2; BB% 11.9 → 11.9 [12.1 → 12.1]; GB hit .286 → .286 [.287 → .287]; reached on ball in play 32.4 → 34.1% [31.7 → 33.4%] (a force at second puts the batter on first, which this line counts as reaching). Runs do not move: with two out, either out ends the inning.

## 6. Open

- The sim's second basemen near the bag take second 81–85% of the time, MLB 45–68%; most are sure carries (a carry has no throw to miss).
- The rule covers any force with two out (third and home as well); only the runner-on-first case was measured.
