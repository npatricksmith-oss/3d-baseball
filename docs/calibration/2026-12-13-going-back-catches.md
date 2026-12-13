# Fly-ball hits, fielding part: outfielders going straight back (2026-12-13)

Thread "Fix too few fly-ball hits (fielding)". Main `ae75b32` (with the doubles thread's 1 ft/s going-back loss, `FielderAttrs::back_slow`). Follows the [outfield start refit note](2026-12-13-outfield-start-refit.md), the [in-and-back note](2026-12-07-outfield-in-and-back.md) and the [too-few-doubles note](2026-12-13-too-few-doubles.md) §4–5. **No game change.**

## 1. Result

- Against Statcast's catch chance (time and distance to the landing point), the sim's outfielders match MLB when they run to the side. Coming straight in they catch a little too much. **Going straight back they catch nearly everything**: on balls MLB catches 20–80% of the time (58% on average), the sim catches 96–100%.
- It is not the read. With the outfielders' read error near zero, or doubled, straight back stays the outlier (§4).
- It is how he gets there. On these balls his progress toward the landing point is the same going back as going to the side (§5). The ball coming down onto his path (he meets it about 4 ft short of where it would land) and his reach along his run give him the rest. Real fielders have the same geometry, yet Statcast finds them *slower* going back. So the sim lacks a cost real fielders pay going straight back.
- A larger top-speed loss is a weak lever: 4 ft/s (four times Statcast's figure) still leaves +4 points. No source gives a value that large, so nothing is built (§6).

## 2. Data

- MLB: Statcast's catch-rate grid (`analysis/statcast/data/catch_rate_grid.json`, 413,725 balls). Statcast's measure: "his shortest possible line from start point to ball landing" and "from the pitcher's release to the ball landing"; going back (150–210°) plays as if the fielder were 1 ft/s slower; no other direction differs (Petriello, MLB.com 2017, "Catch Probability updated to include direction", Tango's study). The probe measures the same way.
- Sim: `examples/catch_grid_run.rs` (new: `catch_grid` plus where and how each catch was made, and the nearest man's progress at 1–4.5 s), seeds 0–599 on `7833365`, 0–199 on `ae75b32`. Script `analysis/statcast/catch_band_by_direction.py`.
- Checked and dropped: measuring a caught ball to the catch point. MLB's glossary gives hit distance to "contact with fielder", but the catch-probability article says landing. With the catch point, straight back is still +6 points.

## 3. Catch rate by direction (main `ae75b32`, 200 games; outfield catches, no wall balls)

| Direction (0° = toward home) | MLB 20–80%: balls, sim, MLB | MLB 80–95%: balls, sim, MLB |
|---|---|---|
| in (0–30°) | 38, .84, .61 | 62, .98, .90 |
| in-side (30–90°) | 74, .64, .54 | 74, .93, .90 |
| back-side (90–150°) | 122, .54, .56 | 136, .95, .90 |
| straight back (150–180°) | 48, 1.00, .58 | 64, 1.00, .90 |

All balls (`catch_by_direction.py`): straight back sim .964 against .870 expected (+.094); back-side +.009, in-side +.009; in +.151 (mostly infielders on short flies, the parked gap of the short-flies note).

## 4. The read is not the cause (seeds 0–299 on `7833365`, before the 1 ft/s)

Outfielders' read error (`read_sigma0`, `read_vel_frac`) times k, MLB 20–80% balls:

| k | in | in-side | back-side | straight back |
|---|---|---|---|---|
| 0.05 | .85 | .74 | .68 | .94 |
| 1 (main) | .83 | .54 | .59 | .96 |
| 2 | .55 | .28 | .40 | .59 |

With a near-perfect read, side runs rise and straight back does not move: it is already at the top. Straight back is easier than a side run by the way he moves, not by what he sees.

## 5. How he gets there (main, MLB 20–80% balls, 4.3–5.8 s)

| Direction | balls | caught | time s | distance ft | ft toward landing at 1 / 2 / 3 / 4 / 4.5 s |
|---|---|---|---|---|---|
| in-side | 28 | .71 | 4.60 | 76 | 0.8 / 13.1 / 34.7 / 59.5 / 71.6 |
| back-side | 69 | .68 | 4.90 | 82 | 0.4 / 11.1 / 31.9 / 56.4 / 67.9 |
| straight back | 42 | 1.00 | 4.75 | 76 | 0.6 / 12.3 / 33.0 / 55.2 / 64.8 |

He runs back as fast as to the side, and catches at the end of the run (median speed at the catch 3.4 m/s, the ball at his body, 1.4 m up). Caught balls going back are met a median 4.1 ft short of where they would land (back-side 2.4 ft; coming in the catch is 2.6 ft beyond it). Statcast's going-back penalty is net of the same geometry, so real fielders lose about 1 ft/s × 5 s + 4 ft ≈ 9–12 ft on a 5 s ball going straight back compared with a side run. The sim loses about 5 ft (the 1 ft/s).

## 6. Trial: a larger going-back speed loss (seeds 0–199, `back_slow` by environment variable, not kept)

| Loss | straight back, 20–80% | straight back, all | back-side, all |
|---|---|---|---|
| 1 ft/s (main) | 1.00 vs .58 | +.094 | +.009 |
| 2.5 ft/s | .88 vs .57 | +.075 | .000 |
| 4 ft/s | .73 vs .57 | +.042 | −.005 |

About 6 ft/s would be needed. Statcast's own figure is 1 ft/s; nothing sources a loss six times larger.

## 7. Candidates for what real fielders pay going back (not sourced yet)

- **The turn.** He starts facing home. Going straight back he must turn his hips 135–180° (drop step and crossover); to the side, 90°; coming in, none. The sim starts every direction the same way. No study found times a 180° turn-and-run against a 90° one (searched 2026-12-13).
- **The ball from behind.** Going back, the ball comes down over his head from behind. The sim lets him take it at his body as on any other run. A real fielder must keep it in view over his shoulder (Statcast's stated reason for the 1 ft/s: "difficult to run full speed while turning your head around").
- **Walls** (doubles note): 12% of straight-back balls in this sample reach the wall.

## 8. Effect if fixed

Straight-back excess ≈ 0.09 × 440 balls per 200 games ≈ 0.1 catches a team-game, about .010 of fly-ball hit rate (MLB .129, main ≈ .065–.073).

## 9. Search for the turn (2026-12-13, after the coordinator chose "source the turn, then build")

- **Expert outfielders do not start later going back.** Oudejans, Michaels & Bakker 1997 (*J Sports Sci* 15:587, Tables 2–3; balls from a launcher, flight 3 s or less, landing 2–12 m in front or behind): experts' first foot movement 313–359 ms to balls behind, 357–368 ms to balls in front; head movement 503–562 against 518–541 ms. Experts made 1 forward false start in 180 trials on balls behind (non-experts 48%). So a delay at the start of a straight-back run is not supported for skilled fielders.
- **Turn-and-run timing.** No study found that times a 180° turn-and-sprint from a set stance against a 90° one. The nearest: a 90° turn added about 0.12 s over 9.1 m against a straight sprint (Dysterheft et al. 2013, as summarised; not read in full); netball 180° turn from a static start (turn and re-acceleration about 23% of a short test). Even 0.2 s at full speed is about 5 ft, against the 12–15 ft the sim lacks, and Statcast finds no difference between coming in (no turn) and side runs (a 90° turn).
- **A confound in the comparison, partly.** The MLB grid mixes wall balls (much harder, Statcast's 2018 wall adjustment) with the rest, and the 2017 direction study came before that adjustment. The sim side of §3 leaves wall balls out. If a fifth of MLB's mid-band straight-back balls were wall balls caught almost never, MLB's non-wall rate there would be about .72, still far under the sim's 1.00. So this explains part, not all.
- **Result: no source found for a going-back cost large enough. Nothing built.** The remaining candidate is the catch of a ball coming down from behind over his head (the sim lets him take it at his body as on any run); no measurement of it was found.
