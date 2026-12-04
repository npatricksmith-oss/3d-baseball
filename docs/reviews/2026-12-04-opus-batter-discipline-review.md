# Review: the batter's sight and swing decision (plate discipline Q95–Q107)

Reviewer: Opus, high effort, a separate cloud thread that wrote none of the change. Brief: `REVIEW-batter-discipline.md`. Branch `claude/project-thread-dk1ks2`, head `f162dec` (main `188e473` merged in at `c4323d5`). Range: `git diff origin/main...f162dec`, sim code `sim/crates/bb_agents/src/{batter,swing,attributes}.rs`, `sim/crates/bb_game/src/pa.rs`, tests in `live.rs` and `bb_ffi`. Date 2026-12-04.

## Result

The change keeps the invariants. No decision code reads the true curve error or any other world value. The expected doubt uses only the batter's own filter, his own predicted path and his own noise sizes. All new draws are in keyed streams, and they come after the old draws in their stream. The filter's new columns are correct, and the test checks them at a non-zero error. All 611 tests pass. I ran the two headline claims again and both hold: the stopped swings fell from about 16 a game to almost none, and the swing curve is 18.3 cm wide (MLB 19.1). Without the curve error it is 13.5 cm, and with the old 0.05 s delay it is 9.5 cm.

**One P1.** Batters almost never swing at strikes down the middle when they have three balls, and seldom at 2-0. Swing rate at pitches more than 8.5 cm inside the zone: 3-0 0% (MLB 18.8%), 3-1 16% (MLB 81.9%), 2-0 37% (MLB 65.4%), 2-1 69% (MLB 84.2%). The ledger and the note group swings only by strikes, so they do not show this. The pre-pitch approach (`READY_SHARE`) was fitted on the assumption that a ready batter swings at about 93% of these pitches at every count, and the Q105–Q107 steps made that untrue. Three P2s: the check swing is now almost gone, and how many a batter has depends on two values that are not related to it; the swing decision ignores the limits on how far the bat can still move, and the spec's reason for that is not true in games; the 25% curve error is a fitted value that only takes its size from the source, so it should not be tagged [S]. Some P3s: doc lines that are now false, small mismatches between the expected doubt and the real filter, and the changed isolation test.

Nothing in this review needs a ruling from the owner before the fixes. P1-1 changes what the batter does in hitter's counts. If the fix changes `READY_SHARE` or the swing decision, it is a calibration change for the owner to see.

## Findings

### P1-1. In hitter's counts the batter takes nearly every good strike

`swing_curve_probe 60 0` on `f162dec`, with `BB_CSV`, pitches more than 8.5 cm inside the ball-widened zone (the note §19 "heart" rule), swing % by count (number of pitches):

