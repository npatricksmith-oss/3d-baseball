# Third-Base Force Study — Runners on First and Second (No Runner on Third)

- **Date:** 2027-01-01
- **Branch / Base commit:** `agy/third-base-force` from `origin/main` at `3bdbf7d` (read-only with respect to gameplay, rules, movement, saves, and Three.js)
- **Diagnostic tools & shared classifier:** [`sim/crates/bb_game/examples/third_base_force.rs`](../../sim/crates/bb_game/examples/third_base_force.rs), [`sim/crates/bb_game/examples/third_base_force/classify.rs`](../../sim/crates/bb_game/examples/third_base_force/classify.rs), [`sim/crates/bb_game/examples/third_base_physical.rs`](../../sim/crates/bb_game/examples/third_base_physical.rs)
- **Companion physical receiving study:** [`docs/calibration/third-base-physical-receiving.md`](third-base-physical-receiving.md)
- **Parity & classification tests:** [`sim/crates/bb_game/tests/third_base_force.rs`](../../sim/crates/bb_game/tests/third_base_force.rs)
- **Related work (read-only reference):** First base live physical receiving (PR #1133, pinned [`2027-01-01-first-base-receiving.md` (`52906c1`)](https://github.com/npatricksmith-oss/3d-baseball/blob/52906c1a994fda30a4c115233c6e9bac644c06b0/docs/calibration/2027-01-01-first-base-receiving.md)); second base force study (draft PR #1134, [shared coordination](https://github.com/npatricksmith-oss/3d-baseball/pull/1134#issuecomment-8288029652)).

---

## Executive Summary (Plain Words First)

When a fair ground ball is hit with runners on first and second and nobody on third, the runner from second (`R2`) is initially forced to third base. We measured **900 standard games** across three clearly labeled 300-game seed sets plus **100 verified exhibition games**:
- **Standard Set 1 (`--seed 0`, literal `0..299`):** 695 eligible plays (241 bases-loaded kept separate).
- **Official Standard Set 2 (`--cli-seed 1000`, game seeds `1,000,003,000..1,000,003,299`, matching `bb_cli games --seed 1000`):** 677 eligible plays (248 bases-loaded kept separate).
- **Additional Literal Set (`--seed 1000`, literal `1000..1299`):** 653 eligible plays (234 bases-loaded kept separate) — kept clearly labeled because the first report's 8 failed infield force feeds and 5 off-bag pitcher catches came from `0..299` + literal `1000..1299`.
- **Exhibition Set (`--exhibition --seed 0 --verify`, `0..99`):** 158 eligible plays (58 bases-loaded kept separate), **100/100 verified byte-for-byte parity**.

Here is what third base does on `main` today:

1. **Where the defense goes initially (strictly attributed by runner and base):** In the official 600 standard games (`0..299` + `1,000,003,000..1,000,003,299`, `n = 1,372`), the third baseman carries to third **49 times (3.6%)**, teammates throw **67 genuine infield force feeds to third (4.9%, 63/67 = 94.0% force outs on `R2`)** — kept separate from **2 non-force infield throws** (`1` on `R1` late, `1` on `R2` tag-out DP after batter out on `1000003282/141`) and **26 outfield throws** (`24` targeting `R1` with `1` CF tag out on `109/117`, `2` targeting forced `R2` on `1000003127/144` and `1000003228/92`) — and the defense goes elsewhere **1,228 times (89.5%)**.
2. **Exact MLB 2024 95-throw pitcher comparison (`1B & 2B only`, `< 2` outs, non-bunts, actual pitcher throws):** Matching the exact eligibility filter of the MLB 2024 Statcast benchmark (`n = 95` throws: `44% 1B / 52% 2B / 4% 3B / 0% Home`), our official 600 standard games have `47` actual pitcher throws (`5` no-throws excluded): **`1B = 8 (17.0%)`, `2B = 18 (38.3%)`, `3B = 21 (44.7%, all 21 force)`, `Home = 0 (0.0%)`** (and across all 900 games, `n = 67` throws: `19.4% 1B / 44.8% 2B / 35.8% 3B / 0.0% Home`). On eligible `< 2`-out non-bunt pitcher throws, our pitchers throw to third **9–11× as often as MLB pitchers (`35.8%–44.7%` vs. `4%`)**.
3. **Pre-move control measurement & reproducible bounded `jog_in` trace (`capture_detailed`):** Opt-in [`choice_trace::capture_detailed`](../../sim/crates/bb_game/src/live/choice_trace.rs) captures pre-move receiver centre/velocity, separate ball coordinates, exact live `tag_throw.rs` per-runner tag gates (`ControlSnap`), pre-contact throw flights (`ThrowFlightSnap`), and no-play actions (`jog_in`, `clear_slide`, `wait_ready`, `run_on`) — with **zero effect on gameplay, saves, recordings, or default `choice_trace::capture`**:
   - Measuring at the exact instant of `GloveSecured` (rather than interpolating ~0.1 s post-move replay tracks) raises off-bag controls (`>= 0.60 m` hip centre) across the 67 official genuine infield force feeds from `15` to **`17`** (`7` in Set 1, `10` in Official Set 2 — notably `76/155` and `1000003290/100` move from interpolated `0.564 m` to pre-move **`0.640613 m`**, and `67/93` measures **`0.720547 m`** / `4.875 m/s`).
   - Bounding post-control decisions to the **same possession** (`possession == t_ctrl`) and stopping at targeted-runner arrival, throw release, or retirement reproduces all **8/8 failed infield force feeds** (`3/3` Set 1, `0/0` Official Set 2, `5/5` Literal Set 2; `abandoned_to_jog_in = 8`, `temp_jog_then_return = 0`), while `ControlSnap.tag_gates` directly observes `catch_to_tag_s` (`0.407–0.419 s`) locking out tagging on `260/230` (`tag_dist = 0.806 m`, `tag_ready_at = 3.834 s` vs. `R2` touch `3.548 s`).
4. **Honest kinematic estimates vs. unknown cleat contact:** On `main`, cleat positions are unknown. Separating **hip-center return**, **single-step foot reach estimate**, **anchored stretch envelope**, and **observed live tag gate** (detailed in [`third-base-physical-receiving.md`](third-base-physical-receiving.md)) shows why catching before `R2` arrives never proves an out was possible — and why kinematic return-time estimates themselves cannot prove cleat contact, a held tag, or impossibility until the shared physical body lands.
5. **Shared design & next phase:** Per the [2B/3B coordination proposal](https://github.com/npatricksmith-oss/3d-baseball/pull/1134#issuecomment-8288029652), physical gameplay implementation waits for Codex's shared body/slide/clearance extraction after PR #1133; our first opt-in 3B case will then start at throw release on the **46 `SS -> 3B` (`25`) and `P -> 3B` (`21`) force feeds** (including misses and LF recovery), saving 3B carries for Case #2.

---

## 1. What Is on `main` vs. PR #1133 (`codex/first-base-live-comparison`)

Before running the study, we inspected `main` (`3bdbf7d`) and `codex/first-base-live-comparison` separately so no first-base-only capability is mistaken for existing `main` behavior:

| Capability | `main` (`3bdbf7d`) | `codex/first-base-live-comparison` (PR #1133) |
|---|---|---|
| Live physical body geometry, fixed bone lengths, joint limits (`body/geometry.rs`, `body/locomotion.rs`, `body/receiver.rs`) | Not present (`src/body/` only has `balance.rs` and `running.rs` from Phases 1–4 drills) | Present, optional mode scoped to the first direct throw to 1B on fair grounders with bases empty |
| 3D glove opening + 25 ms pocket closure + rim deflection | Radial `REACH` / `RECEIVE_REACH` (`1.5 m`) or bag-stretch (`up to 2.1 m`) + Gaussian `POCKET`/`RIM` check (`live.rs:10769–11143`) | Present for the optional 1B receiving case |
| Cleat/shoe contact with bag surface vs. center distance | **Body-center distance check only**: `(base_pos(b) - fd.pos).norm() < BAG_TOUCH_M` (`0.60 m`, `live.rs:14348`) | Cleat-to-bag touch and off-bag return at 1B (`live/first_base_touch.rs`) |
| Runner bag touch | **1D basepath coordinate**: `r.s >= 3 * 27.432 m` (`live.rs:13591`), with `RunnerSlide` timing computed on the 1D track and `head_first` assigned post-hoc in `past_base.rs:98` | Same on bases 2–4; physical 1B race/torso overlap check at 1B |
| Height-aware bag-stretch/jump read (`bag_throw.rs`) | **`first_base_read()` only runs when `to_base == 1`** (`bag_throw.rs:84–102`); third base (`to_base == 3`) falls back to the generic `BAG_REACH_FRAC * RECEIVE_REACH` (`1.35 m`) check (`live.rs:11546–11560`) | Same at 3B; physical receiver at 1B |
| Pivot slide clearance (`pivot_slide.rs`) | **`note_pivot_slide()` only runs for `r.start == 1` at `base == 2`** (`pivot_slide.rs:29–36`); `current_slide(3B)` is always `None` at third | Same |
| Cover priority for third base (`live.rs:10405`, `cover_after_chasers`) | `[3B, SS, P]` (indices `[4, 5, 0]`) | Same |
| Out weights & DP turn at third (`live.rs:3675–3684`, `holder.rs:374, 421`) | 0/1 out: `1B = [0.681, 0.738]`, `2B = 1.0`, `3B = 1.1`; 2 out: all forces `1.0`. `two_out_base` only compares 1B vs 2B. `sliding_into_second` only applies slide delay when `base == 2` (`0.0 s` slide delay on 5-3 carries). | Same |
| Recording parity & choice trace | `Game::step_pitch` with `record: true` + `choice_trace::capture` (plus opt-in `capture_detailed` on this branch for pre-move `ControlSnap`, `RunnerTagGate`, `ThrowFlightSnap`, and no-play actions). | Same plus optional 1B live physical comparison mode |

---

## 2. Reproducible Commands, Sample Sizes, Exclusions, and Reporting Corrections

### Reporting & Diagnostic Corrections Applied

1. **Unified double-play cutoff (`DP_SECOND_OUT_MIN_P = 0.30`):** Both [`classify.rs`](../../sim/crates/bb_game/examples/third_base_force/classify.rs) and every table in this report use the exact same `second_out_p > 0.30` threshold.
2. **Missing `p_out` preserved as `missing_estimate`:** [`classify_third_rejection`](../../sim/crates/bb_game/examples/third_base_force/classify.rs) explicitly returns `ThirdRejectionReason::MissingEstimate` whenever `p_out` is `None` or non-finite, and [`classify_feed_reception`](../../sim/crates/bb_game/examples/third_base_force/classify.rs) never falls back to `planned_receiver` when nobody catches a throw near third (`actual_receiver_at_bag = None`).
3. **Actual standard second seed set (`--cli-seed 1000` → `1,000,003,000..1,000,003,299`):** Per [`docs/metrics-ledger.md`](../metrics-ledger.md) and `sim/crates/bb_cli/src/game_lab.rs:204`, `bb_cli games --seed N` starts at `N * 1_000_003`. Literal `1000..1299` stays explicitly labeled alongside Official Set 2.
4. **Separated Group 2 summary & exact runner/base attribution:** Printed sections `4a`/`4b`/`4c` score the **selected/targeted runner** of each throw while keeping `R2`'s fate strictly separate (`109/117` CF throw retiring `R1` at third is now credited as a tag out on `R1`; `24` of `26` OF throws target `R1` and `2` target forced `R2`; `1000003282/141` targets `R2` after the batter out). Cross-cutting `R2` outcomes require a recorded third-base/home touch or score for `safe_reached_3B_or_beyond` and separate `no_retirement_no_3B_touch` (`224` rows in Official 600) and `out_other_base` (`16/227` and `1000003292/135` tagged at 2B, leaving `6` of `8` `R2` tags at third).
5. **Exact MLB 2024 95-throw pitcher comparison (`5b`):** Enforces `1B & 2B only`, `< 2` outs, non-bunts, pitcher secures first, actual pitcher throws ([`classify_pitcher_mlb_throw`](../../sim/crates/bb_game/examples/third_base_force/classify.rs)).
6. **Pre-move `ControlSnap`, per-runner tag gates & bounded post-control trace (`capture_detailed`):** Replaces replay interpolation at control with exact pre-move `ControlSnap` (used identically in both `third_base_force` and `third_base_physical`), captures live `tag_throw.rs` per-runner tag gates, and bounds `classify_receiver_post_control` to the same possession up through targeted runner arrival, throw release, or retirement (distinguishing abandonment, temporary jog-then-return, and missing-trace unknown). Default `choice_trace::capture`, gameplay, saves, and recordings are unchanged.
7. **Gather measurements.** Match the first `GloveSecured` by fielder and time to the pre-move `ControlSnap`. In the JSON, `gather.pos_m`, `dist_to_3b_m`, `speed_mps` and `vel_toward_3b_mps` describe the player. The last three measurements are horizontal. Positive velocity means he is moving toward third. `gather.ball_pos_m` records the ball separately. The same calculation supplies the carry examples, pickups followed by a play elsewhere and the receiver's motion on feeds.

### Exact Commands

Run from `sim/` on branch `agy/third-base-force` (base `origin/main` `3bdbf7d`):

```bash
# Build release binaries
cargo build --release --locked -p bb_game --example third_base_force --example third_base_physical

# Standard Set 1 (seeds 0..299, matches `bb_cli games --n 300 --seed 0` and `three_replay --average-players`)
./target/release/examples/third_base_force --games 300 --seed 0 --threads 4 --jsonl /tmp/std_0.jsonl

# Official Standard Set 2 (game seeds 1,000,003,000..1,000,003,299, matches `bb_cli games --n 300 --seed 1000`)
./target/release/examples/third_base_force --games 300 --cli-seed 1000 --threads 4 --jsonl /tmp/std_cli1000.jsonl

# Additional Literal Seed Set (literal seeds 1000..1299, kept clearly labeled)
./target/release/examples/third_base_force --games 300 --seed 1000 --threads 4 --jsonl /tmp/std_1000.jsonl

# Exhibition 100-game set with full observation-parity verification (seeds 0..99, matches default `three_replay`)
./target/release/examples/third_base_force --exhibition --games 100 --seed 0 --threads 4 --verify --jsonl /tmp/exh_0.jsonl

# Inspect individual plays (pre-move ControlSnap, live tag_throw.rs gate, bounded post-control trace)
./target/release/examples/third_base_force --inspect 260 230
./target/release/examples/third_base_force --inspect 67 93
./target/release/examples/third_base_force --inspect 1000003166 214
./target/release/examples/third_base_force --inspect 109 117
./target/release/examples/third_base_force --inspect 16 154
./target/release/examples/third_base_force --exhibition --inspect 83 133

# Focused parity, invariant, regression, classification, and physical model tests (17 tests)
cargo test --locked -p bb_game --test third_base_force
```

### Eligibility Criteria & Exclusion Counts

Eligible plays are counted **before** filtering by what the defense chose:
- **Fair ground ball:** `BatContact` present; `FairFoulDecided { fair: true }`; not an infield fly (`InfieldFlyCalled`); not a caught air out (`BallTouched(Ground)` before any `GloveSecured` and not a HR/GRD before ground); launch angle `< 10.0°`.
- **Runners at delivery (`Game::bases()` before `step_pitch`):** runners on **1B and 2B, and nobody on 3B** (`[Some(_), Some(_), None]`).
- **Bases-loaded plays** (`[Some(_), Some(_), Some(_)]`) are counted and kept strictly separate.

| Stage / Category | **Std Set 1 (`0..299`)** | **Official Std Set 2 (`--cli-seed 1000`: `1,000,003,000..299`)** | **Official 600 Std Combined** | **Literal `1000..1299` (Extra 300)** | **100 Exhibition (`0..99`, `--verify`)** |
|---|---:|---:|---:|---:|---:|
| Games simulated | 300 | 300 | **600** | 300 | **100** (100/100 verified) |
| Total pitches | 84,146 | 83,346 | **167,492** | 82,948 | **27,308** |
| Excl. no batted ball | 57,538 | 56,925 | 114,463 | 56,713 | 18,433 |
| Excl. foul balls | 10,857 | 10,654 | 21,511 | 10,464 | 3,796 |
| Excl. infield fly | 36 | 49 | 85 | 40 | 7 |
| Excl. caught air out | 4,400 | 4,412 | 8,812 | 4,343 | 1,371 |
| Excl. HR / GRD before ground | 600 | 591 | 1,191 | 612 | 223 |
| Excl. never grounded before secure | 6 | 5 | 11 | 2 | 0 |
| Excl. fair grounded launch ≥ 10° | 2,302 | 2,261 | 4,563 | 2,399 | 748 |
| **All fair ground balls (launch < 10°)** | **8,407** | **8,449** | **16,856** | **8,375** | **2,730** |
| — Bases empty | 4,535 | 4,537 | 9,072 | 4,515 | 1,599 |
| — 1B only | 1,675 | 1,660 | 3,335 | 1,616 | 529 |
| — 2B only | 673 | 756 | 1,429 | 744 | 221 |
| — 3B only | 172 | 169 | 341 | 148 | 42 |
| — 1B & 3B | 248 | 233 | 481 | 267 | 78 |
| — 2B & 3B | 168 | 169 | 337 | 198 | 45 |
| — **Bases loaded (kept separate)** | **241** | **248** | **489** | **234** | **58** |
| — **Eligible: 1B & 2B, no 3B** | **695** | **677** | **1,372** | **653** | **158** |
| Eligible swings / bunts | 675 / 20 | 656 / 21 | **1,331 / 41** | 626 / 27 | **154 / 4** |
| Eligible by outs (`0 / 1 / 2`) | `128 / 234 / 333` | `157 / 233 / 287` | **`285 / 467 / 620`** | `158 / 236 / 259` | **`33 / 50 / 75`** |
| First secured by infield / outfield | `543 / 152` | `536 / 141` | **`1,079 / 293`** | `510 / 143` | **`115 / 43`** |

---

## 3. Three-Group Breakdown (Carries, Feeds, and Going Elsewhere)

### Top-Level Split Across All Datasets

| Initial Defense Group | **Std Set 1 (`0..299`, `n=695`)** | **Official Std Set 2 (`cli --seed 1000`, `n=677`)** | **Official 600 Std (`n=1,372`)** | **Literal `1000..1299` (`n=653`)** | **100 Exhibition (`n=158`)** |
|---|---:|---:|---:|---:|---:|
| **Group 1 — 3B fields & carries to 3B** | 27 (3.9%) | 22 (3.2%) | **49 (3.6%)** | 20 (3.1%) | 3 (1.9%) |
| **Group 2 — Teammate feeds 3B (all)** | 46 (6.6%) | 49 (7.2%) | **95 (6.9%)** | 40 (6.1%) | 6 (3.8%) |
| — *Infield force feeds on `R2` (`force = true`)* | *29 (4.2%)* | *38 (5.6%)* | ***67 (4.9%)*** | *31 (4.7%)* | *3 (1.9%)* |
| — *Infield non-force throws (`1` on `R1`, `1` on `R2` in Official 600)* | *1 (0.1%)* | *1 (0.1%)* | *2 (0.1%)* | *0* | *0* |
| — *Outfield throws (`24` on `R1`, `2` on forced `R2` in Official 600)* | *16 (2.3%)* | *10 (1.5%)* | *26 (1.9%)* | *9 (1.4%)* | *3 (1.9%)* |
| **Group 3 — Defense goes elsewhere** | 622 (89.5%) | 606 (89.5%) | **1,228 (89.5%)** | 593 (90.8%) | 149 (94.3%) |

### Group 1 — Third Baseman Fields and Carries to Third

- **Official 600 Standard Games (`n = 49`):** **47 force outs (95.9%)**, 0 late touches, **2 abandoned carries** (`141/269` and `1000003141/50` — both switched mid-play to 5-4-3 DPs once the batter visibly left the box), 15 `5-3` double plays. At pickup, `45` were moving toward third, `3` away and `1` laterally. On `141/269` the fielder moved at `1.70 m/s` with just `−0.036 m/s` along the line to third, within the `±0.25 m/s` lateral band. Holder estimated margin (med `+0.64–0.67 s`) matches actual call margin within `-0.003 s` median because `carry_run` uses the same `carry_step` law and `0.60 m` center radius as execution.
- **Literal `1000..1299` (`n = 20`):** 19 force outs, 0 late, 1 abandoned (`1058/43`, 5-4-3 DP), 11 `5-3` DPs.
- **100 Exhibition Games (`n = 3`):** 3/3 force outs (`65/312`, `16/60`, and plant-and-reverse `83/133`).
- **Two structural findings:**
  1. In the official 600 games the third baseman's center was within `2.5 m` of third at pickup on **8 plays**. He carried to third on **2 of 8** (`1000003086/159` at `2.41 m` and `1000003171/57` at `1.64 m`). On `16/154` the ball was `0.61 m` away and the fielder was `0.84 m` away, moving at `6.71 m/s`. He did not touch third and threw wide of first. The earlier six pickups in `0..299` plus literal `1000..1299` counted the **ball** within `2.5 m`. In those same two literal sets, 7 Group 3 plays (`50/154`, `94/223`, `219/107`, `230/256`, `294/78`, `1021/14`, `1152/80`) had 3B tag forced `R2` in the baseline (`OutKind::Force`) before any `choice_trace` ran, turning 6 tag-and-throw DPs.
  2. `holder.rs:374, 421` (`sliding_into_second`) only applies slide delay when `base == 2`, giving 3B `0.0 s` slide-avoidance penalty on `5-3` DPs.

### Group 2 — Teammate Feeds Third (Separated: Genuine Force vs. Non-Force Infield vs. Outfield)

The analyzer's printed summary separates Group 2 into **4a. Genuine Infield Force Feeds to 3B**, **4b. Non-Force Infield Throws to 3B**, and **4c. Outfield Throws to 3B** via [`classify_feed_category`](../../sim/crates/bb_game/examples/third_base_force/classify.rs), scoring the **selected/targeted runner** of each throw while keeping `R2`'s fate separate, and reading receiver position/velocity from the exact pre-move `ControlSnap` (zero replay interpolation):

| Metric (4a. Genuine Infield Force Feeds on `R2` Only) | **Std Set 1 (`0..299`)** | **Official Std Set 2 (`cli --seed 1000`)** | **Official 600 Std** | **Literal `1000..1299`** | **All 900 Std Combined** |
|---|---:|---:|---:|---:|---:|
| **Genuine infield force feeds (`force = true`, target `R2`)** | 29 | 38 | **67** | 31 | **98** |
| **Force outs on `R2`** | 26 (89.7%) | 37 (97.4%) | **63 (94.0%)** | 26 (83.9%) | **89 (90.8%)** |
| **Safe / late (caught off bag, no touch)** | 3 | 0 | **3** | 5 | **8** |
| **Abandoned to `jog_in` (event-ordered same-possession `capture_detailed`)** | **3 (`3` off-bag)** | **0 (`0` off-bag)** | **3 (`3` off-bag)** | **5 (`5` off-bag)** | **8 (`8` off-bag)** |
| **Temp `jog_in` then return / `retired_before_choice` / `post_ctrl_unknown`** | `0` / `22` / `0` | `0` / `27` / `0` | **`0` / `49` / `0`** | `0` / `24` / `0` | **`0` / `73` / `0`** |
| **Missed / wild throw (`planned_never_got_ball`)** | 0 | 1 (`1000003049/91`, `P -> none`, LF backed up) | **1** | 0 | **1** |
| **Catches outside `0.60 m` circle (pre-move `ControlSnap`, `d_ctrl >= 0.60 m`, `missing_snap = 0`)** | 7 (`4` out, `3` fail) | 10 (`10` out, `0` fail) | **17 (`14` out, `3` fail)** | 7 (`2` out, `5` fail) | **24 (`16` out, `8` fail)** |
| **Pulled off bag (`reached < 0.60 m`, pre-move `d_ctrl >= 0.60 m`)** | 3 (`0` returned) | 1 (`1` returned: `1000003166/214`, `0.800 m`) | **4 (`1` returned)** | 3 (`0` returned) | **7 (`1` returned)** |

- **Why off-bag controls rose from `15` to `17` in Official 600:** Replacing ~0.1 s post-move `viz.actors` interpolation with exact pre-move `ControlSnap` restored two approaching `P -> 3B` catches (`76/155` in Set 1 and `1000003290/100` in Official Set 2) from interpolated `0.564 m` (falsely on-bag) to their exact pre-move distance **`0.640613 m`** (`>= 0.60 m`).
- **Event-ordered post-control breakdown (`retired_before_choice` vs. `abandoned_to_jog_in`):** Every on-bag control (`22` Set 1 + `27` Official Set 2 = `49` in Official 600; `24` in literal `1000..1299`) retires `R2` instantaneously before `holder_options` runs (`retired_before_choice = 73`, `post_ctrl_unknown = 0`), so same-tick post-out `jog_in` records such as `54/11` are never labeled abandoned while `raw_first_action` stays preserved for inspection.
- **Who covered third on genuine infield force feeds:** `3B` was planned on **98/98 (100%)** and received at the bag on **97/97** controlled infield force feeds (`1` wild `P` throw on `1000003049/91` went past third and was backed up by `LF`).
- **4b. Non-force infield throws (`2` in Official 600; `0` in literal `1000..1299`):** `1` late deep-SS throw targeting **`R1`** in Set 1 (`0` outs), and `1` catcher throw targeting **`R2`** in Official Set 2 (`1000003282/141`) resulting in a `Tag` double play at third after the batter was already retired (`1` out on `R2`).
- **4c. Outfield throws (`26` in Official 600; `9` in literal `1000..1299`):** Scored on the **targeted runner**:
  - In Official 600, **`24` target `R1`** (`1` tag out at third on **`109/117`** CF in Set 1, `21` late by the current classification [`14` Set 1 + `7` Official Set 2], and `2` with no control within `4 m` of third: **`49/67`** RF where 3B secured the ball `5.79 m` away, and **`1000003031/87`** LF where 3B secured it `11.79 m` away) and **`2` target forced `R2`** (`1000003127/144` LF and `1000003228/92` **CF** in Official Set 2, both late).
  - In literal `1000..1299`, all `9` target `R1` (`1` tag out at third on `R1`, `7` late, `1` no control within `4 m` on `1216/119` CF).

### MLB-Matched Pitcher First-Throw Comparison (`5b`: Exact 95-Throw Eligibility)

Earlier we reported pitcher feeds to third as a share of *all* pitcher-fielded 1st-&-2nd grounders (`25/145 = 17.2%`), which pooled 2-out plays (where 3B's `1.10` force weight drops to `1.00`) and non-throws. The MLB 2024 Statcast benchmark (`n = 95` throws, [`docs/reviews/2026-12-08-opus-pitcher-second-caution-review.md`](../reviews/2026-12-08-opus-pitcher-second-caution-review.md)) uses strict criteria: **runners on 1B & 2B only, `< 2` outs, non-bunts, pitcher fields first, actual pitcher throws**. Printed section `5b` in `third_base_force` now enforces that exact filter ([`classify_pitcher_mlb_throw`](../../sim/crates/bb_game/examples/third_base_force/classify.rs)):

| Sample (`1B & 2B only`, `< 2` outs, non-bunts, actual P throws) | Eligible P Secured | No-Throw Excl. | **Actual P Throws (`n`)** | **1B** | **2B** | **3B (all force)** | **Home** |
|---|---:|---:|---:|---:|---:|---:|---:|
| **Std Set 1 (`0..299`)** | 26 | 5 | **21** | 4 (19.0%) | 9 (42.9%) | **8 (38.1%)** | 0 (0.0%) |
| **Official Std Set 2 (`cli --seed 1000`)** | 26 | 0 | **26** | 4 (15.4%) | 9 (34.6%) | **13 (50.0%)** | 0 (0.0%) |
| **Official 600 Standard Combined** | **52** | **5** | **47** | **8 (17.0%)** | **18 (38.3%)** | **21 (44.7%)** | **0 (0.0%)** |
| **Literal `1000..1299` (Extra 300)** | 22 | 2 | **20** | 5 (25.0%) | 12 (60.0%) | **3 (15.0%)** | 0 (0.0%) |
| **All 900 Standard Combined** | **74** | **7** | **67** | **13 (19.4%)** | **30 (44.8%)** | **24 (35.8%)** | **0 (0.0%)** |
| **MLB 2024 Statcast Benchmark** | — | — | **95** | **44%** | **52%** | **4%** | **0%** |

**Takeaway:** Under exact MLB eligibility, our pitchers throw to third **`44.7%`** of the time in the official 600 standard games (`35.8%` across all 900) — roughly **9–11× MLB's 4%** — while throwing to first only `17.0%–19.4%` vs. MLB's `44%`. Why? In the current engine, a pitcher's `1-5-3` turn faces zero slide interference at third, 3B's `+4.8–5.1 m/s` on-the-run catches are effortless (and in a historical probe on detached `5bf2e06` a `67/93`-like on-the-run catch clipped the glove rim), and `holder.rs` gives third a `1.10` force weight whenever `< 2` outs. Following D28, we will **never** add a quota against pitcher throws to third; instead, physical on-the-run receiving difficulty, slide-lane clearance, and realistic `1-5-3` turn timing should naturally shape the pitcher's perceived margin.

### Group 3 — Defense Goes Elsewhere (Unified `p2 > 0.30` Cutoff & Explicit `missing_estimate`)

*(Enabling opt-in `capture_detailed` also surfaced the rejected `options` on 54 previously silent Group 3 `no_play_jog_in` plays in Official 600 — dropping `no_choice_trace:no_play_jog_in` from `56` to `2` while revealing whether third was `below_gate` or `r2_already_stopped_on_3b`.)*

| Group 3 Breakdown | **Std Set 1 (`0..299`, `n=622`)** | **Official Std Set 2 (`cli --seed 1000`, `n=606`)** | **Official 600 Std (`n=1,228`)** | **Literal `1000..1299` (`n=593`)** | **100 Exhibition (`n=149`, pre-no-play)** |
|---|---:|---:|---:|---:|---:|
| **Evaluated in `choice.options`** | 504 | 511 | **1,015 (82.7%)** | 497 | 113 (75.8%) |
| — `missing_estimate` (`p_out` is `None`/non-finite) | 0 | 0 | **0** | 0 | 0 |
| — `below_gate` (`p_out ≤ 0.30`) | 444 | 435 | **879** | 438 | 93 |
| — `lost_to_dp` (`p_out > 0.30` and chosen `second_out_p > 0.30`) | 34 | 47 | **81** | 39 | 13 |
| — `lost_to_higher_value` (`p_out > 0.30`, non-DP) | 26 | 29 | **55** | 20 | 7 |
| **NOT evaluated in `choice.options`** | 118 | 95 | **213 (17.3%)** | 96 | 36 (24.2%) |
| — `r2_already_headed_home` | 71 | 61 | **132** | 59 | 22 |
| — `no_choice_trace:no_play_jog_in` | 1 | 1 | **2** | 4 | 6 |
| — `r2_already_stopped_on_3b` | 34 | 21 | **55** | 29 | 6 |
| — `r2_already_out` | 4 | 3 | **7** | 2 | 1 |
| — `r2_goal3_absent` / `r2_stopped_or_back_on_2b` | 8 | 9 | **17** | 2 | 1 |

**Infield decision matrix (earlier 600-game sample `0..299` + literal `1000..1299`, `n = 1,053` infield gathers, unified `p2 > 0.30` cutoff):**

| First Fielder | Total | `carry:3B` | `feed:3B` | `throw:2B` | `carry:2B` | `throw:1B` | `carry:1B` | `throw:4B` | `jog_in` | Passed Up `margin ≥ 0` at 3B (`p2 > 0.30` DP) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **3B** | 243 | **47 (19.3%)** | 0 | 66 (27.2%) | 0 | 110 (45.3%) | 0 | 0 | 20 (8.2%) | **3** (`3` DP) |
| **SS** | 277 | 0 | **29 (10.5%)** | 102 (36.8%) | 42 (15.2%) | 91 (32.9%) | 0 | 2 | 11 | **52** (`38` DP) |
| **P** | 103 | 0 | **12 (11.7%)** | 22 (21.4%) | 0 | 58 (56.3%) | 0 | 0 | 11 | **14** (`13` DP) |
| **C** | 26 | 0 | **7 (26.9%)** | 4 (15.4%) | 0 | 12 (46.2%) | 0 | 0 | 3 | **5** (`1` DP) |
| **1B** | 155 | 0 | **9 (5.8%)** | 42 (27.1%) | 0 | 38 (24.5%) | 64 (41.3%) | 0 | 2 | **16** (`5` DP) |
| **2B** | 249 | 0 | **4 (1.6%)** | 78 (31.3%) | 24 (9.6%) | 128 (51.4%) | 0 | 1 | 14 | **6** (`6` DP) |

- **3B slow rollers (`EV < 70 mph`, `n = 63`):** `41` throw 1B (65.1%), `13` throw 2B (20.6%), `5` jog in (7.9%), only `4` carry 3B (6.3%).
- **Outs at delivery (`0..299` + literal `1000..1299`):** Infield attempts at third fall from **14.0%** (0 out) and **11.5%** (1 out) to **2.4%** (2 out) because the `1.10` third-base force weight collapses to `1.00` at 2 outs and `two_out_base` steers routine outs to 1B/2B.

### Cross-Cutting `R2` Fate & Force-Removed Plays (Strictly Attributed by Runner & Base)

Every eligible play classifies `R2`'s fate via [`classify_runner_fate_3b`](../../sim/crates/bb_game/examples/third_base_force/classify.rs): a play is counted as `safe_reached_3B_or_beyond` **only** when a recorded `BaseTouched` at 3B/home or `RunScored` exists for `R2`; plays that end with an out elsewhere before `R2` reaches third are reported separately as `no_retirement_no_3B_touch`, and retirements at bases other than third are reported as `out_other_base` (never folded into 3B tags):

| Cross-Cutting `R2` Outcome | **Std Set 1 (`0..299`, `n=695`)** | **Official Std Set 2 (`cli --seed 1000`, `n=677`)** | **Official 600 Std (`n=1,372`)** | **Literal `1000..1299` (`n=653`)** |
|---|---:|---:|---:|---:|
| **`forced_out_3B`** | 57 | 61 | **118** | 47 |
| **`tagged_out_3B`** | 2 | 4 | **6** | 3 |
| **`out_other_base` (tagged at 2B, not 3B)** | 1 (`16/227`) | 1 (`1000003292/135`) | **2** | 1 |
| **`safe_reached_3B_or_beyond`** (recorded 3B/home touch or score) | 505 | 517 | **1,022** | 511 |
| **`no_retirement_no_3B_touch`** (play ended elsewhere before `R2` touched 3B) | 130 | 94 | **224** | 91 |
| **Force removed before 3B play** (`step_on_3B_no_out` / `tag_out_at_3B`) | `2` (`0` / `2`) | `4` (`0` / `4`) | **`6` (`0` / `6`)** | `2` (`0` / `2`) |

- **Force removed before 3B play:** Across Official 600, `6` plays remove the force before a play at third (`30/165`, `52/144` in Set 1; `4` in Official Set 2 including `1000003282/141`), plus `2` in literal `1000..1299` (`1039/60`, `1118/259`) — **8/8** handled cleanly (`0` erroneous step-on-bag force outs; `R2` retired only by `TagContact` at base 3 with `OutKind::Tag`). `16/227` and `1000003292/135` are tags of `R2` at **second base** (not third) and are now counted under `out_other_base`.

---

## 4. What the Third Baseman Actually Does Between Control and Runner Arrival

This behavior is **100% reproducible directly through our diagnostic tools** via opt-in `choice_trace::capture_detailed` ([`choice_trace.rs`](../../sim/crates/bb_game/src/live/choice_trace.rs), [`live.rs`](../../sim/crates/bb_game/src/live.rs)) and `third_base_force --inspect <seed> <play>`, which records exact pre-move `ControlSnap` (receiver ID, centre, velocity, separate ball coordinates, and live `tag_throw.rs` per-runner tag gates at `GloveSecured`), event-ordered same-possession post-control `choice_trace` actions (`jog_in`, `clear_slide`, `wait_ready`, `run_on`, `carry`, `throw`, with `raw_first_action` preserved even when a same-tick force out precedes `holder_options` as on `54/11`), and the recorded `viz.actors` track (**~0.1 s** cadence plus a final sample, `live.rs:16169-16189`; the ball is recorded every `1/60 s` tick) — with zero temporary logging and zero change to gameplay, saves, recordings, or existing `choice_trace::capture` callers.

### 4.1 Direct Verification of `step_holder` (`fd.up_at`, `fd.ready_at`, `current_slide`, `jog_in`, Live Tag Gate)

On **all 8 failed infield force feeds** (`0..299` + literal `1000..1299`, all `8/8` reported as `abandoned_to_jog_in = 8 (off_bag = 8)`, `temp_jog_then_return = 0`), the trace shows the exact same sequence:
1. **At `GloveSecured` (`live.rs` `try_captures`):** `extending = None`, `stretch_take = false`, `dove = false`. Therefore **`fd.up_at == t_control`** (no `0.30 s` stretch recovery wait, no dive get-up wait). `fd.ready_at == t_control + 0.730 s` (`base_throw_s`, which gates throws/dives only, not carries or `jog_in`). Receiver target is set to `base_pos(3)`.
2. **On the control tick (`tick[0]`, `dt = 0.000 s`):** `sim.holder_act()` runs immediately after `sim.try_captures()`:
   - **Live tag gate (`live.rs:14365–14383`, snapshot at control on `ControlSnap.tag_gates`):** At the instant of control, `catch_to_tag_s` evaluates to `0.407–0.419 s`, placing `tag_ready_at = t_control + 0.407..0.419 s` after `R2`'s recorded arrival (`dt_avail = 0.133–0.400 s`), including on `260/230` (`tag_dist = 0.806 m`, `tag_ready_at = 3.834 s` vs. `R2` touch `3.548 s`) and `1085/214` (`tag_dist = 0.783 m`) where `R2` is already inside `tag_reach_m = 1.20 m`. Note the distinction between what is measured at control vs. later ticks: `ControlSnap.tag_gates` is exact **at control**, whereas on subsequent ticks `live.rs:14365–14383` recalculates `catch_to_tag_s` and `tag_distance` with **current** runner/fielder geometry (not a static delay frozen from control), and no `TagContact` occurs before `R2` reaches third on any of the 8 plays.
   - **Base touch check:** Fails because pre-move hip-center distance `d3` is `0.763–3.194 m >= BAG_TOUCH_M (0.60 m)`.
   - **Option evaluation (`holder_options`):** `carry:3B` IS evaluated on every play, but because 3B's velocity already points **away from third** (`v_to3 = -0.156` to `-2.090 m/s`), braking and reversing the hip center back inside `0.60 m` yields a negative margin (`-0.072 s` to `-0.793 s`) and **`p_out = 0.000–0.274 ≤ 0.30` (`RACE_MIN_P`)**. All throw options also fail (`p_out = 0.000`). Thus **`best = None`**.
   - **No-play branch:** Because `self.t >= fd.up_at` (`wait_up = false`) and `self.current_slide(4)` is **`None`** (confirmed in [`pivot_slide.rs:29–36`](../../sim/crates/bb_game/src/live/pivot_slide.rs): `note_pivot_slide` only fires for `r.start == 1` at `base == 2`, never at third), `step_holder` **immediately overwrites `fd.target = base_pos(3)` with the pitcher's mound `(0.000, 18.288)` and sets `fd.jog_in = true` on `tick[0]`** (emitted as `action = "jog_in"` under `capture_detailed`).
3. **On `tick[1]` through `R2`'s arrival (event-ordered same-possession window):** On all 8 plays, **`best` never changes from `None`**, `fd.target` stays locked on the pitcher's mound, and `fd.jog_in` stays `true` on every tick (`cos_mound = +0.96` to `+1.00`). The third baseman does **not** run back to third, wait to move, clear a slide, prepare another throw, or attempt a tag — he immediately jogs toward the mound. By contrast, on a completed on-bag force out such as **`54/11`** (control, force out, and post-out `jog_in` all at `3.370369 s`), `BaseTouched` retires `R2` *before* `holder_options` runs in `holder_act`, so our event-ordered [`PostControlBounds`](../../sim/crates/bb_game/examples/third_base_force/classify.rs) sets `abandoned_to_jog_in = false`, `retired_before_choice = true`, and preserves `raw_first_action = "jog_in"` for inspection.
4. **Proof that `step_holder` *does* return when margin clears `0.30`:** In Official Standard Set 2 (`--cli-seed 1000`), on `seed 1000003166 play 214` (`P -> 3B`), 3B was pulled off third to pre-move **`0.800 m`** (`-2.13 m/s`), and with `+0.465 s` margin, `carry:3B` cleared `RACE_MIN_P`, `best` chose `carry:3B`, and 3B ran back to touch third `517 ms` after control (`Force` out).

---

### 4.2 Core Comparison: 3 Failed Shortstop Feeds vs. 5 Successful Pitcher Feeds

Comparing the **3 failed `SS -> 3B` feeds** (`260/230`, `1085/214`, `1104/237`) against the **5 successful off-bag `P -> 3B` feeds** (`67/93`, `155/105`, `205/263`, `1003/53`, `1159/15` — plus `76/155` at pre-move `0.641 m`, `+4.80 m/s`) cleanly separates **approach-to-the-bag differences** from **post-control differences**:

| Dimension | **3 Failed `SS -> 3B` Feeds** (`260/230`, `1085/214`, `1104/237`) | **5 Successful Off-Bag `P -> 3B` Feeds** (`67/93`, `155/105`, `205/263`, `1003/53`, `1159/15`) |
|---|---|---|
| **Approach — throw timing & accuracy** | SS fields deeper and releases later (`t_rel = 2.53–2.72 s`), and every throw pulls 3B **offline** (`dball3 = 1.12–1.25 m`, receiver read shifts target `max_dtgt3 = 1.10–1.33 m` off bag). | P fields near mound and releases early (`t_rel = 1.96–2.41 s`) on a straight line **right over third** (`max_dtgt3 = 0.000 m` on all 5; `dball3 = 0.25–0.69 m`). |
| **Approach — 3B path to bag** | On `260/230` & `1085/214`, 3B reaches `0.38 m` / `0.19 m` and is pulled back off the bag; on `1104/237`, he peels off at `0.81 m` before reaching `0.60 m`. | 3B starts `3.81–4.59 m` away at release and sprints **straight at third** (`first_away = NEVER`), catching the ball **in stride** short of the bag. |
| **Pre-move state at control (`ControlSnap`)** | Hip center `d3 = 0.90–1.02 m` — **virtually the same distance** — but velocity points **AWAY from third (`v_to3 = -0.91` to `-2.09 m/s`)**, and `R2` is already **`1.03–2.27 m` away (`0.133–0.367 s` left)**. | Hip center `d3 = 0.72–0.94 m`, velocity points **STRAIGHT TOWARD third (`v_to3 = +4.88` to `+5.09 m/s`)**, and `R2` is still **`4.96–7.77 m` away** (`0.56–0.90 s` left). |
| **Post-control (`tick[0]`, `dt = 0.000 s`)** | `carry:3B` evaluates negative (`-0.184` to `-0.321 s`, `p_out = 0.004–0.062`), live `tag_throw.rs` gate at control (`catch_to_tag_s = 0.419 s`) exceeds time left, `best = None` → **`tgt = MOUND`, `jog_in = true` immediately on `tick[0]`**. | `carry:3B` evaluates **`+0.557` to `+0.903 s` (`p_out = 1.000`, `best = Some(carry:3B)`)** → keeps `tgt = 3B_BAG` (`Brake` on 3 plays preparing 1-5-3 DP; `Cross` → `RunOn` on 2 plays). |
| **Post-control (`tick[1..N]`)** | Stays `tgt = MOUND`, `jog_in = true`, `best = None` on every tick; `d3` grows to `1.20–1.43 m`; `R2` slides in safe. | Hip center crosses `< 0.60 m` in **2–4 ticks (`33–67 ms`)**, emits `BaseTouched` → `Force` out; on `67/93`, `155/105`, `205/263` immediately switches to `throw:1B` for a 1-5-3 DP. |

**Takeaway:** The divergence starts **before control** (offline SS throw pulling 3B away vs. on-line P throw met at `+4.8–5.1 m/s` straight toward third, plus `R2` arriving `~0.5 s` sooner on SS grounders) and is then **amplified after control** by `main`'s three proxy rules: hip-center `< 0.60 m` (no anchored corner cleat), `carry:3B` needing `p_out > 0.30` before `jog_in` aborts the step back, and `tag_throw.rs`'s `catch_to_tag_s` timing (`0.419 s` at control on these SS throws, recalculated each tick from current geometry) leaving no tag on `260/230` or `1085/214` even when `R2` is `0.78–0.81 m` away at control.

---

### 4.3 All 13 Off-Bag Plays Revisited (Group A/B Kinematic Estimates From `third_base_physical --inspect` — Cleat Contact Unknown on `main`)

*The Group A and Group B kinematic estimates below (pre-move control coordinates, hip/step return times, post-closure windows, bag-footprint distances, and control-instant tag gates) are reproduced directly from `third_base_physical --inspect 11 182 --inspect 174 59 --inspect 260 230 --inspect 1085 214 --inspect 1180 154 --inspect 1177 128 --inspect 1104 237 --inspect 1263 153` via [`audit_off_bag_return_3b`](../../sim/crates/bb_game/examples/third_base_physical/model.rs) (`1.85 m` stature, `HALF_BAG = 0.2286 m`, `CLOSE_S = 25 ms`, `SHUFFLE_BRAKE = 10.2 m/s²`). Use `third_base_force --inspect` for the Group C control and touch times and the estimated out probability for the first `carry:3B` option. Neither inspector reports the receiver’s earlier closest approach to third (`min_d3`). `ball_from_bag_footprint` is the clamped XY distance from the **45°-rotated bag footprint square** (`[-HALF_BAG, +HALF_BAG]^2`, which is `0.000 m` when the ball projects inside the square, as on `1180/154`; a specific corner is a distinct point). On `main`, actual cleat locations and 3D glove-to-runner tag geometry are **unknown**: catching before `R2` arrives never proves an out was possible, and simplified single-body kinematic estimates never prove cleat contact, a held tag, or physical impossibility.*

#### Group A — 6 Failed Feeds Where 3B Reached the `0.60 m` Circle (`0.00–0.38 m`) and Moved Away

| Seed / Play | Feed (Type) | Min `d3` Before Pull | Pre-Move Control: `d3` / `dball3` | Pre-Move Speed & `v_to3` | Time Left (`R2` to 3B / Post-25 ms) | `carry:3B` on `tick[0]` | `tag_throw.rs` Gate at Control (`tag_d` / `tag_ready − t_r2`) | Event-Ordered Post-Control (`capture_detailed`) | Single-Source `third_base_physical --inspect` Kinematic Estimates (Cleat Contact Unknown) |
|---|---|---:|---:|---:|---:|---:|---:|---|---|
| **`11 / 182`** | `2B -> 3B` (swing) | `0.000 m` (set) | `1.353 m` / `1.313 m` | `0.76` / `-0.76 m/s` | `400 ms` (**`375 ms`**) | `-0.163 s` (`p=0.088`) | `3.60 m` / `+0.019 s` | `tick[0]` → `jog_in` (`MOUND`) | **Hip est.:** `783 ms`. **Step est.:** **`469 ms`** (`> 375 ms`, `single_step=false`). **Footprint dist:** `0.991 m` (vs `1.830 m` envelope). **Tag:** `R2` `3.42 m` after closure. (`est_step_exceeds_window_ball_in_stretch_envelope`) |
| **`174 / 59`** | `1B -> 3B` (swing) | `0.139 m` | `1.308 m` / **`0.780 m`** | `0.16` / `-0.16 m/s` | `350 ms` (**`325 ms`**) | `-0.102 s` (`p=0.199`) | `3.35 m` / `+0.069 s` | `tick[0]` → `jog_in` (`MOUND`) | **Hip est.:** `705 ms`. **Step est.:** **`366 ms`** (`> 325 ms`, `single_step=false`). **Footprint dist:** `0.469 m` (vs `1.832 m` envelope). **Tag:** `R2` `3.19 m` after closure. (`est_step_exceeds_window_ball_in_stretch_envelope`) |
| **`260 / 230`** | `SS -> 3B` (swing) | `0.376 m` | `1.022 m` / `1.194 m` | `1.01` / `-0.97 m/s` | `133 ms` (**`108 ms`**) | `-0.231 s` (`p=0.027`) | **`0.81 m`** / `+0.286 s` | `tick[0]` → `jog_in` (`MOUND`) | **Hip est.:** `718 ms`. **Step est.:** **`180 ms`** (`> 108 ms`, `single_step=true`). **Footprint dist:** `0.872 m` (vs `1.702 m` envelope). **Tag:** `R2` `0.78 m` after closure (`108 ms` window). (`est_step_exceeds_window_ball_in_stretch_envelope`) |
| **`1085 / 214`** | `SS -> 3B` (swing) | `0.187 m` | `0.899 m` / `1.248 m` | `2.12` / `-2.09 m/s` | `217 ms` (**`192 ms`**) | `-0.321 s` (`p=0.004`) | **`0.78 m`** / `+0.202 s` | `tick[0]` → `jog_in` (`MOUND`) | **Hip est.:** `841 ms`. **Step est.:** **`364 ms`** (`> 192 ms`, `single_step=false`). **Footprint dist:** `0.941 m` (vs `1.804 m` envelope). **Tag:** `R2` `0.66 m` after closure (`192 ms` window). (`est_step_exceeds_window_ball_in_stretch_envelope`) |
| **`1180 / 154`** | `1B -> 3B` (swing) | `0.014 m` | `0.798 m` / **`0.148 m`** | `1.45` / `-1.45 m/s` | `367 ms` (**`342 ms`**) | `-0.072 s` (`p=0.274`) | `2.99 m` / `+0.041 s` | `tick[0]` → `jog_in` (`MOUND`) | **Hip est.:** `714 ms`. **Step est.:** **`182 ms`** (inside `342 ms`, `single_step=true`). **Footprint dist:** **`0.000 m`** (ball projects inside bag footprint square; vs `1.827 m` envelope). **Tag:** `R2` `2.83 m` after closure. (`est_step_return_within_window`) |
| **`1177 / 128`** *(Bunt — kept separate)* | **`C -> 3B` (BUNT)** | `0.000 m` (set) | `0.763 m` / **`0.870 m`** | `1.12` / `-1.12 m/s` | `250 ms` (**`225 ms`**) | `-0.085 s` (`p=0.239`) | `1.62 m` / `+0.169 s` | `tick[0]` → `jog_in` (`MOUND`) | **Hip est.:** `658 ms`. **Step est.:** **`180 ms`** (inside `225 ms`, `single_step=true`). **Footprint dist:** `0.546 m` (vs `1.785 m` envelope). **Tag:** `R2` `1.48 m` after closure. (`est_step_return_within_window`) |

#### Group B — 2 Failed Feeds Where 3B Never Reached the `0.60 m` Circle (Still Moving Away at Control)

*(Note: Both had `d_ctrl < d_rel` because 3B started `2.59–3.85 m` away at release, but 3B peeled off to chase an offline throw **before** reaching `0.60 m` and was already moving **away** from third at catch.)*

| Seed / Play | Feed | Closest Approach `min_d3` | Pre-Move Control: `d3` / `dball3` | Pre-Move Speed & `v_to3` | Time Left (`R2` to 3B / Post-25 ms) | `carry:3B` on `tick[0]` | `tag_throw.rs` Gate at Control (`tag_d` / `tag_ready − t_r2`) | Event-Ordered Post-Control (`capture_detailed`) | Single-Source `third_base_physical --inspect` Kinematic Estimates (Cleat Contact Unknown) |
|---|---|---:|---:|---:|---:|---:|---:|---|---|
| **`1104 / 237`** | `SS -> 3B` (swing) | `0.809 m` (`t=3.178`) | `0.991 m` / `1.124 m` | `1.87` / `-0.91 m/s` | `367 ms` (**`342 ms`**) | `-0.184 s` (`p=0.062`) | `2.52 m` / `+0.053 s` | `tick[0]` → `jog_in` (`MOUND`) | **Hip est.:** `701 ms`. **Step est.:** **`247 ms`** (inside `342 ms` window, `single_step=false`). **Footprint dist:** `0.892 m` (vs `1.832 m` envelope). **Tag:** `R2` `2.39 m` after closure. (`est_step_return_within_window`; cleat contact remains unknown) |
| **`1263 / 153`** | `1B -> 3B` (swing) | `1.290 m` (`t=2.741`) | `3.194 m` / `3.009 m` | `1.67` / `-0.83 m/s` | `150 ms` (**`125 ms`**) | `-0.793 s` (`p=0.000`) | `3.73 m` / `+0.269 s` | `tick[0]` → `jog_in` (`MOUND`) | **Hip est.:** `1165 ms`. **Step est.:** **`1045 ms`** (`> 125 ms`, `single_step=false`). **Footprint dist:** `2.715 m` (`> 0.829 m` envelope). **Tag:** `R2` `3.66 m` after closure. (`est_return_and_stretch_outside_window`) |

#### Group C — 5 Original Successful Off-Bag Catches (`d3 >= 0.60 m`, All `P -> 3B`)

| Seed / Play | Feed | `d3` at Release | Pre-Move Control: `d3` / `dball3` | Pre-Move Speed & `v_to3` | `R2` Rem. Dist at Control | `carry:3B` on `tick[0]` | `BaseTouched` Delay (`t_touch − t_ctrl`) | Post-Control Sequence |
|---|---|---:|---:|---:|---:|---:|---:|---|
| **`67 / 93`** | `P -> 3B` | `4.26 m` | `0.721 m` / `0.403 m` | `4.88` / **`+4.88 m/s`** | `7.45 m` | `+0.880 s` (`p=1.000`) | **`+0.033 s`** (2 ticks, `d3=0.562 m`) | `carry(3)/Brake` → `BaseTouched` → `throw:1B` (**1-5-3 DP**) |
| **`155 / 105`** | `P -> 3B` | `4.59 m` | `0.802 m` / `0.500 m` | `4.95` / **`+4.95 m/s`** | `7.77 m` | `+0.903 s` (`p=1.000`) | **`+0.050 s`** (3 ticks, `d3=0.562 m`) | `carry(3)/Brake` → `BaseTouched` → `throw:1B` (**1-5-3 DP**) |
| **`205 / 263`** | `P -> 3B` | `4.26 m` | `0.884 m` / `0.690 m` | `5.03` / **`+5.03 m/s`** | `7.53 m` | `+0.857 s` (`p=1.000`) | **`+0.067 s`** (4 ticks, `d3=0.562 m`) | `carry(3)/Brake` → `BaseTouched` → `throw:1B` (**1-5-3 DP**) |
| **`1003 / 53`** | `P -> 3B` | `4.04 m` | `0.937 m` / `0.587 m` | `5.09` / **`+5.09 m/s`** | `5.30 m` | `+0.583 s` (`p=1.000`) | **`+0.067 s`** (4 ticks, `d3=0.588 m`) | `carry(3)/Cross` → `BaseTouched` → `RunOn` (1 out; `1B` `-0.22 s`) |
| **`1159 / 15`** | `P -> 3B` | `3.81 m` | `0.853 m` / `0.254 m` | `5.01` / **`+5.01 m/s`** | `4.96 m` | `+0.557 s` (`p=1.000`) | **`+0.050 s`** (3 ticks, `d3=0.597 m`) | `carry(3)/Cross` → `BaseTouched` → `RunOn` (1 out; `1B` `-0.24 s`) |

*(Note: Under exact pre-move `ControlSnap`, Set 1 also includes `76/155` at `d_ctrl = 0.641 m`, `+4.80 m/s` — previously interpolated as `0.564 m` — bringing Set 1 to `4` successful off-bag catches. Official Standard Set 2 has **10** successful off-bag catches: `7` `P -> 3B` on-the-run catches including `1000003290/100` at `0.641 m`, `+4.80 m/s`, `1` `SS -> 3B` approaching catch `1000003063/85` at `0.753 m`, `2.33 m/s`, `1` `1B -> 3B` approaching catch `1000003201/34` at `1.40 m/s`, and `1` pulled-off `P -> 3B` return `1000003166/214` at pre-move `0.800 m`, `-2.13 m/s`, which touched third `517 ms` after control.)*

---

## 5. Fact Provenance Audit: What Is Proven vs. Approximated vs. Unknown on `main`

Under D28, we never infer a touch from a call and never mistake a proxy check for physical contact. Rust owns the coordinates; the viewer cannot supply a missing foot, glove, or tag.

| Fact / Field | Source on `main` (`3bdbf7d`) + Branch Diagnostic Trace | Provenance Tier | What It Does **Not** Prove |
|---|---|---|---|
| Base occupancy & outs at delivery | `Game::bases()`, `Game::outs()` before `step_pitch` | **Exact rules state** | — |
| Batted ball (`EV`, `LA`, spray, bounces) | `PitchStep.facts` (`BatContact`, `BallTouched(Ground)`) + `viz.batted` | **World physics** (3D ball kinematics) | — |
| `GloveSecured` (gather & feed catch) | `live.rs` `try_captures`: radial `REACH` / `RECEIVE_REACH` (`1.5–2.1 m`) + Gaussian `POCKET`/`RIM` draw | **Approximation** (radial catch sphere + RNG draw) | Does not prove 3D hand/glove pocket entry, 25 ms closure, or fixed-bone reachability. |
| Exact pre-move receiver & ball state + tag-gate snapshot at control | Opt-in `capture_detailed` → `ControlSnap` (recorded inside `try_captures` immediately before `GloveSecured` and before post-catch motion) + `ThrowFlightSnap` + `RimContactSnap` | **Exact live simulation state at control** (matches `Choice.from`) | Measures body-center coordinates and the `tag_throw.rs` gate at the control instant only; later ticks recalculate `catch_to_tag_s` and `tag_distance` with current geometry (`live.rs:14365–14383`). Does not measure cleat boxes or 3D glove contact. |
| `BaseTouched { holding_ball: true }` | `live.rs:14415`: `(base_pos(3) - fd.pos).norm() < BAG_TOUCH_M` (`0.60 m`) | **Approximation** (2D body-center circle) | Does **not** prove where a shoe/cleat was, which foot touched third, whether a heel stayed anchored during a stretch, or whether a shoe clipped a corner while hips were `0.61–1.2 m` away. |
| `BaseTouched { holding_ball: false }` (`R2` at 3B) | `live.rs:13591`: 1D basepath `r.s >= 3 * 27.432 m` | **Approximation** (1D arc-length crossing) | Does **not** prove lead cleat vs. hand touch, slide pop-up/overslide, or slide-lane clearance around 3B's legs. Note: `RunnerSlide.head_first` is assigned **post-hoc** in `past_base::go_past` only when `t_touch` is finite. |
| `TagContact` | `live.rs:14365–14383` + `tag_throw.rs`: `tag_distance < tag_reach_m` (`1.2 m`) once `t >= secured_at + catch_to_tag_s(current geometry)` | **Approximation** (center-to-runner distance + geometry-recalculated tag time) | `ControlSnap.tag_gates` records the exact check at control (`0.407–0.419 s` on the 8 failures), while later ticks recalculate using live positions. Does **not** prove 3D glove-to-body sweep contact. |
| `ChoiceTrace` (`options`, `runners`, `margin`, `p_out`, opt-in no-play `jog_in`/`clear_slide`/`wait_ready`/`run_on`) | `live/choice_trace.rs` + `live/holder.rs` (`capture_detailed`, event-ordered `PostControlBounds` for `possession == t_ctrl`) | **Player internal estimate** (separates holder `seen_goal` from runner `audit_intended`) | Excludes post-out movement (`c.t >= target_out_at`) from decisions about the retired runner while preserving `raw_first_action` for inspection (`54/11` vs. `260/230`), without altering default `capture` or gameplay. |
| Fielder & runner tracks | `PitchStep.viz.actors` (**~0.1 s** sampled centers plus final sample, `live.rs:16169–16189`; `viz.ball` recorded every `1/60 s` tick) | **Recorded body-center track** | Sparse (~0.1 s) center-of-mass trajectory only; no joints, footfalls, shoe boxes, torso facing, or sightline. Not used for control-instant measurements (replaced by `ControlSnap`). |
| Cover assignment (`Role::Cover(3)`) | Internal `live.rs:10405` (`[3B, SS, P]`) | **Internal only / inferred** | Not exported on `PitchStep` when no throw to 3B occurs. |

### Smallest Read-Only Changes to Expose Missing Facts

1. **Opt-in `capture_detailed` (`ControlSnap`, `RunnerTagGate`, `ThrowFlightSnap`, `RimContactSnap`, no-play actions) — DONE on this branch:** Captures exact pre-move receiver/ball state and control-instant `tag_throw.rs` gates at `GloveSecured` plus `jog_in`/`clear_slide`/`wait_ready`/`run_on` with zero overhead when disabled and zero change to default `choice_trace::capture`, gameplay, saves, or recordings.
2. **Export active `Role::Cover(1..=4)` in `choice_trace` or optional debug metadata:** Lets any study verify who broke to cover third even when the ball went elsewhere.
3. **Reuse shared physical body/slide/clearance primitives after PR #1133 (see [`third-base-physical-receiving.md`](third-base-physical-receiving.md) §5):** Cleat-to-bag contact intervals, back-foot lift time, 25 ms glove closure timestamps, stay-on-base runner slide/overslide events (including continuous shin contact), and runner-vs-fielder clearance.

---

## 6. Third-Base Research (Repository Footage, MLB Video, and Coaching Mechanics)

### Existing Repository Calibration & Footage References

- **[`docs/calibration/2026-12-08-double-plays.md`](2026-12-08-double-plays.md) (§13) & [`docs/reviews/2026-12-08-opus-pitcher-second-caution-review.md`](../reviews/2026-12-08-opus-pitcher-second-caution-review.md):** MLB 2024 1st-&-2nd `< 2`-out non-bunt pitcher first-throw benchmark (`n = 95`: `44% 1B / 52% 2B / 4% 3B / 0% Home`). Under that exact filter, our pitchers still throw to third **`44.7%`** in Official 600 (`35.8%` across 900) — **9–11× MLB's 4%** — driven by zero-interference `1-5-3` turns, effortless `+4.8–5.1 m/s` on-the-run catches, and `holder.rs`'s `1.10` third-base force weight.
- **[`docs/calibration/2026-12-26-carry-to-a-bag.md`](2026-12-26-carry-to-a-bag.md):** Carry braking vs. crossing (`carry_max_m = 8.0 m`).
- **[`docs/calibration/2026-12-26-first-then-second.md`](2026-12-26-first-then-second.md):** 16 MLB bag-touch-to-throw turns (median **0.45 s** from touching the bag to releasing the next throw).
- **[`docs/calibration/2026-12-27-past-the-base.md`](2026-12-27-past-the-base.md):** 38 MLB runner arrivals (including Fernando Tatis Jr. and CJ Abrams sliding into third), confirming runners decelerate and slide to **stay on third** rather than sprinting through it.
- **[`docs/calibration/2026-12-26-throw-on-the-run.md`](2026-12-26-throw-on-the-run.md):** 4 MLB barehand slow-roller pickups (`0.43–0.55 s`).
- **[`saved-plays/seed5593-play56-20261122-230332.toml`](../../saved-plays/seed5593-play56-20261122-230332.toml):** Existing saved third-base grounder sequence in the repository.

### MLB Video References (Verified Clip Pages & Camera Visibility)

*(Headless environment does not decode video frames directly, so internal frame timestamps are not fabricated; official clip durations, Statcast metadata, and camera-visibility limits are listed.)*

1. **Fielding near the line / recovering to step on third (`5-3` DP):**
   - **Kris Bryant stumbles and turns 5-3 DP** (07/26/2020, `0:16`, [MLB.com](https://www.mlb.com/video/kris-bryant-stumbles-turns-two)), **Chase Headley 5-3 DP** ([YouTube](https://www.youtube.com/watch?v=AhjPYPG5w_M)), **Miguel Sanó 5-3 DP** ([YouTube](https://www.youtube.com/watch?v=vEXCok0UmGo)). *Camera note:* High-home broadcast views show approach angle, recovery momentum, and `R2` closing from second, but obscure exact cleat-to-bag edge contact.
2. **Charging a slow roller and deciding against third:**
   - **Manny Machado's barehanded play** (07/02/2022, `0:28`, `67.3 mph EV`, `-46° LA`, [MLB.com](https://www.mlb.com/video/manny-machado-s-barehanded-play)), **Nolan Arenado's strong throw to first** (07/04/2016, `0:11`, [MLB.com](https://www.mlb.com/video/arenado-s-strong-throw-to-first-c893984383)). *Camera note:* Center-field / high-home views show the forward charge vector taking 3B 10–18 m away from third; side angles are needed for plant-and-release timing.
3. **Receiving a feed at third with a runner approaching from second:**
   - **Tigers 1-5-3 DP (pitcher Troy Melton to 3B to 1B)** (08/15/2026, `0:42`, `34.4 mph EV`, `-56° LA`, 0 out, [MLB.com](https://www.mlb.com/video/troy-melton-in-play-out-s-to-jake-rogers)), **Pirates 6-5-3 DP** (09/22/2018, `0:17`, [MLB.com](https://www.mlb.com/video/williams-yields-6-5-3-dp-in-5th-c2500005083)), **Javier Báez 6-5-4 DP** (09/06/2017, [MLB.com](https://www.mlb.com/video/baez-begins-a-6-5-4-double-play-c1816179783)). *Camera note:* Broadcast view shows throw flight and whether 3B leaves the bag, while low-third / high-first replays are required to prove cleat anchor, glove closure, and slide-lane contact.

### Written Coaching Mechanics (Why Third Base ≠ First Base)

From Perry Hill's *Infield System Manual* (`goldglovedefense.com`), ABCA Magazine, Mind Game Baseball, and Baseball Academy:
- **Foot choice & slide lane:** On a force feed, a right-handed 3B anchors his **left (glove-side) heel or arch on the inside (fair/home-side) corner** of third, leaving the **outer (2B / left-field) corner** open for the sliding runner. On a tag play (force removed), he sets slightly in front of the 2B edge to drop the glove onto the slide path.
- **Sightline:** Throws from `SS` keep `R2` in 3B's front field of view; throws from `P`, `C`, or `1B` put `R2` on 3B's right-shoulder blind side.
- **Throw across the diamond:** Clearing toward **fair territory** (inside step toward home/pitcher) keeps hips aligned to throw to 1B rather than drifting into foul ground.
- **Stay-on-base runner:** `R2` decelerates and slides to remain on third — never transplant the batter-runner's upright sprint through first.

---

## 7. Specific Plays Nathan Can Reopen in Three.js

From `threejs/`:
- **Exhibition (default launcher):** `npm run export -- <SEED> --inning <INNING> <top|bottom>` (or `--whole-game`).
- **Standard (`--average-players`):** `npm run export -- --average-players <SEED> --inning <INNING> <top|bottom>`.

| Category | Reopen Command | Seed / Play (Inning, Outs) | What Happens | Proven on `main` | Uncertain on `main` |
|---|---|---|---|---|---|
| **1a. Clean 3B Carry Force** | `npm run export -- 65 --inning 9 bottom` | **Exh Seed 65, Play 312** (B9, 2 out) | 3B gathers `6.01 m` out moving toward third (`+1.79 m/s`), carries across bag (`t = 3.205 s`), `R2` out (`+0.362 s`). | 68-tick carry choice, body center `< 0.60 m` (`0.566 m`) before `R2`. | Exact cleat touch, which foot, slide-lane clearance (`R2` slide `t_leave = 3.171 s`). |
| **1b. Clean SS → 3B Force Feed** | `npm run export -- 5 --inning 7 bottom` | **Exh Seed 5, Play 240** (B7, 1 out) | SS skips `-0.028 s` 2B option, feeds set 3B (`d3 = 0.00 m`, `0.24 m/s`), `R2` out (`+0.362 s`). | SS choice table, release, 3B center on bag, `GloveSecured` + `BaseTouched` at `3.426 s`. | Ball secured `1.52 m` from bag while 3B center is `0.00 m` (radial reach proxy, no 25 ms closure). |
| **2a. Pulled-Off SS → 3B Feed (Tag Lockout)** | `npm run export -- --average-players 260 --inning 7 bottom` | **Std Seed 260, Play 230** (B7, 1 out) | SS throws offline (`1.19 m`); 3B pulled `1.02 m` off bag (`-0.97 m/s`), catches `133 ms` before `R2` (`tag_d = 0.81 m`), immediately jogs toward mound on `tick[0]`. | `d3 = 1.02 m`, `v_to3 = -0.97 m/s`, `tgt = MOUND` on `tick[0]`, `tag_ready` `+286 ms` late, `R2` safe. | Whether anchored cleat could reach `1.19 m` or quick tag sweep could reach `R2` in `< 133 ms`. |
| **2b. Pulled-Off 1B → 3B Feed (Ball 78 cm from Bag)** | `npm run export -- --average-players 174 --inning 3 top` | **Std Seed 174, Play 59** (T3, 0 out) | 1B throws `0.78 m` from bag center; 3B pulled to `1.31 m` (`-0.16 m/s`), catches `350 ms` before `R2`, immediately jogs toward mound on `tick[0]`. | `d3 = 1.31 m`, `dball3 = 0.78 m`, `dt_avail = 350 ms`, `tgt = MOUND` on `tick[0]`. | Whether anchored back cleat (`dball3 = 0.78 m`) or 1-step foot return in `350 ms` beats `R2`. |
| **2c. Successful Off-Bag P → 3B Catch on the Run** | `npm run export -- --average-players 67 --inning 3 bottom` | **Std Seed 67, Play 93** (B3, 1 out) | P feeds straight over third; 3B sprints in at `+4.88 m/s`, catches `0.72 m` short, crosses `0.60 m` **33 ms later**, turns **1-5-3 DP**. | Approach `+4.88 m/s`, `carry:3B` kept `tgt = 3B_BAG`, `BaseTouched` `+33 ms`, 1-5-3 DP. | Exact stride footfall timing on the corner and throw alignment across diamond. |
| **2d. Pulled-Off Receiver Who *Did* Return (Std Set 2)** | `npm run export -- --average-players 1000003166 --inning 7 top` | **Std Set 2 Seed 1000003166, Play 214** (T7, 1 out) | P feeds third; 3B pulled off to pre-move `0.800 m` (`-2.13 m/s`), has enough margin (`+0.465 s`) so `carry:3B` clears `0.30`, returns to touch 3B `517 ms` later (`Force` out). | `d3 = 0.800 m`, `v_to3 = -2.13 m/s`, `pulled = true`, `touch3 = ctrl + 0.517 s`, `Force` out. | Real footwork and braking/re-acceleration geometry vs. `carry_step`. |
| **3a. Difficult Plant-and-Reverse Return** | `npm run export -- 83 --inning 5 bottom` | **Exh Seed 83, Play 133** (B5, 0 out) | 3B gathers `9.85 m` out moving away (`-2.26 m/s`), plants, reverses, beats `R2` (`+0.660 s`). | Gather velocity away, 128-tick carry, center `< 0.60 m` at `3.196 s`. | Real footing/deceleration from `-2.26 m/s` and slide-lane clearance. |
| **3b. Pickup Near Third and Wild Throw** | `npm run export -- --average-players 16 --inning 6 top` | **Std Seed 16, Play 154** (T6, 1 out) | At pickup the ball is `0.61 m` from third. The third baseman is `0.84 m` away, moving at `6.71 m/s` with `+3.09 m/s` toward third. He throws wide of first. | No third-base touch by the fielder. He secures the ball at `2.531 s` and releases at `3.431 s`. | Whether a cleat reached the bag during the pickup or the next step. |
| **4. Decisions to Go Elsewhere** | `npm run export -- 29 --inning 3 bottom` & `npm run export -- 26 --inning 6 top` | **Exh 29/61** (B3, 0 out) & **Exh 26/136** (T6, 1 out) | `29/61`: 3B charges slow roller `17.67 m` out, rejects `-1.754 s` SS cover, throws to 1B. `26/136`: SS passes up `+1.646 s` at 3B for a 6-4-3 DP. | Explicit `choice_trace` comparisons in both plays. | Barehand pickup physics (`29/61`); 2B pivot timing (`26/136`). |
| **5. Force Removed → Tag Required** | `npm run export -- --average-players 30 --inning 5 top` | **Std Seed 30, Play 165** (T5, 0 out) | SS steps on 2B first (`Force` on `R1`), throws to 3B (`force = false`); 3B catches with his center on the bag (`0.000 m`) and the ball `0.38 m` from the center, gets no force out, tags sliding `R2` out (`OutKind::Tag`). | `force = false` in `choice_trace`, no erroneous force out, `TagContact` → `OutKind::Tag`. | Exact 3D tag sweep geometry onto slide. |

---

## 8. Focused Tests (Parity, Invariants, Classification & Physical Model)

[`sim/crates/bb_game/tests/third_base_force.rs`](../../sim/crates/bb_game/tests/third_base_force.rs) runs **17 focused tests** (`6` live behavior/parity tests finding plays dynamically with zero hardcoded seed/play expectations per `AGENTS.md` rule 9, plus `11` unit tests directly exercising [`classify.rs`](../../sim/crates/bb_game/examples/third_base_force/classify.rs) and [`third_base_physical/model.rs`](../../sim/crates/bb_game/examples/third_base_physical/model.rs)):

1. `observing_third_base_forces_leaves_standard_games_unchanged` — Byte-for-byte identical `digest` and `log` between `record=false` and `record=true` + `choice_trace::capture` across standard games containing carries, feeds, and decisions elsewhere.
2. `observing_third_base_forces_leaves_exhibition_games_unchanged` — Same parity assertion on exhibition games (`exhibition(seed)`).
3. `third_base_force_calls_match_recorded_facts_and_force_status` — Verifies choice trace structural consistency, matching `BaseTouched`/`TagContact` fact for every `OutKind::Force` on `R2`, and zero force outs credited after a trailing runner is already retired.
4. `third_base_study_is_repeatable_for_same_seed` — Verifies deterministic `digest`, `log`, and observed summaries across repeated runs.
5. `capture_with_no_play_reproduces_jog_in_without_changing_game_or_default_capture` — Verifies that opt-in `choice_trace::capture_with_no_play` leaves game `digest` and `log` byte-for-byte identical, keeps default `choice_trace::capture` completely free of no-play actions, and reproducibly captures `jog_in` / `wait_ready` / `clear_slide` / `run_on` records on live games.
6. `capture_detailed_matches_choice_from_and_preserves_parity_and_default_capture` — Verifies that opt-in `choice_trace::capture_detailed` leaves game `digest` and `log` byte-for-byte identical, leaves ordinary `choice_trace::capture` completely unchanged, records exact pre-move `ControlSnap` matching `Choice.from` (`<= 1e-6 m`) with control-instant `tag_throw.rs` `RunnerTagGate` entries and `ThrowFlightSnap` trajectories, and confirms live same-tick force-outs never classify post-out `jog_in` as abandoned.
7. `classify_third_rejection_preserves_missing_estimate_and_dp_cutoff` — Exercises `classify_third_rejection`, `best_third_option`, `chosen_option`, and `ThirdRejectionReason::as_str`, proving `p_out: None` and `NaN` map to `MissingEstimate` (never `BelowGate`) and verifying the unified `DP_SECOND_OUT_MIN_P = 0.30` cutoff (`0.29` → `LostToHigherValue`, `0.31` → `LostToDoublePlay`).
8. `classify_feed_reception_handles_planned_receiver_who_never_gets_ball` — Exercises `classify_feed_reception` for an unrecovered wild throw (`None`), an errant throw backed up by `LF` far from third, a different fielder catching at third (`SS` instead of planned `3B`), and a clean planned reception.
9. `classify_holder_decisions_tracks_changed_decision_after_catch` — Exercises `classify_holder_decisions` for an abandoned 3B carry switched to a 2B throw (without touching 3rd), a completed 5-3 DP carry-then-throw (touching 3rd), an SS carry-to-2B switched to throw-to-3B, an abandoned carry to `jog_in`, and an unchanged direct feed.
10. `cli_seed_matches_bb_cli_standard_second_set` — Verifies `cli_first_seed(0) == 0` and `cli_first_seed(1000) == 1_000_003_000`.
11. `classify_feed_category_separates_genuine_force_non_force_and_outfield` — Verifies `GenuineInfieldForce`, `NonForceInfield`, and `Outfield` separation.
12. `classify_pitcher_mlb_throw_enforces_exact_95_throw_eligibility` — Verifies exact MLB 2024 95-throw pitcher filter (`1B & 2B`, `< 2` outs, non-bunts, actual pitcher throws to 1B/2B/3B/Home, excluding 2 outs, bunts, non-pitchers, and no-throws).
13. `classify_receiver_post_control_detects_abandoned_jog_in_vs_carry_return` — Verifies event-ordered same-possession `PostControlBounds` across every order: genuine abandonment (`260/230` order), same-tick force out before `holder_options` (`54/11` order: `abandoned_to_jog_in = false`, `retired_before_choice = true`, `raw_first_action = Some("jog_in")` preserved), same-tick runner arrival (inclusive), same-tick throw release (inclusive), active carry with post-out `run_on`/`jog_in` excluded, temporary `jog_in` then carry return, and ignored different possessions.
14. `classify_runner_fate_and_slide_timing_enforce_runner_base_attribution` — Verifies `classify_runner_fate_3b` (`ForcedOut3B`, `TaggedOut3B`, `OutOtherBase`, `SafeReached3BOrBeyond`, `NoRetirementNo3BTouch`) and `classify_slide_timing_at_control` (`NoSlide`, `StartsAfterControl`, `StrictlySpanningControl`, `TruncatedAtControlOutNoTouch`, `EndedBeforeControl`).
15. `classify_throw_zone_aligned_matches_first_base_rules` — Verifies line-for-line alignment with `52906c1:sim/crates/bb_cli/src/game_lab/first_base.rs:16-67` (`OnTarget`, `LowBounce`, `High`, `Wide`, `Beyond`).
16. `third_base_physical_model_separates_feasible_borderline_impossible_and_overslide` — Exercises `third_base_physical::model` across throw classification, sightline angles, off-bag return estimates (approaching vs. moving away vs. wild vs. missing `R2` arrival, plus `ball_dist_from_bag_footprint_m == 0.0` inside the bag square), feet-first/head-first slides (clean, too-early short, late overslide/pop-off), and static 2D slide-lane corridor occupancy.
17. `gather_motion_uses_the_fielder_even_when_the_ball_is_past_the_bag` — The fielder is one meter from the bag, moving toward it. The ball is beyond the bag. Check identity, time, position, horizontal speed and direction, including the zero-distance case.

**Gather correction.** The new regression test, ten existing unit tests and the detailed-capture parity test passed locally.

**Original study test results (61 passed, 0 failed, 0 ignored)**
- `cargo test --locked -p bb_game --test third_base_force`: `16 passed; 0 failed; 0 ignored`
- `cargo test --locked -p bb_game --test determinism`: `6 passed; 0 failed; 0 ignored`
- `cargo test --locked -p bb_game --test throw_choices`: `39 passed; 0 failed; 0 ignored`
- `cargo clippy --locked --no-deps -p bb_game --example third_base_force --example third_base_physical --test third_base_force`: `0` warnings across all new/modified files; `rustfmt --edition 2024 --check` passed cleanly.

---

## 9. Recommendation & Next Physical Phase at Third Base

*(Full physical receiving study, historical `5bf2e06` probe notes, stay-on-base sliding mechanics, and the 6 shared design & ownership points aligned with Codex's 2B/3B coordination proposal live in [`docs/calibration/third-base-physical-receiving.md`](third-base-physical-receiving.md). Physical gameplay implementation waits until the shared body/slide/clearance primitives land after PR #1133.)*

### Start with **Infield Force Feeds to Third (`SS -> 3B` and `P -> 3B`) From Throw Release**

The 3-SS vs. 5-P comparison makes the smallest, highest-leverage physical entry point unmistakable: **a third baseman receiving an infield force feed (`SS -> 3B` and `P -> 3B`) starting at throw release**, leaving ground-ball fielding and 3B carries for Case #2.

#### Why This Is the Smallest Complete Physical Slice

1. **Zero coupling to unbuilt ground-ball fielding/gather physics:** Starting at throw release lets third base share the exact same physical body, fixed bone lengths, joint limits, 25 ms glove closure, rim deflection, and cleat-to-bag contact primitives proven at first base — without building a parallel skeleton or blocking on ground-ball gather/plant-and-reverse physics.
2. **Directly resolves the exact two regimes we measured:**
   - **On-the-run approach (`P -> 3B`):** 3B sprinting in at `+5 m/s` catches short of the bag and must physically land a stride cleat on the inside corner of third before `R2`'s slide arrives (and optionally plant to turn a `1-5-3` DP).
   - **Offline feed / corner anchor vs. pull-off (`SS -> 3B`, plus `1B/C -> 3B`):** Instead of a `0.60 m` hip-center cutoff that turns a `78–87 cm` throw (`174/59`, bunt `1177/128`) into an instant jog to the mound, the physical receiver either keeps his trailing left cleat anchored on the inside corner within joint/balance limits, or lifts the cleat, completes 25 ms closure, and physically chooses between stepping a cleat back onto third and applying a quick glove tag (removing the blind `0.419 s` tag lockout when `R2` is already `0.78–0.81 m` away on `260/230` and `1085/214`).
3. **Exercises the exact shared capability first base does not have:** **stay-on-base sliding arrival** (`R2`'s sliding lead foot/hand reaching the outer corner of third vs. 3B's inside-corner cleat and slide-lane clearance — a shared primitive directly reusable at second base too).
4. **Directly unlocks Case #2 (3B carries):** Once stride-cleat bag contact, slide-lane clearance, and follow-on throw footwork are proven on `P -> 3B` and `SS -> 3B` feeds, applying them to a third baseman carrying to third (`83/133`, `16/154`) needs only the gather-to-carry handoff.

#### Demonstrating Both a Success and Physically Possible Failures (D28)

1. **Successes:**
   - *Anchored corner stretch (`SS -> 3B`):* 3B anchors his left cleat on the inside corner (outer lane clear), stretches within fixed bone limits to an offline feed (`~0.8–1.0 m`), completes 25 ms glove closure while maintaining cleat contact (`t_cleat_on_bag <= t_control < t_runner_slide_touch`) with zero torso/leg overlap.
   - *On-the-run catch (`P -> 3B`):* 3B catches in stride `0.7–0.9 m` short of third at `~5 m/s` and lands his stride cleat on the inside corner before `R2` reaches third.
2. **Physically Possible Failures (emerging from throw dispersion, timing, and body limits — never scripted):**
   - *Pulled cleat + late return:* A wide throw (`1.1–1.4 m`) pulls 3B's cleat off the corner before `t_control`; he secures the ball cleanly and lunges back (or sweeps a tag), and `R2`'s sliding foot touches the outer edge before 3B's cleat re-establishes contact or glove reaches `R2` (`Safe`).
   - *Glove-rim deflection + live continuation:* A low/wide feed clips the glove rim (`RIM`), deflecting past third so `LF` backs it up and `R2` tries to score (Principle 2, like `1000003049/91`).
   - *Late on-the-run stride:* On a hard comebacker where 3B started deeper, he secures the throw cleanly in stride `0.8 m` short of third, but his first cleat contact lands `30 ms` *after* `R2`'s slide touches the outer corner (`Safe`).
