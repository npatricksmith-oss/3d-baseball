# Third-Base Physical Receiving Study — Force Throws From Shortstop and Pitcher

- **Date:** 2027-01-01
- **Branch / Base commit:** `agy/third-base-force` from `origin/main` at `3bdbf7d` (draft PR #1135; strictly read-only with respect to gameplay, saves, recordings, and Three.js)
- **Diagnostic study & shared geometry model:** [`sim/crates/bb_game/examples/third_base_physical.rs`](../../sim/crates/bb_game/examples/third_base_physical.rs), [`sim/crates/bb_game/examples/third_base_physical/model.rs`](../../sim/crates/bb_game/examples/third_base_physical/model.rs)
- **Companion baseline study:** [`docs/calibration/third-base-force.md`](third-base-force.md)
- **Codex shared body evaluation reference:** Evaluated in a separate detached integration worktree against `origin/codex/first-base-live-comparison` at **`5bf2e06`** (PR #1133; [`docs/first-base.md`](../first-base.md), [`docs/calibration/2027-01-01-first-base-receiving.md`](2027-01-01-first-base-receiving.md)). Our committed branch remains independent of unmerged PR #1133 changes and introduces zero competing skeleton, coordinate system, or glove physics.

---

## Executive Summary (Plain Words First)

Receiving a force throw at third base is physically different from receiving at first base in four major ways:
1. **The runner wants to stop and stay on third.** Unlike a batter-runner sprinting straight through first, the runner from second (`R2`) slides feet-first or head-first (`48%` head-first at third in MLB per Sports Info Solutions 2024) into the second-base side of the bag. First physical contact, staying on the bag versus oversliding/popping off, and avoiding cleats in the slide lane are central to the play.
2. **Throw angles collide with the runner's lane.** A pitcher's throw from `(0, +18.3)` arrives nearly along `-X` (`~49°–52°` off `R2`'s approach line), keeping `R2` to a right-handed third baseman's left (glove side). A shortstop's throw from `(-13, +42)` or deeper in the hole arrives within **`14.7°–54.7°`** of `R2`'s approach line — on plays up the middle (`1104/237`, `14.7°`), the runner runs almost straight down the throw path.
3. **Handedness creates a real forehand/backhand asymmetry.** Testing Codex's actual PR #1133 (`5bf2e06`) fixed-length body directly at third base proved that a right-handed `1.85 m` third baseman facing the shortstop can keep his cleat anchored at **`0.0 mm` bag gap** on a `+1.05 m` infield-side (forehand) throw, whereas a `-1.10 m` foul-side (backhand) throw from the pitcher pulls his cleat **`87.6 mm` off third** and costs **`125 ms`** to return.
4. **Momentum + mandatory `25 ms` glove closure separate true outs from physically impossible plays.** Catching the ball before `R2` touches third never proves an out was possible. Separating hip-center motion, single-step shoe contact (`bag_gap == 0`), anchored stretch reach, and sweep-tag geometry shows that once legacy `bag_throw` pulled 3B `1.04 m` east moving away at `-1.11 m/s` on `260/230`, returning to step on third in the remaining `108 ms` post-closure was **physically too late** — even though an anchored stretch on that same `0.87 m`-from-corner throw was physically reachable **without ever leaving the bag**.

---

## 1. How Third Base Differs From First Base (Six-Principle Design Analysis)

All 11 third-base receiving behaviors below follow D28 and the Six Principles: Rust owns the player bodies, bone lengths, joints, cleats, and glove pocket; players react only to noisy observations (never true future trajectories or rulings); rules receive timed physical facts (`BallTouched`, `GloveSecured` after `25 ms` closure, cleat `BaseTouched`/`BaseLeft`, `TagContact`); and Three.js renders Rust's timeline faithfully.

### 1.1 Coordinate Geometry at Third Base (100% Compatible With Codex `body/geometry.rs`)

- **Origin:** `base_pos(3) = (-19.3974, +19.3974, 0.0)` m.
- **Bag solid (shared with PR #1133):** `457.2 mm × 457.2 mm × 76.2 mm` (18 in square, 3 in high), rotated 45° to the field axes. Because the 3B–2B line is `BAG_AXIS_TO_2B = (+1/√2, +1/√2, 0)` (identical to `body::geometry::BAG_AXIS`!) and the 3B–Home foul line is `BAG_AXIS_TO_HOME = (+1/√2, -1/√2, 0)`, **Codex's `Footprint`, `support_height`, and `bag_gap` work at third base with zero geometric changes** once translated by `pos - base_pos(3)`.
- **Four corners in bag-local XY (`HALF_BAG = 0.2286 m`, corner radius `0.3233 m`):**
  - **Infield point `(+0.323, 0.000)`:** Closest to pitcher's mound `(0, +18.29)` and 1B.
  - **Home-side / inside edge `(0, 0) → (+0.162, -0.162)`:** Keeps 3B completely clear of `R2`'s slide lane (`clearance = +33 mm` at `(+0.32, -0.32)`).
  - **2B-facing front edge `(+0.162, +0.162)`:** First physical contact surface for `R2` sliding along `(-1/√2, -1/√2)`.
  - **Foul-territory point `(-0.323, 0.000)`:** Outer corner; stepping here opens a clear throwing lane from LF/deep SS when a throw comes down the runner's line, at the cost of a longer return throw to 1B.

### 1.2 The 11 Third-Base Physical Behaviors

| # | Behavior | Physical Mechanics & Coaching Basis | Legacy `main` Shortcut Replaced |
|---|---|---|---|
| 1 | **Approaching third while tracking** | 3B starts `~9.9 m` from third (`(-21.54, +29.11)`), breaks to cover on contact/call, and transitions from sprint (`5–6 m/s`) into braking/facing the thrower once the throw is seen (`reaction = 0.15 s`). On `P -> 3B` comebackers (`67/93`, `1000003166/214`), 3B arrives near release at `4.1–5.3 m/s`; failing to brake onto the bag corner caused the `0.83 m` south overshoot on `1000003166/214`. | Cover code moves 2D center toward `base_pos(3)` without facing/sightline coupling or corner braking. |
| 2 | **Position & foot selection** | Per Perry Hill and Doug Bernier (Pro Baseball Insider): on a **force play**, a right-handed 3B anchors his **right (throwing) or left (glove) heel/arch on the inside/infield corner** so the 2B-facing outer half stays open for `R2`'s slide and hips align to throw to 1B (`1-5-3` / `6-5-3`). On a **tag play** (force removed), straddling or setting just ahead of the 2B edge lets the ball travel in the air as long as possible (`ball in air > ball in glove`) before dropping straight down to the front edge of the bag. | No foot choice, no corner selection, no stance distinction between force and tag. |
| 3 | **Establishing & maintaining bag contact** | Cleat-to-bag Euclidean solid gap `bag_gap(sole, forward, sole_length) == 0.0` (exact 8-vertex oriented cleat prism vs. `457.2 mm × 76.2 mm` bag solid, from Codex `body/geometry.rs`). Contact is lost immediately when the sole lifts during a jump (`355.3 mm` gap at `z = 2.62 m`) or slides off on a wide reach. | `live.rs:14333` body-center circle `dist(fd.pos, base_pos(3)) < 0.60 m`. |
| 4 | **Accurate, high, low, wide & bouncing throws** | Same swept curved ball trajectory (`first_base_contact::sweep`) against moving glove pocket (`POCKET = 60 mm`), rim (`RIM = 120 mm`, `15%` normal restitution), and body capsules, plus `25 ms` mandatory pocket closure (`CLOSE_S`) and `bb_physics::ground::bounce_on` short-hop rebounds. | Radial `RECEIVE_REACH` (`1.5–2.1 m`) + Gaussian roll; `first_base_read` disabled at `to_base == 3`. |
| 5 | **Balanced stretching** | Joint-speed-limited 3D trunk + arm IK (`TRUNK 155°/s`, `SHOULDER 540°/s`, `ELBOW 1000°/s`, `WRIST 540°/s`, `LEAN ≤ 30°`, `PITCH ≤ 55°`, `ELBOW 4–145°`, `KNEE 5–135°`). Keeping the pivot shoe within `29%` of stature horizontally from the hip maintains balance; reaching further requires lifting the pivot foot. | Unlimited body-center teleport/stretch without balance or fixed bone lengths. |
| 6 | **Leaving the bag when necessary** | When the perceived throw crosses outside the balanced anchored reach (e.g., `+1.90 m` wide infield or `-1.10 m` backhand foul), the receiver leaves the bag to secure the baseball rather than letting it get past third to LF (preventing `R2` from scoring). | Legacy `bag_throw` pulled 3B off the bag on throws only `0.78–1.05 m` from the corner (`174/59`, `260/230`, `1177/128`). |
| 7 | **Braking, planting & returning to third** | Outward velocity `≤ 3.0 m/s` with a planted support foot brakes at dry-footing shuffle deceleration **`10.2 m/s²`** (Han et al. 2026; `2026-12-23-stop-out-of-the-shuffle.md`); speeds `> 3.0 m/s` brake at sprint rate **`4.75 m/s²`**. Returning aims the nearer free shoe directly inside the nearest bag edge (`Locomotion::return_to_bag`), achieving `bag_gap == 0.0` well before hip center reaches bag center. | Legacy `carry_step` required hip center `< 0.60 m` and aborted immediately to `jog_in` whenever `p_out ≤ 0.30`. |
| 8 | **Attempting a sweep tag** | After `25 ms` glove closure, if `R2` is already closing inside reach (`~1.1–1.3 m`) or force has been removed (`force == false`), the receiver sweeps the closed mitt toward `R2`'s last observed torso/extremity trajectory (`first_base_touch::tag`), using actual arm angular rate limits rather than a blind timer. | Flat `catch_to_tag_s` (`0.407–0.419 s`) locked out all tags even when `R2` was `0.61–0.81 m` away (`260/230`, `1085/214`). |
| 9 | **Recognizing realistic force vs. tag vs. no play** | Holder compares estimated shoe-return time (`bag_gap == 0`) vs. sweep-tag time vs. `R2`'s visible arrival, respecting live force status. Only when neither a force touch nor a tag is realistically playable (e.g., wild throw `3.01 m` off third with `150 ms` left on `1263/153`) does he hold/jog in. | `no_play_jog_in` silently dropped out of `choice_trace` (now fixed via opt-in `capture_with_no_play`). |
| 10 | **Runner approach, slide, first contact & staying on third** | Feet-first pop-up slide (`52%` at 3B) vs. head-first slide (`48%` at 3B, SIS 2024; Hosey et al. 2003: `3.67 s` vs `3.65 s`, statistically equal; Ficklin et al. 2016: `0.96 m` hand reach, `0.09 s` cost, `9.0 m/s²` dirt friction; 38 MLB slides in [`2026-12-27-past-the-base.md`](2026-12-27-past-the-base.md)). First physical contact occurs when the lead cleat/hand meets the 2B-facing edge (`-HALF_BAG_M`). Late high-speed slides can **overslide or pop off the far edge** (`lost_bag_contact = true`), exposing `R2` to a live tag if 3B keeps the glove on (Baseball Prospectus 2023). | `come_in.rs:489` snaps `r.v = 0.0` instantaneously at `r.s >= 3 * BASE_L`; `past_base.rs` paints post-bag motion onto the replay track *after* the play ends with zero rules effect (`0` overslide outs possible). |
| 11 | **Runner avoidance & genuine physical contact** | Measures 3D separation between 3B's lower-body/torso corridor and `R2`'s sliding corridor along `(-K, -K)`. Inside/home-side corner leaves `+33 mm` clearance; being pulled into the 2B–3B lane produces **`385–420 mm` genuine body overlap** (requiring physical collision/avoidance response rather than passing through). | `pivot_slide.rs` only runs at `base == 2`; zero slide-lane avoidance or collision check exists at third base. |

---

## 2. Direct Evaluation of Codex's PR #1133 Physical Body (`5bf2e06`) at Third Base

In an isolated detached worktree at `origin/codex/first-base-live-comparison` (`5bf2e06`), we ran Codex's **actual** `Skeleton`, `Locomotion`, `Reach`, `Jump`, `geometry::bag_gap`, `first_base_contact::sweep` (`CLOSE_S = 25 ms`), and `first_base_touch::{intervals, tag}` directly at third base (`origin = base_pos(3)`) with a `1.85 m` right-handed third baseman (`arm_scale = 1.0`).

### 2.1 Controlled 10-Throw Battery at Third Base (Successes, Pull-Off Returns, Jump Delay, and Impossibles)

Throws originate from standard `P` `(0.0, 18.29, 1.75)` at `33 m/s` or `SS` `(-13.12, 42.14, 1.75)` at `34–36 m/s` using `bb_physics::flight::fly` and `bb_physics::ground::bounce_on`:

| Throw Scenario | First Physical Contact (`sweep`) | Legal Control (`+25 ms` closure) | Min Cleat Gap at Control (`bag_gap`) | First Held Bag Touch (`intervals`) | Physical Lesson Demonstrated |
|---|---|---:|---:|---:|---|
| **1. `P -> 3B` accurate chest-high (`z = 1.20 m`)** | `Pocket @ 0.596 s` | `0.621 s` | **`0.0 mm`** | `0.621 s` | Clean anchored force out at control. |
| **2. `SS -> 3B` accurate chest-high (`z = 1.20 m`)** | `Pocket @ 0.676 s` | `0.701 s` | **`0.0 mm`** | `0.701 s` | Clean anchored force out from SS angle (`~29.5°` from runner lane). |
| **3. `P -> 3B` high standing reach (`z = 2.35 m`)** | `Pocket @ 0.612 s` | `0.637 s` | **`0.0 mm`** | `0.637 s` | Straightening knees keeps both cleats on third; immediate force out. |
| **4. `P -> 3B` high jump catch (`z = 2.62 m`)** | `Pocket @ 0.612 s` | `0.637 s` | **`355.3 mm` (airborne!)** | **`0.983 s` (`+346 ms`)** | `Jump::plan` lifts both cleats `35.5 cm` off third; no force out until physical landing `346 ms` later! |
| **5. `P -> 3B` unreachable sky-high (`z = 3.05 m`)** | **`MISS`** | `—` | `—` | `None` | Physically impossible throw sails cleanly past the mitt. |
| **6. `SS -> 3B` low scoop (`z = 0.22 m`)** | `Pocket @ 0.676 s` | `0.701 s` | **`0.0 mm`** | `0.701 s` | Deep hip hinge + open knee secures low throw with anchor intact. |
| **7. `SS -> 3B` short-hop bounce (`2.0 m` short)** | `Pocket @ 0.712 s` | `0.737 s` | **`0.0 mm`** | `0.737 s` | Real `Field` dirt rebound caught cleanly on the rise while anchored. |
| **8. `SS -> 3B` wide infield (`+1.05 m` east, `260/230`-like)** | `Pocket @ 0.720 s` | `0.745 s` | **`0.0 mm`** | **`0.745 s`** | **Forehand glove-side stretch:** facing SS, a RHT 3B's glove is on the east/infield side, keeping his right cleat anchored at `0.0 mm`! |
| **9. `P -> 3B` wide foul-side (`-1.10 m` south)** | `Pocket @ 0.600 s` | `0.625 s` | **`87.6 mm` (pulled off)** | **`0.750 s` (`+125 ms`)** | **Backhand asymmetry:** facing P, south is his throwing-arm side, pulling his cleat `8.8 cm` off third; `return_to_bag()` recovers in `125 ms`. |
| **10. `SS -> 3B` very wide infield (`+1.90 m` east)** | `Pocket @ 0.720 s` | `0.745 s` | **`1,022.8 mm` (off bag)** | **`1.350 s` (`+605 ms`)** | Forced `1.02 m` off third to secure the throw; braking + return takes `605 ms` (runner easily beats a close force!). |

### 2.2 Forensic Walkthroughs of the Diagnostic Plays (Legacy vs. Physical Audit vs. Codex `5bf2e06` Body)

*(These plays are diagnostic investigation examples only; no test hardcodes their seeds or requires them to succeed.)*

1. **Seed 260, Play 230 (`SS -> 3B`, failed shortstop feed — `out_at_3B = false` on `main`):**
   - **Throw geometry:** `flight = 0.883 s`, `z_circle = 1.26 m`, `z_ctrl = 0.77 m` (waist/thigh height), `signed_lat = +1.07 m`, `ball_dist_3B = 1.19 m`, `ball_from_nearest_corner = 0.87 m`, `sightline_angle = 47.9°`.
   - **Legacy `main`:** `3B` reached `0.38 m` of third, was pulled `1.04 m` east moving away at `-1.11 m/s` (`cos_mound = +0.99`), caught `133 ms` before `R2`'s head-first slide (`t_ctrl = 3.415 s`, `t_r2 = 3.548 s`), and immediately entered `action=jog_in` (`450 ticks`, now 100% reproducible via `third_base_force --inspect 260 230`) while `catch_to_tag_s` (`0.419 s`) locked out tagging even though `R2` was `0.78 m` away.
   - **Physical audit:** After mandatory `25 ms` closure (`+108 ms` left), returning a cleat from `1.04 m` moving `-1.11 m/s` away requires at least **`180 ms`** (`min_hip_return = 741 ms`) — **returning to step on third after being pulled off was physically TOO LATE**. However, `0.87 m` from the infield corner lay inside the `1.70 m` anchored stretch envelope (and battery case #8 proved Codex's `5bf2e06` body catches a `+1.05 m` east SS throw at `0.0 mm` cleat gap!).
   - **Unexpected finding on Codex `5bf2e06` Mode A (legacy track):** Feeding `260/230`'s legacy 3B center track directly into Codex's `sweep` produced **`hit = Receiver @ 3.399 s`** (the throw struck the torso before reaching the mitt!) because legacy movement drives the body center directly onto the ball line without a shoulder/arm lateral offset!

2. **Seed 67, Play 93 (`P -> 3B`, successful running catch + 1-5-3 DP — `out_at_3B = true` on `main`):**
   - **Throw geometry:** `flight = 0.600 s`, `z_circle = 1.43 m`, `z_ctrl = 1.17 m`, `signed_lat = +0.06 m`, `ball_dist_3B = 0.40 m`, `ball_from_nearest_corner = 0.12 m`, `sightline_angle = 52.0°`.
   - **Legacy `main`:** `3B` sprints in from `4.26 m` out at release, catches `0.645 m` north of third moving **`+5.31 m/s` straight toward third** with `+0.884 s` post-closure time left (`R2` still `7.39 m` away), triggers `BaseTouched` `33 ms` later at `d_hip = 0.483 m` (still `100 ms` before his hips cross bag center at `2.720 s`), and turns a `1-5-3` DP (`margin = +0.216 s` at 1B).
   - **Unexpected finding on Codex `5bf2e06` Mode A:** At `5.31 m/s` full sprint, Codex's `sweep` clipped the glove rim (**`hit = Rim @ 2.579 s`**), demonstrating that catching a `33 m/s` feed at `5.3 m/s` full sprint is physically much less automatic than legacy's instant catch — and confirming why `P -> 3B` catches on the dead run are currently too easy on `main`!

3. **Seed 1000003166, Play 214 (`P -> 3B`, pulled off & returned — `out_at_3B = true` on `main`):**
   - **Throw geometry:** `flight = 0.550 s`, `z_circle = 1.47 m`, `z_ctrl = 1.31 m`, `signed_lat = -0.17 m`, **`ball_dist_3B = 0.19 m`** (`ball_from_nearest_corner = 0.00 m` — directly over the bag!).
   - **Legacy `main`:** `3B` sprinted down from `(-21.54, +29.11)` at `5.02 m/s`, **overshot third base past the home-plate side** (`0.827 m` south at `-2.65 m/s` away), decelerated out to `1.003 m`, reversed, and crossed `0.536 m < 0.60 m` at `3.631 s` (`margin = +0.097 s` vs. `R2`'s feet-first slide).
   - **Codex `5bf2e06` Mode A (legacy track):** **`hit = Pocket @ 3.111 s`**, **`t_ctrl (25 ms) = 3.136 s`**, **`shoe_gap_at_ctrl = 489.6 mm`** (nearly half a metre off third!), then `Locomotion::return_to_bag` + swipe produced **`tag = 3.643 s`** and **`held_touch = 3.647 s`** (`16 ms` after legacy `3.631 s`, still beating `R2`'s `~3.728 s` touch by `~81 ms`). Physical lesson: once 3B brakes onto the bag corner properly on arrival, he never overshoots a `0.19 m` throw by `0.83 m` in the first place!

4. **Additional Borderline `SS -> 3B` Plays (`1085/214` and `1104/237`):**
   - **`1085/214`:** Ball `0.94 m` from nearest corner (`z = 1.61 m`), `post_25ms = +0.192 s`, `v_to3 = -2.29 m/s`, `min_shoe_touch = 0.492 s` (return physically impossible once pulled off!), while `R2` slid head-first within **`0.61 m`** (`lane_clearance = +80 mm`). On Codex Mode A: `Pocket @ 3.434 s`, `t_ctrl = 3.459 s`, `shoe_gap_at_ctrl = 568.2 mm`, `held_touch = None` (legacy jogged toward mound).
   - **`1104/237`:** Throw angle **`14.7°`** off the 2B–3B line! Ball `0.89 m` from nearest corner (`z = 1.34 m`), `post_25ms = +0.342 s`, `min_shoe_touch = 0.409 s` (marginal/too late once pulled `1.00 m` off at `-1.48 m/s`). When tested on Codex's `5bf2e06` anchored body, `3B` caught it **`Pocket @ 3.378 s` → `t_ctrl = 3.403 s` at `0.0 mm` cleat gap**, beating `R2` (`3.744 s`) by **`+0.342 s`**!

---

## 3. Stay-on-Base Sliding Runner & Slide-Lane Collision Study (`third_base_physical --scenarios`)

Using `SLIDE_DECEL = 9.0 m/s²` (Ficklin et al. 2016 + 38 MLB slides in [`2026-12-27-past-the-base.md`](2026-12-27-past-the-base.md)), `HALF_BAG = 0.2286 m`, and finite bag-stop energy absorption (`55%` feet-first cleat impact vs. `30%` head-first):

| Slide Scenario (into Third Base) | Style | Takeoff Dist | Entry Speed | First Bag Contact | Speed at Touch | Final Hip vs. Center | Lost Bag Contact? | Overslide / Short |
|---|---|---:|---:|---:|---:|---:|---|---:|
| Clean feet-first pop-up slide | Feet-first | `3.20 m` | `7.8 m/s` | `0.327 s` | `4.85 m/s` | `-0.54 m` (short) | No | `0.000 m` |
| Clean head-first slide | Head-first | `3.30 m` | `8.0 m/s` | `0.322 s` | `5.10 m/s` | `-0.18 m` (short) | No | `0.000 m` |
| Too-early feet-first slide | Feet-first | `4.60 m` | `7.2 m/s` | **`None` (short!)** | `0.00 m/s` | `-1.72 m` | **Yes (short)** | `-0.591 m` |
| Late high-speed feet-first slide | Feet-first | `2.00 m` | `9.2 m/s` | `0.100 s` | `8.30 m/s` | `+0.60 m` (past) | No (foot hooks) | `0.000 m` |
| Late high-speed head-first slide | Head-first | `1.80 m` | `9.4 m/s` | `0.067 s` | `8.80 m/s` | **`+1.82 m` (past!)** | **Yes (overslide!)** | **`+0.741 m`** |

**Slide-lane corridor clearance (`3B` torso radius `0.18 m` vs. `R2` sliding corridor half-width `0.24 m` along `(-K, -K)`):**
- Inside / home-side corner `(+0.32, -0.32)`: **`+33 mm` clear** (safe force stance).
- Infield corner `(+0.35, 0.00)`: **`-173 mm` overlap** if `R2` slides dead-center without hooking foul.
- Foul-side corner `(-0.45, +0.10)`: **`-31 mm` graze**.
- Pulled into the 2B–3B lane `(+0.70, +0.65)`: **`-385 mm` genuine physical collision**.
- Straddling bag center `(0.00, 0.00)`: **`-420 mm` genuine physical collision** (explaining why real 3B straddle only with feet clear of the front sliding face or clear quickly after the tag).

---

## 4. Live 600-Game Third-Base Throw Geometry Sample (`Official Sets 1 & 2`)

From `third_base_physical --games 300 --seed 0` (`0..299`) and `third_base_physical --games 300 --cli-seed 1000` (`1,000,003,000..1,000,003,299`), covering every genuine `SS -> 3B` and `P -> 3B` force feed with runners on 1B & 2B:

| Metric (`SS -> 3B` & `P -> 3B` Genuine Force Feeds) | **Std Set 1 (`0..299`)** | **Official Std Set 2 (`cli --seed 1000`)** | **Official 600 Std Combined** |
|---|---:|---:|---:|
| **Total genuine `SS`/`P` force feeds to 3B** | 21 (`P`: 8, `SS`: 13) | 25 (`P`: 13, `SS`: 12) | **46 (`P`: 21, `SS`: 25)** |
| **Statcast class: `on_target`** | 20/21 (`95.2%` outs) | 24/24 (`100.0%` outs) | **44/45 (`97.8%` outs)** |
| **Statcast class: `beyond` (wild throw)** | 0 | 0/1 (`1000003049/91`) | **0/1 (`0.0%` outs)** |
| **Statcast class: `high` / `low` / `wide` / `scoop` / `bounce`** | 0 | 0 | **0 (0.0%)** |
| **Off-bag catches (`d_hip >= 0.60 m`)** | 4 (`3` out, `1` safe) | 8 (`8` out, `0` safe) | **12 (`11` out, `1` safe)** |
| — `shoe_return_plausible` | 3 (`67/93`, `155/105`, `205/263`) | 8 (`6` P run, `1000003063/85` SS, `1000003166/214` P pull-off) | **11** |
| — `return_too_late_but_anchored_stretch_plausible` | 1 (`260/230`, `jog_in = true`) | 0 | **1** |
| **Slide-lane body corridor overlap (`clearance < 0 m` at control)** | **16 / 21 (76.2%)** | **20 / 25 (80.0%)** | **36 / 46 (78.3%)** |
| **`R2` slides into third (head-first / feet-first)** | 14 (`1` HF / `13` FF) | 16 (`0` HF / `16` FF) | **30 (`1` HF = 3.3% / `29` FF = 96.7%)** |

### Three Empirical Gaps Exposed by the 600-Game Physical Scan

1. **78.3% slide-lane corridor overlap (`36/46`):** Because legacy cover logic parks 3B's hip center directly at `(0.0, 0.0)` bag center (or runs straight across third), 3B's torso overlaps `R2`'s `(-K, -K)` sliding corridor on nearly four out of five force feeds (`-420 mm` overlap at bag center). Positioning 3B on the **inside / home-side corner** (`(+0.32, -0.32)`, `+33 mm` clear) is essential before introducing physical player-to-player collision handling.
2. **Near-zero vertical/bouncing throw dispersion (`0/46` `high`, `low`, `wide`, `scoop`, or `bounce`):** Every controlled `SS`/`P` force feed fell inside Statcast's `on_target` box (`45/46`) except one wild `beyond` throw (`1000003049/91`). That confirms why our controlled 10-throw battery in Section 2.1 had to test jumping (`z = 2.62 m`), low scoops (`z = 0.22 m`), short-hop dirt bounces, and wide pulls explicitly, and suggests future throw-dispersion checks once physical receiving is wired up.
3. **`R2` slides head-first only `3.3%` (`1/30`) into third vs. MLB's `48%`:** Sports Info Solutions 2024 measured `48%` head-first slides into third base (cited in [`2026-12-27-past-the-base.md`](2026-12-27-past-the-base.md)), whereas our live force-feed cohort produced only `1/30` head-first slides (`260/230`) and `29/30` feet-first slides. Because head-first slides have different reach (`0.96 m` hand reach), lower bag-stop energy absorption (`30%` vs. `55%`), and higher overslide/pop-off exposure, this gap matters directly for third-base tag and overslide realism.

---

## 5. Shared Capabilities Needed From Codex's PR #1133 Architecture (Coordination List)

Our detached evaluation against `5bf2e06` proved that Codex's `body` crate **already works at third base with minimal changes**. To integrate physical third-base (and second-base) receiving cleanly without duplicating any skeleton, locomotion, or glove code, we need these **six shared generalizations** once PR #1133 merges (or in a coordinated follow-up):

1. **Base-neutral visibility & module split:** Promote `body::receiver::{Reach, Jump, Aim, receive_plan}`, `Locomotion::return_to_bag`, `first_base_contact::{sweep, glove_at, CLOSE_S, Hit, Kind, bones, capsule_hit, cleat_hit}`, and `first_base_touch::{intervals, tag}` into shared `body::contact` / `live::bag_receive` modules parameterized by `base: u8` (`origin = base_pos(base)`).
2. **Configurable `GloveSpec` (infielder glove vs. 1B mitt):** Parameterize `POCKET`, `RIM`, and `WRIST_TO_POCKET` so 3B and 2B use an `11.5–11.75 in` infielder's glove while 1B keeps the `12.5–13 in` first baseman's mitt (matching `bag_throw::FIRST_MITT`).
3. **Base- & thrower-aware ready offset and facing:** Replace `first_base_motion::receive_spot`'s hardcoded `Vec3::Z.cross(BAG_AXIS)` and `-Vec3::X` default facing with `(base, thrower_dir, runner_approach_dir)` so 3B sets up on the inside/home-side corner clear of `R2`'s `(-K, -K)` slide lane while facing `P` (`+X`) or `SS` (`+0.27, +0.96`).
4. **Shared `RunnerSlideBody` (stay-on-base runner for 2B & 3B):** Replace upright `run_through::Finish` at 2B/3B with a physical feet-first / head-first sliding body providing lead-cleat / lead-hand `bag_gap` contact intervals, friction deceleration (`9.0 m/s²`), bag-impact stopping vs. overslide/pop-off `BaseLeft` events, and low-height torso/limb capsules for `tag()` and collision checks.
5. **Force-vs-tag & off-bag decision hook in `bag_receive`:** Let the receiver check live force status (`force_pending_at(base)`): if force is active, prefer anchored shoe contact or `return_to_bag()`; if force is removed OR the runner is closer than the bag after `25 ms` closure, drive `Reach` into a sweep tag toward the runner's last observed lead hip/extremity (and hold the tag through a potential overslide!).
6. **Shared player-to-player capsule separation / overlap reporting:** Extend Codex's 1B torso-overlap check (`3/232` at 1B) to full-body slide-lane collision detection and avoidance between a covering 3B and sliding `R2` (also generalizing `pivot_slide.rs` beyond `base == 2`).

---

## 6. Research References (MLB Footage, Coaching & Peer-Reviewed Biomechanics)

- **Repository empirical datasets:**
  - [`docs/calibration/2026-12-27-past-the-base.md`](2026-12-27-past-the-base.md) — 38 MLB runner arrivals (including Fernando Tatis Jr. and CJ Abrams sliding into third), head-first vs. feet-first resting hip offsets, and Sports Info Solutions 2024 head-first slide shares (`48%` at third vs. `30%` at second).
  - [`docs/calibration/2026-12-23-stop-out-of-the-shuffle.md`](2026-12-23-stop-out-of-the-shuffle.md) — Han, Lee, Park & Park (2026), *Korean Journal of Sport Science* 37(2):367–376 (`10.2 m/s²` dry-footing side-shuffle stop).
  - [`docs/calibration/2026-12-26-first-then-second.md`](2026-12-26-first-then-second.md) — 16 MLB bag-touch-to-throw turns (`0.45 s` median).
- **Peer-reviewed sliding biomechanics:**
  - Hosey, Mattacola & Shapiro (2003), *High-speed video analysis of head-first and feet-first sliding techniques in collegiate baseball players*, [PubMed 12855927](https://pubmed.ncbi.nlm.nih.gov/12855927/) (`200 fps`: feet-first `3.67 s` vs. head-first `3.65 s`, `P = 0.357`; `74%` primarily used feet-first, `90%` perceived it safer).
  - Ficklin, Dapena & Brunfeldt (2016), [PMC6188574](https://pmc.ncbi.nlm.nih.gov/articles/PMC6188574/) (`0.96 m` hand reach ahead of COM; `0.09 s` slide cost in last 10 m).
  - Kane et al. (2016), *A comparison of base running and sliding techniques in collegiate baseball players*, [PubMed 30356476](https://pubmed.ncbi.nlm.nih.gov/30356476/).
- **MLB third-base coaching & tag analysis:**
  - Doug Bernier (former MLB infielder), *Tag Plays at Third Base* ([Pro Baseball Insider](https://probaseballinsider.com/baseball-instruction/third-base/tag-plays-at-third-base/)): inside vs. outside corner setup to keep throws out of the runner's lane, letting the ball travel in the air before tagging, and why placing both feet in front of third (1B habit) slows tags.
  - Perry Hill, *Infield System Manual* (`goldglovedefense.com`): inside-corner force anchor leaving the outer half of third open for the slide.
  - *Best of BP: Measuring Tags, One of Defense's Data Voids* ([Baseball Prospectus](https://www.baseballprospectus.com/news/article/87420/best-of-bp-measuring-tags-one-of-defenses-data-voids/)): tag route efficiency and holding tags through overslides when runners lose bag contact.

---

## 7. Reproducible Commands

Run from `sim/` on `agy/third-base-force`:

```bash
# Controlled physical scenarios (sliding, overslide, off-bag reachability, slide-lane clearance)
cargo run --release --locked -p bb_game --example third_base_physical -- --scenarios

# Inspect key diagnostic plays physically (260/230, 67/93, 1000003166/214)
cargo run --release --locked -p bb_game --example third_base_physical -- \
  --inspect 260 230 --inspect 67 93 --inspect 1000003166 214

# Full 300-game live SS->3B & P->3B physical geometry scan (Official Sets 1 & 2)
cargo run --release --locked -p bb_game --example third_base_physical -- --games 300 --seed 0
cargo run --release --locked -p bb_game --example third_base_physical -- --games 300 --cli-seed 1000

# Focused unit + parity tests (13 tests, zero frozen seeded outcomes)
cargo test --locked -p bb_game --test third_base_force
```
