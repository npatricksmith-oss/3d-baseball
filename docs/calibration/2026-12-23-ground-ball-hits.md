# The missing hits on ground balls (2026-12-23, PR #680)

About .205 of our ground balls were hits, against .242 in the major leagues. The missing hits were balls **through the infield**. The infielders got to too many hard grounders because they started too fast. Their start is now the measured one, the same as the outfielders'. Ground-ball hits are now about .245.

All before and after numbers here are main `5e0fbdda` (with #668 and #681) against `d4ca7572`.

## The data

- **MLB:** 50,252 ground balls of 2024 (launch below 10°, no bunts), Baseball Savant, and Savant's play-by-play infield Outs Above Average file, which gives where each fielder stood and how far he had to go. `analysis/statcast/infield_range.py` matches the two. It finds 39,607 of the balls; .183 of them got through, against .181 of all balls that miss the pitcher, so the match is not one-sided.
- **Game:** `gb_hit_probe`, 300 games (seeds 0–149 and 1000–1149), average fielders, about 8,000 ground balls before and after.
- `analysis/statcast/gb_hits_by_part.py` splits both by speed, launch, direction and fielder. "Same balls" gives our balls the major-league mix of batter's side, direction, speed and launch, so that only the fielding differs.

## Where the hits were missing

| | MLB | Before | Now |
|---|---|---|---|
| Ground balls that are hits | .242 | .206 | .251 |
| through the infield | .169 | .123 | .160 |
| infield hits | .074 | .082 | .091 |
| Hits, on the major-league mix of balls | .242 | .173 | .224 |
| Hits, 80–90 mph | .173 | .133 | .176 |
| Hits, 90–100 mph | .290 | .256 | .301 |
| Hits, 100 mph and up | .418 | .367 | .455 |

Standard error of the game's hit rate is about .004.

- Fielders **reached too many balls**. They did not throw out too many runners: infield hits were already as common as in the major leagues.
- The largest gaps were up the middle within 8° (.242 of balls were hits, now .303, MLB .392), on the third-base side of short (.168, now .238, MLB .253) and down the first-base line (.152, now .185, MLB .219), and on balls at 80 mph and up.
- By first man to the ball (MLB, before, now, % of grounders): pitcher 6.9, 12.0, 10.4; first base 12.0, 15.6, 14.3; second base 20.9, 19.3, 20.3; third base 19.6, 21.1, 18.5; shortstop 23.1, 19.5, 20.3; outfield 16.9, 12.4, 16.0.

How far to his side an infielder reaches half the balls, by the time the ball takes to get to his depth, launch below 0°:

| Time | MLB | Before | Now |
|---|---|---|---|
| 1.00–1.15 s | 2.7 m | 5.2 m | 4.2 m |
| 1.15–1.25 s | 3.1 m | 6.2 m | 5.3 m |
| 1.25–1.35 s | 3.6 m | 6.8 m | 6.4 m |
| 1.35–1.45 s | 4.4 m | 7.8 m | 6.7 m |
| 1.45–1.60 s | 6.0 m | 8.3 m | 7.5 m |
| 1.60–1.80 s | 8.3 m | 9.6 m | 8.6 m |

Savant gives no ball times, so each major-league ball has the mean time of our balls with its speed and launch. The first row has only 73 major-league balls.

## The cause and the change

A fielder's speed follows `v_max(1 − e^(−t/τ))`. The code had τ = 0.7 s for infielders, the pitcher and the catcher, and 1.0 s for outfielders. No source was given for 0.7, and agent-models §10 says 1.0 for every average player.

[Miyanishi & Endo](https://ojs.ub.uni-konstanz.de/cpa/article/download/6058/5538) (ISBS, Table 1) measured fourteen college fielders on force plates, starting sideways at full effort: 2.4–2.5 m/s 0.56 s after the signal and 3.4–3.5 m/s 0.80 s after it. Less a 0.2 s reaction, that is τ = 0.94–1.07 s at an infielder's 7.9 m/s. With 0.7 s he would be at about 3.2 and 4.5 m/s.

So `FIELDER_TAU_S` = 1.0 s for every fielder. Top speed, reaction, reach and dive are unchanged. The value comes from the paper and the spec, not from the hit rate.

**Evidence the other way.** [Vuong et al. 2023](https://pmc.ncbi.nlm.nih.gov/articles/PMC9808808/) timed athletes over 5 m sideways in 1.21–1.31 s from first movement, indoors, with the direction known. That fits τ of about 0.7–0.86 s. The force-plate study is baseball players and starts from a signal, and the Savant distances point the same way, so it was preferred. Our **runners** keep 0.68 s, fitted to measured 90-foot times (agent-models §6); they start from another stance and run straight, and that value was not checked again here.

## Three faults the slower start showed

- **Slow to start before a stop.** A fielder who had to stop, turn or cross a bag on the way also started more gently, in step with the lower speed he was allowed. Having to stop later is no reason to start slowly, and his own plan did not count on it. He now starts at full effort up to that speed (`step_within`).
- **A wrong time guess on the run.** A man already running across his path to the ball worked out his time with a formula that was up to 0.41 s off his real movement. His turn is now stepped as he moves: within 0.02 s (`closed_gap`, test `reach_estimate_tracks_the_movement_step`).
- **Trading a fly ball.** Two outfielders under one fly could take it off each other every 0.3 s over a lead of 3–5 ms. A man who gave way now takes a called ball back only when he is ahead by more than one step of the clock, 1/60 s (`call_level_with`).

None of the three has a fitted number.

## The effect on games

300 games per set, standard run (seed 0 [seed 1000]). See the [ledger](../metrics-ledger.md).

- Runs per team-game 3.23 → 3.72 [3.26 → 3.69]; MLB 2024 about 4.4.
- Ground-ball hits .210 → .245 [.200 → .246].
- Line-drive hits .611 → .640 [.600 → .621], fly balls .064 → .079 [.068 → .071].
- Two or more outs on a ground ball 6.5% → 5.6% [6.9% → 6.0%]. MLB 2024: 6.3% were double plays.
- Strikeouts, walks and home runs stay within about 0.4 points.

**Runners doubled off on line drives** (#681's count, `doubled_off_probe` sets 5–8, 1,620 games, balls below 25° caught by an infielder, 0-1 out, runners more than 8 m off at contact left out; chance = Fisher test of now against MLB):

| Caught by | Runner on | MLB 2022-24 | Before | Now | Chance |
|---|---|---|---|---|---|
| Pitcher | First | 33 of 51 (65%) | 15 of 24 (62%) | 14 of 21 (67%) | 1.00 |
| First baseman, only first occupied | First | 117 of 169 (69%) | 33 of 56 (59%) | 38 of 48 (79%) | 0.21 |
| First baseman, first and second | First | 14 of 71 (20%) | 13 of 29 (45%) | 5 of 20 (25%) | 0.76 |
| Second baseman | First | 81 of 469 (17%) | 16 of 102 (16%) | 10 of 90 (11%) | 0.16 |
| Third baseman | First | 26 of 363 (7%) | 11 of 100 (11%) | 2 of 80 (2%) | 0.20 |
| Shortstop | First | 30 of 497 (6%) | 6 of 120 (5%) | 2 of 87 (2%) | 0.20 |
| Second baseman | Second | 56 of 251 (22%) | 10 of 62 (16%) | 6 of 55 (11%) | 0.06 |
| Shortstop | Second | 57 of 252 (23%) | 26 of 71 (37%) | 10 of 53 (19%) | 0.72 |
| Third baseman | Second | 14 of 162 (9%) | 3 of 51 (6%) | 2 of 58 (3%) | 0.25 |
| First baseman | Second | 20 of 166 (12%) | 0 of 55 (0%) | 0 of 43 (0%) | 0.02 |
| All infielders | All | 502 of 2,924 (17%) | 136 of 760 (18%) | 93 of 655 (14%) | 0.07 |

The two groups #681 left high are now near MLB. Most other groups fell a little and are now on the low side of MLB.

### With the new leads (#695)

#695 (runners' leads) was merged while this was tested. The two together, `56f72060`, same seeds. "Before" is main with #695, from [its note](2026-12-23-runner-leads.md):

- Runs per team-game 3.33 → 3.81 [3.25 → 3.76]. Ground-ball hits .209 → .248 [.199 → .248].
- Now: K 19.4% [19.3%], BB 11.8% [12.1%], HR/PA 2.46% [2.34%], line-drive hits .635 [.615], fly balls .078 [.072], pop-ups .001 [.003], two or more outs on a ground ball 5.0% [5.7%]. No rules warnings.
- **Doubled off on liners, all infielders:** 173 of 769 (22%) → 133 of 733 (18%), MLB 17%. This count has the few runners who went on the pitch in it, as #695's does. By group, without them, the same way as the table above:

| Caught by | Runner on | MLB 2022-24 | Now, with #695 | Chance |
|---|---|---|---|---|
| Pitcher | First | 65% | 19 of 26 (73%) | 0.61 |
| First baseman, only first occupied | First | 69% | 39 of 47 (83%) | 0.07 |
| First baseman, first and second | First | 20% | 6 of 23 (26%) | 0.56 |
| Second baseman | First | 17% | 17 of 98 (17%) | 1.00 |
| Third baseman | First | 7% | 2 of 82 (2%) | 0.13 |
| Shortstop | First | 6% | 3 of 94 (3%) | 0.34 |
| Second baseman | Second | 22% | 13 of 66 (20%) | 0.74 |
| Shortstop | Second | 23% | 15 of 58 (26%) | 0.61 |
| Third baseman | Second | 9% | 2 of 58 (3%) | 0.25 |
| First baseman | Second | 12% | 0 of 50 (0%) | 0.005 |
| All infielders | All | 17% | 123 of 723 (17%) | 0.96 |

Only one group is clearly off: the first baseman never doubles off a runner at second. That was so before too.

### With the two-out throws (#714) as well

#714 changes whom an infielder throws out with two out, and reached main last. All three together, `47dcb34a`, same seeds. "Before" is main with #695 and #714, from [its note](2026-12-24-two-out-force.md):

- Runs per team-game 3.36 → 3.81 [3.19 → 3.76]. No rules warnings.
- Now: ground-ball hits .247 [.246], K 19.3% [19.3%], BB 11.8% [12.1%], HR/PA 2.45% [2.32%], line-drive hits .636 [.621], fly balls .079 [.073], pop-ups .000 [.003], two or more outs on a ground ball 4.9% [5.5%].
- Doubled off on liners, all infielders: 137 of 717 (19%) with the runners who went on the pitch, 127 of 707 (18%) without them. MLB 17%. By group, without them: pitcher 23 of 29; first baseman 38 of 48 (only first occupied) and 6 of 22 (first and second); second baseman 19 of 95; third baseman 3 of 76; shortstop 2 of 92. Runner on second: second baseman 11 of 61, shortstop 17 of 61, third baseman 2 of 55, first baseman 0 of 50. Again only the last is clearly off.

## Still off

- **Where the balls go.** .245 is close to .242 partly by luck. On major-league balls our fielders give .224. Our batters make up for it: 21% of our grounders go up the middle, 11% in the major leagues, and too few are pulled. See [grounders and pull](2026-12-13-grounders-and-pull.md).
- **Infield hits** are too common, .091 against .074. They were .082.
- **Infielders still reach 1.5–3 m farther** than major leaguers on the hardest balls. The reach and dive on the run ([dive on the run](2026-12-22-dive-on-the-run.md)) and the time to read the ball's direction are the leads. No source was found for either.
- **Pitchers** touch 10% of grounders, against 7%. Most of that is direction too.
- **Double plays** are about 1 point low with the new leads, 5.0% [5.7%] of grounders with two or more outs against 6.3%.
- **First baseman to second.** He never doubles off the runner on second, 0 of 50 against 12%. It was 0 of 55 before.
- **Carrying the ball to a bag** a fielder slows to stop on it, about 0.3 s later than he plans (found in #681). It may cost outs on grounders too; not measured.
- **Runners** judge a throw with a typical fielder of their own (8.0 m/s, 0.9 s). That was not changed.
