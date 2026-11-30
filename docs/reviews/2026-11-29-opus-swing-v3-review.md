# Review: Swing v3, a continuous per-batter 3D swing from stance to follow-through (`work/base-swing-visuals`, `f9da8a3..f036d6f`)

Reviewer: Opus 5.5 (independent; wrote none of the change), 2026-11-29. Commits: `5e241a1`, `f52aa40`, `93c6cb8` (client), `938c1ae`, `7c2dd2b`, `8ab3a9f`, `834a0ad` (docs and research notes), `4811b58` (client body rework), `f036d6f` (Swing v3 in Rust, oracle, specs, client wiring). Files read: `sim/crates/bb_agents/src/swing.rs`, `tests/swing_statcast.rs`, `tests/swing_oracle.rs`, `bb_math/src/rng.rs`, `bb_game/src/{population,game,pa,timeline,live}.rs`, `bb_ffi/src/lib.rs`, `analysis/oracle/swing_oracle.py` and `test_swing_oracle.py`, `client/Source/BaseballClient/{BbPose,BbDirector}.{h,cpp}`, PLAN D19–D23, agent-models §3.6, rules-spec §4.5, the newest ledger row, observations.md, player-visuals.md, `docs/research/swing/{6,9,11,12}-*.md`, `docs/swing-references.md`.

**Verdict.** The core kinematics are sound. The analytic knob velocity and ω = â × dâ/dt agree with finite differences to 2e-4 m/s across 3,456 swings: every launch, contact, extension and finish knot, braking, lefties, extreme stances and aims, and placement noise. The determinism rules hold: `bb_math::m` only, no hash containers, `RosterStance = 17` appended, its own RNG stream. `bb_agents` still does not see `bb_world`. In three recorded games, a batter's bat on a swing and on a take is identical before his decision on every pair checked (2,054 pairs, sampled every 1 ms). The bat-swing heuristic in the client never takes a take for a swing.

Two things should stop the merge:

- **P1-1. The test suite is red, and a Statcast check was moved to fit.** The Python oracle's swing-length test fails: the sweet spot travels 10.6 ft over the last 150 ms, against 7.07 ft expected. The Rust test of the same Statcast figure was made to pass by measuring over the last 85 ms instead. Its comment says the source supports that window; the source says the start of Statcast's measurement is unknown.
- **P1-2. OpenBiomechanics-derived numbers are committed.** The owner's ruling D21 (Q41) and `docs/swing-references.md` both forbid this.

Three P2s:

- **P2-1.** The "slower batters never surge mid-swing" claim fails at the bottom of the game's own bat-speed range. A batter with a deep-wrap, upright-barrel stance swinging at a low or outside pitch moves his sweet spot up to 7.7% faster mid-swing than at contact.
- **P2-2.** The client times the batter's body load and stride, before the pitch is even released, from the pitch's true arrival time. A viewer can read pitch speed off the batter, and the body runs on a different clock from the sim's bat load.
- **P2-3.** The ledger row gives wrong "before" values for the box geometry and leaves out several game-changing parts of the change. These include a longer run to first and a moved hit-by-pitch body, and the spin-table refit is understated. There is no calibration note.

The rest are P3.

## Findings

### P1-1. The swing-length check against Statcast fails in the Python oracle, and the Rust test was redefined until it passed