| Count | Sim | MLB (note §19, the values in `READY_SHARE`'s doc comment) |
|---|---|---|
| 0-0 | 51.2 (1,348) | 49.5 |
| 1-0 | 55.1 (606) | 63.9 |
| 2-0 | 37.2 (218) | 65.4 |
| 3-0 | 0.0 (96) | 18.8 |
| 0-1 | 86.1 (503) | 81.4 |
| 1-1 | 83.8 (439) | 84.2 |
| 2-1 | 69.3 (342) | 84.2 |
| 3-1 | 16.0 (175) | 81.9 |
| two strikes | 94.6–99.3 | 93.2 |

- At 3-1 the batter is ready on 87.9% of pitches (`READY_SHARE`), so the swing decision itself refuses about 82% of strikes down the middle. At 3-0 it refuses all of them.
- Probable cause: when a ball is a walk, taking looks good. His believed contact chance at the heart is 0.60, against 0.76 real (same run). With a low contact chance, a swing looks like a likely strike, and the take wins. Note §32 already lists the flat contact belief as a separate finding. This shows its cost.
- `READY_SHARE` is each count's MLB heart swing rate divided by the two-strike rate (93.2%). That is correct only if a ready batter swings at about 93% of heart pitches at every count. After Q105–Q107 this is no longer true, so the approach and the decision now both hold back the same swings at 1-0, 2-0, 2-1 and 3-x.
- The aggregate figures hide it: Z-Swing at 0 and 1 strikes are 42 and 64 (MLB 48 and 77) in `run_env_diag 30 0`, and BB% is near MLB (9.4) because other parts compensate.
- With `CURVE_WEBER` 0 the pattern is the same (3-0 0%, 3-1 37%, 2-0 47%), so it does not come from the curve error.

Fix: add heart swing % by count to the standard checks (the probe CSV has it). Find why the decision refuses at 3-x first (the believed contact chance is the first suspect), then refit `READY_SHARE` on the decision as it is now.

### P2-1. The check swing is almost gone, and its window depends on unrelated values

Measured, `run_env_diag 30 0`: before Q107 (`243d8fb`) 472 checks in 30 games (15.7 a game; 332 called balls). On `f162dec` 2 checks in 30 games (0.07 a game). So the note's claim holds: those swings now go on and become chases.

But why so few: the batter decides at about (planned contact − `T_swing` − `T_latency`) = 0.30 s before contact for an average batter, and the check is allowed only until 0.28 s. I measured the window (planned contact − 0.28 s − decision time) on 3,373 swings (`review_gap_probe`, my own probe, not in the branch): 10th percentile −11 ms, median +11 ms, 90th percentile +32 ms; 27% of swings have no window. With looks every 10 ms, most batters get one look or none. The window is `T_swing + T_latency − CHECK_COMMIT_S`. A batter with quick hands (`T_swing` 0.13 s at grade 80) never has a window, and a slow batter has a larger one. That is a side effect of three values, not a sourced fact.

Also: Petrich & Clark's 280 ms is for one hitter against a pitching machine at about 80 mph equivalent (60 mph at 40 ft), with a light as the stop signal. The sim uses one fixed time for every pitch speed.

Real batters do start and stop swings (umpires rule on check-swing appeals in most games). I did not find a public count per game. Fix: find a count of check swings in MLB play, and state the check point as a time after the swing starts or a fraction of the swing, so that it does not depend on the batter's decision delay. Until then, write in the spec that the rule removes nearly all check swings.

### P2-2. The swing decision ignores how far the bat can still move; the spec says this does not matter, but it does

agent-models §3.5 says: "He does not count the bat's limited speed of correction (`v_adj`, §3.6): with 0.15 s of correction the bat can move about 9 cm, more than most of what he learns." Measured on 3,371 full swings (`review_gap_probe 30`, the record's `known_gap`, `commit_error`, `est_error`, `aim_error`):

- RMS height error of his estimate: 14.2 cm at the decision, 6.6 cm at the cut-off. RMS height error of the bat's final aim: 10.6 cm.
- What the limits left uncorrected at the last tick: RMS 7.9 cm in height, 4.7 cm across, 3.8 ms in time. On 63% of swings more than 1 cm in height was left.

So the bat cannot follow what he learns on most swings, and the decision counts on a doubt of about 6.6 cm where the bat is about 10.6 cm off. In total his believed contact (0.59) is still below his real contact (0.67), so another part of the decision is pessimistic and the two errors partly cancel. By band they do not cancel: chase 0.55 believed against 0.40 real, waste 0.52 against 0.12 (same run). Fix: in `expected_doubt`, limit the variance he can remove to what the bat can follow (`v_adj` × time to the cut-off across and in height, `adj_phase_frac` in time), or at least remove the false sentence from the spec and write the measured gap.

### P2-3. `CURVE_WEBER` 0.25 is an engineering value, not a sourced one

Brouwer, Brenner & Smeets 2002 (Percept Psychophys 64(7):1160–1168, read): the threshold is the 75%-correct point of a two-choice task, expressed as "percentage of change in velocity (the difference between the final and initial velocity, divided by the mean velocity)", about 25% in both of their methods, for dots on a screen. The abstract adds that subjects probably did not detect the acceleration itself but the change of speed between start and end. It is not a fraction of the acceleration or of the path's bow. The spec says this honestly ("the mapping … is ours"), but the code comment tags it `[S: Brouwer …]`. It should be `[E]`, sized from Brouwer, with Calderone & Kaiser (60%) and Babler & Dannemiller (20%) as the range. The note should give the curve width at, for example, 0.15 and 0.40, so the owner can see how much rests on this value. (A 75%-correct threshold in a two-choice task is about one standard deviation of the noise, so using it as an SD is a fair size choice, if the mapping is accepted.)

### P3-1. The expected doubt and the real filter stop at different times

- The real adjustment loop stops at `t_aim − adj_cutoff_s`, where `t_aim` is the time at his contact depth. `expected_doubt` runs to `t_release + aim.mean.z − adj_cutoff_s`, the time at the plate plane, which is later by the ball's travel from contact depth to the plate (about 10 ms). So the expected doubt often counts one more look than the bat will get.
- The first look time is `t_rel + 0.010 × (floor((t_from − t_rel)/0.010) + 1)`. With `t_rel` = 0, floating point gives `floor(0.29/0.01)` = 28, so at t = 0.29, 0.58 and 0.59 s the look he has just taken is counted again. Use the integer look index.
- The τ σ in `expected_doubt` leaves out the (1 + s[9]) factor of his own bias state. Very small.
All three make him a little more sure than his filter will be. Small next to P2-2.

### P3-2. Doc lines that are now false

- agent-models §3.4: "For a 95 mph fastball (0.40 s flight), this leaves about 0.2 s of viewing before commit." With `T_latency` 0.15 s it is about 0.10 s.
- PLAN.md line 270: "until a cutoff about 50–80 ms before contact". Now 150 ms (owner Q105). PLAN wins over the other files, so fix it there.
- agent-models §3.5: the sentence on `v_adj` (P2-2).
- TASKS.md §4 "Plate discipline" item still says "refit perception ≤2.0 and b (Z-Swing 71 vs 67.8 …)". Q106 set it to 1.0; the figures are old.
- agent-models §3.6 and the `CHECK_COMMIT_S` comment call the 2018 meeting "SABR's Sabermetrics, Scouting and the Science of Baseball". The authors' page says only "Sabermetrics, Scouting and the Science of Baseball 2018"; that meeting is not run by SABR. Drop "SABR".

### P3-3. The changed isolation test

`live::tests::isolation_seed_0_a_private_cutoff_job_moves_nobody` can still fail on a leak: it asserts that the real gate leaks nothing at the chosen moment, and it fails if no moment with a leaking control is found. Two weak points: the last assert (`!control.is_empty()`) is now always true by construction, and the real gate is checked at only one moment, while moments where the control does not leak are computed and then thrown away. Better: assert that the real gate leaks nothing at every candidate moment, and require at least one moment where the control leaks.

### P3-4. Small points

- No test checks that the world's distorted look and the filter's h(s, ε) agree at the true state (same chord, same flight progress). The finite-difference test checks h only against itself. A test that builds the true state of one pitch and compares the two looks would close this.
- The pre-pitch draw is made in `pa.rs`, and `PitchRecord.decision.swing` stays true on a pitch he took because he was not ready. The probes use `swung`, so nothing is wrong now, but a later reader of `decision.swing` will count swings that were not made. Record `ready` in the record.
- D1: the pre-pitch approach is an agent's decision drawn at random (`AgentPolicy`, documented in data-formats §2.3), not a world outcome roll. It is allowed. Note that it is a fitted rate with no mechanism yet; the spec says so.
- Higuchi 2016 supports the 150 ms bat cut-off (hiding the last 150 ms changed nothing; the authors put it down to visuo-motor delay and cite 150–200 ms for simple corrections). It does not measure a decision delay. `T_latency` 0.15 s for the go decision rests on Nasu 2018's stated (not measured) "another 150–200 ms", for one former professional batter. The spec's wording is fair; the tag could say "[S, weak]".

## Answers to the brief's questions

1. **Invariants.** Kept. `decide`, `expected_doubt` and the check gate use only `Bank` state, `Scouting`, `Perception` and the batter's own planned contact time `t_aim`. The true ε (`curve_err`) is used only in pa.rs's world-side `observe` closure to make the seen point. New draws: `curve_err` is two draws at the end of `BatterPerception` sub 0 (nothing draws from that stream after it); the approach is the first use of `AgentPolicy` (10) for agent BATTER, sub 0, one uniform per pitch, documented. No `Purpose` value added or reused. No direct `f64` transcendental calls or `HashMap` in sim code (the `atan2`/`powi` calls in the diff are in example probes).
2. **Filter.** Column 10 = ∂p/∂ε_x = bow.x, column 11 = bow.z; the (1 + ε) factors on columns 3, 4 and on ∂/∂f (column 2) are right; the chord terms (columns 0, 1, 5, 6) carry no ε, as they should. The test uses ε = (0.2, −0.15) at three flight times and all 12 columns. Prior σ on states 10–11 = `CURVE_WEBER` = the world's draw σ (truncated at 4σ). Consistent.
3. **Expected doubt.** Same measurement model as `observe` (angular σ × `kp·wi`, τ σ = `weber·wi` × τ), same 10 ms grid, same blackout, no process noise in either. Differences: P3-1 (end time, a repeated look, the τ factor) and P2-2 (the bat's limits).
4. **Check gate.** Uses `t_aim`, his own plan, moved by his own adjustments. Not the true arrival. At the edges: a quick-hands batter has no window at all; a slow pitch does not widen the window, because the decision moves with the believed arrival (P2-1).
5. **Headline mechanisms.** Both confirmed by my runs (Verification).
6. **Sources.** Brouwer: number right, unit different (P2-3). Higuchi: right; supports the cut-off more than the decision delay (P3-4). Nasu: both quotes found as stated ("begins to adjust his movement for a changeup pitch about 300 ms after the ball leaves the pitcher's hand"; "another 150–200 ms for the batter to physically respond"). Petrich & Clark: one hitter, 77 tries, 380 / 240 / 280 ms as stated, times measured from the stop light to the plate; venue wording (P3-2).
7. **Tests.** The Jacobian test is not tautological: it checks the analytic Jacobian against finite differences of h. The isolation test can still fail on a leak (P3-3). The `bb_ffi` change reads the latency from `Perception::default()`, which is right.
8. **Docs.** No `CORRECTION_CREDIT`, `correct_z` or `correct_t` left outside dated records. Stale lines in P3-2.

## Verification

All on `f162dec` in a fresh cloud clone (4 CPUs, Rust 1.99.1). Probe builds used separate target dirs under `sim/target/review-*`. Counterfactual trees were git worktrees outside the repository; nothing in the branch was edited.

| Run | Command | Result |
|---|---|---|
| Stopped swings before Q107 | worktree at `243d8fb`, `run_env_diag 30 0` | 472 checks (15.7 a game): 332 called balls, 38 called strikes, 41 swinging strikes, 61 foul or in play; O-Swing 21.9, BB% 12.6 |
| Stopped swings now | `run_env_diag 30 0` | 2 checks (0.07 a game); O-Swing 29.6, Z-Swing 58.1, K% 20.6, BB% 9.4 |
| Curve width now | `BB_CSV=… swing_curve_probe 60 0`, then `swing_curve_within_batter.py sim` | model fit 18.3 cm; curve summary 19.2 cm (note: 18.2 / 19.2) |
| Curve error off | worktree, `CURVE_WEBER` = 0.0, same | model fit 13.5 cm; curve summary 14.3 cm; slider / curve widths 10.6 / 10.1 cm (now 18.3 / 20.2) |
| Old decision delay | `BB_LATENCY=0.05` (decision delay only; bat cut-off stays 0.15 s), same | model fit 9.5 cm; curve summary 12.8 cm; RMS height error at the decision 7.7 cm (now 14.5) |
| Bat limits and check window | `review_gap_probe 30` (my probe: reads `known_gap`, `commit_error`, `est_error`, `aim_error`, `t_decide`, `swing.t_c`) | P2-1, P2-2 figures |
| Heart swing by count | from the `curve_head.csv` and `curve_cw0.csv` files | P1-1 table |
| Full tests | `touch` of the changed sources, then `cargo test --workspace` | 611 passed, 0 failed, 4 ignored (57 test binaries); `observation_jacobian_matches_finite_differences` and `isolation_seed_0_a_private_cutoff_job_moves_nobody` pass |

Sources read: Brouwer, Brenner & Smeets 2002 (PDF from the authors' page, Perception & Psychophysics 64(7):1160–1168); Higuchi et al. 2016 (PMC4743964); Nasu 2018 (NTT Technical Review 16(3):12–16, ntt-review.jp); Petrich & Clark (joepetrich.com/CheckedSwings).

## Resolution

Author thread, 2026-12-04. Merged to main with the owner's OK (Q111 B). The review fixes were not reviewed again: the owner chose to merge first.

- **P1-1 fixed** (`bf94ab6`, `d2c932a`; plate-discipline note §34): his own contact windows fitted to the sim's swings; the pre-pitch approach gains "sit on a pitch" in hitter's counts (owner Q110 A, because MLB's own values make a weighing batter take at 3-1). Heart swing % by count now within a few points of MLB. Heart swing by count is in the note; adding it to the standard checks is deferred (TASKS). New gap found: two-strike chases (Q111, next task).
- **P2-1 deferred:** the check-swing window still depends on `T_swing + T_latency`; the spec says the rule removes nearly all check swings (13 in 30 games). Source a count of MLB check swings and restate the stop point as a fraction of the swing: TASKS.
- **P2-2 fixed** (`a4ec729`): `expected_doubt` adds back what the bat cannot follow (`batter::with_bat_limit`); spec §3.5 corrected.
- **P2-3 fixed:** `CURVE_WEBER` tagged [E], sized from Brouwer 2002, range 20-60% in the spec. The width at 0.15 and 0.40 is not yet measured (deferred, TASKS).
- **P3-1 fixed:** doubt ends at contact depth's cut-off, integer look index, τ factor (1 + s[9]).
- **P3-2 fixed:** agent-models §3.4 viewing time, PLAN cut-off, §3.5 sentence, TASKS item, "SABR" dropped.
- **P3-3 fixed:** the isolation test checks the real gate at every candidate moment (1,775 in seed 0) and needs a leaking control at one at least (1,707 leak).
- **P3-4:** `PitchRecord.approach` recorded. Light check of the world-look vs h(s, ε) agreement deferred (TASKS). Higuchi/Nasu tag wording left as is.
- Also: two tests that counted swings or runner pitches in one game read a second game when needed (fewer runners per game after Q110).
