# The missing hits on ground balls (2026-12-23, PR #680)

About .208 of our ground balls were hits, against .242 in the major leagues. The missing hits were balls **through the infield**. The infielders got to too many hard grounders because they started too fast. Their start is now the measured one, the same as the outfielders'.

## The data

- **MLB:** 50,252 ground balls of 2024 (launch below 10°, no bunts), Baseball Savant, and Savant's play-by-play infield Outs Above Average file, which gives where each fielder stood and how far he had to go. `analysis/statcast/infield_range.py` matches the two. It finds 39,607 of the balls; .183 of them got through, against .181 of all balls that miss the pitcher, so the match is not one-sided.
- **Game:** `gb_hit_probe`, 300 games (seeds 0–149 and 1000–1149), average fielders, about 8,000 ground balls before and after.
- `analysis/statcast/gb_hits_by_part.py` splits both by speed, launch, direction and fielder. "Same balls" gives our balls the major-league mix of batter's side, direction, speed and launch, so that only the fielding differs.

## Where the hits were missing

| | MLB | Before | Now |
|---|---|---|---|
| Ground balls that are hits | .242 | .206 | .263 |
| through the infield | .169 | .124 | .166 |
| infield hits | .074 | .082 | .097 |
| Hits, on the major-league mix of balls | .242 | .172 | .230 |
| Hits, 80–90 mph | .173 | .135 | .162 |
| Hits, 90–100 mph | .290 | .253 | .329 |
| Hits, 100 mph and up | .418 | .366 | .459 |

Standard error of the game's hit rate is about .004.

- Fielders **reached too many balls**. They did not throw out too many runners: infield hits were already as common as in the major leagues.
- The largest gaps were up the middle within 8° (.246 of balls were hits, MLB .392), on the third-base side of short (.153, MLB .253) and down the first-base line (.147, MLB .219), and on balls at 80 mph and up.
- By first man to the ball (MLB, before, now, % of grounders): pitcher 6.9, 11.8, 10.4; first base 12.0, 15.4, 13.9; second base 20.9, 19.6, 19.6; third base 19.6, 21.0, 18.8; shortstop 23.1, 19.6, 20.6; outfield 16.9, 12.5, 16.6.

How far to his side an infielder reaches half the balls, by the time the ball takes to get to his depth, launch below 0°:

| Time | MLB | Before | Now |
|---|---|---|---|
| 1.00–1.15 s | 2.7 m | 5.2 m | 4.7 m |
| 1.15–1.25 s | 3.0 m | 6.6 m | 5.3 m |
| 1.25–1.35 s | 3.6 m | 6.9 m | 6.0 m |
| 1.35–1.45 s | 4.4 m | 7.6 m | 6.6 m |
| 1.45–1.60 s | 6.0 m | 8.2 m | 7.2 m |
| 1.60–1.80 s | 7.9 m | 9.6 m | 8.6 m |

Savant gives no ball times, so each major-league ball has the mean time of our balls with its speed and launch. The first row has only 73 major-league balls.

## The cause and the change

A fielder's speed follows `v_max(1 − e^(−t/τ))`. The code had τ = 0.7 s for infielders, the pitcher and the catcher, and 1.0 s for outfielders. No source was given for 0.7, and agent-models §10 says 1.0 for every average player.

[Miyanishi & Endo](https://ojs.ub.uni-konstanz.de/cpa/article/download/6058/5538) (ISBS, Table 1) measured fourteen college fielders on force plates, starting sideways at full effort: 2.4–2.5 m/s 0.56 s after the signal and 3.4–3.5 m/s 0.80 s after it. Less a 0.2 s reaction, that is τ = 0.94–1.07 s at an infielder's 7.9 m/s. With 0.7 s he would be at about 3.2 and 4.5 m/s.

So `FIELDER_TAU_S` = 1.0 s for every fielder. Top speed, reaction, reach and dive are unchanged. The value comes from the paper and the spec, not from the hit rate.

**Evidence the other way.** [Vuong et al. 2023](https://pmc.ncbi.nlm.nih.gov/articles/PMC9808808/) timed athletes over 5 m sideways in 1.21–1.31 s from first movement, indoors, with the direction known. That fits τ of about 0.7–0.86 s. The force-plate study is baseball players and starts from a signal, and the Savant distances point the same way, so it was preferred. Our **runners** keep 0.68 s, fitted to measured 90-foot times (agent-models §6); they start from another stance and run straight, and that value was not checked again here.

## The effect on games

Main `c63d705` against this branch, 300 games per set, standard run (seed 0 [seed 1000]). See the [ledger](../metrics-ledger.md).

- Runs per team-game 3.24 → 3.80 [3.32 → 3.83].
- Ground-ball hits .211 → .266 [.205 → .256].
- Line-drive hits .611 → .624 [.601 → .617], fly balls .069 → .078 [.071 → .078].
- Two or more outs on a ground ball 6.9% → 5.3% [6.8% → 5.3%]. MLB 2024: 6.3% were double plays. It was a little high; it is now a little low.
- Strikeouts, walks and home runs do not move.

## Still off

- **The overall rate is now above .242.** On major-league balls our fielders give .230. The rest is our batters: 21% of our grounders go up the middle, 11% in the major leagues, and too few are pulled. See [grounders and pull](2026-12-13-grounders-and-pull.md).
- **Infield hits** are too common, .097 against .074. They were .082.
- **Infielders still reach 1–2.5 m farther** than major leaguers on the hardest balls. The reach and dive on the run ([dive on the run](2026-12-22-dive-on-the-run.md)) and the time to read the ball's direction are the leads. No source was found for either.
- **Pitchers** touch 10% of grounders, against 7%. Most of that is direction too.
- **Double plays** are about one point low.
- **Runners** judge a throw with a typical fielder of their own (8.0 m/s, 0.9 s). That was not changed.
