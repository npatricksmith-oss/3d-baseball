# Third-Base Physical Receiving Study — Force Throws From Shortstop and Pitcher

- **Date:** 2027-01-01
- **Branch / Base commit:** `agy/third-base-force` from `origin/main` at `3bdbf7d` (draft PR #1135; strictly read-only with respect to gameplay, saves, recordings, and Three.js)
- **Diagnostic study & geometry model:** [`sim/crates/bb_game/examples/third_base_physical.rs`](../../sim/crates/bb_game/examples/third_base_physical.rs), [`sim/crates/bb_game/examples/third_base_physical/model.rs`](../../sim/crates/bb_game/examples/third_base_physical/model.rs)
- **Companion baseline study:** [`docs/calibration/third-base-force.md`](third-base-force.md)
- **Pinned first-base references (on PR #1133, absent on this branch):**
  - First-base receiving study: [`docs/calibration/2027-01-01-first-base-receiving.md` (`52906c1`)](https://github.com/npatricksmith-oss/3d-baseball/blob/52906c1a994fda30a4c115233c6e9bac644c06b0/docs/calibration/2027-01-01-first-base-receiving.md)
  - First-base throw zone classifier: [`sim/crates/bb_cli/src/game_lab/first_base.rs` (`52906c1`)](https://github.com/npatricksmith-oss/3d-baseball/blob/52906c1a994fda30a4c115233c6e9bac644c06b0/sim/crates/bb_cli/src/game_lab/first_base.rs#L16-L67)
  - Shared 2B/3B coordination proposal: [PR #1134 comment](https://github.com/npatricksmith-oss/3d-baseball/pull/1134#issuecomment-8288029652)

---

## Executive Summary (Plain Words First)

This study measures all **46 genuine `SS -> 3B` (`25`) and `P -> 3B` (`21`) force-throw attempts** with runners on first and second across the two official 300-game standard sets (`--seed 0` and `--cli-seed 1000`), using opt-in **pre-move control snapshots** (`ControlSnap`, captured at the instant of `GloveSecured` before `holder_act` and before `move_fielders`) and the **exact same pre-contact throw zone classifier** used at first base (`52906c1:first_base.rs`).

1. **Pre-move control measurement fixes replay-interpolation bias:** Earlier measurements interpolated `viz.actors` (~0.1 s samples taken after movement), misclassifying `76/155` and `1000003290/100` as on-bag (`0.564 m`) when both were **`0.640613 m`** off-bag at control, shifting `67/93` from **`0.720547 m`** / `4.88 m/s` to `0.645 m` / `5.31 m/s`, and flipping static corridor signs on `1000003015/159` and `1000003278/20` (`-24 mm` → `+17 mm`). With pre-move `ControlSnap` covering all **45/45 controls** (plus **1 unknown** on the missed throw `1000003049/91` recovered by LF), **14 of 45 controls** are off-bag (`>= 0.60 m` hip centre; `13` outs, `1` safe: `260/230`).
2. **1B-aligned throw zone classification before first contact:** All **46/46 (100%)** genuine `SS`/`P` force throws crossed the 8-ft cylinder around third **`On Target`** (`44/46 = 95.7%` outs) — including `1000003049/91` (`z = 1.311 m`, `wide = -0.516 m`), which crossed on target before missing 3B's glove on the run and rolling to LF.
3. **Static 2D corridor occupancy is NOT a collision count:** Separating the `1` uncontrolled throw (`1000003049/91`, unknown at control) and measuring pre-move `ControlSnap.pos` leaves **32/45** controls with the receiver's hip centre inside a fixed 2D `0.42 m` corridor along the 2B–3B line (`13/45` outside). Breaking those `32` controls down by `R2`'s actual slide timing shows: **`7` had no `R2` slide**, **`1` started sliding after control** (`1000003041/97`), **`24` had `t_leave < control == t_end` with `R2` retired and no finite slide touch** (the out truncated `R2`'s slide), and **`0` had a slide strictly spanning control** (all `3` plays where a slide strictly spanned control — `260/230`, `1000003063/85`, `1000003175/88` — were outside the static corridor). **No physical collision count or "safe corner" conclusion follows from this static 2D check**; moving 3D body separation must be measured simultaneously in the shared body layer.
4. **Replay-assigned slide style vs. live intent:** On `main`, `RunnerSlide.head_first` is **not** chosen during live simulation — it is rolled post-hoc in [`past_base.rs:98`](../../sim/crates/bb_game/src/live/past_base.rs#L91-L107) only when `s.t_touch.is_finite()`. Across the 46 attempts, `28` of `30` `RunnerSlide` records had `t_touch = inf` (ended by a force out) and were forced `head_first = false`; among the `2` slides with a finite touch (`260/230` and `1000003049/91`), `1/2 (50%)` was assigned `head_first = true`.
5. **Kinematic return-time estimates do not prove cleat contact or impossibility:** On `main`, cleat positions are unknown. Our off-bag estimates keep receiver centre and ball coordinates separate, record exact live `tag_throw.rs` per-runner tag gates (`ControlSnap.tag_gates`), and label `R2` arrival provenance explicitly (`recorded_touch`, `call_margin_estimate`, or `missing`).

---

## 1. How Third Base Differs From First Base (Six-Principle Design Analysis)

All 11 third-base receiving behaviors below follow D28 and the Six Principles: Rust owns player bodies, fixed bone lengths, joints, cleats, and glove pockets; players decide only from noisy observations (never future trajectories or rulings); rules judge time-ordered physical facts; and Three.js displays Rust's timeline faithfully.

### 1.1 Coordinate Geometry at Third Base

- **Origin:** `base_pos(3) = (-19.3974, +19.3974, 0.0)` m.
- **Bag solid (shared with PR #1133):** `457.2 mm × 457.2 mm × 76.2 mm` (18 in square, 3 in high), rotated 45° to the field axes. Because the 3B–2B line is `BAG_AXIS_TO_2B = (+1/√2, +1/√2, 0)` (same axis direction as `body::geometry::BAG_AXIS`) and the 3B–Home foul line is `BAG_AXIS_TO_HOME = (+1/√2, -1/√2, 0)`, rotated 3B fixtures can share the same bag solid geometry once translated to `base_pos(3)`.
- **Four corners in bag-local XY (`HALF_BAG = 0.2286 m`, corner radius `0.3233 m`):**
  - **Infield point `(+0.323, 0.000)`:** Closest to pitcher's mound `(0, +18.29)` and 1B.
  - **Home-side / inside edge `(0, 0) → (+0.162, -0.162)`:** Off the static 2B–3B line (actual dynamic clearance requires simultaneous moving 3D bodies).
  - **2B-facing front edge `(+0.162, +0.162)`:** First surface encountered by `R2` approaching along `(-1/√2, -1/√2)`.
  - **Foul-territory point `(-0.323, 0.000)`:** Outer corner.

### 1.2 The 11 Third-Base Physical Behaviors to Model in Shared Body Work

| # | Behavior | Physical Mechanics & Coaching Basis | Legacy `main` Shortcut to Replace |
|---|---|---|---|
| 1 | **Approaching third while tracking** | 3B starts `~9.9 m` from third (`(-21.54, +29.11)`), breaks to cover, and transitions from sprint (`4.8–5.1 m/s`) into braking/facing the thrower on the throw read. Carry approach velocity and support foot through release; a fielder can miss the plant. | 2D centre pursuit toward `base_pos(3)` without facing/sightline coupling or corner braking. |
| 2 | **Position & foot selection** | Per Perry Hill and Doug Bernier (Pro Baseball Insider): aim for the inside corner using the throw read, handedness, support foot, and approach velocity so hips align for a possible throw to 1B while keeping a tag/force distinction. | No foot choice, no corner selection, no stance distinction between force and tag. |
| 3 | **Establishing & maintaining bag contact** | Cleat-to-bag solid overlap (`bag_gap == 0.0`) separate from hip centre; contact is lost when a cleat lifts during a jump or wide pull. | `live.rs:14348` body-centre circle `dist(fd.pos, base_pos(3)) < 0.60 m`. |
| 4 | **Accurate, high, low, wide & bouncing throws** | Shared swept ball trajectory against moving `GloveSpec` pocket/rim (`25 ms` closure after measured pocket contact) and ground bounce physics. | Radial `RECEIVE_REACH` (`1.5–2.1 m`) + Gaussian roll; `first_base_read` disabled at `to_base == 3`. |
| 5 | **Balanced stretching** | Joint-speed-limited 3D trunk + arm reach keeping pivot cleat balance; reaching past balanced limits lifts the pivot foot. | Unlimited stretch without fixed bones or balance limits. |
| 6 | **Leaving the bag when necessary** | Leave the bag when the read throw crosses outside balanced reach so the ball does not get past third to LF (allowing `R2` to score). | Legacy `bag_throw` pulled 3B off the bag on throws near the bag corner (`260/230`, `1177/128`). |
| 7 | **Braking, planting & returning to third** | Shuffle deceleration (`10.2 m/s²`, Han et al. 2026) up to `3.0 m/s`, sprint brake (`4.75 m/s²`) above `3.0 m/s`, aiming the nearer free shoe directly onto the nearest bag edge. | Legacy `carry_step` required hip centre `< 0.60 m` and aborted to `jog_in` when `p_out ≤ 0.30`. |
| 8 | **Attempting a sweep tag** | Choose return vs. sweep tag from player observations after `25 ms` closure; score time-ordered held tags (including when force is removed or on an overslide). | Flat `catch_to_tag_s` (`0.387–0.419 s` directly observed on `ControlSnap.tag_gates`) locked out tagging on `260/230` (`tag_dist = 0.806 m`) and `1085/214`. |
| 9 | **Recognizing realistic force vs. tag vs. no play** | Compare estimated return vs. tag from observations, respecting live force status and trailing-runner outs that remove the force (`bb_rules/src/engine.rs:1978-1983`). | `no_play_jog_in` previously invisible without opt-in `capture_detailed`. |
| 10 | **Runner approach, slide, first contact & staying on third** | Shared `RunnerSlideBody` for 2B & 3B: staying on is an intention, not an automatic stop; sweep tilted shoes and hands (including fingertips), combine overlapping contact intervals, and allow upright stops, short arrivals, overslide loss (`BaseLeft`), and retouch. | `come_in.rs:444-500` clamps and snaps `r.v = 0.0` at `r.s >= 3 * BASE_L`; `past_base.rs` paints post-bag motion and `head_first` style post-hoc with zero rules effect. |
| 11 | **Moving-body separation & genuine physical contact** | Measure moving 3D body separation continuously through the play; resolve blocked steps/reaches before scoring; count physical delay once; continue retired bodies for clearance only (without further scoring facts). | `pivot_slide.rs` only runs at `base == 2`; live play ends a retired runner's slide (`live.rs:6048-6067`). |

---

## 2. Live 600-Game Third-Base Throw & Control Sample (`Official Sets 1 & 2`)

From `third_base_physical --games 300 --seed 0` (`0..299`) and `third_base_physical --games 300 --cli-seed 1000` (`1,000,003,000..1,000,003,299`), using pre-move `ControlSnap` (exact receiver centre/velocity at `GloveSecured`, separate from ball coordinates) and the 1B-aligned pre-contact zone classifier (`52906c1:first_base.rs:16-67`):

| Metric (`SS -> 3B` & `P -> 3B` Genuine Force Attempts) | **Std Set 1 (`0..299`)** | **Official Std Set 2 (`cli --seed 1000`)** | **Official 600 Std Combined** |
|---|---:|---:|---:|
| **Total genuine `SS`/`P` force attempts to 3B** | 21 (`P`: 8, `SS`: 13) | 25 (`P`: 13, `SS`: 12) | **46 (`P`: 21, `SS`: 25)** |
| **Bag controls observed (`ControlSnap` missing = 0)** | 21 | 24 | **45 (`missing_snap = 0`)** |
| **No control at bag (retained as unknown for control metrics)** | 0 | 1 (`1000003049/91`, LF recovery) | **1 (`1` LF recovery)** |
| **1B-aligned throw zone before first contact: `On Target`** | 20/21 (`95.2%` outs) | 24/25 (`96.0%` outs) | **44/46 (`95.7%` outs; `46/46` On Target)** |
| **1B-aligned zones: `High` / `Low` / `Wide` / `Scoop` / `Bounce` / `Beyond`** | 0 | 0 | **0 (0.0%)** |
| **Off-bag controls (`>= 0.60 m` pre-move hip centre, among 45 controls)** | **5** (`4` out, `1` safe) | **9** (`9` out, `0` safe) | **14 / 45** (`13` out, `1` safe) |
| — `est_step_return_within_window` (kinematic estimate only) | 4 | 9 | **13** |
| — `est_step_exceeds_window_ball_in_stretch_envelope` (estimate only) | 1 (`260/230`) | 0 | **1** |
| **Static 2D corridor at control (NOT dynamic collision):** | | | |
| — Receiver centre inside static 2D `0.42 m` corridor | 16 / 21 | 16 / 24 | **32 / 45** |
| — Receiver centre outside static 2D `0.42 m` corridor | 5 / 21 | 8 / 24 | **13 / 45** |
| — Unknown (no control at bag) | 0 | 1 (`1000003049/91`) | **1** |
| **`R2` slide timing across all 45 controls:** | | | |
| — `no_slide` | 7 | 9 | **16** |
| — `starts_after_control` (`t_leave > control`) | 0 | 2 | **2** |
| — `truncated_at_control_out_no_touch` (`t_leave < control == t_end`, out, no touch) | 13 | 11 | **24** |
| — `strictly_spanning_control` (`t_leave < control < t_end`) | 1 (`260/230`) | 2 (`1000003063/85`, `1000003175/88`) | **3** |
| **`R2` slide timing among the 32 static-corridor-occupied controls:** | | | |
| — `no_slide` | 3 | 4 | **7** |
| — `starts_after_control` | 0 | 1 (`1000003041/97`) | **1** |
| — `truncated_at_control_out_no_touch` | 13 | 11 | **24** |
| — `strictly_spanning_control` | **0** | **0** | **0** |
| **`R2` `RunnerSlide` records (all 46 attempts):** | 14 | 16 | **30** |
| — Slides with finite `t_touch` (eligible for post-hoc `past_base` style) | 1 (`260/230`) | 1 (`1000003049/91`) | **2** |
| — Slides with no finite `t_touch` (ended by force out) | 13 | 15 | **28** |
| — Replay-assigned `past_base::go_past` `head_first` among finite-touch slides | 1 / 1 | 0 / 1 | **1 / 2 (`50.0%`, vs. `48%` config)** |

### Key Diagnostic Plays (Pre-Move `ControlSnap` & Live `tag_throw.rs` Gate)

*(Investigation examples only; no test hardcodes their seeds or outcomes.)*

1. **Seed 260, Play 230 (`SS -> 3B`, safe on `main`):**
   - **1B-aligned throw zone:** `On Target` (`z_zone = 1.262 m`, `wide = -1.204 m`, `flight = 0.883 s`). Ball at control (separate from receiver): `z = 0.769 m`, `ball_d3 = 1.194 m` (`0.872 m` from the 45°-rotated bag footprint square).
   - **Pre-move `ControlSnap`:** `d_ctrl = 1.022061 m`, `spd = 1.007 m/s`, `v_to3 = -0.969 m/s`, `post = jog_in`, `static_corridor = +0.251 m`, `slide_timing = strictly_spanning_control`.
   - **Live `tag_throw.rs` gate at control:** `on_base = false`, `catch_to_tag_s = 0.419 s`, `tag_ready_at = 3.834 s` (vs. `R2` recorded touch `3.548 s` → `+0.286 s` after arrival at control-instant geometry; on later ticks `live.rs:14365-14383` recalculates `catch_to_tag_s` and `tag_distance` with current geometry), `tag_dist = 0.806 m < 1.20 m` reach.
   - **Kinematic estimate (`r2_arrival = recorded_touch`, `raw_rem = +0.133 s`, `post_25ms = +0.108 s`):** `est_hip_return = 0.718 s`, `est_shoe_touch = 0.180 s` (`est_step_exceeds_window_ball_in_stretch_envelope`). Does not prove cleat contact or impossibility; shows why an anchored stretch vs. off-bag return must be tested on the shared physical body.
2. **Seed 67, Play 93 (`P -> 3B`, force out + 1-5-3 DP on `main`):**
   - **Pre-move `ControlSnap`:** `d_ctrl = 0.720547 m` (matches `Choice.from` exactly; replay interpolation gave `0.645 m`), `spd = 4.875 m/s`, `v_to3 = +4.875 m/s`, `ball_z = 1.17 m`, `ball_d3 = 0.40 m`, `post = carry`, `slide_timing = no_slide`.
   - **Live `tag_throw.rs` gate at control:** `catch_to_tag_s = 0.418 s`, `tag_dist = 7.087 m`.
3. **Seed 76, Play 155 & Seed 1000003290, Play 100 (`P -> 3B`, force outs on `main`):**
   - Both had `0.564198 m` from replay interpolation (falsely classifying them on-bag `< 0.60 m`), whereas pre-move `ControlSnap` proves both were **`0.640613 m`** off-bag at control (`spd = 4.796 m/s`, `v_to3 = +4.796 m/s`), touching third one tick later.
4. **Seed 1000003015, Play 159 & Seed 1000003278, Play 20 (`P -> 3B`, force outs on `main`):**
   - Pre-move `ControlSnap` gives `d_ctrl = 0.936923 m`, `spd = 5.086 m/s`, flipping `static_corridor` from `-0.024 m` (interpolated) to **`+0.0172 m`** (`+17 mm` outside the static corridor).
5. **Seed 1000003166, Play 214 (`P -> 3B`, pulled off & returned for force out on `main`):**
   - **Pre-move `ControlSnap`:** `d_ctrl = 0.799920 m`, `spd = 2.13 m/s`, `v_to3 = -2.13 m/s`, `ball_z = 1.31 m`, `ball_d3 = 0.19 m` (`0.000 m` from the bag footprint square because the ball projects inside the square), `post = carry`, `slide_timing = starts_after_control`.
6. **Seed 1000003049, Play 91 (`P -> 3B`, missed catch, LF recovery on `main`):**
   - **1B-aligned throw zone:** `On Target` (`z_zone = 1.311 m`, `wide = -0.516 m`). No bag control (`controlled = false`, `lf_backup = true`); all control-only fields remain explicitly `None` / unknown.

---

## 3. Stay-on-Base Sliding Model Scenarios (`third_base_physical --scenarios`)

Using `SLIDE_DECEL = 9.0 m/s²` (Ficklin et al. 2016 + 38 MLB slides in [`2026-12-27-past-the-base.md`](2026-12-27-past-the-base.md)), `HALF_BAG = 0.2286 m`, and finite bag-stop energy absorption (`55%` feet-first vs. `30%` head-first):

| Slide Scenario (into Third Base) | Style | Takeoff Dist | Entry Speed | First Bag Contact | Speed at Touch | Final Hip vs. Center | Lost Bag Contact? | Overslide / Short |
|---|---|---:|---:|---:|---:|---:|---|---:|
| Clean feet-first pop-up slide | Feet-first | `3.20 m` | `7.8 m/s` | `0.327 s` | `4.85 m/s` | `-0.54 m` (short) | No | `0.000 m` |
| Clean head-first slide | Head-first | `3.30 m` | `8.0 m/s` | `0.322 s` | `5.10 m/s` | `-0.18 m` (short) | No | `0.000 m` |
| Too-early feet-first slide | Feet-first | `4.60 m` | `7.2 m/s` | **`None` (short!)** | `0.00 m/s` | `-1.72 m` | **Yes (short)** | `-0.591 m` |
| Late high-speed feet-first slide | Feet-first | `2.00 m` | `9.2 m/s` | `0.100 s` | `8.30 m/s` | `+0.60 m` (past) | No (foot hooks) | `0.000 m` |
| Late high-speed head-first slide | Head-first | `1.80 m` | `9.4 m/s` | `0.067 s` | `8.80 m/s` | **`+1.82 m` (past!)** | **Yes (overslide!)** | **`+0.741 m`** |

*(These scenarios are standalone 1D/kinematic illustrations showing why the shared `RunnerSlideBody` must treat staying on the base as an intention rather than an automatic clamp. They do not replace simultaneous 3D moving-body contact.)*

---

## 4. Historical Exploratory Note: Detached PR #1133 (`5bf2e06`) Probe

*(**Explicitly historical / non-runnable on this branch:** Prior to Codex's extraction of shared primitives, we ran an exploratory probe in a separate detached worktree against `origin/codex/first-base-live-comparison` at `5bf2e06`, then removed that temporary worktree so this branch stays independent of unmerged PR #1133. Results below are preserved as historical design context only, not reproducible from `agy/third-base-force`.)*

- **What the historical probe confirmed:** Codex's `body/geometry.rs` `bag_gap` solid works identically at third base once translated to `base_pos(3)`; `Jump::plan` lifted cleats `355.3 mm` off third on a `z = 2.62 m` catch (delaying held touch by `+346 ms` until landing); feeding legacy hip-centered tracks directly into `sweep` produced a torso hit (`260/230`) and a full-sprint rim clip (`67/93`), illustrating why live physical receiving needs real lateral ready offsets and braking rather than replaying legacy body-center paths.
- **Handedness correction noted during review:** An earlier draft misdescribed an east (`+1.05 m`) shortstop throw as "forehand / glove-side." Per [`body/receiver.rs:201-206` (`52906c1`)](https://github.com/npatricksmith-oss/3d-baseball/blob/52906c1a994fda30a4c115233c6e9bac644c06b0/sim/crates/bb_game/src/body/receiver.rs#L201-L206), for a right-handed thrower (left-hand glove) facing SS along `(+0.27, +0.96)`, the **glove side (left)** is `(-0.96, +0.27)` (west / foul side), and **east (+infield)** is the **throwing-arm (backhand) side**. Any future pinned reproduction against #1133 must mirror one variable at a time (east vs. west from SS; foul vs. fair from P) before attributing reach asymmetry to handedness.

---

## 5. Shared Design & Ownership (Aligned With 2B/3B Coordination Proposal)

Following the [2B/3B coordination proposal](https://github.com/npatricksmith-oss/3d-baseball/pull/1134#issuecomment-8288029652), we leave all physical gameplay implementation for the shared work after PR #1133 lands. Proposed division of work: **Codex** extracts the shared body/contact/slide/clearance code after #1133, **Claude** supplies second-base fixtures and owns 2B integration, and **Antigravity** supplies rotated third-base fixtures and owns 3B integration.

The six shared design points documented for the post-#1133 extraction:

1. **Base-neutral `body::contact` and `live::bag_receive`:** Generalize with actual player IDs, bag pose (centre and orientation), approach direction, and a common clock. Preserve first-base facts, calls, poses, and replay identically before adding shared 2B/3B pieces.
2. **Configurable `GloveSpec`:** Parameterize pocket, rim, and wrist geometry (`GloveSpec`) while keeping `FIRST_MITT` error scaling separate. Close `25 ms` after measured pocket contact.
3. **Inside-corner setup from throw read & approach:** Aim for the inside corner using the throw read, handedness, support foot, and approach velocity carried through release. A fielder can miss the plant.
4. **One shared `RunnerSlideBody` for 2B and 3B:** Treat staying on the base as an intention, not an automatic clamp. Sweep tilted shoes, shins, and hands (including fingertips) between ticks too, combine overlapping contact intervals so a foot-to-hand transfer (or a transfer while a shin still touches the bag) stays continuous, and allow upright stops, short arrivals, overslide loss (`BaseLeft`), and retouch.
5. **Observation-driven return vs. tag and time-ordered scoring:** Choose return or tag from player observations. Score time-ordered possession plus cleat overlap or a held tag (respecting runner priority on ties, a trailing out removing the force, and an overslide tag).
6. **Continuous moving-body separation and clearance:** Measure moving body separation continuously through the play. Resolve blocked steps/reaches before scoring and count any physical delay once (replacing preset `pivot_slide` cost on measured plays). Continue retired bodies for clearance only without further scoring facts.

**Planned first opt-in 3B physical slice (after shared primitives land):** All **46 genuine `SS -> 3B` (`25`) and `P -> 3B` (`21`) force feeds** starting at throw release, including misses and LF backup (`1000003049/91`), with rotated 3B fixtures matching the shared 2B matrix (clean/short/overslide/upright stop, foot lifting during closure, continuous foot-to-hand transfer vs. gap-and-tag, **continuous shin-contact transfer so bag contact does not stop**, blocked step, trailing out just before/after contact, and retired runner continuing to slide), plus one shared throw-zone interval-crossing test coordinated with PR #1133 for grazing throws whose adjacent 10 ms samples straddle the `2.4384 m` circle (`Beyond` vs. `Wide`; zero effect observed on this sample, throw tuning unchanged). Save 3B carries for Case #2, and deliver before/after 300-game comparisons plus quarter-speed Three.js clips when motion changes begin.

---

## 6. Research References (MLB Footage, Coaching & Peer-Reviewed Biomechanics)

- **Repository empirical datasets:**
  - [`docs/calibration/2026-12-27-past-the-base.md`](2026-12-27-past-the-base.md) — 38 MLB runner arrivals (including Fernando Tatis Jr. and CJ Abrams sliding into third) and Sports Info Solutions 2024 head-first shares (`48%` at third vs. `30%` at second).
  - [`docs/calibration/2026-12-23-stop-out-of-the-shuffle.md`](2026-12-23-stop-out-of-the-shuffle.md) — Han, Lee, Park & Park (2026), *Korean Journal of Sport Science* 37(2):367–376 (`10.2 m/s²` dry-footing side-shuffle stop).
  - [`docs/calibration/2026-12-26-first-then-second.md`](2026-12-26-first-then-second.md) — 16 MLB bag-touch-to-throw turns (`0.45 s` median).
- **Peer-reviewed sliding biomechanics:**
  - Hosey, Mattacola & Shapiro (2003), [PubMed 12855927](https://pubmed.ncbi.nlm.nih.gov/12855927/) (`200 fps`: feet-first `3.67 s` vs. head-first `3.65 s`, `P = 0.357`).
  - Ficklin, Dapena & Brunfeldt (2016), [PMC6188574](https://pmc.ncbi.nlm.nih.gov/articles/PMC6188574/) (`0.96 m` hand reach ahead of COM; `0.09 s` slide cost in last 10 m).
  - Kane et al. (2016), [PubMed 30356476](https://pubmed.ncbi.nlm.nih.gov/30356476/).
- **MLB third-base coaching & tag analysis:**
  - Doug Bernier, *Tag Plays at Third Base* ([Pro Baseball Insider](https://probaseballinsider.com/baseball-instruction/third-base/tag-plays-at-third-base/)).
  - Perry Hill, *Infield System Manual* (`goldglovedefense.com`).
  - *Best of BP: Measuring Tags, One of Defense's Data Voids* ([Baseball Prospectus](https://www.baseballprospectus.com/news/article/87420/best-of-bp-measuring-tags-one-of-defenses-data-voids/)).

---

## 7. Reproducible Commands

Run from `sim/` on `agy/third-base-force`:

```bash
# Build release binary
cargo build --release --locked -p bb_game --example third_base_physical

# Standalone physical sliding & kinematic estimate scenarios
./target/release/examples/third_base_physical --scenarios

# Inspect key diagnostic plays (explicit --inspect covers all genuine infield force feeds;
# aggregate --games scans preserve the 46-attempt SS/P cohort)
./target/release/examples/third_base_physical \
  --inspect 67 93 --inspect 76 155 --inspect 1000003290 100 \
  --inspect 1000003015 159 --inspect 1000003278 20 \
  --inspect 1000003049 91 --inspect 260 230 --inspect 1000003166 214

# Reproduce the Group A/B kinematic estimates in third-base-force.md §4.3
./target/release/examples/third_base_physical \
  --inspect 11 182 --inspect 174 59 --inspect 260 230 --inspect 1085 214 \
  --inspect 1180 154 --inspect 1177 128 --inspect 1104 237 --inspect 1263 153

# Full 600-game official SS->3B & P->3B scan (Official Sets 1 & 2)
./target/release/examples/third_base_physical --games 300 --seed 0 --threads 4
./target/release/examples/third_base_physical --games 300 --cli-seed 1000 --threads 4

# Focused parity, invariant, regression, and classification tests (16 tests)
cargo test --locked -p bb_game --test third_base_force
```
