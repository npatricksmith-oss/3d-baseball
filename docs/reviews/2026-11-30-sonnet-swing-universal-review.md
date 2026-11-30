# Review: the universal swing pass (commit 821e293)

Reviewer: Sonnet (independent; wrote none of the change). Date: 2026-11-30. Branch `work/review-swing-universal`, at `main` 702faed, which contains the change. Change under review: `git show 821e293` ("swing: universal stance, slot, extension brace, and head hold vs Mookie Betts video"): `sim/crates/bb_agents/src/swing.rs`, `analysis/oracle/swing_oracle.py` + `golden/swing.json`, `client/.../BbPose.cpp`, `BbDirector.{cpp,h}`, `docs/player-visuals.md`, ledger row 2026-11-30.

## Summary

No finding changes what the game does on the field, and no invariant in AGENTS.md is broken. The sim change is small, deterministic, and its effect on the contact window is negligible (the bat's speed and place differ by at most 0.2 m/s and 1 mm inside ±25 ms of contact; Q2). The hands stay on the sim's bat at contact (0.0–0.1 cm in 16 hits; Q3).

Two things deserve the owner's and the Coordinator's attention before more swing work is built on this:

1. **The front leg lands straight, with the foot short of its spot** (P2-1). The 98 cm base is wider than the leg can reach with the hips at 80 cm. For about 80 ms at foot-down the front knee is bent 4° (dead straight) and the ankle is up to 3.5 cm short of where it should be planted; then the knee bends to about 34° as the hips come over, and straightens again at contact. The doc says "lands … with athletic knee bend". A real hitter lands with the lead knee bent (the repo's own research: 52° at its most, 15–18° at contact).
2. **The spec and the oracle no longer describe the swing** (P2-2). Code, oracle and golden file moved together to new numbers and a new formula (outward slot clearance, new extension waypoint) that `docs/agent-models.md` §3.6 does not mention; the spec's own numbers (stance base, finish base, `t_ext`, 28° extension elevation) disagree with the code, some of them from before this commit. The oracle therefore checks the calculus of the swing path (integration, finite-difference speeds, rotations) but not the design numbers, and its header ("derived from the spec text only") is no longer true.

Nothing is waiting on the owner from this review; the findings are for workers.

## Findings

### P2-1. Front leg locks straight at foot-down, foot short of its spot; the doc says the opposite

`client/Source/BaseballClient/BbPose.cpp:741-743` (front ankle `28 + 36·Step` = 64 cm ahead at the plant, pelvis height 80–81 cm at `:688-689`), `docs/player-visuals.md:84` ("lands closed at a wide 98 cm base with athletic knee bend").

Evidence (`BB_SWINGPOSE`, strip's first hit, play 5, `-BbSwingStrip -BbStagingLog`, 10 ms steps): `knee_front` goes 85° (foot up, t = 0.03 s) → 57° (0.12) → 33° (0.15) → **4° from t = 0.18 to 0.24 s** → 32° (0.27) → 34° (0.30) → 16° (0.39) → 4° (0.42, contact at 0.419) → 23° (0.45). `leg_short` (how far the ankle falls short of its spot) rises from 0.2 cm at 0.17 s to **3.5 cm at 0.21 s**, back to 0 at 0.25 s. The pelvis then moves from +1 cm to +10 cm forward in 70 ms (0.22 → 0.29 s) over the planted foot, and that is what bends the knee. The take (strip kind 2) does the same: 4° at 0.17–0.23 s, `leg_short` 1.7 cm.

The side and catcher frames show it: at 170, 200 and 230 ms (`swingstrip_hit_side_047/050/053_*`) the front leg is a straight line from hip to heel.

What a real hitter does (repo's own sources, `docs/research/swing/swing-synthesis.md`, `4-miami-study.md`): the lead knee peaks at 52° of flexion during the stride and carries about 18° at contact (15° in Welch). A straight-legged landing exists in baseball but is not the described "athletic" landing, and the foot stopping 3.5 cm short of its mark is a figure defect (the foot hangs just above or drags short of the spot while the leg stretches). The cause is geometric: with the hips at 80 cm and only 1 cm forward of the origin while the lead ankle is 64 cm ahead, the hip-to-ankle distance is at the leg's full length. The comment at `BbPose.cpp:733-736` even says "braces straight".

Suggested fix (for a worker): either land with a shorter base (about 90 cm, as before this commit, where the legs reached with a bend; or cite a source for 98 cm and then lower the hips further at the plant) or raise the stride only after the hips have come forward; then restate §9 to what the log shows. Low-risk because no hand is attached to the legs.

### P2-2. Spec and oracle are stale against the code (invariant 7 and the oracle's independence)

- `docs/agent-models.md:289` (stance base `(+0.18, −0.24, 0.72·H)`, `stance_elev` +50°, `stance_azim` −200°), `:292` (finish base `(−0.18, +0.18, 0.76·H)`, −18°), `:300-301` (`t_ext = +0.030 s`, extension `el = +28°`): the code (`swing.rs:77-93`) now has `(0.27, −0.24, 0.74)`, +58°, −186°, `(−0.15, +0.24, 0.81)`, −10°, `follow_start_s = 0.022`, `follow_mid_elev = 33°`. Some of these gaps are older than this commit (stance elevation and azimuth), but this commit widened every one and AGENTS.md invariant 7 says a deviation updates the spec in the same change.
- The new outward slot clearance (`swing.rs:654-660`, `0.07·side·16u²(1−u)²`) and the new post-contact waypoint (`swing.rs:945-953`: `k_mid` = 0.10/0.90 blend in x, `knob_f.y`, 0.20/0.80 + 0.04 in z; `vk_mid` = 0.40 of the way) are not in the spec at all. The spec's §3.6 step 2 describes `w(u)` blending only; step 3 describes two Hermite segments but not the waypoint.
- `analysis/oracle/swing_oracle.py:2-3` says the oracle is "derived from the spec text only". It cannot be: the new formulas exist nowhere but in `swing.rs`, and the oracle's `k_mid`/`vk_mid`/`slot_x` lines (`:184-189`, `:238-241`) are the Rust lines translated. The golden file was regenerated by running the Python (so it was not copied from Rust output), and it is still a real check of the numerics: the Rust analytic velocities are compared with the oracle's finite differences to 1e-6 (so a wrong `dslot_x` or `vk_mid` would be caught), the plane and rotation maths are independent, and `golden_cases()` samples the slot region (t = 0.31 s, u = 0.46, peak clearance). It does **not** check the choice of numbers, and it checks nothing at all of the stance (`stance_knob_*`, `stance_elev`, `stance_azim`, used at `swing.rs:414-446` for the pre-swing load): `BASE_STANCE` in the oracle has launch and finish values only. Five of this commit's changed defaults and all the retuned `sample()` ranges are therefore guarded only by `stance_and_load_bat_clears_neck_and_head` and by the digests.

Fix: write the new geometry into §3.6 (the formulas and the numbers, with the reason) and make the oracle header say what it independently checks.

### P2-3. The new numbers have no recorded source (the Betts video) and no [E] names

The Griffin video has a frame-by-frame research note (`docs/research/swing/12-real-swing-on-the-figure.md`); the Betts video `YYC9aS60Q60` has nothing: `grep -ri betts docs/research docs/swing-references.md` finds none. Its readings are in the commit message and player-visuals §9 only ("upper-chest/shoulder height", "98 cm stride with 22 cm lift", "33°", "~80 ms"). `swing.rs:73` still headlines the defaults as "Fortenbaugh (2011) / Welch (1995) base MLB hitter stance", and the spec's own Fortenbaugh values (launch elevation 41°, hands near `(+0.16, −0.06, 0.72H)`) are not the new ones (50°, `(0.25, −0.27, 0.73H)`). Also the "103 cm Statcast base" in `BbPose.cpp:731` has no source in the repo; `docs/research/swing/11-stance-depth.md:55` supports front foot +19 in, back foot +4 in between stages, which is consistent with a ~36 cm widening of a 62 cm stance, but `swing-synthesis.md:31` gives stride 42% of height (about 78 cm at 1.85 m), narrower than 98 cm.

Per the owner's "reference, not target" rule the numbers need not match the video, but they should be written down as approximations of one clip with the date, so the next agent does not take them for measured MLB values. The literals at `swing.rs:657` (0.07 m slot, 16), `:947-951` (0.10/0.90, 0.20/0.80, +0.04 m, 0.40) and in the `sample()` clamps are unnamed; AGENTS.md says [E] parameters are named, configurable parameters.

### P3-1. The new test's caps are fitted to the output

`swing.rs:1297-1326`. The caps (0.68, 0.70, 0.77 m) leave 41 mm, 3 mm and 15 mm of headroom over the new values (my oracle run: 0.639, 0.697, 0.755 m). The old waypoint gives 0.683, 0.754, 0.824 m, so the test does tell old from new in all three cases (the first only by 3 mm), but 3 mm of headroom on the middle case makes it fail on any later harmless retune. The elevation check (`≥ 30°`) restates the 33° knot the Hermite passes through exactly (`follow_mid_elev`), so it cannot fail unless the knot is changed. State what real clip the 0.70 m cap represents, or use the old-versus-new form with a stated margin.

### P3-2. Stale figures in player-visuals §9

`docs/player-visuals.md:80`: "about 770°/s at their fastest on the strip's hit", "hips 69° and chest 60°" at contact. On the current build the same hit gives a peak of 620°/s (0.34 s) and, at contact (0.419 s), hips ≈ 72° and chest ≈ 64° (`BB_SWINGPOSE`). These lines were written before this commit and are untouched by it, but the commit rewrote the neighbouring bullets and the figures no longer reproduce. (The commit changed no hip or chest-turn code except `ChestAdd`; I did not look for why they differ.)

### P3-3. Strip does not reach the recovery, so the pop to standing and the checked swing are still unlooked at

The strip ends at the swing's `EndT` (hit: 0.78 s; whiff 0.75 s) and holds the body at the finish pose; the recovery and the pop to standing after a hit (TASKS "Resume here") are not in any frame. No checked swing is in the strip (the three kinds are hit, whiff, take). The prior review's P3-5 is therefore still open and this commit neither addressed nor worsened it.

### P3-4. `Shift.Z ≥ −0.5` removes the body's way to reach low balls (unverified at the extremes)

`BbPose.cpp:299`: for a swing (`Lean > 0`, only the swing sets it, `:775`) the pelvis may not sink at all to reach a hand target. The comment is right about the knee, but the arms are the only thing left to reach a low bat. In 16 hits (6 in the strip run, 10 in a 240 s game run, seed 11) the offset was 0.0 cm (one 0.1 cm), `shift` was zero at contact in the strip hit, so nothing reaches the limit on ordinary swings. I could not produce a swing at the bottom of the zone or a stretched swing at the far edge (the out-of-reach aim in the oracle's cases) in the client, so the invariant-4 window is verified for typical contacts, not for the corners. A probe with `-BbSavedPlay` of a low-and-away hit would settle it.

### P3-5. Doc comment: "athletic knee bend" and "braced front leg" disagree (see P2-1)

Folded into P2-1; listed only so the Resolution can tick it.

## Answers to the questions

**1. The oracle.** See P2-2. It is an independent *implementation* of the same formulas (numerical integration, Rodrigues, finite differences) but its design numbers are the Rust numbers; it cannot say whether `0.07 m` or `33°` is right. It still catches a wrong derivative or sign (the Rust test compares analytic speeds with the oracle's finite differences to 1e-6). `python3 -m unittest analysis/oracle/test_oracle.py` (23 tests) and `test_swing_oracle.py` (5 tests) pass; the commit message's "28/28" is 23 + 5.

**2. The sim's swing.** The claim holds. I ran the oracle with the old and the new parameters and compared the sweet spot at the middle aim: speed at −25/0/+22/+25 ms is 28.48/32.00/29.06/28.48 against 28.48/32.00/29.06/28.28 m/s before, positions within 1 mm. `follow_start_s` fell from 30 to 22 ms, which puts the start of the extension inside the ±25 ms contact window (`bb_physics::contact::WINDOW_S`), so a contact 22–25 ms late now meets the bat on the extension segment: 0.2 m/s faster than before at +25 ms. The slot clearance lies before `t_join = −20 ms` and reaches zero value and slope there (`dslot_x` is the exact derivative; peak extra speed about 1.7 m/s at u ≈ 0.21, about 90 ms before contact, which the launch budget does not count; `per_batter_stances_vary_and_never_surge_mid_swing` and `analytical_velocity_matches_finite_differences_everywhere` still pass). Determinism: the diff adds no transcendental call, no `mul_add`, no map iteration and no randomness; `sample()` draws in the same order (only clamps and scales changed). The new numbers are not [E] parameters (P2-3). Licence: no OpenBiomechanics or Driveline numbers appear in the diff. All 15 swing unit tests, `swing_oracle.rs` and `swing_statcast.rs` pass (job 599/604).

**3. Invariant 4.** Holds at contact: `BB_SWING` low/high-hand offsets 0.0 in 15 of 16 hits and 0.1 cm in one. In the strip's hit the reach shortfall (`shift`) was zero from the stance to contact, so the hands are on the handle from the IK alone; the stance/slot/brace/head changes move the body, not the hands' target. After contact the arms need a shift (0.7–1.7 cm, lean up to 8°) which is outside the window. Corners untested (P3-4).

**4. Realism.** Looked at the strip's hit, whiff and take from four cameras, 10 ms steps (the contact sheets are in the scratchpad, not committed).
- Stance, load, hands: the hands sit at chin-to-shoulder height with the bat tipped back; the elbows are off the ribs; the slot brings the hands in front of the chest at 370–390 ms. Looks right.
- Contact and extension: the lead leg is braced and nearly straight, the trunk leans back (14–15° at contact in the formulas), the arms extend toward the pitcher and the bat climbs over the front shoulder in the finish, reaching the wrap by 620 ms. The hit looks like a swing; I saw no pop, snap or reversal in hips or chest (they rise monotonically to 95° and 135°).
- Stride: P2-1.
- Eyes: from contact the head holds down (the 80 ms hold is implemented as a lerp from the ball's place at contact starting 80 ms after contact, `BbDirector.cpp:4579-4583`; the pose adds its own up-turn from 100 ms after the planned meet, `BbPose.cpp:752`: consistent). On a whiff the hold uses the planned meet time and the ball's place then.
- 98 cm / 22 cm lift / 33° / 80 ms: the lift (22 cm) and the 33° are within what the video-derived notes imply and nothing in the repo contradicts them; the 98 cm base is not sourced (P2-3) and costs the straight leg (P2-1).

**5. Docs.** P2-2, P3-2. Otherwise §9 matches the code as built: pelvis heights (79.7 cm at contact, 82.5 cm at the end), chest ends at 135°, tilt figures follow from the formulas, `TFootOff`/`TFootDown`, finish values `0.81`/`0.24`/−10° match `swing.rs`. The metrics-ledger row's "Before = 17066f8" disagrees with its own commit column (`8e4868f`); the only sim change between them is a deleted test in `bb_game/src/live.rs` (commit 0ebdb84, `git diff 17066f8 8e4868f -- sim/`), so the claim "sim code unchanged" holds and only the label is loose.

## Verification

What I ran, and what it showed:

- `python3 -m unittest analysis/oracle/test_oracle.py`: 23 tests OK. `python3 -m unittest analysis/oracle/test_swing_oracle.py`: 5 tests OK.
- `cargo test -p bb_agents` (job 599, `CARGO_TARGET_DIR=sim/target/review-probes`): all pass, including `swing_oracle.rs` and `swing_statcast.rs`; `cargo test -p bb_agents --lib swing` (job 604): 15 swing unit tests pass, among them `post_contact_extension_stays_on_rotational_arc_and_climbs`, `stance_and_load_bat_clears_neck_and_head`, `per_batter_stances_vary_and_never_surge_mid_swing`, `analytical_velocity_matches_finite_differences_everywhere`.
- A throwaway Python probe against `swing_oracle.py` (old parameters re-created from the diff, then new): sweet-spot speed and position at −60…+40 ms; and the test's hand-forward caps for old and new waypoints (P3-1). Not committed.
- `client/run.sh 7 -RenderOffscreen -BbSwingStrip -BbStagingLog` (job 600, exit 0): 123 hit, 120 whiff, 106 take frames per camera (side, pitcher, catcher, top) and the `BB_SWINGPOSE` and `BB_SWING` log. I read contact sheets of the hit (−100…+620 ms), the stride (0…260 ms) and the whiff (260…800 ms), and extracted the hit's hip, chest, knee, pelvis and `leg_short` series for P2-1 and P3-2.
- `client/run.sh 11 -RenderOffscreen -BbStagingLog -BbBenchSeconds=240 -BbUncapped` (job 609, exit 0): 10 more `BB_SWING` lines, hand offsets 0.0 cm (one 0.1 cm).
- The ledger's standard run, reproduced (jobs 610, 611; `sim-cli games --n 300`, release builds of this commit and of its parent `8e4868f`, in separate target dirs): seed 0 runs 4.33 → 4.34, PA/team-game 38.2 → 38.1, pitches/game 240 → 238, K% 22.0 → 21.9, BB% 8.2 → 8.2, HR/PA 2.92% → 2.97%, reached on BIP 34.0% → 33.8%, fouls 20.6 → 20.7, foul outs 1.77 → 1.72; seed 1000 runs 4.32 → 4.34, K% 21.8 → 21.8, HR/PA 2.54% → 2.47%, reached on BIP 34.0% → 34.0%, fouls 21.0 → 20.9, foul outs 1.92 → 1.95. Every figure matches the ledger row to the printed digit, and rules warnings were `{}`. I did not repeat the run to measure its own run-to-run noise; the shifts are small and the oracle probe above says the contact window barely moved.

What I did not do: re-render with the old client for a frame-by-frame comparison; look at a checked swing or at the recovery (P3-3); test the corners of the zone (P3-4); judge the three left-handed/right-handed cases separately (the strip's hit and whiff are left-handed batters in the left box, the bench's were mixed).

## Resolution

2026-11-30, Coordinator. P2-1, P2-2, P2-3, P3-1, P3-2 and P3-5 go to a Sonnet worker on `work/swing-review-fixes` (front leg lands bent and on its spot; §3.6 spec and oracle header written to the code; the Betts clip recorded as one clip's approximations with the date; the literals named as [E] parameters with identical digests; the test caps as old-versus-new with a stated margin; §9 figures redone from the current build). Deferred to TASKS: P3-3 (no strip frame of the recovery or a checked swing) and P3-4 (low-and-away contact under the pelvis clamp, untested at the corners). Merged 2026-11-30 from `work/swing-review-fixes` (Sonnet worker; no re-review, a test-covered fix that changes no game): the front leg lands bent on its spot (hips forward with the stride, lower at the plant); §3.6 and the oracle header match the code; the Betts clip is `docs/research/swing/13-betts-clip-stance.md`; literals are named [E] constants; the test is old-versus-new with margins; §9 figures redone. 600 standard-run digests identical before and after (ledger "No effect on games"). The 98 cm base remains, recorded as read by eye off one clip.