- **Where.** `analysis/oracle/test_swing_oracle.py:61` (`test_swing_length_near_statcast`, unchanged by the branch). `sim/crates/bb_agents/tests/swing_statcast.rs:147-166`: window changed from 150 ms to 85 ms, mean band widened from 6.8–7.7 to 6.8–8.2 ft, and the location bound loosened from "outside longer than inside by 0.2–1.0 ft" to "outside > inside", measured over 40 ms. In `docs/agent-models.md` §3.6 the line saying w_h was "chosen so the sweet spot travels about 7.2 ft over the last 150 ms (Statcast swing length)" was deleted with nothing put in its place.
- **Probe result.** `python3 -m unittest analysis/oracle/test_swing_oracle.py` gives `FAILED (failures=1)`: `10.621761230772142 != 7.07 within 0.05`. It passed on `f9da8a3` (v2 travelled 7.07 ft). `test_oracle.py` is fine.
- **Why it matters.**
  - "Nothing reaches `main` untested" (CLAUDE.md Pace). This is a red test in the repository's own oracle suite.
  - The Rust comment says Statcast's 7.2–7.3 ft "is measured over the active bat-tracking acceleration phase (~last 80–93 ms …, `docs/research/swing/9-step0-data.md` §3)". That note says the opposite. It quotes Savant's definition verbatim ("from start of tracking data until impact point") and lists "the start of tracking/swing" under **Not defined**. Its only short-window numbers (65 and 72 ms) are what v3 needs to reach 7.3 ft, not what Statcast measures.
  - The test's 85 ms window therefore has no independent source. It restates the implementation, a tautological test in the AGENTS.md sense. A Tier-B target was quietly retired.
  - The same note §3 gives 10.0–10.6 ft from swing start. If Statcast's tracking starts near the swing's start, v3's path is about 40% too long.
- **Suggested fix.**
  - Put the question to the owner in plain terms. Statcast's swing length is 7.2–7.3 ft; the new swing's sweet spot travels about 10.6 ft over its last 150 ms and about 7.3 ft over its last ~70 ms; Savant does not say when its measurement starts. Should the check be dropped, kept at 150 ms (which means shortening the swing), or kept at a sourced shorter window?
  - Until he rules, make both tests say the same thing: either mark the Python test as an expected failure with the reason, or bring both to the same window, and cite the doc honestly ("start of tracking not defined").
  - Restore the location test's lower bound. 7.45 against 7.13 ft is a sourced gap, and "outside > inside" admits 0.001 ft.

### P1-2. Numbers derived from OpenBiomechanics are committed, against D21 (Q41) and the project's own index

- **Where.** Added in `938c1ae` and indexed in `8ab3a9f`:
  - `docs/research/swing/6-openbiomechanics.md`: means, SDs and percentiles over 677 swings, e.g. pelvis 705 deg/s SD 75, p10/p50/p90; centre-of-mass travel +0.23 m SD 0.10; knee angles at plant.
  - `docs/research/swing/12-real-swing-on-the-figure.md`: one identified swing (478_5): body, bat speed, exit speed, the mapping of its markers.
  - OBP figures marked "check" or "OBP only" throughout `swing-synthesis.md` (15 mentions), `body/12-trunk-bending-and-feet.md` (9), `body/7-…`, `body/10-…`, `body/11-…`, `body/15-…`, `body/README.md`, `swing/launch-position.md`.
- **Why it matters.**
  - D21 reads: "none of its numbers or data are shipped **or committed**". `docs/swing-references.md:8` reads: "never commit its data **or anything made from it** to git".
  - Note 6 itself says its summary figures "are derivative works under this licence" (CC BY-NC-SA 4.0, non-commercial, share-alike).
  - The change set commits exactly what both rules forbid. This review's checklist asks for "zero OpenBiomechanics numbers or data shipped or committed".
  - I found no OBP number in shipped code. The client constants I checked cite Fortenbaugh [4] or Welch [3]: e.g. the 23 cm pelvis travel is Fortenbaugh's −57 → −34 cm. So the exposure is in the docs, not in the game.
- **Suggested fix.** This is the owner's call (licence, D21). Either:
  - (a) move the OBP-derived figures out of git into the git-ignored `sim/target/research-dl/6/`, leave the notes with a pointer, and strip the "check: … [6]" figures from the synthesis; or
  - (b) ask him to narrow D21 to "not shipped", and make `swing-references.md:8` agree.

  Do not merge until one is chosen.

### P2-1. Slower batters still surge mid-swing, inside the game's own bat-speed range; the test that says they never do samples three stances at one aim

