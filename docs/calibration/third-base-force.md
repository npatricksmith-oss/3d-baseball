# Third-Base Force Study — Runners on First and Second (No Runner on Third)

- **Date:** 2027-01-01
- **Branch / Base commit:** `agy/third-base-force` from `origin/main` at `3bdbf7d` (read-only with respect to gameplay, rules, movement, saves, and Three.js)
- **Diagnostic tool:** [`sim/crates/bb_game/examples/third_base_force.rs`](../../sim/crates/bb_game/examples/third_base_force.rs)
- **Parity / behavior tests:** [`sim/crates/bb_game/tests/third_base_force.rs`](../../sim/crates/bb_game/tests/third_base_force.rs)
- **Related work (read-only reference):** First base live physical receiving (`codex/first-base-live-comparison`, draft PR #1133; [`docs/first-base.md`](../first-base.md), [`docs/calibration/2027-01-01-first-base-receiving.md`](2027-01-01-first-base-receiving.md)); second base force study (draft PR #1134).

---

## Executive Summary (Plain Words First)

When a fair ground ball is hit with runners on first and second and nobody on third, the runner from second (`R2`) is initially forced to third base. Across **600 standard games** (`seeds 0..299` and `1000..1299`, 167,094 pitches) there were **1,348 eligible fair ground balls** (with 475 bases-loaded grounders counted and kept separate), plus **158 eligible plays across 100 verified exhibition games** (`seeds 0..99`, 100/100 byte-for-byte parity verified).

Here is how third base works on `main` today:

1. **The defense goes to third on the initial play about 8% of the time on infield force plays** (47 third-baseman carries = 3.5%, plus 60 infield force feeds = 4.5%; another 25 outfield throws and 1 deep-shortstop throw to third were non-force tag attempts on `R1` advancing first-to-third after `R2` was already past third or scored). On the remaining **90.1%** (1,215 plays), the defense went elsewhere — mostly because the third-base force was genuinely too late (856 plays failed the `p_out > 0.30` gate), or because a double play through second base beat the single force at third (75 plays).
2. **Third-baseman carries look artificially clean (45/47 force outs, 0 late touches, 2 abandoned for 5-4-3 DPs)** because the player's carry-time estimate uses the exact same braking/running law and `0.60 m` hip-center touch radius as execution (median estimate error `-0.003 s`). Only **3 of 47 carries** required planting and reversing direction; in the other 44, the third baseman's momentum was already taking him toward third. Meanwhile, a third baseman fielding **61 cm** from third at `7.1 m/s` (`seed 16, play 154`) missed the `0.60 m` center cutoff by 1 cm, slid 5+ meters past the bag during `0.90 s` of gather settle, and could not reach back with a foot.
3. **Infield force feeds to third expose a clear, physical-shaped failure mode (52/60 outs = 86.7%, 8 safe = 13.3%).** On **all 8 failed infield force feeds**, the third baseman actually caught the ball **133 to 400 ms before `R2` touched third**, between `0.77 m` and `3.21 m` off the bag (6 pulled off the bag). Yet **0 of 6 pulled-off receivers ever stepped back to touch third or tagged `R2`**. Why? On `main`, the height-aware bag-stretch planner (`first_base_read`) only runs at first base, `BaseTouched` checks hip center (`< 0.60 m`) rather than a cleat on a corner of the bag, and once `carry_run` estimates a center-to-bag return will miss `p_out > 0.30`, the holder logic overwrites the receiver's step-to-bag target with the pitcher's mound.
4. **The rules engine handles force removal properly.** Across 600 games, 5 plays retired the trailing runner at second first and then made a play on `R2` at third (or between second and third). In all 5, the choice code switched `force` to `false`, standing on third did not produce a bogus force out, and `R2` was retired only by `TagContact` (`OutKind::Tag`).
5. **What we cannot prove yet on `main`:** None of the live third-base plays on `main` prove where a cleat touched the bag, whether a receiver's back foot stayed anchored while stretching, how long glove closure took, whether the fielder left a legal slide lane for a runner trying to *stay* on third, or whether the fielder could see the runner approaching. All of PR #1133's live physical body code (`body/geometry.rs`, `body/locomotion.rs`, `body/receiver.rs`, 25 ms glove closure, shoe-to-bag touch) is still only on `codex/first-base-live-comparison` and only runs on bases-empty throws to first.
6. **Recommendation for the first physical case at third:** Start with **infield force feeds to third base (starting with `SS -> 3B` and `P -> 3B`)** — reusing PR #1133's shared physical receiving and shoe-to-bag primitives, and adding the third-base-specific mechanics first base never needed: a **stay-on-base sliding runner**, **receiving corner / slide-lane footwork**, **catching on the run into the bag**, and **pulled-off return vs. sweep tag**. Once cleat contact and momentum-across-the-bag are working there, physical 3B carries (and plant-and-reverse returns) become the direct next milestone.

---

## 1. What Is on `main` vs. PR #1133 (`codex/first-base-live-comparison`)

Before running the study, we inspected `main` (`3bdbf7d`) and `codex/first-base-live-comparison` separately so no first-base-only capability is mistaken for existing `main` behavior:

| Capability | `main` (`3bdbf7d`) | `codex/first-base-live-comparison` (PR #1133) |
|---|---|---|
| Live physical body geometry, fixed bone lengths, joint limits (`body/geometry.rs`, `body/locomotion.rs`, `body/receiver.rs`) | Not present (`src/body/` only has `balance.rs` and `running.rs` from Phases 1–4 drills) | Present, optional mode scoped to the first direct throw to 1B on fair grounders with bases empty |
| 3D glove opening + 25 ms pocket closure + rim deflection | Radial `REACH` / `RECEIVE_REACH` (`1.5 m`) or bag-stretch (`up to 2.1 m`) + Gaussian `POCKET`/`RIM` check (`live.rs:10769–11143`) | Present for the optional 1B receiving case |
| Cleat/shoe contact with bag surface vs. center distance | **Center-distance check only**: `(base_pos(b) - fd.pos).norm() < BAG_TOUCH_M` (`0.60 m`, `live.rs:14333`) | Cleat-to-bag touch and off-bag return at 1B (`live/first_base_touch.rs`) |
| Runner bag touch | **1D basepath coordinate**: `r.s >= 3 * 27.432 m` (`live.rs:13591`), with `RunnerSlide` timestamps computed on the 1D track | Same on bases 2–4; physical 1B race/torso overlap check at 1B |
| Height-aware bag-stretch/jump read (`bag_throw.rs`) | **`first_base_read()` only runs when `to_base == 1`** (`bag_throw.rs:84–102`); third base (`to_base == 3`) falls back to the generic `BAG_REACH_FRAC * RECEIVE_REACH` (`1.35 m`) check (`live.rs:11546–11560`) | Same at 3B; physical receiver at 1B |
| Cover priority for third base (`live.rs:10405`, `cover_after_chasers`) | `[3B, SS, P]` (indices `[4, 5, 0]`) | Same |
| Out weights & DP turn at third (`live.rs:3675–3684`, `holder.rs:374, 421`) | 0/1 out: `1B = [0.681, 0.738]`, `2B = 1.0`, `3B = 1.1`; 2 out: all forces `1.0`. `two_out_base` only compares 1B vs 2B. `sliding_into_second` only applies slide delay when `base == 2` (`0.0 s` slide delay on 5-3 carries). | Same |
| Recording parity & choice trace | `Game::step_pitch` with `record: true` + `choice_trace::capture` exposes `PitchStep.facts`, `rules_events`, `calls`, `viz`, `credits`, `ruling`, `choice_trace`, and `60 Hz` actor tracks. | Same plus optional 1B live physical comparison mode |

---

## 2. Reproducible Commands, Sample Sizes, and Exclusions

### Exact Commands

Run from `sim/` on branch `agy/third-base-force` (base `origin/main` `3bdbf7d`):

```bash
# Build release binary
cargo build --release --locked -p bb_game --example third_base_force

# Standard 300-game set A (seeds 0..299, average players, matches three_replay --average-players)
./target/release/examples/third_base_force --games 300 --seed 0 --threads 4 --jsonl /tmp/std_0.jsonl

# Standard 300-game set B (seeds 1000..1299, average players)
./target/release/examples/third_base_force --games 300 --seed 1000 --threads 4 --jsonl /tmp/std_1000.jsonl

# Exhibition 100-game set with full observation-parity verification (seeds 0..99, matches default three_replay)
./target/release/examples/third_base_force --exhibition --games 100 --seed 0 --threads 4 --verify --jsonl /tmp/exh_0.jsonl

# Inspect any individual play in full detail
./target/release/examples/third_base_force --exhibition --inspect 65 312
./target/release/examples/third_base_force --inspect 174 59

# Focused parity & behavior tests (4 tests)
cargo test --locked -p bb_game --test third_base_force
```

### Eligibility Criteria & Exclusion Counts

Eligible plays are counted **before** filtering by what the defense chose:

- **Fair ground ball:** `BatContact` present; `FairFoulDecided { fair: true }`; not an infield fly (`InfieldFlyCalled`); not a caught air out (`BallTouched(Ground)` before any `GloveSecured` and not a HR/GRD before ground); launch angle `< 10.0°` (matching the existing fair ground-ball threshold).
- **Runners at delivery (`Game::bases()` before `step_pitch`):** runners on **1B and 2B, and nobody on 3B** (`[Some(_), Some(_), None]`).
- **Bases-loaded plays** (`[Some(_), Some(_), Some(_)]`) are counted and kept strictly separate because the force at home changes the defense's value table and throw decisions.

| Stage / Category | Std Set A (`0..299`) | Std Set B (`1000..1299`) | **Combined 600 Std Games** | **100 Exhibition Games (`0..99`, `--verify`)** |
|---|---:|---:|---:|---:|
| Games simulated | 300 | 300 | **600** | **100** (100/100 verified parity) |
| Total pitches | 84,146 | 82,948 | **167,094** | **27,308** |
| Excl. no batted ball | 57,538 | 56,713 | 114,251 | 18,433 |
| Excl. foul balls | 10,857 | 10,464 | 21,321 | 3,796 |
| Excl. infield fly | 36 | 40 | 76 | 7 |
| Excl. caught air out | 4,400 | 4,343 | 8,743 | 1,371 |
| Excl. HR / GRD before ground | 600 | 612 | 1,212 | 223 |
| Excl. never grounded before secure | 6 | 2 | 8 | 0 |
| Excl. fair grounded with launch ≥ 10° | 2,302 | 2,399 | 4,701 | 748 |
| **All fair ground balls (launch < 10°)** | **8,407** | **8,375** | **16,782** | **2,730** |
| — Bases empty | 4,535 | 4,515 | 9,050 | 1,599 |
| — 1B only | 1,675 | 1,616 | 3,291 | 529 |
| — 2B only | 673 | 744 | 1,417 | 221 |
| — 3B only | 172 | 148 | 320 | 42 |
| — 1B & 3B | 248 | 267 | 515 | 78 |
| — 2B & 3B | 168 | 198 | 366 | 45 |
| — **Bases loaded (kept separate)** | **241** | **234** | **475** | **58** |
| — **Eligible: 1B & 2B, no 3B** | **695** | **653** | **1,348** | **158** |
| Eligible swings / bunts | 675 / 20 | 626 / 27 | **1,301 / 47** | **154 / 4** |
| Eligible by outs at delivery (`0 / 1 / 2`) | `128 / 234 / 333` | `158 / 236 / 259` | **`286 / 470 / 592`** | **`33 / 50 / 75`** |
| First secured by infield (1–6) / outfield (7–9) | `543 / 152` | `510 / 143` | **`1,053 (78.1%) / 295 (21.9%)`** | **`115 (72.8%) / 43 (27.2%)`** |

---

## 3. Three-Group Breakdown (Carries, Feeds, and Going Elsewhere)

### Top-Level Split (All Eligible Plays)

| Initial Defense Group | 600 Std Games (`n = 1,348`) | Share | 100 Exh Games (`n = 158`) | Share |
|---|---:|---:|---:|---:|
| **Group 1 — 3B fields and carries to third** | **47** | **3.5%** | **3** | **1.9%** |
| **Group 2 — Teammate feeds third (all)** | **86** | **6.4%** | **6** | **3.8%** |
| — *Infield force feeds on `R2` (`force = true`)* | *60* | *4.5%* | *3* | *1.9%* |
| — *Infield non-force feed on `R1` (`seed 91/45`, SS deep in CF)* | *1* | *0.1%* | *0* | *0.0%* |
| — *Outfield non-force feeds on `R1` (`LF/CF/RF`, `force = false`)* | *25* | *1.9%* | *3* | *1.9%* |
| **Group 3 — Defense goes elsewhere** | **1,215** | **90.1%** | **149** | **94.3%** |

**Effect of outs at delivery (600 standard games):**

| Outs at Delivery | Eligible Plays | Group 1 (3B Carry) | Group 2 (Infield Feed) | Group 2 (Outfield Feed) | Total Infield Attempts at 3B |
|---|---:|---:|---:|---:|---:|
| **0 out** | 286 | 12 (4.2%) | 28 (9.8%) | 3 (1.0%) | **40 (14.0%)** |
| **1 out** | 470 | 25 (5.3%) | 29 (6.2%) | 10 (2.1%) | **54 (11.5%)** |
| **2 out** | 592 | 10 (1.7%) | 4 (0.7%)* | 12 (2.0%) | **14 (2.4%)** |

*\*Includes the 1 non-force SS-from-CF throw on `R1` (`seed 91, play 45`); only 3 true infield force feeds occurred with 2 outs.*

The sharp drop at 2 outs (14.0% / 11.5% down to 2.4%) comes directly from `live.rs:3675–3684` and `holder.rs:496`: with 0 or 1 out, the third-base force carries a `1.10` weight (above `1.00` at 2B and `0.681–0.738` at 1B); with 2 outs, all force weights collapse to `1.00` and `two_out_base` steers routine plays to 1B/2B.

---

### Group 1 — Third Baseman Fields and Carries to Third (`n = 47` in 600 Std Games; `n = 3` in 100 Exh Games)

All 47 carries occurred on swings (0 on bunts).

| Metric | 600 Std Games (`n = 47`) | 100 Exh Games (`n = 3`) |
|---|---|---|
| **Outcomes** | **45 force outs (95.7%)**, 0 late touches, **2 abandoned carries** | **3 force outs (100%)**, 0 late, 0 abandoned |
| **Double plays** | **22 total** (20 were 5-3 DPs after touching 3rd; 2 were 5-4-3 DPs after abandoning carry) | 0 |
| **Gather distance to 3B** | min `2.77 m`, p25 `5.78 m`, **med `7.16 m`**, p75 `9.15 m`, max `10.99 m` | `5.62 m`, `10.03 m`, `11.08 m` |
| **Momentum at gather** | **44 moving toward third**, **3 moving away (`plant & reverse`)**, 0 stationary/lateral | **2 toward third**, **1 moving away (`seed 83/133`)** |
| **Crossed the bag (> 1.5 m/s after touch)** | **44 of 45 completed carries** (97.8%) | **3 of 3** (100%) |
| **Instant on-bag touch (at gather)** | **0** | **0** |
| **Holder estimated margin (`choice_trace`)** | min `+0.110 s`, p25 `+0.461 s`, **med `+0.625 s`**, p75 `+0.788 s`, max `+1.338 s` | `+0.282 s`, `+0.435 s`, `+0.618 s` |
| **Actual call margin (`r2_out_call`)** | min `+0.162 s`, p25 `+0.461 s`, **med `+0.621 s`**, p75 `+0.769 s`, max `+1.315 s` | `+0.362 s`, `+0.660 s`, `+0.760 s` |
| **Actual − Estimated margin (`n = 45`)** | med **`-0.003 s`** (min `-0.087 s`, max `+0.430 s`) | — |

**Key findings in Group 1:**

1. **Zero late carries and near-zero estimation error (`-0.003 s` median):** Because `holder.rs::carry_run` simulates the exact same `carry_step` deceleration/acceleration law and `BAG_TOUCH_M = 0.60 m` center radius that `live.rs` uses to execute the carry, the third baseman almost never misjudges his own run to third once `p_out > 0.30`. Under physical locomotion (variable footing, cleat placement, planting from a glove-side lunge), carry margins will have real variance and physically possible late touches.
2. **Almost no plant-and-reverse carries (3 of 47):** Only `seed 25/95` (`10.10 m`, `v_toward = -2.25 m/s`, force out), `seed 141/269` (`5.94 m`, `-0.30 m/s`, abandoned for 5-4-3 DP), and `seed 1058/43` (`6.90 m`, `-2.13 m/s`, abandoned for 5-4-3 DP) in the 600-game sample — plus `seed 83/133` (`10.03 m`, `-2.67 m/s`, force out) in the 100-game exhibition sample — started moving away from third.
3. **Why both abandoned carries (`141/269`, `1058/43`) happened:** In `seed 141 play 269`, 3B gathered at `t = 1.095 s` while the batter was still leaving the box (`s = -0.08 m`, `seen_goal = 0` vs `audit_intended = 1`). Because 3B could not yet see the batter running to first, `throw:2B` had `p2 = None` (`val = 1.000`), so `carry:3B` (`val = 1.100`) won for 3 ticks. Half a second later (`t = 1.595 s`), once the batter was visibly running (`seen_goal = 1`), `throw:2B` jumped to `val = 1.900` (`p2 = 1.000`), and 3B aborted his carry and threw to second for a clean 5-4-3 double play. This is honest D28 perception at work.
4. **The 61 cm near-miss (`seed 16 play 154`) and 7 baseline tag force outs:** Across 600 games, 3B fielded within `2.5 m` of third only 6 times — and **0 of those 6** became a `Group 1` carry! In `seed 16 play 154`, 3B gathered **0.61 m** from bag center at `7.09 m/s` — **1 cm outside `BAG_TOUCH_M = 0.60 m`** — then spent `0.900 s` decelerating 5+ meters past the bag before `step_holder` let him choose, forcing a wild throw into the right-field wall. Meanwhile, on **7 Group 3 plays** (`50/154`, `94/223`, `219/107`, `230/256`, `294/78`, `1021/14`, `1152/80`), 3B fielded near the runner's path (`1.97–13.06 m` from 3B) and emitted `TagContact` on the forced `R2` before any `choice_trace` ran (scored as `OutKind::Force` under OBR 5.09(b)(6)), turning **6 tag-and-throw double plays** to 1B/2B.
5. **No slide-avoidance penalty on 5-3 DPs (`20` plays):** `holder.rs:374, 421` (`sliding_into_second`) only adds slide-avoidance time when `option.base == 2`, so a third baseman carrying across third and throwing to first is modeled as completely unbothered by `R2` sliding into third.

---

### Group 2 — Teammate Feeds Third (`n = 86` in 600 Std Games; `n = 6` in 100 Exh Games)

Separating **infield force feeds on `R2`** from **outfield / deep non-force throws on `R1`** is essential; lumping them hides the real force conversion rate:

| Metric | Infield Force Feeds on `R2` (600 Std, `n = 60`) | Infield Non-Force (`91/45`, SS deep CF, `n = 1`) | Outfield Non-Force Feeds on `R1` (600 Std, `n = 25`) | Exhibition Infield Force Feeds (100 Exh, `n = 3`) |
|---|---|---|---|---|
| **Throwers** | **SS 28, P 12, 1B 9, C 7, 2B 4** | SS 1 | LF 15, CF 8, RF 2 | SS 2, 1B 1 |
| **Who covered 3B** | **3B: 60 / 60 (100%)** | 3B: 1 | SS: 15, 3B: 10 | **3B: 3 / 3 (100%)** |
| **Force outs on `R2`** | **52 / 60 (86.7%)** | 0 (R2 scored) | 0 (R2 scored on 24/25) | **3 / 3 (100%)** |
| **Safe / late at 3B** | **8 / 60 (13.3%)** | 1 | 24 (plus 1 missed throw) | 0 |
| **Missed / dropped throws (`control_s = None`)** | **0** | 0 | 1 (`seed 1216/119`, CF throwing error, 2 runs score) | 0 |
| **LF backed up throw** | 0 | 0 | 0 | 0 |
| **Double plays completed** | **7** (1-5-3 / 6-5-3 / etc.) | 0 | 0 | 0 |
| **Receiver state at control (`BAG_TOUCH_M = 0.60 m`, `BAG_SET_MPS = 1.0 m/s`)** | Set on bag: **29** · Moving on bag: **18** · **Off bag (> 0.60 m): 13** | Off bag: 1 (`3.01 m`) | Set: 15 · Moving: 2 · Off bag: 7 · Miss: 1 | Set: 2 · Moving: 1 · Off bag: 0 |
| **Pulled off bag (`d_ctrl > d_rel` & `d_ctrl > 0.60 m`)** | **6 (0 of 6 returned to touch 3B!)** | 1 (0 returned) | 6 (0 returned) | 0 |
| **Thrower estimated margin** | min `+0.007 s`, p25 `+0.236 s`, **med `+0.245 s`**, p75 `+0.286 s`, max `+1.077 s` | `+0.275 s` | med `+1.234 s` (min `-0.045 s`, max `+1.801 s`) | `+0.243 s`, `+0.243 s`, `+0.337 s` |
| **Actual call margin (outs only)** | min `+0.147 s`, p25 `+0.290 s`, **med `+0.348 s`**, p75 `+0.561 s`, max `+1.201 s` | — | — | `+0.324 s`, `+0.362 s`, `+0.627 s` |

#### The Critical Finding in Group 2: All 8 Failed Infield Force Feeds

Every single one of the **8 failed infield force feeds** in 600 games had the exact same signature — **3B caught the throw 133 to 400 ms BEFORE `R2` reached third**, off the `0.60 m` hip-center circle, and **never touched third base or tagged `R2`**:

| Seed / Play | Outs | Feed | Est. Margin | `t_control` | `R2` Touch 3B | Control Before `R2` | 3B Dist at Control | 3B Speed at Control | Pulled Off Bag? | 3B Bag Touch? |
|---|---:|---|---:|---:|---:|---:|---:|---:|---|---|
| `11 / 182` | 1 | `2B -> 3B` | `+0.245 s` | `6.234 s` | `6.634 s` | **`+0.400 s`** | `1.36 m` | `1.19 m/s` | Yes | `None` |
| `174 / 59` | 0 | `1B -> 3B` | `+0.235 s` | `3.218 s` | `3.568 s` | **`+0.350 s`** | `1.31 m` | `0.28 m/s` | Yes | `None` |
| `260 / 230` | 1 | `SS -> 3B` | `+0.135 s` | `3.415 s` | `3.548 s` | **`+0.133 s`** | `1.04 m` | `1.15 m/s` | Yes | `None` |
| `1085 / 214` | 0 | `SS -> 3B` | `+0.007 s` | `3.437 s` | `3.654 s` | **`+0.217 s`** | `0.94 m` | `2.31 m/s` | Yes | `None` |
| `1104 / 237` | 1 | `SS -> 3B` | `+0.236 s` | `3.378 s` | `3.744 s` | **`+0.367 s`** | `1.00 m` | `2.20 m/s` | No (arriving) | `None` |
| `1177 / 128` | 0 | `C -> 3B` (bunt) | `+0.141 s` | `3.281 s` | `3.531 s` | **`+0.250 s`** | `0.77 m` | `1.56 m/s` | Yes | `None` |
| `1180 / 154` | 0 | `1B -> 3B` | `+0.246 s` | `3.224 s` | `3.590 s` | **`+0.367 s`** | `0.82 m` | `1.57 m/s` | Yes | `None` |
| `1263 / 153` | 1 | `1B -> 3B` | `+0.243 s` | `3.625 s` | `3.775 s` | **`+0.150 s`** | `3.21 m` | `1.77 m/s` | No (arriving) | `None` |

Compare those 8 failures against the **only 5 off-bag catches (`> 0.60 m`) that still recorded an out** (`67/93`, `155/105`, `205/263`, `1003/53`, `1159/15`): all 5 were `P -> 3B` feeds where 3B was already sprinting straight at third at **`5.28–5.31 m/s`**, caught the ball `0.64–0.85 m` short of bag center, and his forward momentum carried his center inside `0.60 m` **33–67 ms later**.

**Why did 0 of the 8 slower/pulled-off catches return to touch third?**
1. At `GloveSecured`, `live.rs:11074` sets `fd.target = base_pos(3)` ("A receiver steps straight to the bag").
2. On the very next tick, `step_holder` (`live.rs:14372–14507`) evaluates `holder_options(3B)`. From near-rest (`0.28–2.31 m/s`), `carry_run` estimates the time to accelerate the fielder's *hip center* into `< 0.60 m` of third; when that takes `0.35–0.50 s`, `carry:3B` drops below `RACE_MIN_P = 0.30`.
3. With `best = None`, `live.rs:14496–14507` ("No play for an infielder: he trots the ball in to the pitcher") **immediately overwrites `fd.target = base_pos(3)` with the pitcher's mound** — aborting any step back to third!
4. Furthermore, at `0.77–1.31 m` from bag center (`1177/128`, `1180/154`, `174/59`, `260/230`), a real third baseman could often have kept his back cleat anchored on the corner of third while stretching (unavailable because `first_base_read()` never runs for `to_base == 3` and `BaseTouched` checks hip center `< 0.60 m`), or lunged a foot back / swept a tag onto the sliding runner in `< 250 ms`.

**Pitcher feeds to third vs. MLB:** Across 600 games, pitchers threw to third on **12 of 103** eligible grounders they fielded (**11.7%**). That is dramatically closer to reality than the 63–65% recorded before `P_FORCE_SECOND_SURE_S` was scoped off 1st & 2nd (`docs/calibration/2026-12-08-double-plays.md` §13), though still roughly 3× the 2024 MLB figure (~4%) cited in that study — largely because `P -> 3B -> 1B` 1-5-3 double plays (`seed 67/93`) are evaluated with zero slide interference at third and high catch reliability on the run (`5.3 m/s`).

---

### Group 3 — Defense Goes Elsewhere (`n = 1,215` in 600 Std Games; `n = 149` in 100 Exh Games)

#### Was Third Considered? (Evaluated vs. Never Evaluated)

| Group 3 Reason | 600 Std Games (`n = 1,215`) | 100 Exh Games (`n = 149`) | Explanation |
|---|---:|---:|---|
| **Evaluated in `choice.options`** | **975 (80.2%)** | **113 (75.8%)** | Third appeared explicitly in `holder_options` |
| — Rejected: `p_out ≤ 0.30` (`RACE_MIN_P`) | 856 | 93 | Runner too close to third (`margin < 0` on 864; `-inf` when no cover reaches bag on 10) |
| — Rejected: beat by a double play (`second_out_p > 0.05`) | 75 | 13 | Mostly 6-4-3 / 5-4-3 / 1-6-3 / 3-6-3 DPs (`value ≈ 1.9–2.0` > `1.10`) |
| — Rejected: beat by higher expected value (non-DP) | 44 | 7 | Higher `p_out × weight` elsewhere (e.g. sure 2-out force at 1B/2B) |
| **NOT evaluated in `choice.options`** | **240 (19.8%)** | **36 (24.2%)** | Third never entered the option table at initial decision |
| — `r2_already_headed_home` (`seen_goal == 4`) | 127 | 22 | Outfield hits / slow plays where `R2` is already past third |
| — `no_choice_trace:no_play_jog_in` | 61 | 6 | Infielder had no playable option (`live.rs:14496` emits no `choice_trace`) |
| — `r2_already_stopped_on_3b` | 36 | 6 | `R2` already reached third and stopped safely (`visible_target = None`) |
| — `r2_already_out` | 6 | 1 | `R2` already retired (e.g., baseline tag by 3B before choice) |
| — `r2_stopped_or_back_on_2b` | 5 | 0 | `R2` still frozen/holding near 2B (`seen_goal = 2`) |
| — `r2_goal3_absent` | 5 | 1 | Rundown or edge transition |

*Estimated margin distribution on rejected 3B options (finite values, `n = 965` in 600 std games):* min `-3.981 s`, p25 `-1.075 s`, **med `-0.708 s`**, p75 `-0.314 s`, max `+1.538 s` (`101` had `margin ≥ 0`).

#### Infield Decision Matrix by First Fielder (600 Standard Games, `n = 1,053` Infield Gathers)

| First Fielder | Total | `carry:3B` | `feed:3B` | `throw:2B` | `carry:2B` | `throw:1B` | `carry:1B` | `throw:4B` | `jog_in` | Passed Up `margin ≥ 0` at 3B (DP-driven) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **3B** | 243 | **47 (19.3%)** | 0 | 66 (27.2%) | 0 | 110 (45.3%) | 0 | 0 | 20 (8.2%) | **3** (3 DP-driven: `159/86`, `1252/283`, `1268/210`) |
| **SS** | 277 | 0 | **29 (10.5%)** | 102 (36.8%) | 42 (15.2%) | 91 (32.9%) | 0 | 2 | 11 | **52** (39 DP-driven) |
| **P** | 103 | 0 | **12 (11.7%)** | 22 (21.4%) | 0 | 58 (56.3%) | 0 | 0 | 11 | **14** (13 DP-driven) |
| **C** | 26 | 0 | **7 (26.9%)** | 4 (15.4%) | 0 | 12 (46.2%) | 0 | 0 | 3 | **5** (1 DP-driven) |
| **1B** | 155 | 0 | **9 (5.8%)** | 42 (27.1%) | 0 | 38 (24.5%) | 64 (41.3%) | 0 | 2 | **16** (6 DP-driven) |
| **2B** | 249 | 0 | **4 (1.6%)** | 78 (31.3%) | 24 (9.6%) | 128 (51.4%) | 0 | 1 | 14 | **6** (6 DP-driven) |

**Three behavioral insights from this matrix:**

1. **Slow rollers to 3B (`EV < 70 mph`, `n = 63`):** The third baseman went to **1B on 41 (65.1%)**, 2B on 13 (20.6%), jogged in on 5 (7.9%), and carried to third only **4 times (6.3%)**. Because charging a slow roller pulls 3B far from third (`> 8 m` on 167/243 gathers) and sends his momentum toward home/first, `holder.rs:654` (`carry_max_m = 8.0`) drops `carry:3B` unless carrying beats a throw to a cover fielder — which means in **125 of 162** Group 3 plays where 3B evaluated third, the only 3B option in the table was `throw:3B` to `SS` or `P` arriving `4.4–5.7 s` after contact (`margin = -0.8` to `-2.5 s`).
2. **When 3B *can* beat `R2` to third, he almost always takes it:** Across 600 games, 3B passed up a positive-margin carry to third only **3 times**, and all 3 were for a `> 96%` 5-4-3 double play (`val ≈ 1.90` vs `0.44–0.82`).
3. **Bunts (`n = 47`):** Zero 3B carries, **4 feeds to third** (`C -> 3B` × 3, `P -> 3B` × 1; 3 force outs and 1 off-bag failure on `1177/128`), 21 throws to 1B, 19 to 2B, and 3 jog-ins.

### Cross-Cutting Events (600 Standard Games, `n = 1,348`)

- **All `R2` outcomes:** `104` force outs (`45` Group 1 carries + `52` Group 2 infield feeds + `7` Group 3 baseline tags by 3B on forced `R2`), `7` tag outs (`5` after force was removed at second + `2` non-force tags at 3B/home on `1113/186` and `1215/39`), `1,237` safe (`247` scored).
- **Force removed before 3B play (`5` plays):** `16/227` (triple play, R2 tagged at 2B), `30/165`, `52/144`, `1039/60`, `1118/259` (all 4 retired `R1` at 2B first, then tagged `R2` out at 3B with `OutKind::Tag`). **Zero** erroneous step-on-bag force calls after force removal.
- **Deflections / bobbles (`pre_secure_touches > 1`):** `16` plays across 600 games (including `94/223`, where 3B bobbled twice and still tagged forced `R2` out).

---

## 4. Fact Provenance Audit: What Is Proven vs. Approximated vs. Unknown on `main`

Under D28, we never infer a touch from a call and never mistake a proxy check for physical contact. Every fact recorded by `third_base_force.rs` traces back to one of four provenance tiers:

| Fact / Field | Source on `main` (`3bdbf7d`) | Provenance Tier | What It Does **Not** Prove |
|---|---|---|---|
| Base occupancy & outs at delivery | `Game::bases()`, `Game::outs()` before `step_pitch` | **Exact rules state** | — |
| Batted ball (`EV`, `LA`, spray, bounces) | `PitchStep.facts` (`BatContact`, `BallTouched(Ground)`) + `viz.batted` | **World physics** (3D ball kinematics) | — |
| `GloveSecured` (gather & feed catch) | `live.rs:10769–11120` radial `REACH` / `RECEIVE_REACH` (`1.5–2.1 m`) + Gaussian `POCKET`/`RIM` draw | **Approximation** (radial catch sphere + RNG draw) | Does not prove 3D hand/glove pocket entry, 25 ms closure, or fixed-bone reachability. |
| `BaseTouched { holding_ball: true }` | `live.rs:14333`: `(base_pos(3) - fd.pos).norm() < BAG_TOUCH_M` (`0.60 m`) | **Approximation** (2D hip-center circle) | Does **not** prove where a cleat was, which foot touched third, whether the heel stayed anchored during a stretch, or whether a shoe clipped a corner while hips were `0.61–1.2 m` away. |
| `BaseTouched { holding_ball: false }` (`R2` at 3B) | `live.rs:13591`: 1D basepath `r.s >= 3 * 27.432 m` | **Approximation** (1D arc-length crossing) | Does **not** prove lead cleat vs. hand touch, slide pop-up/overslide, or slide lane clearance around the third baseman's legs. |
| `TagContact` | `live.rs:14298`: `tag_distance < tag_reach_m` (`1.2 m`) after `catch_to_tag_s` | **Approximation** (center-to-runner distance + flat delay) | Does **not** prove glove-to-body sweep contact or avoiding a swim move. |
| `ChoiceTrace` (`options`, `runners`, `margin`, `p_out`) | `live/choice_trace.rs` + `live/holder.rs` | **Player internal estimate** (explicitly separates holder's `seen_goal` from runner's `audit_intended`) | Not emitted at all when `step_holder` hits `no_play_jog_in` (`live.rs:14496`, 61 plays). |
| Fielder & runner positions / velocities | `PitchStep.viz.actors` (`60 Hz` sampled centers) | **Recorded center track** | Center-of-mass trajectory only; no joints, footfall timing, torso facing at contact, or sightline. |
| Cover assignment (`Role::Cover(3)`) | Internal `live.rs:10405` (`[3B, SS, P]`) | **Internal only / inferred from tracks & `choice_trace.receiver`** | Not exported directly on `PitchStep` when no throw to 3B occurs. |
| Rulings (`RunnerOut`, `calls`, `credits`, `ruling`) | `bb_rules/src/engine.rs` consuming `PitchStep.facts` | **Rules judgment on discrete facts** | Accurate *given* the facts fed in; inherits every proxy gap in `BaseTouched`/`GloveSecured`/`TagContact`. |

### Smallest Future Read-Only Changes to Expose Missing Facts

1. **Emit a `choice_trace` entry on `no_play_jog_in` (`live.rs:14496`, ~1 line):** Calling `self.trace_choice(by, "hold", 0, false, None, &options)` (already a no-op outside `choice_trace::capture`) exposes the exact rejected `options` table on those 61 plays where an infielder gives up and jogs in — including the 8 off-bag third-base catches where 3B aborted his return to third.
2. **Export the active bag-cover timeline (`Role::Cover(1..=4)`) in `choice_trace` or optional debug metadata:** Lets any study verify who *actually* broke to cover third (and when) even when the ball went to 1B/2B or no throw was made.
3. **Reuse PR #1133's physical body telemetry when extended to 3B:** Cleat-to-bag distance and contact interval, back-foot lift time, glove-entry-to-closure (`25 ms`) timestamps, and fielder-vs-runner torso/leg clearance.

---

## 5. Third-Base Research (Repository Footage, MLB Video, and Coaching Mechanics)

### Existing Repository Calibration & Footage References

- **[`docs/calibration/2026-12-08-double-plays.md`](2026-12-08-double-plays.md) (§13):** Established the MLB 2024 1st-&-2nd pitcher-throw-to-third benchmark (~4%) that previously caught a 63–65% simulator over-throw bug. Our 600-game study shows `P -> 3B` is now **11.7%** (12/103), much improved but still elevated by zero-interference 1-5-3 turns.
- **[`docs/calibration/2026-12-26-carry-to-a-bag.md`](2026-12-26-carry-to-a-bag.md):** Measured how infielders carry to a bag (`carry_max_m = 8.0 m`), brake vs. cross, and carry past the base.
- **[`docs/calibration/2026-12-26-first-then-second.md`](2026-12-26-first-then-second.md):** Measured 16 MLB bag-touch-to-throw turns (median **0.45 s** from touching the bag to releasing the next throw) — directly relevant to 5-3 and 1-5-3 double plays at third.
- **[`docs/calibration/2026-12-27-past-the-base.md`](2026-12-27-past-the-base.md):** Analyzed 38 MLB runner arrivals (including Fernando Tatis Jr. and CJ Abrams sliding into third base), highlighting that runners arriving at third decelerate and slide to **stay on the base** — completely different from the batter-runner sprinting through first base.
- **[`docs/calibration/2026-12-26-throw-on-the-run.md`](2026-12-26-throw-on-the-run.md):** Timed 4 MLB barehand/slow-roller pickups (`0.43–0.55 s` glove/hand-to-release), directly relevant to a third baseman charging a slow roller and deciding against third.
- **[`saved-plays/seed5593-play56-20261122-230332.toml`](../../saved-plays/seed5593-play56-20261122-230332.toml):** Existing saved play in the repository showing a third-base grounder sequence for replay reference.

### MLB Video References (Verified Clip Pages & Camera Visibility)

*(Note: Because this headless study environment does not decode video frames directly, exact per-frame timestamps inside external clips are not fabricated; each verified MLB.com / YouTube clip below lists its official duration, play metadata, and what broadcast vs. infield-angle cameras show or hide.)*

1. **Fielding near the line / recovering to step on third for a 5-3 DP:**
   - **Kris Bryant stumbles and still turns 5-3 DP** (07/26/2020, `0:16`, [MLB.com](https://www.mlb.com/video/kris-bryant-stumbles-turns-two)) — Shows the classic hot-corner recovery: fielding near the line, regaining balance to reach the third-base bag for the force, and resetting hips to fire across the diamond to first. *Camera note:* High-home broadcast view clearly shows approach angle, footwork onto the bag, and runner `R2` closing from second, but obscures exact cleat-to-bag edge contact and whether the heel or toe grazed the corner.
   - **Chase Headley 5-3 DP** ([YouTube](https://www.youtube.com/watch?v=AhjPYPG5w_M)) and **Miguel Sanó 5-3 DP** ([YouTube](https://www.youtube.com/watch?v=vEXCok0UmGo)) — Standard line-side gathers where momentum already carries the third baseman across third toward foul territory or toward home, requiring a strong right-foot plant after the touch to redirect momentum 90° toward first base.
2. **Charging a slow roller and deciding against third:**
   - **Manny Machado's barehanded play** (07/02/2022, `0:28`, Statcast `67.3 mph EV`, `-46° LA`, [MLB.com](https://www.mlb.com/video/manny-machado-s-barehanded-play)) and **Nolan Arenado's strong throw to first** (07/04/2016, `0:11`, [MLB.com](https://www.mlb.com/video/arenado-s-strong-throw-to-first-c893984383)) — Charging hard in toward home plate takes the third baseman 10–18 m away from third with forward momentum pointing toward first/home; going back to third is physically dead unless a teammate covers early and the runner held up. *Camera note:* Center-field and high-home views clearly show the forward charge vector and barehand-to-release continuity, while side-angle replay is needed to judge knee-bend and foot-plant timing on the throw.
3. **Receiving a feed at third with a runner approaching from second:**
   - **Tigers turn 1-5-3 DP (pitcher Troy Melton to 3B to 1B)** (08/15/2026, `0:42`, `34.4 mph EV`, `-56° LA`, 0 out, [MLB.com](https://www.mlb.com/video/troy-melton-in-play-out-s-to-jake-rogers)) — Pitcher fields a slow comebacker and feeds third while `R2` breaks from second; 3B receives on the inside corner, steps off toward the diamond to clear the runner's slide lane, and throws across to first.
   - **Pirates turn 6-5-3 DP** (09/22/2018, `0:17`, [MLB.com](https://www.mlb.com/video/williams-yields-6-5-3-dp-in-5th-c2500005083)) and **Javier Báez starts 6-5-4 DP** (09/06/2017, [MLB.com](https://www.mlb.com/video/baez-begins-a-6-5-4-double-play-c1816179783)) — Shortstop feeds third from the hole/mid-infield while 3B retreats or sets up at the bag. *Camera note:* Broadcast view shows throw flight, receiver setup relative to the runner's approach, and whether 3B has to step off the bag for an offline feed, but only tight low-third or high-first replay angles reveal exact cleat placement, glove closure moment, and whether the runner's lead foot reached the outside corner before the force touch.

### Written Coaching Mechanics (Why Third Base ≠ First Base)

Synthesizing Perry Hill's *Infield System Manual* (`goldglovedefense.com`), ABCA Magazine, Mind Game Baseball, and Baseball Academy force-vs-tag / bunt-defense mechanics:

1. **Foot choice & receiving corner:** On a **force feed** from SS, P, 1B, or C, a right-handed third baseman typically anchors his **left (glove-side) heel or arch on the inside (fair/home-side) corner** of third base, body angled toward the thrower, leaving the **outer (left-field / 2B-side) corner and lane clear** for the sliding runner. When the play is a **tag** (force removed, or `R1` advancing first-to-third), he straddles the bag or sets slightly in front of the 2B-facing edge so he can drop the glove directly onto the slide path.
2. **Approach angle & sightline to the runner:** Receiving a throw from **SS** faces 3B toward the 2B–3B corridor, so `R2` is directly in or near his line of sight. Receiving a throw from **P, C, or 1B** turns 3B's chest toward the infield/right side, putting `R2` on his **right-shoulder / peripheral blind side** — he has to read the runner early (or rely on teammates' verbal call) and protect his lead ankle from a late slide.
3. **Preparing for the 5-3 / 1-5-3 / 6-5-3 throw across the diamond:** On a 3B carry (fielding near the line with 0/1 out), coaching emphasizes tagging the bag with the **right foot or inside-left step** that lets the fielder clear the runner's slide path into **fair territory toward home/pitcher**, plant his right foot, and throw online to first — rather than crossing straight into foul territory where throwing across the body loses velocity and accuracy.
4. **Runner staying on third vs. running through first:** Unlike the batter-runner sprinting straight through first (OBR 5.09(b)(4)), `R2` arriving at third **must stop on or stay in contact with the bag**, so he begins decelerating and sliding ~3–4 m out (`RunnerSlide` in `live.rs`). Any physical model at third must evaluate the runner's sliding lead foot/hand against the fielder's cleat and glove — not transplant the first-base upright sprint-through path.

---

## 6. Specific Plays Nathan Can Reopen in Three.js

Every play below comes straight from our fixed batches (`exh 0..99` or `std 0..299`).

### How to Reopen

From `threejs/`:
- **Exhibition plays** (named teams, varying player talents — default launcher mode):
  ```bash
  npm run export -- <SEED> --whole-game
  # or a single half-inning:
  npm run export -- <SEED> --inning <INNING> <top|bottom>
  ```
- **Standard (`--average-players`) plays** (from the 600-game sample):
  ```bash
  npm run export -- --average-players <SEED> --whole-game
  # or a single half-inning:
  npm run export -- --average-players <SEED> --inning <INNING> <top|bottom>
  ```
  Then open the play number listed below in the Three.js viewer (hide the call first per Principle 5).

### Curated Reopenable Plays

| Category | Mode / Reopen Command | Seed / Play (Inning, Outs) | What Happens | What Is **Proven** on `main` | What Remains **Uncertain** on `main` |
|---|---|---|---|---|---|
| **1a. Clean 3B Carry Force** | Exhibition (`npm run export -- 65 --inning 9 bottom`) | **Seed 65, Play 312** (B9, 2 out) | `83.9 mph` grounder down the line; 3B Jesus Suarez gathers `5.62 m` from 3B moving toward third (`+2.13 m/s`), carries across bag (`t = 3.205 s`), retires `R2` Austin Green (`est +0.282 s`, `call +0.362 s`). | Gather pos/time, continuous 68-tick carry decision, 3B hip center within `0.566 m` at `t = 3.205 s` while `R2` is `0.362 s` short. | Exact cleat contact instant, which foot touched third, whether his stride cleared `R2`'s feet-first slide (`t_leave = 3.171 s`). |
| **1b. Clean SS -> 3B Force Feed** | Exhibition (`npm run export -- 5 --inning 7 bottom`) | **Seed 5, Play 240** (B7, 1 out) | `81.4 mph` grounder to SS Diego Acosta (`17.36 m` from 3B); SS rejects tight 2B option (`-0.028 s`) and throws to 3B Paul Adams (`est +0.243 s`). Adams is set on bag (`d = 0.00 m`, `0.24 m/s`), controls at `3.426 s`, `R2` out (`call +0.362 s`). | SS's full option table, throw release (`2.859 s`), 3B center on bag (`0.00 m`), `GloveSecured` + `BaseTouched` at `3.426 s`. | Notice `GloveSecured` ball pos is `1.52 m` from 3B while 3B center is `0.00 m` (radial `RECEIVE_REACH` catch!); unverified whether fixed arm+glove reach with an anchored cleat reaches `1.52 m`, and no 25 ms closure. |
| **2. Late / Pulled-Off Force Feed** | Standard (`npm run export -- --average-players 260 --inning 7 bottom`) — also see `174 / 59` (T3, 0 out, `1B -> 3B`, `+0.350 s` before R2!) | **Seed 260, Play 230** (B7, 1 out) | `104.3 mph` grounder to SS Andrew Perry; throws to 3B Connor Bell (`est +0.135 s`, `p = 0.87`). Bell is **pulled `1.04 m` off the bag** at control (`t = 3.415 s`) — **`133 ms` BEFORE `R2` touches third** (`3.548 s`) — yet **never touches 3rd or tags `R2`** (`safe`). (`174/59` has `350 ms` to spare at `1.31 m`!) | Throw release (`2.532 s`), control (`3.415 s`) before `R2` touch (`3.548 s`), 3B hip center at `1.04 m` (`> 0.60 m`), zero `BaseTouched` emitted, `R2` safe. | Whether a real 3B could keep his trailing cleat anchored across `1.04 m`, lunge a foot back in `133 ms` (or `350 ms` in `174/59`), or sweep a tag onto `R2`'s head-first slide (`t_leave = 3.065 s`). |
| **3a. Difficult Plant-and-Reverse Return** | Exhibition (`npm run export -- 83 --inning 5 bottom`) | **Seed 83, Play 133** (B5, 0 out) | `97.7 mph` grounder; 3B Fernando Vargas gathers **`10.03 m` from 3B moving AWAY at `-2.67 m/s`**, plants, reverses, and sprints back to touch 3rd (`t = 3.196 s`, `est +0.435 s`, `call +0.660 s`). | Gather pos/velocity away from 3B, 128-tick carry trace, center arrival `< 0.60 m` (`0.437 m`) at `3.196 s`. | Whether a real 3B's plant-and-turn footing from `-2.67 m/s` across `10 m` is physically as fast as `carry_step`, and whether crossing at speed left a legal slide lane. |
| **3b. 61 cm Near-Miss & Settle Slide** | Standard (`npm run export -- --average-players 16 --inning 6 top`) | **Seed 16, Play 154** (T6, 1 out) | 3B Owen Hill sprints forward and secures the ball **`0.61 m` from 3B center** at `7.09 m/s` (`t = 2.531 s`), misses `BAG_TOUCH_M = 0.60 m` by **1 cm**, spends `0.90 s` settling 5+ m past the bag, then fires wildly to 1B off the RF wall. | Gather at `0.61 m` (`t = 2.531 s`), no `BaseTouched`, first `choice_trace` delayed until `t = 3.431 s` (`5.69 m` away), wild throw to 1B. | With real shoe geometry, Hill's shoe almost certainly crossed the `0.38 m` base at `t ≈ 2.53 s` — proving why the `0.60 m` hip-center proxy misjudges close plays both ways. |
| **4a. Decision to Go Elsewhere (Slow Roller)** | Exhibition (`npm run export -- 29 --inning 3 bottom`) | **Seed 29, Play 61** (B3, 0 out) | `39.2 mph` bunt/slow roller; 3B Cesar Vargas charges **`18.07 m` away from 3B** toward home (`+4.27 m/s`), evaluates `throw:3B` to SS (`margin = -1.754 s`, `p = 0.00`), cleanly takes sure out at 1B (`+0.666 s`). | Gather location/velocity, full `choice_trace` showing 3B evaluated SS covering third (`rcv_at = 5.21 s`) and rejected it cleanly in favor of 1B. | Barehand/glove gather physics and whether SS breaking earlier on a bunt read would tighten the third-base window. |
| **4b. Decision to Go Elsewhere (DP Beats 3B)** | Exhibition (`npm run export -- 26 --inning 6 top`) | **Seed 26, Play 136** (T6, 1 out) | `81.2 mph` grounder to SS Jack Allen; third base is wide open (`+1.646 s`, `p = 1.00`, `val = 1.10`), but SS chooses `throw:2B` (`val = 2.00`, `p2 = 1.00`) for a crisp 6-4-3 inning-ending DP. | Explicit `choice_trace` comparison: `3B` evaluated (`+1.646 s`), beaten by 6-4-3 DP value (`2.00` vs `1.10`). | Exact pivot timing at 2B (Claude's domain). |
| **5. Bonus: Force Removed -> Tag Required** | Standard (`npm run export -- --average-players 30 --inning 5 top`) | **Seed 30, Play 165** (T5, 0 out) | SS Javier Castro carries to 2B (`2.825 s`, force out on `R1`), removing the force on `R2`, then throws to 3B Matt Roberts (`force = false`). Roberts catches ON third (`0.38 m`, `4.091 s`), gets no force out, and tags sliding `R2` out at `4.558 s` (`OutKind::Tag`). | Force removal in `choice_trace` (`force = false`), `GloveSecured` on bag without erroneous force out, `TagContact` -> `OutKind::Tag`. | Exact 3D tag sweep geometry onto `R2`'s slide (`tag_reach_m = 1.2 m` proxy). |

*(Additional notable plays from the logs: `seed 67 play 93` standard — `P -> 3B -> 1B` 1-5-3 DP where 3B catches on the run at `5.31 m/s` `0.65 m` short and steps onto third `33 ms` later; `seed 141 play 269` standard — 3B starts carrying to 3rd before seeing the batter leave the box, then switches to a 5-4-3 DP.)*

---

## 7. Focused Tests (Observation Parity & Behavior)

[`sim/crates/bb_game/tests/third_base_force.rs`](../../sim/crates/bb_game/tests/third_base_force.rs) adds **4 focused, behavior-driven tests** (no frozen seeds, play indices, player names, or hardcoded outcomes, per `AGENTS.md` Rule 9):

1. `observing_third_base_forces_leaves_standard_games_unchanged` — Runs standard games with `record=false` (unobserved) vs. `record=true` + `choice_trace::capture` (observed), finds all three behavioral groups (carries, feeds, and going elsewhere), and asserts byte-for-byte identical `digest` and `log` on every eligible game.
2. `observing_third_base_forces_leaves_exhibition_games_unchanged` — Same parity and behavioral coverage assertion on exhibition games (`exhibition(seed)`), matching `three_replay`.
3. `third_base_force_calls_match_recorded_facts_and_force_status` — Scans games dynamically across eligible plays, verifies structural integrity of `choice_trace` records, confirms every `OutKind::Force` on `R2` at third is backed by a matching timestamped `BaseTouched` or `TagContact` fact, and asserts that no force out on `R2` is ever credited after a trailing runner is already retired.
4. `third_base_study_is_repeatable_for_same_seed` — Verifies identical `digest`, `log`, and observed third-base summaries across repeated runs of the same seed.

**Focused test result:** `4 passed; 0 failed; 0 ignored` (`cargo test --locked -p bb_game --test third_base_force`).

---

## 8. Recommendation: The First Physical Case at Third Base

### Recommendation: Start with **Infield Force Feeds to Third (`SS -> 3B` and `P -> 3B`)**

Between the two candidate starting points — (A) a third baseman fielding and carrying to third vs. (B) a third baseman receiving an infield force feed at third — the evidence strongly favors **starting with the infield force feed to third**, and making the 3B carry the immediate second milestone.

#### Why Feed First (and Carry Second)

1. **It targets the biggest real breakdown in today's simulation.** In 600 games, **13.3% (8/60)** of infield force feeds fail solely because `main` uses a `0.60 m` hip-center touch check, never runs `first_base_read` at third, and aborts off-bag returns (`0 of 6` pulled-off receivers returned despite catching `133–400 ms` ahead of `R2`). Carries, by contrast, currently depend heavily on unbuilt physical ground-ball fielding/gather and deceleration-to-reverse locomotion.
2. **Maximum reuse of PR #1133's shared body architecture.** Starting at throw release lets third base share Codex's exact physical body profile, fixed bone lengths, joint limits, 25 ms glove closure, rim deflection, and shoe-to-bag contact geometry (`body/geometry.rs`, `body/locomotion.rs`, `body/receiver.rs`) without building a parallel third-base body or coupling prematurely to ground-ball fielding mechanics.
3. **Exercises the exact shared capabilities that first base does *not* cover:**
   - **Stay-on-base sliding runner geometry:** `R2` slides into third to stop on the bag rather than sprinting through it, requiring slide-lane clearance between the receiver's legs/cleats and the runner's sliding lead foot/hand.
   - **Corner selection and approach angles:** Receiving from `SS` (facing the runner) vs. `P` (runner on the blind-side shoulder) and catching **on the run** (`5.3 m/s` on `P -> 3B`, like `seed 67/93`) vs. set on the corner (`SS -> 3B`, like `seed 5/240`).
   - **Pulled-off return vs. sweep tag:** Once a wide throw pulls the receiver's cleat off the corner (`seed 174/59`, `seed 260/230`), he must physically either step a cleat back onto third OR apply a glove-to-runner tag before the slide reaches the outer corner.
   - **Optional follow-on throw prep (0/1 out):** Clearing the sliding runner into fair territory to turn a `1-5-3` or `6-5-3` double play (closing the `sliding_into_second`-only gap in `holder.rs`).
4. **Directly unlocks the carry case next:** The shoe-to-bag touch, approach-at-speed (`5.3 m/s` on `P -> 3B`), and slide-lane clearance built for the feed receiver are the exact same bag-contact primitives needed to replace the `0.60 m` center check on 3B carries (`seed 83/133`, `seed 16/154`) in Case #2.

#### Shared Body Capabilities Needed (No Parallel Skeleton)

- Shared **body profile** (fixed limb lengths, handedness, joint limits, shoe box/sole geometry, attached glove pocket) loaded from the same Rust body layer PR #1133 introduces — no third-base-only rig.
- Shared **locomotion & foot-anchor model**: braking into a bag, planting a trailing left cleat on the inside corner while stretching toward the throw line, lifting the cleat when the throw exceeds joint/balance limits, and stepping back to re-establish cleat contact.
- Shared **glove contact & 25 ms closure** (`catch`, `deflect`, `miss`): a deflected or missed feed stays live in the same world so `LF` backs it up and `R2` can try to score (Principle 2).
- **New shared sliding-arrival contact primitive** (usable at both 2B for Claude and 3B here): runner's sliding lead cleat/hand reaching the outer base edge vs. fielder's cleat-on-bag and glove-tag volume, plus torso/leg overlap reporting.

#### How to Demonstrate Both a Success and a Physically Possible Failure (D28)

Following `AGENTS.md` and D28, never force an outcome — show both emerging from the same physical rules:

1. **Demonstrated Success (e.g., `SS -> 3B` / `P -> 3B` clean force):**
   - Receiver reaches third, anchors his left cleat on the inside corner leaving the outer lane clear, stretches within fixed bone lengths to catch an on-target or modestly offline throw, completes 25 ms glove closure at `t_control`, and maintains continuous cleat contact (`t_cleat_on_bag <= t_control < t_runner_touch`) with zero torso/leg overlap.
   - Variant: on-the-run `P -> 3B` catch (`~5 m/s`) where glove closure finishes 40 ms before the stride foot lands on the inside corner of third, still beating `R2`'s slide.
2. **Demonstrated Physically Possible Failures (emerging naturally from throw dispersion, late arrival, or body limits):**
   - **Pulled cleat / late return:** A throw `1.0–1.4 m` up the line or toward home pulls the receiver's cleat off third before `t_control`; he secures the ball cleanly, plants, and reaches a foot back toward third (or sweeps a tag), and `R2`'s sliding foot touches the outer edge of third `40–150 ms` before the receiver's cleat re-touches the bag (`Safe`, no fabricated touch).
   - **Glove-rim deflection / live continuation:** A low or wide feed clips the glove rim (`RIM` contact instead of pocket closure), deflecting into foul territory behind third; `R2` pops up or rounds third while `LF` charges in to back it up and the real game keeps going.
   - **Late on-the-run arrival:** On a hard comebacker where 3B started deep, he catches the feed cleanly in stride `0.7 m` short of third, but his first cleat contact lands `30 ms` *after* `R2`'s slide touches the outer corner (`Safe`).
