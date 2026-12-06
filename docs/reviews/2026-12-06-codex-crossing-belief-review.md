# Review of the batter’s crossing belief

Reviewed `77f47b1..c61c97a` at detached HEAD `c61c97a`.

## Findings

### P2-1. The filter uses the wrong chord for a pitch with a break correction

The perception generator draws the chord from release to the actual crossing. The filter draws it to the plate state alone, even though its own crossing is plate state plus break. At flight progress `f`, the filter therefore scales `f²b` by the persistent curve error where the generator’s geometry calls for `(f² − f)b`. At the plate the true bow is zero, but the filter’s computed bow still includes `b`. At one quarter of the flight, a 10 cm break correction and a 25% curve error give a 6.25 mm difference in the position put into the eye angles. I checked the substitution in both predictors and the Jacobian. The discrepancy predates this patch, but the new prior deliberately shifts more uncertainty into the break term. Use the crossing including break to form the chord and test the Jacobian against chord geometry independent of the filter. [batter.rs:356](../../sim/crates/bb_agents/src/batter.rs#L356), [batter.rs:378](../../sim/crates/bb_agents/src/batter.rs#L378), [pa.rs:659](../../sim/crates/bb_game/src/pa.rs#L659)

### P2-2. The movement prior takes its scale from the pitcher’s exact shape

Historical tracking could give a hitter the typical movement and scatter of a type, much as it could give him a location map. This implementation derives the scatter from the exact release point, shape and aim solve, even when the hitter's picture of the pitcher is explicitly noisy. With scouting held fixed, changing the hidden arm speed changes the doubt sent to the bank. In the flight probe, I kept scouting at 41.8 m/s and raised true arm speed by 10%. The four-seam picture SD changed from 11.580 / 7.659 cm to 11.560 / 7.550 cm (across / height). The standard game uses league-average pitchers apart from handedness, which limits the impact there. Use a public historical summary or the hitter’s estimated shape for this calculation. The current-pitch target, executed release and drawn motor errors stay behind the boundary. The fixed motor SDs are population constants. [pa.rs:224](../../sim/crates/bb_game/src/pa.rs#L224), [pa.rs:234](../../sim/crates/bb_game/src/pa.rs#L234), [pa.rs:639](../../sim/crates/bb_game/src/pa.rs#L639), [game.rs:244](../../sim/crates/bb_game/src/game.rs#L244), [agent-models.md:56](../agent-models.md#L56)

### P2-3. Borderline strike belief still runs high against right-handers

On seeds 5000–5119, pitches from right-handers in the 30–40% band were strikes 30.4% of the time against a believed 34.9% (1,534 pitches). The gap was −4.55 points, with a whole-game clustered SE of 1.17 points. That is a substantial reversal from the base’s +8.87-point gap in the same band. Left-handers were within 2.3 points in every band. The change improves calibration, and the pooled regression test passes. The current spec’s one-band claim of agreement and the inference that crossing belief is settled need to account for the remaining right-handed bias. [strike_belief.rs:20](../../sim/crates/bb_game/tests/strike_belief.rs#L20), [agent-models.md:389](../agent-models.md#L389), [plate-discipline note §40](../calibration/2026-12-01-plate-discipline-remeasure.md#L872)

### P3-1. The prior diagnostic reports the wrong variance

`TypeBelief.prior` claims to report the crossing SD, but `prior0` reads the individual plate-state diagonals. With the new covariance this reports `sqrt(location² + picture²)` instead of `sqrt(location² + pitch²)`. I followed the value into the existing location-calibration test and `plate_doubt_probe`. They compare the actual crossing with the spread of a different variable. For the average right-hander’s four-seam at 0–0, the logged horizontal SD is 26.45 cm and the filter’s projected crossing SD is 23.89 cm. Populate the diagnostic using `Hypothesis::plate()` and `plate_cov()`. [pa.rs:345](../../sim/crates/bb_game/src/pa.rs#L345), [pa.rs:640](../../sim/crates/bb_game/src/pa.rs#L640), [type_belief.rs:83](../../sim/crates/bb_game/tests/type_belief.rs#L83), [plate_doubt_probe.rs:23](../../sim/crates/bb_game/examples/plate_doubt_probe.rs#L23)

### P3-2. The movement calculation stops at the rear apex

`break_doubt` uses `YBelow(0.0)`. The aim solver, type model and world judge the crossing at `Y_JUDGE`, 0.2159 m earlier. Holding the perturbed release fixed and moving the measurement to the judgment plane reduced the computed movement SDs by 0.18–0.31 cm across the standard arsenal. The four-seam, for example, went from 11.81 / 7.93 cm to 11.50 / 7.72 cm. Use `Y_JUDGE` for the deviation as well. [pa.rs:240](../../sim/crates/bb_game/src/pa.rs#L240), [pitch.rs:115](../../sim/crates/bb_physics/src/pitch.rs#L115), [batter.rs:656](../../sim/crates/bb_agents/src/batter.rs#L656), [zone.rs:6](../../sim/crates/bb_physics/src/zone.rs#L6)

### P3-3. The exposed flat-break knob and some descriptions are stale

The swing-curve probe still multiplies the legacy 6 cm `Perception::break_sigma` field, which the simulation no longer reads. `BB_BREAK_SIGMA_X` changes neither a matchup’s computed movement doubt nor the game’s cached values. I traced every reference and checked that the game already cached its previous prior before this override. Remove the no-op override and stale field or wire the diagnostic to the new prior. In the spec, limit the exposure law to the picture part and update §3.3’s “Break deviation … as before.” [batter.rs:30](../../sim/crates/bb_agents/src/batter.rs#L30), [swing_curve_probe.rs:41](../../sim/crates/bb_game/examples/swing_curve_probe.rs#L41), [game.rs:262](../../sim/crates/bb_game/src/game.rs#L262), [pa.rs:1143](../../sim/crates/bb_game/src/pa.rs#L1143), [agent-models.md:212](../agent-models.md#L212), [agent-models.md:387](../agent-models.md#L387)

### P3-4. The spec’s movement and run figures describe the previous revision

The spec lists a four-seam movement SD of 10.9 / 9.0 cm. The checked-in both-sided calculation gives 11.81 / 7.93 cm at its current stopping plane. The coordinator’s remeasurement on the standard seeds gave 2.31% HR/PA on both sets, and 3.87 / 3.91 runs per team-game. §40 still quotes 2.26% / 2.28% and 3.73 / 3.93, respectively. Label those numbers with the measured revision and record the new measurements in the ledger when the change lands. The coordinator’s holdout on seeds 3000–3149 put all eight fitted heart-swing rates within 2.4 points of their target with the checked-in shares. [agent-models.md:388](../agent-models.md#L388), [plate-discipline note §40](../calibration/2026-12-01-plate-discipline-remeasure.md#L878), [metrics ledger](../metrics-ledger.md#how-to-add-a-row-every-task-from-2026-11-14)

## Covariance and decision path

Per axis, write the two states as `L − M` and `M + U`, where `L` is target plus angle scatter, `M` is picture error and `U` is pitch-to-pitch movement. With those independent sources the sign and diagonals are correct. The determinant is `l²m² + l²u² + m²u²`, so the symmetric block is positive semidefinite, including zero-error cases. The crossing has variance `l² + u²`. The observed and projected EKF updates both use the full covariance and symmetrize it, the anchoring pull follows `(I − KH)`, and `plate_cov` includes all terms when projecting the states. The observation and projection paths keep the off-diagonals through to the decision. Times-through exposure scales picture SD alone, with the same scaled variance in both diagonal terms and their covariance. [batter.rs:242](../../sim/crates/bb_agents/src/batter.rs#L242), [batter.rs:317](../../sim/crates/bb_agents/src/batter.rs#L317), [batter.rs:429](../../sim/crates/bb_agents/src/batter.rs#L429), [batter.rs:466](../../sim/crates/bb_agents/src/batter.rs#L466), [batter.rs:512](../../sim/crates/bb_agents/src/batter.rs#L512), [pa.rs:1143](../../sim/crates/bb_game/src/pa.rs#L1143)

The pitcher solves against his actual nominal shape before the motor draws. `location_beliefs` adds release-angle scatter only. The new pitch term adds speed, spin rate and spin axis, so these inputs are counted once each. The 2 cm release-point jitter is absent from that simple unconditional location variance. The release observation carries its effect on the apparent point. The independently drawn shape inputs can induce correlated displacement and timing, and the diagonal-per-axis input is an approximation. Applying the same two-sided perturbations at the judgment plane gave the four-seam picture errors an x–z correlation of +0.78 for right-handers and −0.78 for left-handers. Within the pitch-only component, height and time correlations were −0.72 to −0.93. These describe the movement terms alone, before adding target and command scatter. [pitcher.rs:141](../../sim/crates/bb_agents/src/pitcher.rs#L141), [pa.rs:523](../../sim/crates/bb_game/src/pa.rs#L523), [pa.rs:604](../../sim/crates/bb_game/src/pa.rs#L604), [motor.rs:48](../../sim/crates/bb_agents/src/motor.rs#L48)

Allowing for movement back toward the zone when a pitch starts wide is plausible hitter behavior. The existing take or sit rule uses the hitter’s projected location, and changing the shares does not consult the result of the pitch. The change preserves the existing keyed draws and their order. It still resolves outcomes through the world’s physics. The new production math uses `bb_math::m::sqrt` and ordered iteration. [batter.rs:886](../../sim/crates/bb_agents/src/batter.rs#L886), [pa.rs:745](../../sim/crates/bb_game/src/pa.rs#L745)

## Independent calibration

On `swing_curve_probe 60 5000`, the pooled 30–40% bin was 35.0% believed and 30.9% in the zone (1,149 pitches). Every other pooled bin was within 2.3 percentage points. Mean squared error divided by believed variance on correctly read pitches was 0.94 / 0.95 for four-seams, 0.95 / 1.01 for sliders, 0.96 / 1.05 for curves, and 1.06 / 0.92 for changeups (across / height). The reported probability is for the unhindered pitch entering the zone, which can be checked on swings too.

The paired 120-game probe covers every pitch with a recorded crossing and decision. The table shows in-zone rate minus belief in percentage points.

| Believed strike chance | Base, pooled | Review head, pooled | Review head, RHP | Review head, LHP |
| --- | ---: | ---: | ---: | ---: |
| 0–10% | +3.20 | −0.01 | −0.09 | +0.16 |
| 10–20% | +5.20 | −1.97 | −1.82 | −2.27 |
| 20–30% | +5.20 | −2.10 | −2.81 | −0.58 |
| 30–40% | +8.28 | −3.75 | −4.55 | −2.02 |
| 40–50% | +3.90 | −1.92 | −2.20 | −1.33 |
| 50–60% | +1.77 | −0.17 | −1.10 | +2.04 |
| 60–70% | +1.36 | −1.67 | −1.92 | −1.09 |
| 70–80% | −0.59 | −0.56 | −0.76 | −0.10 |
| 80–90% | −0.66 | +0.11 | −0.03 | +0.41 |
| 90–100% | −0.59 | +0.04 | +0.12 | −0.15 |

On correct reads, horizontal mean squared error divided by believed variance for four-seam, slider, curve and changeup was **0.98 / 0.92 / 0.96 / 1.09** against right-handers and **0.99 / 0.90 / 0.98 / 1.09** against left-handers. The respective base values were 1.93 / 1.24 / 1.69 / 1.24 and 2.06 / 1.08 / 1.63 / 1.22. Vertical results at the review head were 0.93–1.11 across both hands and all four types.

The regression test checks actual flights and zone outcomes independently of the bank. On its 16 seeds the three bins held 631, 636 and 765 pitches and the gaps were −0.9, +1.5 and +0.2 percentage points (in-zone rate minus belief). At these sizes the independent-pitch binomial SE is approximately 1.6–2.0 points, so the 6-point cutoff is reasonable for catching a large pooled regression. It leaves finer and handedness-specific inaccuracies unguarded. All four pitch types qualified for the over-400 check on these seeds (484–2,250). The test still pools hands and checks only horizontal variance. Deleting only the two symmetric plate–break covariance assignments, with the new diagonals intact, failed the first band. The mutant believed 29.8% and saw 37.7% strikes on 673 pitches, a 7.9-point gap. [strike_belief.rs:13](../../sim/crates/bb_game/tests/strike_belief.rs#L13), [strike_belief.rs:41](../../sim/crates/bb_game/tests/strike_belief.rs#L41)

## Contact and home runs

On the 120 paired games, HR/PA went from 201/9,247 (2.17%) to 183/9,341 (1.96%). The two 60-game halves went 2.27% → 1.71% and 2.08% → 2.22%. The paired whole-game bootstrap interval for the overall change was −0.60 to +0.17 percentage points (95%). The standard sets both rose to 2.31% (from 1.98% and 2.04%), so the standard-run increase persisted, but its direction did not carry over to these held-out games.

Fair balls ending plate appearances, including HRs, rose from 6,274 to 6,592. Holding baseline HR per fair ball fixed, the extra fair contact would add 0.087 points to HR/PA. Conversion instead went from 3.20% to 2.78%. The largest count-group change was on one strike (75 → 62 HRs). Four-seam HRs fell 151 → 129 despite 285 more fair balls on four-seams, curves fell 20 → 7, sliders rose 20 → 33, and changeups rose 10 → 14. Fair-contact exit speed, launch angle and impact station from the knob averaged 87.8 mph / 6.4° / 73.1 cm before and 87.6 mph / 5.1° / 72.8 cm after. Home runs averaged 104.0 → 104.8 mph, 29.4° → 28.4°, and 72.3 → 71.9 cm from the knob. Moreover, the first 60 games showed fewer barrels (168 → 140) and fewer over-fence HRs at 25–35° (66 → 52). The measured contact shifts explain some of the decline on these seeds. The standard-run rise remains unexplained.

The strikeout mechanism did reproduce. Total strikeouts were 1,702 → 1,616, with called third strikes down 662 → 519 and other strikeouts up 1,040 → 1,097. On the first 60 games, swings within 8.5 cm outside the zone rose from 26.1% to 29.0%, and swings at strikes rose from 59.7% to 62.5%.

## Verification

- Queued a fresh build and `cargo test -p bb_game --test strike_belief --test type_belief --test anchoring --test adaptation -- --nocapture` (seven passed), then `cargo test -p bb_agents --test exec_isolation` (five passed). With adaptation, contact rose from 72.5% to 76.8% from the first to third trip. Without it, contact went from 72.7% to 71.9%.
- Ran the fresh release `sim-cli game --seed 7` twice. The output matched apart from the timing line (2,287 and 2,273 ms). Both produced 75 PA, 268 pitches, 11 K, 8 BB and 1 HR.
- Ran `swing_curve_probe 60 5000` at `c61c97a` and `run_env_diag 60 5000` at both revisions. The same independent probe ran at each revision for seeds 5000–5119, pairing whole games for the HR interval and splitting calibration by pitcher hand. It took the contact station from the ball center projected onto the executed bat axis at impact. A separate flight probe checked the judgment plane and sensitivity to nominal shape.
- Ran the covariance-only deletion in a copied tree with `CARGO_TARGET_DIR=sim/target/review-probes`. The comparison tree for `77f47b1` built under `sim/target/review-baseline`. The copy initially reused stale shared-target dependencies, so I rebuilt it with a unique Rust artifact key before running the probe and mutation. Compared the patch and checked whitespace with `git diff --check 77f47b1 c61c97a -- sim docs`.

## Resolution

Closed 2026-12-06 by the Coordinator. Reviewer: Codex GPT-6.2-Sol at high effort. The fixes were read again and the final commit tested by a second Codex session (medium effort); its report is summarised at the end.

- **P2-1 fixed** (`add40cc`). `h_jac` draws his chord to the crossing with its break; the bow is the nominal curvature plus (f² − f)·break; the Jacobian follows. The existing finite-difference test still holds, and it now also checks the geometry on its own terms: at arrival he expects the ball at the crossing whatever his misjudgment of the bow. It moved the game more than expected: strikeouts, which had fallen to 17.9%, are back at 19.2% [19.4%] (plate-discipline note §40, item 3; not explained).
- **P2-2 fixed** (`add40cc`). `break_doubt(mu, sc)` flies the type as the batter pictures it (`TypeModel::believed`: the believed shape and its release direction, kept when his scouting is built), never the pitcher's true shape; one per batting slot in a game, rebuilt with his picture in the times-through path.
- **P2-3 recorded, not fixed.** After P2-1 the 30–40% band on seeds 5000–5119 is 35.0% believed, 33.3% called (pooled; was 35.0 / 30.9), and every band is within 2.7 points, all the same way: he believes "strike" one to three points too often. The spec and note §40 say so and list it as open; the test's 6-point bound stays a guard against the large error only.
- **P3-1 fixed** (`add40cc`): `prior0` reports `plate()` and `plate_cov()`. **P3-2 fixed** (`add40cc`): the doubt is measured at `Y_JUDGE`. **P3-3 fixed** (`add40cc`, `01e51d3`): `Perception::break_sigma` and the probe's override are gone; the spec's §3.3 and §3.8 lines are corrected. **P3-4 fixed**: the spec, note §40 and the ledger carry the final version's figures.
- **Deferred** (TASKS.md): the across–height link of a type's movement errors (±0.78 for a four-seam), which his doubt takes as independent; a split of the test by pitcher hand and a check in height.
- **Home runs.** The reviewer's 120 held-out games did not show the rise the standard sets show (+0.2 points on both, final version). Recorded as not explained in the ledger and note §40.
- **Found while re-measuring, fixed here** (`01e51d3`, `c06ff81`, `1bb216a`): a timeline test's bound on how far the ball may be from its holder now allows the stretch at a bag (2.5 m; the stretch reaches 2.1 m); and a runner whose step ended a micrometre short of a base was stopped there with no touch reported, so one play ran to its timeout (seed 1000003052 play 31; `live.rs` `move_runners`, with a test that fails without the fix).

**Second read and final test** (Codex GPT-6.2-Sol, medium effort, on `c06ff81`): 630 tests passed, none failed; the standard run on both seed sets with no rules warnings (runs 3.73 [3.70], K% 19.2 [19.4], BB% 11.9 [11.9], HR/PA 2.23% [2.22%]); the new chord's Jacobian, the doubt's inputs and the diagnostic checked and found right. Its three findings, fixed in `1bb216a` and not read a third time (small and test-covered):

- P2: my first runner fix let him reach the bag one tick late and from a standstill (0.18 m/s where he was running at 4.97). Now the step that ends within a micrometre short of his base is on it and reports the touch at his running speed; the arrival test is as it was. The test starts him one step and half a micrometre from second and requires the touch on that step.
- P3: that first fix could also give a runner standing a fraction of a micrometre off his bag after a tag-up an extra step and a second touch. Gone with the arrival test restored.
- P3: `batter::type_model` could build a model without the pitch it was flown from, which `break_doubt` then refused. It now takes that pitch as an argument.

The final commit was tested again by the Coordinator (full tests and the standard run).