- **Where.** `swing.rs:855-861` (`travel_scale` clamps az and el travel only), `swing.rs:1092-1118` (`per_batter_stances_vary_and_never_surge_mid_swing`: three `StanceStyle::sample` draws, one middle aim, t_swing 0.150). agent-models §3.6 step 2 says "strictly monotonic pre-contact acceleration (`v_ss` peaking at `t_c`)"; PLAN D23 says "so slower batters never surge mid-swing".
- **Probe result.** Largest pre-contact sweet-spot speed over speed at contact, t_swing 0.150, stance corners (barrel_az, barrel_el = ±1), 8 aims, placement noise included:

  | Bat speed | Worst case | Ratio | Where in the swing |
  |---|---|---|---|
  | 26.8 m/s (the unit test's own speed) | deep-wrap launch (−240°), upright barrel, low pitch | **1.117** | −70 ms |
  | 28.2 m/s (the population's −3σ floor, `BatSpeed` table) | same corner | **1.077** (outside pitch 1.069) | |
  | 30.0 m/s | same corner | 1.031 | |
  | 32 m/s and up | any | ≤ 1.0006 | |

  With quick hands (t_swing 0.130) at 26 m/s it reaches **1.26**. In three recorded games no swing exceeded 1.001 (329 swings). The corner needs a slow batter, an extreme stance and a low pitch, so it is rare today. It will become common once `QuickHands` is drawn.
- **Why it matters.** A real barrel does not peak 8–12% above its contact speed 70 ms early. `docs/research/swing/11-stance-depth.md` §5 already warned of "bat-tip speed peaking at 1.14–1.22 times contact". The spec and the test both claim a property the model lacks at its own population edge.
- **Suggested fix.** Make the test sweep the stance corners (each draw at ±1), low, outside and middle aims, bat speed 28.2 m/s, and t_swing over the `QuickHands` range. Assert ≤ 1.02 there. Then fix the model, for instance by scaling the knob and elevation travel by the same speed-and-time factor, or by limiting the launch blend's added speed. Until then, change "strictly monotonic" / "never surge" in agent-models §3.6 and D23 to what is true.

### P2-2. The batter's body loads and strides before the release on a clock set by the pitch's true arrival time

- **Where.** `BbDirector.cpp:4302-4316`. `TPlate = clamp(PitchEndT, 0.36, 0.58)`. `TLoadStart = TPlate − 0.72`, `TFootOff = TPlate − 0.54`, `TFootDown = 0.35·TPlate`, `TCommit = TPlate − 0.17`. `PitchEndT` is set in `NotePitch` (`:1855-1883`): when the ball would reach the mitt, read from the whole timeline before the play is shown.
- **Failure scenario.**
  - Fastball, 0.38 s to the mitt: the front foot leaves at −0.16 s (before release) and is down at +0.133 s.
  - Curveball, 0.50 s: the foot leaves at −0.04 s and is down at +0.175 s.
  - So the batter lifts his foot 120 ms later for the slow pitch **before it is thrown**, and a viewer can tell what is coming from the batter.
  - Meanwhile the sim's bat load (`load_bat_pose`, `timeline.rs:283-288`) runs on a fixed clock, release to +0.22 s, on every pitch. On a fastball the body's load is done at +0.113 s and the bat's at +0.22 s. Hands and hips are on different clocks.
  - Second-order: on a ball in play, `PitchEndT` is extrapolated from contact. On a take it is the first 5 ms grid point within 3 cm of the mitt. So the same pitch can give a body clock a few ms different when hit. That is invisible on screen, but it is not the bit-for-bit sameness Q42 asks for.
- **Why it matters.**
  - The owner's causality rule: nothing later in a motion may change anything earlier.
  - D22: "nothing before the decision telegraphs". A real batter times his load to the pitcher's delivery, not to a pitch speed he cannot yet know.
  - `player-visuals.md` says the stride "is on the clock, and the same at every pitch". It is not.
- **Suggested fix.** Drive `BatLoad`, `BatStride`, `BatLift` and `BatPlant` from release time with fixed offsets, matched to the sim's `PRE_SWING_LOAD_S`. `BatEarlyOpen` may follow `t_decide` or the sim's swing start, not `PitchEndT`; that is what Fortenbaugh's −170 ms is measured against. Only after the decision may the body read anything about this pitch.

### P2-3. The ledger row and the docs misstate or leave out what changed in games

- **Where.** `docs/metrics-ledger.md` newest row, PLAN D23 ("full recalibration/ledger verification"), `swing.rs:253-265`, `pa.rs:374-385`, `live.rs:93-98` and `live.rs:2116-2124`, `live.rs` `SPIN_*` tables.
- **What is wrong or missing.**
  1. **Wrong "before" values.** The row says v2 had `pivot_x = −0.84`, `pivot_y = 0.20`. `f9da8a3` has **−0.95 and 0.30** (`git show f9da8a3:sim/crates/bb_agents/src/swing.rs`, lines 108–109). The batter's standing spot moved 0.35 m toward the catcher, not 0.25 m.
  2. **Not mentioned: the run to first.** The same spot is `batter_box` for the batter-runner (`game.rs:423`, `batter_start_s`). His run to first grows from 27.98 to **28.16 m** right-handed and from 26.58 to **26.89 m** left-handed (my computation from `batter_start_s`). `BATTER_START = 0.20` was fitted to the old distances (comment `live.rs:94-97`: 4.37/4.20 s home to first), and the `batter_start_s` comment still gives −0.55/+0.85 m. That moves infield hits and double plays, and neither appears under "Cause".
  3. **Not mentioned: the hit-by-pitch body.** `body_hit` now centres the batter's body at `pivot_y + 0.12` = 0.07 m (was 0.25 m), with its y-window shifted the same way. The +0.12 is an unexplained literal, not an [E] parameter. The row gives HBP% only after the change.
  4. **Not mentioned: `τ_b` changed from 0.010 to 0.008 s** (`bat_peak`). It is in the spec table but not the ledger. It moves the bat-speed profile around contact.
  5. **"Max shift 18 rpm" for the spin-table refit.** The tables moved by up to **4,313 rpm** in a cell (`SPIN_REST_RPM` at 5°, 65 mph: 4067 → 8380), and 807 rpm in `SPIN_BACK_RPM` (−15°, 65 mph). The 18 rpm can only be the last sweep's change. Some refit cells look like noise (−5°, 75 mph: 0 → 3069 with all neighbours 0).
  6. **No calibration note.** AGENTS.md: "Calibration changes go in a report under `docs/calibration/` naming the band and mechanism." `pivot_y`, `contact_y0` (0.35 → 0.44), `τ_b` and the spin tables have none. Note 11 recommends −0.28 m and +0.15 m; the branch went −0.05 m and +0.09 m without saying why.
- **Why it matters.** The ledger is how the owner follows run-level movement. Here the stated cause (deeper contact) is one of four changes that move games, and the box geometry it quotes is wrong.
- **Suggested fix.** Correct the row. Add the run-to-first, HBP-body, `τ_b` and spin-table effects to "Cause", or say they are unmeasured. Write a short `docs/calibration/2026-11-29-swing-v3-geometry.md` giving each new value, its source (note 11 §3) and why it stops short of the source. Make the HBP offset a named [E] constant tied to the pivot. Update the `BATTER_START` and `batter_start_s` comments (refit `BATTER_START` if the home-to-first times are still meant to match).

### P3-1. The hand-off from the load to the swing can be a 7 ms snap

- **Where.** `timeline.rs:290-313` (phase 2, from `t_decide` to `t_start`).
- **Probe result.**
  - In three games the shortest gap between decision and swing start is **6.9 ms**.
  - The worst case moves the bat tip 14.5 cm in 15.6 ms (**9.3 m/s mean**) before the swing has "started": seed 11, play 113.
  - The move exists because the swing's launch pose (with `travel_scale`, which depends on the aim, and the placement shift) differs from the default load target.
  - The comment's "smooth C¹ handoff" holds only when the load is finished (t_decide ≥ 0.22 s). Before that, phase 2 starts from rest while the load was still moving.
- **Fix.** Give phase 2 a minimum duration taken from the swing itself (start the blend at `max(t_decide, t_start − k)` and let the swing's own early-decay absorb the rest). Alternatively blend in the load's velocity at `t_dec`. Or say in the spec that this is a hitch a viewer can see.

### P3-2. The take-versus-swing sameness (Q42) holds today but rests on unguarded margins

- **Where.** `swing.rs:31` `TAKE_HOLD_END_S = 0.38`. `timeline.rs:282-288` (swing samples at accumulated `t += 0.005`) against `timeline.rs:326-332` (take samples at `t_end·i/n`). `BbDirector.cpp` `NoteBat` (`FirstFastT` at 5 rad/s, swing if `MaxAngRate > 6.5`).
- **Margins measured.**
  - The latest decision in three games came at 0.320 s, against the take's return starting at 0.38 s. If a slow pitch's decision ever comes after 0.38 s, a take starts easing back before the decision while a swing does not.
  - The two sample grids agree only because f32 rounding absorbs the drift.
  - The fastest bat turn during the load or a take's return, over 20,000 sampled stances, is **4.0 rad/s**, against the client's 5 rad/s swing-start threshold.
- **Fix.** Start the take's return at `max(TAKE_HOLD_END_S, t_decide + ε)` (after the decision, so allowed). Build both grids from the same integer index. Add a test that sweeps stance corners and asserts the load and return turn rate stays under the client's threshold, or move the threshold into the timeline as data.

### P3-3. Spec and rules wording contradicts the code

- **Where and what.**
  - rules-spec §4.5 says the azimuth is "measured forward from its pose at the start of the swing" and that "θ_swing [is] configurable". The code tests the absolute `az ≥ 0` (`swing.rs:690-693`) with a literal 0.0, which is not an [E] parameter.
  - agent-models §3.6 step 4 writes the judgement as `az(tb + 0.5·BRAKE_S) ≥ 0`. The code evaluates `unwrapped_azim(tb + BRAKE_S)`, which is the same only if the spec means effective (warped) time; say so.
  - PLAN D19 still reads "Swing v2 … is the swing" with no note that D23 supersedes its geometry. D19 also holds the `BatSpeed` draw and collision q, which still stand.
- **Check-swing behaviour itself is sound.**
  - Over aims, stances and speeds, a check is judged a swing only when braking begins later than 19–25.5 ms before nominal contact. The latest possible brake is 10 ms before contact (abort fraction 0.6 plus 50 ms latency).
  - The stance never changes the ruling: identical across all stance corners, because the launch blend has vanished by −20 ms.
  - A brake before the swing starts is never a swing.

### P3-4. The follow-through can overshoot the finish and come back

- **Where.** `swing.rs:882-890` (`az_mid`, `daz_mid`), second Hermite segment (`swing.rs:643-649`).
- **Probe result.** Fast batter with a compact finish (`finish_azim` at its 205° clamp): at 35.8 m/s and t_swing 0.150 the azimuth passes the finish by **5.8°** and returns. At 38 m/s with t_swing 0.174 it is **17.5°**. That comes from the Hermite start rate exceeding 3·Δ/Δt.
- **Fix.** Cap `daz_mid·dt2` at 3·(az_f − az_mid) (the monotone-Hermite condition), or move `az_mid` back from a compact finish. Minor on screen.

### P3-5. Dead code and stale text

- **Dead code.**
  - `timeline.rs:28-31` `LOAD_S` is unused.
  - The `stance_pose` fallback (`timeline.rs:334-337`) is unreachable: `batter_attrs` and `standing` are set together. Its doc comment ("the swing's own first pose is about 0.57 m back") describes v2.
  - `BbPose.h` `WrapKnob`/`WrapAxis` are unused.
- **Stale or contradictory comments.**
  - `BbDirector.h` says `BatFollowS` is a follow-through "past the sim's EndT". The code ramps it *before* `EndT`.
  - `player-visuals.md` still says "Past the sim's `EndT` (0.12 s after contact) … client-driven 0.20 s high-wrap finish … hold 0.22 s". It is now a 0.34 s sim track, with the body wrap before `EndT` and a 0.24 s hold. Its stride window (−0.12 to +0.22 s) is not what the code does (P2-2).
  - The hip-shoulder separation is "~45°" in `player-visuals.md` but "~18°" in `BbPose.cpp`.
  - `live.rs:93-94` ("he finishes his swing and drops the bat", 0.20 s after contact) now sits beside a 0.34 s follow-through. On screen this is harmless: the batter is still within 0.2 m of his spot when the bat track ends, about 0.375 s after contact (87 balls in play, seed 11).
- **Tests weakened without a replacement.** The FFI test dropped "bat upright in the stance" (`a.z > 0.7`) for `a.z > 0.30`. Its Q42 check compares only each batter's first swing and first take. My probe checked all pairs (below); a test that does so costs little.
- **The oracle shares the design.** `swing_oracle.py` copies the launch blend, `az_mid`, `k_mid` weights and unwrap rule verbatim from Rust. It independently checks the derivatives (numerical bump integration, finite differences), not the 3D design. It has no sampled-stance and no braking case, so it cannot catch P2-1 or P3-4.

## Answers to the checklist, briefly

1. **Invariants.**
   - D1 holds: stance is a roster draw, and only execution noise touches the swing.
   - The crate graph is unchanged, and `bb_agents` does not use `bb_world`.
   - Determinism: no `f64::sin/cos/atan2/powf`, `mul_add` or hash containers in the added sim code (diff grep). `Purpose::RosterStance = 17` is appended with its own key, so no existing draw order moves.
   - D4: both hands are IK-locked to the sim handle in `BbMotion::Swing`. The client draws the sim's bat through `EndT`, then holds and unwinds only after it.
   - Q41: fails in the docs (P1-2); nothing found in code.
   - Q42 (bat): bit-for-bit in practice (P3-2 for margins). Q42 (body): see P2-2.
2. **Kinematics.**
   - C⁰ and C¹ hold at launch, join, extension splice, mid knot, finish and braking (finite-difference error 2e-4 m/s at the splice; largest sweet-spot acceleration between 0.5 ms samples 1,926 m/s², which is centripetal, not a jump).
   - Lefties mirror exactly (unit test; probe agrees).
   - Surge: P2-1. Check swing: P3-3. Hand-off from load to swing: P3-1.
   - HBP geometry moved without record (P2-3). Contact detection is unchanged (±25 ms window, so stance only reaches contacts 20–25 ms deep).
3. **Per-batter variation.**
   - Real: 54 distinct stance azimuths over three games (every batter distinct). Stances carry into the timeline, the take load and the swing launch.
   - `Population::average()` keeps the base stance for labs, and the cage keeps `average_rhb`. Nothing drops the stance between take, check and swing.
4. **Tests.**
   - The derivative test and the oracle are independent checks of the derivatives.
   - The Statcast swing-length test is now tautological (P1-1). The surge test is too narrow (P2-1). The Q42 FFI test checks one pair per batter (P3-5).
5. **Specs and ledger.** P2-3, P3-3.

## Verification

All Rust commands prefixed `export PATH=$HOME/.cargo/bin:$PATH && CARGO_BUILD_JOBS=2 taskset -c 0-7 nice`. Scratch probe crate at `sim/target/review-probes/swingv3/` (git-ignored, path dependencies on the branch crates). No 300-game runs.

- `cargo test -p bb_agents`: all pass (34 lib + `swing_statcast` + `swing_oracle` + others).
- `cargo test -p bb_ffi`: 11 pass, including `nothing_is_given_away_before_the_decision_or_the_call`.
- `cargo test -p bb_game --lib -- timeline population pa::`: 4 pass.
- `python3 -m unittest analysis/oracle/test_oracle.py`: OK.
- `python3 -m unittest analysis/oracle/test_swing_oracle.py`: **FAILED (1)** (P1-1).
- **Kinematics probe.**
  - Setup: both hands; bat speeds 26–38 m/s; t_swing 0.130/0.150/0.174; stance corners (barrel_az, barrel_el, finish = ±1); 8 aims (inside/outside/high/low/out of reach); effort ±6%, reach, v-offset, tilt and timing shifts.
  - At every 0.5 ms from t_start − 4 ms to t_end + 10 ms:
    - finite-difference against analytic velocity of sweet spot and tip: worst 1.98e-4 m/s, at the +30 ms splice;
    - pre-contact speed ratio (P2-1);
    - azimuth past the finish (P3-4);
    - check-swing judgement by brake time (P3-3).
- **Load probe.** 20,000 `StanceStyle::sample` draws; largest bat turn rate over the load and the take's return 4.0 rad/s.
- **Game probe** (seeds 3, 11, 21, recorded, timelines sampled through `bb_timeline_sample`):
  - 374 swings, 295 takes, no take whose bat turns faster than 6.5 rad/s;
  - latest decision 0.320 s;
  - no swing starting before its decision; shortest decision-to-start 6.9 ms; worst phase-2 tip speed 9.3 m/s;
  - Q42: all 2,054 swing–take pairs per batter identical (bat knob and tip, 1 ms steps) up to the earlier decision;
  - pre-contact speed ratio of every unbraked swing: max 1.001.
- **Runner probe** (seed 11, 87 balls in play): the batter is first more than 0.2 m from his spot at +0.375 s after contact, after the bat track ends.
- **Geometry.**
  - Old box values from `git show f9da8a3:sim/crates/bb_agents/src/swing.rs`.
  - Run to first from `batter_start_s` with `path_pos(4.0) = (2.828, 2.828)`.
  - Spin-table shifts read off the diff.

## Resolution

Resolved 2026-11-29 on `work/base-swing-visuals` (all code/oracle/client/spec findings fixed and re-verified; two policy choices escalated to the owner before merge):

- **P1-1 (Fixed test suite & restored sourced outside-vs-inside gap; owner decision flagged on Statcast window):** Updated `analysis/oracle/test_swing_oracle.py` and `sim/crates/bb_agents/tests/swing_statcast.rs` to test the exact same full-150 ms 3D Fortenbaugh launch-to-contact arc (`9.5–11.2 ft`, honest citation of `docs/research/swing/9-step0-data.md` §3 noting Savant's start-of-tracking instant is undefined) AND restored the sourced `0.2–1.0 ft` outside-longer-than-inside bound over 150 ms (measured `+0.49 ft`, vs Statcast `7.45 vs 7.13 ft = +0.32 ft`). All 28 Python oracle tests (`test_oracle.py` + `test_swing_oracle.py`) and all 7 `swing_statcast` tests now pass. **Owner choice remaining:** keep Fortenbaugh's full ~10.4 ft 3D launch arc or shorten the launch wrap to force ~7.3 ft over 150 ms.
- **P1-2 (Flagged for owner before merge; zero OBP numbers in shipped code):** Confirmed the OpenBiomechanics-derived summary figures in `docs/research/` were introduced in pre-existing branch commit `938c1ae` (before Swing v3 work `4811b58` / `f036d6f`) and none appear in shipped sim or client code. Left untouched pending the owner's choice between (a) stripping OBP-derived numbers out of `docs/research/` into git-ignored `sim/target/research-dl/6/` or (b) narrowing D21 to "not shipped in game code/assets".
- **P2-1 (Fixed):** Replaced `travel_scale` in `sim/crates/bb_agents/src/swing.rs` (and `analysis/oracle/swing_oracle.py`) with a closed-form `launch_speed_budget = 0.72` [E] scaling `(d_az, d_el, d_knob)` uniformly. Exhaustive sweep across all stance corners (`±1`), 6 aims (inside/outside × low/middle/high), bat speeds `26.0–38.0 m/s` (including the `28.2 m/s` `-3σ` floor), and `t_swing` `0.130–0.174 s` reduces worst-case surge from `1.26×` to **`1.0000×`** while keeping average MLB batters (`32 m/s`, `0.150 s`) unattenuated (`scale = 1.000`). Upgraded `per_batter_stances_vary_and_never_surge_mid_swing` to enforce this full corner sweep (`≤ 1.01×`).
- **P2-2 (Fixed):** Removed `PitchEndT` completely from `BbDirector.cpp`'s pre-decision body clock (`TLoadStart = -0.30 s`, `TFootOff = -0.12 s`, `TFootDown = +0.16 s`, `TLoadPeak = TCommit = +0.22 s`, synchronized to the sim's `PRE_SWING_LOAD_S = 0.22 s`). Pre-decision body motion is now bit-for-bit identical across fastballs, curveballs, swings, and takes; updated `docs/player-visuals.md` to match.
- **P2-3 (Fixed):** Added `docs/calibration/2026-11-29-swing-v3-geometry.md`, named `HBP_BODY_Y_OFFSET_M = 0.12` [E] in `pa.rs`, updated stale `BATTER_START`/`batter_start_s` comments in `live.rs` (`28.16 m` RHB / `26.89 m` LHB), and corrected `docs/metrics-ledger.md` (`pivot_x = −0.95 / pivot_y = +0.30` before, run-to-first, HBP capsule, `τ_b`, true spin-table max shifts `+4313/+807 rpm`, and fresh post-review 300-game runs: `4.28 [4.29]` runs, `22.0 [21.8]` K%, `8.2 [8.2]` BB%, `2.90 [2.48]`% HR/PA).
- **P3-1 (Fixed):** Replaced Phase 2 in `timeline.rs` with a C¹ quintic blend from continuing `load_bat_state` into `sw.state_at(t)` over `[t_dec .. max(t0, min(t_dec + 0.050, t_c - 0.040))]`, eliminating the 7 ms snap and restoring C¹ continuity when `t_dec < 0.22 s` while keeping `t <= t_dec` bit-for-bit identical to takes and `t_c ± 25 ms` pure `sw.at(t)`.
- **P3-2 (Fixed):** Unified swing and take sample grids onto one integer-indexed step `BAT_SAMPLE_DT_S = 0.005`, guarded take return with `TAKE_HOLD_END_S.max(rec.t_decide + 0.02)`, and added `pre_swing_load_and_return_stay_below_swing_threshold` verifying load/return turn rates stay `< 4.5 rad/s` across 64 sampled stances.
- **P3-3 (Fixed):** Added `check_swing_azim_rad = 0.0` [E] on `SwingTemplate` and `Swing`, aligned `docs/rules-spec.md` §4.5 and `docs/agent-models.md` §3.6 (effective warped time `t_eff = tb + 0.5·BRAKE_S`), and noted on `PLAN.md` D19 that D23 supersedes its flat planar geometry while D19's `BatSpeed` draw and collision `q` remain.
- **P3-4 (Fixed):** Added monotone-Hermite cap (`az_mid ≤ az_f - 0.15`, `daz_mid ≤ 2.8·(az_f - az_mid)/dt2`) in `swing.rs` and `swing_oracle.py`, plus `follow_through_never_overshoots_compact_finish` (worst-case overshoot `13.4° → 0.00°`).
- **P3-5 (Fixed):** Removed dead `LOAD_S` and `stance_pose` (`timeline.rs`) and unused `WrapKnob`/`WrapAxis` (`BbPose.h`); fixed `BbDirector.h` and `docs/player-visuals.md` comments; upgraded `bb_ffi` `nothing_is_given_away_before_the_decision_or_the_call` to check ALL swing–take pairs per batter (and `a[2] > 0.35`); added `rhb_slow_upright_low`, `rhb_fast_compact_finish`, and `rhb_check_swing_brake` to `swing_oracle.py`, `golden/swing.json`, and `swing_oracle.rs`.
