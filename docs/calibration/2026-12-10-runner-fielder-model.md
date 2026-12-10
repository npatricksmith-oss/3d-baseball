# Runner's model of a fielder in his catch read (2026-12-10)

Thread "Fix runner's catch guess on line drives", branch `claude/project-thread-c5rcl8` from main `621119c`. Follows [catch-read curve](2026-12-09-catch-read-curve.md) §6 and its Opus review (P2-2 (b), P2-4).

## 1. What the sim did

In his catch read (agent-models §6.3) a runner asks of each point on a path: can a fielder's glove get there? His model was a straight run at the typical speed (`TYPICAL_SPEED` 8.0 m/s, τ 0.9 s), from the moment he looks, from the fielder's seen position and speed, plus `REACH` 1.0 m. Its doubts were the glove (0.30 m) and the fielder's top speed (0.45 m/s). It had no jump, read or route.

The review found that with the true flight and no curve doubt, 14% of the liners he scored 0.95+ were not caught, and most of those at 0.80–0.95 were not.

## 2. Source and cause

Statcast's outfield catch rates by opportunity time (pitch release to the ball coming down) and distance (fielder's spot to where it comes down): 413,725 balls, every tracked season, `analysis/statcast/data/catch_rate_grid.json` (fetched 2026-12-07 for the [reach-and-dive note](2026-12-07-reach-and-dive.md); there the sim's own fielders matched it within about 1 m at 3.8–4.2 s).

His model at his first look, with the true landing point, against MLB (catch rate MLB / his model; a 0.42 s pitch flight; his look at contact):

| Opportunity | Distance where MLB catches half | His model at that distance |
|---|---:|---:|
| 3.0–3.4 s | about 42 ft | about 91% at 45 ft |
| 3.5–3.9 s | about 55 ft | 97% at 55 ft |
| 4.0–4.4 s | about 68 ft | 99% at 65 ft |
| 4.5–4.9 s | about 80 ft | 66% at 85 ft (MLB 26%) |

He put the half-caught distance 2–3 m too far out at 3–4.5 s, and his drop from caught to not caught was far too sharp (MLB goes from 90% to 10% over about 20 ft).

## 3. The fit

Two named terms in his model of a fielder, fitted by maximum likelihood to the grid (`analysis/statcast/runner_fielder_fit.py`):

- `RUNNER_FIELDER_START_S` = 0.5 s (fit 0.52): a fielder is not on his way before this long after contact. Before contact plus this time his run counts for nothing; after it, the run is from the fielder's seen position and speed, as before.
- `RUNNER_FIELDER_ROUTE_MPS` = 0.85 m/s: the spread of how far a fielder gets (his jump, read and route), σ = 0.85 m per second of his run, on top of the top-speed spread.

Log-likelihood −241,285 (old model) → −64,013. By opportunity band the fit holds for 3.0–5.4 s (start 0.50–0.60 s, route 0.70–0.90 m/s alone). For long flights (5.4 s and more) MLB fielders reach farther than any fixed start allows (start 0.25 and 0 s alone): there the fitted model is too doubtful (at 6.0 s and 125 ft, MLB 64% caught, model 33%). A spread capped in time fitted worse. This is a few deep flies at the wall; noted, not built.

Fielders' own play is unchanged. Spec: agent-models §6.3, "His doubts".

## 4. Result

Calibration (300 games seed 1000, balls in the field only, `score_probe`; Brier, lower is better), main `621119c` → branch:

| | First look: liners | fly balls | pop-ups | all | Later looks: all |
|---|---:|---:|---:|---:|---:|
| Main | 0.156 | 0.079 | 0.028 | 0.099 | 0.040 |
| Branch | 0.146 | 0.083 | 0.033 | 0.098 | 0.041 |

First look, liners: read 0.80+ now 27 balls (74% caught; main 82 at 62%). Fly balls read 0.20–0.50 are now caught 49% (main 26%): on fly balls he is now a little shy.

Outs after a catch (`catch_outs`, review probe, 1,200 games seed 0, main → branch): 89 → 99 (noise about ±13); doubled off from first on liners 38 → 45, from second on liners 40 → 44, from first on fly balls 4 → 2 (review P2-4: the fielder who ran past the spot). Runner on second tags to third after a deep catch, 0 / 1 out: 27.6 / 21.3% → 27.4 / 21.5%.

Standard run: runs 3.42 → 3.40 [3.46 → 3.49]. 657 tests pass.

`runner_rates` 1,800 games (seeds 0–1799), main → branch: runner from first scores on a double 31.9 → 31.9% (out 3.2 → 2.8%), by outs 20.3 / 23.8 / 44.4 → 20.0 / 24.0 / 45.0%; first to third 23.3 → 23.6%; second to home 58.2 → 59.0%; tag from third 0 / 1 out 75.3 / 77.9 → 74.0 / 77.5%; outs after a catch 0.036 → 0.039 per team-game. The game hardly moves: the change is to how sure he is, not to how often he is right in the end.

`runner_rates` 600 games seed 0: runner from first scores on a double 32.9 → 33.3% (out 3.9 → 3.3%); first to third 23.5 → 23.9%; second to home 58.6 → 59.3%; outs after a catch 0.043 → 0.048 per team-game.

## 5. Not done: the liner carry error

At first look his typical-spin projection carries liners 2.4–3.4 m too far on average (catch-read note §2; review P2-2). The typical spin comes from `believed_flight`, which the fielders' reads share, so a fix changes fielders too. A likely cause, not checked: lift does not grow in step with spin, so the lift of the mean spin is larger than the mean lift. It is a separate task.

## 6. Review fixes (2026-12-10)

Opus review: [file](../reviews/2026-12-10-opus-runner-fielder-model-review.md). No P1.

- **P2-1.** The start delay held back infielders too. The grid has no infielders; an infielder on a liner has no depth read to make. On low liners (5–16°) at an infielder the runner read the catch below 0.2 at his first look, broke and was doubled off (review: 17 new outs, 5 gone, on paired plays). Now the delay is for outfielders only (`OUTFIELDER_FIRST`); the route spread stays for all.
- **P2-2.** The fit's range (opportunity 3.0 s and more) is named in the constant's doc; outfield liners that come down sooner are an extrapolation (review: their first-look read improves).
- **P3-1, P3-2.** At later looks he runs the fielder from his seen state with no wait (spec); the fit is at the landing point, the code at the best point on the path (under 1 m more generous). Noted, no change.
- **P3-3.** Doc comments and spec: the catch read names the start and route; the loose-ball read leaves them out on purpose.
- **P3-4.** New test `a_runners_model_of_an_outfielder_matches_statcast_half_caught_distances`: with a still outfielder, the model's even-chance distance is Statcast's half-caught distance within 1.5 ft at 3.4–5.0 s (the old model was 5–7 ft too far).

After the fixes: 658 tests pass. Standard run 3.42 → 3.39 [3.46 → 3.46]. Outs after a catch (`catch_outs`, 1,200 games): main 89, first build 99, now 80 (liners from first 38 → 34, from second 40 → 38). Review's trial of the same fix: first-look Brier all 0.096 (main 0.099), liners 0.146 (0.156). `runner_rates` 1,800 games, main → now: runner from first scores on a double 31.9 → 31.6% (out 3.2 → 3.0%), by outs 20.3 / 23.8 / 44.4 → 19.7 / 23.8 / 45.0%; first to third 23.3 → 23.3%; second to home 58.2 → 58.3%; tag from third 0 / 1 out 75.3 / 77.9 → 74.4 / 77.1%; outs after a catch 0.036 → 0.034 per team-game.
