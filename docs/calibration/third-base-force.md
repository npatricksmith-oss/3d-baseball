# Third-Base Force Study — Runners on First and Second (No Runner on Third)

- **Date:** 2027-01-01
- **Branch / Base commit:** `agy/third-base-force` from `origin/main` at `3bdbf7d` (read-only with respect to gameplay, rules, movement, saves, and Three.js)
- **Diagnostic tool & shared classifier:** [`sim/crates/bb_game/examples/third_base_force.rs`](../../sim/crates/bb_game/examples/third_base_force.rs), [`sim/crates/bb_game/examples/third_base_force/classify.rs`](../../sim/crates/bb_game/examples/third_base_force/classify.rs)
- **Parity & classification tests:** [`sim/crates/bb_game/tests/third_base_force.rs`](../../sim/crates/bb_game/tests/third_base_force.rs)
- **Related work (read-only reference):** First base live physical receiving (`codex/first-base-live-comparison`, draft PR #1133; [`docs/first-base.md`](../first-base.md), [`docs/calibration/2027-01-01-first-base-receiving.md`](2027-01-01-first-base-receiving.md)); second base force study (draft PR #1134).

---

## Executive Summary (Plain Words First)

When a fair ground ball is hit with runners on first and second and nobody on third, the runner from second (`R2`) is initially forced to third base. We measured **900 standard games** across three clearly labeled 300-game seed sets plus **100 verified exhibition games**:
- **Standard Set 1 (`--seed 0`, literal `0..299`):** 695 eligible plays (241 bases-loaded kept separate).
- **Official Standard Set 2 (`--cli-seed 1000`, game seeds `1,000,003,000..1,000,003,299`, matching `bb_cli games --seed 1000`):** 677 eligible plays (248 bases-loaded kept separate).
- **Additional Literal Set (`--seed 1000`, literal `1000..1299`):** 653 eligible plays (234 bases-loaded kept separate) — kept clearly labeled because the first report's 8 failed infield force feeds and 5 off-bag pitcher catches came from `0..299` + literal `1000..1299`.
- **Exhibition Set (`--exhibition --seed 0 --verify`, `0..99`):** 158 eligible plays (58 bases-loaded kept separate), **100/100 verified byte-for-byte parity**.

Here is what third base does on `main` today:

1. **Where the defense goes initially:** In the official 600 standard games (`0..299` + `1,000,003,000..1,000,003,299`, `n = 1,372`), the third baseman carries to third **49 times (3.6%)**, teammates throw infield force feeds to third **67 times (4.9%)** (plus 2 deep infield non-force throws and 26 outfield non-force throws on `R1`), and the defense goes elsewhere **1,228 times (89.5%)**. In the earlier 600-game sample (`0..299` + literal `1000..1299`, `n = 1,348`), the split is virtually identical: **47 carries (3.5%)**, **60 infield force feeds (4.5%)**, 1 deep-SS + 25 outfield non-force throws, and **1,215 elsewhere (90.1%)**.
2. **What the third baseman actually does between gaining control and the runner arriving (verified tick-by-tick):** Temporary diagnostic logging in our isolated worktree (kept strictly out of the PR) verified our `step_holder` claim directly across all **8 failed infield force feeds** (`0..299` + literal `1000..1299`) and all **5 successful off-bag pitcher catches**:
   - On **all 8 failed feeds**, `extending = None`, `stretch_take = false`, `dove = false`, so **`fd.up_at == t_control`**, `current_slide(3B) == None` (confirmed from [`pivot_slide.rs`](../../sim/crates/bb_game/src/live/pivot_slide.rs): `note_pivot_slide` only runs at second base), and `carry:3B` evaluates negative (`-0.072 s` to `-0.793 s`, `p_out = 0.000–0.274 ≤ 0.30`). On the **exact catch tick (`dt = 0.000 s`)**, `holder_act` picks `best = None`, **immediately overwrites `fd.target = base_pos(3)` with the pitcher's mound `(0.000, 18.288)`, and sets `fd.jog_in = true`**. On every subsequent tick through `R2`'s arrival, `best` stays `None` and he jogs toward the mound — never running back, never waiting to move, never clearing a slide, never preparing another throw, and locked out of any tag because `catch_to_tag_s` (`0.407–0.419 s`) exceeds the entire time left (`0.133–0.400 s`).
   - Conversely, on **all 5 successful off-bag pitcher catches** (`67/93`, `155/105`, `205/263`, `1003/53`, `1159/15`), 3B catches at nearly the **same distance** (`0.72–0.94 m`), but moving **straight toward third at `+4.88` to `+5.09 m/s`** with `R2` still `5.0–7.8 m` away — so `carry:3B` wins (`+0.56` to `+0.90 s`, `p_out = 1.000`), keeps `tgt = 3B_BAG`, and crosses the `0.60 m` hip-center circle **33–67 ms later**. And in Official Standard Set 2, `seed 1000003166 play 214` (`P -> 3B`, pulled off to `0.83 m` with `+0.465 s` margin) proves that a pulled-off receiver **does** run back and record the force out (`517 ms` after control) whenever `carry:3B` clears `p_out > 0.30`.
3. **Catching before `R2` arrives does not prove an out was physically possible.** Separating hip-center distance (`d3`) from unknown shoe contact and measuring actual time remaining (`0.133–0.400 s`) splits the 8 failures honestly: one (`1263/153`, `3.19 m` off bag, `150 ms`) was physically impossible; two (`260/230`, `1085/214`, `133–217 ms`, moving away `-0.97` to `-2.09 m/s`) were impossible as center returns and are really tag-sweep or anchored-stretch questions; two (`11/182`, `1104/237`, `366–400 ms`) were genuinely borderline off-bag returns; and three (`1180/154` [ball `0.15 m` over bag], `174/59` [ball `0.78 m`], and bunt `1177/128` [ball `0.87 m`]) had throws right near third where an anchored corner cleat or not overshooting the bag on an early read would decide the play.
4. **Smallest physical case at third:** Start with **infield force feeds to third base (`SS -> 3B` and `P -> 3B`) starting at throw release**, exercising three minimal shared capabilities: (a) fixed-bone reach + 25 ms glove closure, (b) cleat-to-bag contact separate from hip center (anchored inside corner vs. pulled off vs. stride foot landing on the run), and (c) stay-on-base sliding arrival + pulled-off return vs. sweep-tag decision — without touching ground-ball fielding or carries yet.

---

## 1. What Is on `main` vs. PR #1133 (`codex/first-base-live-comparison`)

Before running the study, we inspected `main` (`3bdbf7d`) and `codex/first-base-live-comparison` separately so no first-base-only capability is mistaken for existing `main` behavior:

| Capability | `main` (`3bdbf7d`) | `codex/first-base-live-comparison` (PR #1133) |
|---|---|---|
| Live physical body geometry, fixed bone lengths, joint limits (`body/geometry.rs`, `body/locomotion.rs`, `body/receiver.rs`) | Not present (`src/body/` only has `balance.rs` and `running.rs` from Phases 1–4 drills) | Present, optional mode scoped to the first direct throw to 1B on fair grounders with bases empty |
| 3D glove opening + 25 ms pocket closure + rim deflection | Radial `REACH` / `RECEIVE_REACH` (`1.5 m`) or bag-stretch (`up to 2.1 m`) + Gaussian `POCKET`/`RIM` check (`live.rs:10769–11143`) | Present for the optional 1B receiving case |
| Cleat/shoe contact with bag surface vs. center distance | **Body-center distance check only**: `(base_pos(b) - fd.pos).norm() < BAG_TOUCH_M` (`0.60 m`, `live.rs:14333`) | Cleat-to-bag touch and off-bag return at 1B (`live/first_base_touch.rs`) |
| Runner bag touch | **1D basepath coordinate**: `r.s >= 3 * 27.432 m` (`live.rs:13591`), with `RunnerSlide` timestamps computed on the 1D track | Same on bases 2–4; physical 1B race/torso overlap check at 1B |
| Height-aware bag-stretch/jump read (`bag_throw.rs`) | **`first_base_read()` only runs when `to_base == 1`** (`bag_throw.rs:84–102`); third base (`to_base == 3`) falls back to the generic `BAG_REACH_FRAC * RECEIVE_REACH` (`1.35 m`) check (`live.rs:11546–11560`) | Same at 3B; physical receiver at 1B |
| Pivot slide clearance (`pivot_slide.rs`) | **`note_pivot_slide()` only runs for `r.start == 1` at `base == 2`** (`pivot_slide.rs:29–36`); `current_slide(3B)` is always `None` at third | Same |
| Cover priority for third base (`live.rs:10405`, `cover_after_chasers`) | `[3B, SS, P]` (indices `[4, 5, 0]`) | Same |
| Out weights & DP turn at third (`live.rs:3675–3684`, `holder.rs:374, 421`) | 0/1 out: `1B = [0.681, 0.738]`, `2B = 1.0`, `3B = 1.1`; 2 out: all forces `1.0`. `two_out_base` only compares 1B vs 2B. `sliding_into_second` only applies slide delay when `base == 2` (`0.0 s` slide delay on 5-3 carries). | Same |
| Recording parity & choice trace | `Game::step_pitch` with `record: true` + `choice_trace::capture` exposes `PitchStep.facts`, `rules_events`, `calls`, `viz`, `credits`, `ruling`, `choice_trace`, and `60 Hz` actor tracks. | Same plus optional 1B live physical comparison mode |

---

## 2. Reproducible Commands, Sample Sizes, Exclusions, and Reporting Corrections

### Three Reporting Corrections Applied in This Revision

1. **Unified double-play cutoff (`DP_SECOND_OUT_MIN_P = 0.30`):** Both [`classify.rs`](../../sim/crates/bb_game/examples/third_base_force/classify.rs) and every table in this report now use the exact same `second_out_p > 0.30` threshold (fixing an earlier prose vs. analyzer mismatch where an ad-hoc summary used `> 0.05` while the analyzer used `> 0.30`).
2. **Missing `p_out` preserved as `missing_estimate`:** [`classify_third_rejection`](../../sim/crates/bb_game/examples/third_base_force/classify.rs) explicitly returns `ThirdRejectionReason::MissingEstimate` whenever `p_out` is `None` or non-finite, instead of coercing `unwrap_or(0.0)` into `below_gate`. Across all live datasets (`0..299`, `1,000,003,000..1,000,003,299`, literal `1000..1299`, and exhibition `0..99`), `missing_estimate = 0`, and unit tests verify `None` / `NaN` behavior directly. Similarly, [`classify_feed_reception`](../../sim/crates/bb_game/examples/third_base_force/classify.rs) no longer falls back to `planned_receiver` when nobody catches a throw near third (`actual_receiver_at_bag = None`, counted separately as `planned_never_got_ball`).
3. **Actual standard second seed set (`--cli-seed 1000` → `1,000,003,000..1,000,003,299`):** Per [`docs/metrics-ledger.md`](../metrics-ledger.md) and `sim/crates/bb_cli/src/game_lab.rs:204`, `bb_cli games --seed N` starts at `N * 1_000_003`. The analyzer now supports `--cli-seed N` alongside literal `--seed S`. We keep the earlier literal `1000..1299` sample explicitly labeled and add the actual standard second set (`1,000,003,000..1,000,003,299`) alongside it for full comparison.

### Exact Commands

Run from `sim/` on branch `agy/third-base-force` (base `origin/main` `3bdbf7d`):

```bash
# Build release binary
cargo build --release --locked -p bb_game --example third_base_force

# Standard Set 1 (seeds 0..299, matches `bb_cli games --n 300 --seed 0` and `three_replay --average-players`)
./target/release/examples/third_base_force --games 300 --seed 0 --threads 4 --jsonl /tmp/std_0.jsonl

# Official Standard Set 2 (game seeds 1,000,003,000..1,000,003,299, matches `bb_cli games --n 300 --seed 1000`)
./target/release/examples/third_base_force --games 300 --cli-seed 1000 --threads 4 --jsonl /tmp/std_cli1000.jsonl

# Additional Literal Seed Set (literal seeds 1000..1299, kept clearly labeled)
./target/release/examples/third_base_force --games 300 --seed 1000 --threads 4 --jsonl /tmp/std_1000.jsonl

# Exhibition 100-game set with full observation-parity verification (seeds 0..99, matches default `three_replay`)
./target/release/examples/third_base_force --exhibition --games 100 --seed 0 --threads 4 --verify --jsonl /tmp/exh_0.jsonl

# Inspect any individual play in full detail
./target/release/examples/third_base_force --exhibition --inspect 65 312
./target/release/examples/third_base_force --inspect 260 230

# Focused parity, invariant, and classification unit tests (8 tests)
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
| — *Infield non-force feeds on `R1`* | *1 (0.1%)* | *1 (0.1%)* | *2 (0.1%)* | *0* | *0* |
| — *Outfield non-force feeds on `R1`* | *16 (2.3%)* | *10 (1.5%)* | *26 (1.9%)* | *9 (1.4%)* | *3 (1.9%)* |
| **Group 3 — Defense goes elsewhere** | 622 (89.5%) | 606 (89.5%) | **1,228 (89.5%)** | 593 (90.8%) | 149 (94.3%) |

### Group 1 — Third Baseman Fields and Carries to Third

- **Official 600 Standard Games (`n = 49`):** **47 force outs (95.9%)**, 0 late touches, **2 abandoned carries** (`141/269` and `1000003141/50` — both switched mid-play to 5-4-3 DPs once the batter visibly left the box), 15 `5-3` double plays. Momentum at gather: `45` toward third, only `4` away (`plant & reverse`). Holder estimated margin (med `+0.64–0.67 s`) matches actual call margin within `-0.003 s` median because `carry_run` uses the same `carry_step` law and `0.60 m` center radius as execution.
- **Literal `1000..1299` (`n = 20`):** 19 force outs, 0 late, 1 abandoned (`1058/43`, 5-4-3 DP), 11 `5-3` DPs; 19 toward third, 1 away.
- **100 Exhibition Games (`n = 3`):** 3/3 force outs (`65/312`, `16/60`, and plant-and-reverse `83/133`).
- **Two structural findings:**
  1. Across `0..299` + literal `1000..1299`, 3B gathered within `2.5 m` of third 6 times and **0 of 6** became Group 1 carries (e.g., `seed 16 play 154`: gathered **0.61 m** from third at `7.09 m/s`, missed `BAG_TOUCH_M = 0.60 m` by 1 cm, slid 5+ m past the bag during `0.90 s` settle, then sailed a wild throw to 1B). Meanwhile, 7 Group 3 plays (`50/154`, `94/223`, `219/107`, `230/256`, `294/78`, `1021/14`, `1152/80`) had 3B tag forced `R2` in the baseline (`OutKind::Force`) before any `choice_trace` ran, turning 6 tag-and-throw DPs.
  2. `holder.rs:374, 421` (`sliding_into_second`) only applies slide delay when `base == 2`, giving 3B `0.0 s` slide-avoidance penalty on `5-3` DPs.

### Group 2 — Teammate Feeds Third (Infield Force Feeds vs. Non-Force Feeds)

| Metric (Infield Force Feeds on `R2` Only) | **Std Set 1 (`0..299`)** | **Official Std Set 2 (`cli --seed 1000`)** | **Official 600 Std** | **Literal `1000..1299`** | **All 900 Std Combined** |
|---|---:|---:|---:|---:|---:|
| **Infield force feeds (`force = true`)** | 29 | 38 | **67** | 31 | **98** |
| **Force outs on `R2`** | 26 (89.7%) | 37 (97.4%) | **63 (94.0%)** | 26 (83.9%) | **89 (90.8%)** |
| **Safe / late (caught off bag, no touch)** | 3 | 0 | **3** | 5 | **8** |
| **Missed / wild throw (`planned_never_got_ball`)** | 0 | 1 (`1000003049/91`, `P -> none`, LF backed up) | **1** | 0 | **1** |
| **Catches outside `0.60 m` circle (`d_ctrl > 0.60 m`)** | 6 (`3` out, `3` fail) | 9 (`9` out, `0` fail) | **15 (`12` out, `3` fail)** | 7 (`2` out, `5` fail) | **22 (`14` out, `8` fail)** |
| **Pulled off bag (`reached < 0.60 m`, caught `> 0.60 m`)** | 3 (`0` returned) | 1 (`1` returned: `1000003166/214`) | **4 (`1` returned)** | 3 (`0` returned) | **7 (`1` returned)** |

- **Who covered third on infield force feeds:** `3B` was planned on **98/98 (100%)** and received at the bag on **97/97** controlled infield force feeds (`1` wild `P` throw on `1000003049/91` went past third and was backed up by `LF`).
- **Pitcher feeds to third:** `8/56 (14.3%)` in Std Set 1 (`0..299`), `13/42 (31.0%)` in Official Std Set 2 (`1,000,003,000..1,000,003,299`), and `4/47 (8.5%)` in literal `1000..1299` — combined **25 / 145 (17.2%)** across all 900 games (`21/98 = 21.4%` in the official 600-game standard pair). This is far below the earlier 63–65% bug (`2026-12-08-double-plays.md` §13), but still well above MLB's ~4% benchmark because `P -> 3B` catches on the run (`+5.3 m/s`) and `1-5-3` turns currently face zero slide interference.
- **Outfield feeds (`26` in Official 600; `9` in literal `1000..1299`):** All `force = false`, targeting `R1` advancing first-to-third after `R2` scored or passed third (`0` outs on `R2`; `2` wild outfield throws with `actual_receiver = none`: `1216/119` CF error and `1000003031/87` LF).

### Group 3 — Defense Goes Elsewhere (Unified `p2 > 0.30` Cutoff & Explicit `missing_estimate`)

| Group 3 Breakdown | **Std Set 1 (`0..299`, `n=622`)** | **Official Std Set 2 (`cli --seed 1000`, `n=606`)** | **Official 600 Std (`n=1,228`)** | **Literal `1000..1299` (`n=593`)** | **100 Exhibition (`n=149`)** |
|---|---:|---:|---:|---:|---:|
| **Evaluated in `choice.options`** | 488 | 498 | **986 (80.3%)** | 487 | 113 (75.8%) |
| — `missing_estimate` (`p_out` is `None`/non-finite) | 0 | 0 | **0** | 0 | 0 |
| — `below_gate` (`p_out ≤ 0.30`) | 428 | 422 | **850** | 428 | 93 |
| — `lost_to_dp` (`p_out > 0.30` and chosen `second_out_p > 0.30`) | 34 | 47 | **81** | 39 | 13 |
| — `lost_to_higher_value` (`p_out > 0.30`, non-DP) | 26 | 29 | **55** | 20 | 7 |
| **NOT evaluated in `choice.options`** | 134 | 108 | **242 (19.7%)** | 106 | 36 (24.2%) |
| — `r2_already_headed_home` | 69 | 61 | 130 | 58 | 22 |
| — `no_choice_trace:no_play_jog_in` | 34 | 22 | 56 | 27 | 6 |
| — `r2_already_stopped_on_3b` | 19 | 13 | 32 | 17 | 6 |
| — `r2_already_out` | 4 | 3 | 7 | 2 | 1 |
| — `r2_goal3_absent` / `r2_stopped_or_back_on_2b` | 8 | 9 | 17 | 2 | 1 |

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
- **Force removed before 3B play:** `5` plays in `0..299` + literal `1000..1299` (`16/227`, `30/165`, `52/144`, `1039/60`, `1118/259`) and `5` plays in Official Standard Set 2 — **10/10** handled cleanly (`0` erroneous step-on-bag force outs; `R2` retired only by `TagContact` with `OutKind::Tag`).

---

## 4. What the Third Baseman Actually Does Between Control and Runner Arrival

To test our earlier claim about `step_holder` without guessing, we ran temporary env-gated tick-by-tick diagnostic logging in our isolated worktree (reverted cleanly before commit; zero lines touched in `sim/crates/bb_game/src/`) across **all 13 off-bag infield force catches (`d_ctrl > 0.60 m`)** from `0..299` + literal `1000..1299`: the **8 failed infield force feeds** and the **5 successful off-bag pitcher catches**.

### 4.1 Direct Verification of `step_holder` (`fd.up_at`, `fd.ready_at`, `current_slide`, `jog_in`)

On **all 8 failed infield force feeds**, the tick-by-tick trace proves the exact same sequence:
1. **At `GloveSecured` (`live.rs:11019–11084`):** `extending = None`, `stretch_take = false`, `dove = false`. Therefore **`fd.up_at == t_control`** (no `0.30 s` stretch recovery wait, no dive get-up wait). `fd.ready_at == t_control + 0.730 s` (`base_throw_s`, which gates throws/dives only, not carries or `jog_in`). Line `11074` sets `fd.target = base_pos(3)`.
2. **On the very same 1/60 s tick (`tick[0]`, `dt = 0.000 s`):** `sim.holder_act()` runs immediately after `sim.try_captures()` (`live.rs:16697–16705`):
   - **Tag check (`live.rs:14298`):** Blocked on all 8 plays because `catch_to_tag_s` (`0.407–0.419 s`) makes `tag_ready = t_control + 0.407..0.419 s` — **later than `R2`'s arrival on all 8 plays (`dt_avail = 0.133–0.400 s`)**, even on `260/230` (`tag_d = 0.806 m`) and `1085/214` (`tag_d = 0.783 m`) where `R2` is already inside `tag_reach_m = 1.20 m`!
   - **Base touch check (`live.rs:14333`):** Fails because hip-center distance `d3` is `0.763–3.194 m >= BAG_TOUCH_M (0.60 m)`.
   - **Option evaluation (`holder_options`):** `carry:3B` IS evaluated on every play, but because 3B's velocity already points **away from third** (`v_to3 = -0.156` to `-2.090 m/s`), braking and reversing the hip center back inside `0.60 m` yields a negative margin (`-0.072 s` to `-0.793 s`) and **`p_out = 0.000–0.274 ≤ 0.30` (`RACE_MIN_P`)**. All throw options also fail (`p_out = 0.000`). Thus **`best = None`**.
   - **No-play branch (`live.rs:14496–14519`):** Because `self.t >= fd.up_at` (`wait_up = false`) and `self.current_slide(4)` is **`None`** (confirmed in [`pivot_slide.rs:29–36`](../../sim/crates/bb_game/src/live/pivot_slide.rs): `note_pivot_slide` only fires for `r.start == 1` at `base == 2`, never at third), lines `14516–14517` **immediately overwrite `fd.target = base_pos(3)` with the pitcher's mound `(0.000, 18.288)` and set `fd.jog_in = true` on `tick[0]`**.
3. **On `tick[1]` through `R2`'s arrival:** On all 8 plays, **`best` never changes from `None`**, `fd.target` stays locked on the pitcher's mound, and `fd.jog_in` stays `true` on every single tick. The third baseman does **not** run back to third, wait to move, clear a slide, prepare another throw, or attempt a tag — he immediately jogs toward the mound.
4. **Proof that `step_holder` *does* return when margin clears `0.30`:** In Official Standard Set 2 (`--cli-seed 1000`), on `seed 1000003166 play 214` (`P -> 3B`), 3B was pulled off third to `0.83 m`, but with `+0.465 s` margin, `carry:3B` cleared `RACE_MIN_P`, `best` chose `carry:3B`, and 3B ran back to touch third `517 ms` after control (`Force` out).

---

### 4.2 Core Comparison: 3 Failed Shortstop Feeds vs. 5 Successful Pitcher Feeds

Comparing the **3 failed `SS -> 3B` feeds** (`260/230`, `1085/214`, `1104/237`) against the **5 successful off-bag `P -> 3B` feeds** (`67/93`, `155/105`, `205/263`, `1003/53`, `1159/15`) cleanly separates **approach-to-the-bag differences** from **post-control differences**:

| Dimension | **3 Failed `SS -> 3B` Feeds** (`260/230`, `1085/214`, `1104/237`) | **5 Successful Off-Bag `P -> 3B` Feeds** (`67/93`, `155/105`, `205/263`, `1003/53`, `1159/15`) |
|---|---|---|
| **Approach — throw timing & accuracy** | SS fields deeper and releases later (`t_rel = 2.53–2.72 s`), and every throw pulls 3B **offline** (`dball3 = 1.12–1.25 m`, receiver read shifts target `max_dtgt3 = 1.10–1.33 m` off bag). | P fields near mound and releases early (`t_rel = 1.96–2.41 s`) on a straight line **right over third** (`max_dtgt3 = 0.000 m` on all 5; `dball3 = 0.25–0.69 m`). |
| **Approach — 3B path to bag** | On `260/230` & `1085/214`, 3B reaches `0.38 m` / `0.19 m` and is pulled back off the bag; on `1104/237`, he peels off at `0.81 m` before reaching `0.60 m`. | 3B starts `3.81–4.59 m` away at release and sprints **straight at third** (`first_away = NEVER`), catching the ball **in stride** short of the bag. |
| **State at control (`t_ctrl`)** | Hip center `d3 = 0.90–1.02 m` — **virtually the same distance** — but velocity points **AWAY from third (`v_to3 = -0.91` to `-2.09 m/s`)**, and `R2` is already **`1.03–2.27 m` away (`0.133–0.366 s` left)**. | Hip center `d3 = 0.72–0.94 m`, velocity points **STRAIGHT TOWARD third (`v_to3 = +4.88` to `+5.09 m/s`)**, and `R2` is still **`4.96–7.77 m` away** (`0.56–0.90 s` left). |
| **Post-control (`tick[0]`, `dt = 0.000 s`)** | `carry:3B` evaluates negative (`-0.184` to `-0.321 s`, `p_out = 0.004–0.062`), `tag_ready` (`+0.419 s`) locks out any tag, `best = None` → **`tgt = MOUND`, `jog_in = true` immediately on `tick[0]`**. | `carry:3B` evaluates **`+0.557` to `+0.903 s` (`p_out = 1.000`, `best = Some(carry:3B)`)** → keeps `tgt = 3B_BAG` (`Brake` on 3 plays preparing 1-5-3 DP; `Cross` → `RunOn` on 2 plays). |
| **Post-control (`tick[1..N]`)** | Stays `tgt = MOUND`, `jog_in = true`, `best = None` on every tick; `d3` grows to `1.20–1.43 m`; `R2` slides in safe. | Hip center crosses `< 0.60 m` in **2–4 ticks (`33–67 ms`)**, emits `BaseTouched` → `Force` out; on `67/93`, `155/105`, `205/263` immediately switches to `throw:1B` for a 1-5-3 DP. |

**Takeaway:** The divergence starts **before control** (offline SS throw pulling 3B away vs. on-line P throw met at `+5 m/s` straight toward third, plus `R2` arriving `~0.5 s` sooner on SS grounders) and is then **amplified after control** by `main`'s three proxy rules: hip-center `< 0.60 m` (no anchored corner cleat), `carry:3B` needing `p_out > 0.30` before `jog_in` aborts the step back, and the flat `0.419 s` `catch_to_tag_s` lockout even when `R2` is `0.78–0.81 m` away.

---

### 4.3 All 13 Off-Bag Plays Traced Tick-by-Tick (Separated by Pre-Catch Group & Bunt)

*Measurements below are Rust body-center coordinates (`d3`, `v_to3`, `tag_d`) and ball-to-bag-center distance (`dball3`). Shoe/cleat contact is **unknown** on `main`; the viewer cannot supply a missing foot, glove, or tag.*

#### Group A — 6 Failed Feeds Where 3B Reached the `0.60 m` Circle (`0.00–0.38 m`) and Moved Away

| Seed / Play | Feed (Type) | Min `d3` Before Pull | At Control: `d3` / `dball3` | Speed & `v_to3` at Control | Time & Dist Left (`R2` to 3B) | `carry:3B` on `tick[0]` | `tag_d` / `tag_ready − t_r2` | Post-Control Action (`tick[0..end]`) | Physical Feasibility Assessment (Body Center ≠ Shoe) |
|---|---|---:|---:|---:|---:|---:|---:|---|---|
| **`11 / 182`** | `2B -> 3B` (swing) | `0.000 m` (set) | `1.353 m` / `1.313 m` | `0.76` / `-0.76 m/s` | `0.400 s` (`2.51 m`) | `-0.163 s` (`p=0.088`) | `3.60 m` / `+0.019 s` | `tick[0]` → `MOUND`, `jog=true`, `best=None` | **Borderline return:** braking `-0.76 m/s` (`~0.09 s`) leaves `~310 ms` to step `~1.35 m` back; not guaranteed, but never attempted. |
| **`174 / 59`** | `1B -> 3B` (swing) | `0.139 m` | `1.308 m` / **`0.780 m`** | `0.16` / `-0.16 m/s` | `0.350 s` (`2.27 m`) | `-0.102 s` (`p=0.199`) | `3.35 m` / `+0.069 s` | `tick[0]` → `MOUND`, `jog=true`, `best=None` | **Plausible anchored stretch or quick return:** nearly stationary, ball only `78 cm` from bag center, `350 ms` available; hidden by `0.60 m` hip-center proxy + `jog_in`. |
| **`260 / 230`** | `SS -> 3B` (swing) | `0.376 m` | `1.022 m` / `1.194 m` | `1.01` / `-0.97 m/s` | `0.133 s` (`1.03 m`) | `-0.231 s` (`p=0.027`) | **`0.81 m`** / `+0.286 s` | `tick[0]` → `MOUND`, `jog=true`, `best=None` | **Center return unlikely (`133 ms`); tag/stretch question:** `R2` is already `0.81 m` away (inside `1.20 m` tag reach), but `catch_to_tag_s` (`0.419 s`) locks out tagging until `286 ms` after `R2` is safe. |
| **`1085 / 214`** | `SS -> 3B` (swing) | `0.187 m` | `0.899 m` / `1.248 m` | `2.12` / `-2.09 m/s` | `0.217 s` (`1.38 m`) | `-0.321 s` (`p=0.004`) | **`0.78 m`** / `+0.202 s` | `tick[0]` → `MOUND`, `jog=true`, `best=None` | **Center return impossible (`-2.09 m/s` takes `~260 ms` just to stop); tag question:** `R2` closes to `0.70 m` on `tick[1]`, locked out by `0.419 s` `catch_to_tag_s`. |
| **`1180 / 154`** | `1B -> 3B` (swing) | `0.014 m` | `0.798 m` / **`0.148 m`** | `1.45` / `-1.45 m/s` | `0.366 s` (`2.43 m`) | `-0.072 s` (`p=0.274`) | `2.99 m` / `+0.041 s` | `tick[0]` → `MOUND`, `jog=true`, `best=None` | **Receiver-read overshoot on an on-bag throw:** ball crossed **15 cm** from bag center, but an early read (`max_dtgt3 = 0.97 m`) carried 3B's center past third; `p = 0.274` missed the `0.30` gate by `0.026`. |
| **`1177 / 128`** *(Bunt — kept separate)* | **`C -> 3B` (BUNT)** | `0.000 m` (set) | `0.763 m` / **`0.870 m`** | `1.12` / `-1.12 m/s` | `0.250 s` (`1.59 m`) | `-0.085 s` (`p=0.239`) | `1.62 m` / `+0.169 s` | `tick[0]` → `MOUND`, `jog=true`, `best=None` | **Bunt force — anchored-cleat question:** 3B was set at `0.000 m` at release; throw was only `87 cm` from bag center (`d3 = 0.763 m`, just `16 cm` outside `0.60 m`). With a physical corner anchor, he likely never had to leave third. |

#### Group B — 2 Failed Feeds Where 3B Never Reached the `0.60 m` Circle (Still Moving Away at Control)

*(Note: Both had `d_ctrl < d_rel` because 3B started `2.67–3.95 m` away at release, but tick-by-tick logs prove 3B peeled off to chase an offline throw **before** reaching `0.60 m` and was already moving **away** from third at catch.)*

| Seed / Play | Feed | Closest Approach `min_d3` | At Control: `d3` / `dball3` | Speed & `v_to3` at Control | Time & Dist Left (`R2` to 3B) | `carry:3B` on `tick[0]` | `tag_d` / `tag_ready − t_r2` | Post-Control Action (`tick[0..end]`) | Physical Feasibility Assessment |
|---|---|---:|---:|---:|---:|---:|---:|---|---|
| **`1104 / 237`** | `SS -> 3B` (swing) | `0.809 m` (`t=3.178`) | `0.991 m` / `1.124 m` | `1.87` / `-0.91 m/s` | `0.366 s` (`2.27 m`) | `-0.184 s` (`p=0.062`) | `2.52 m` / `+0.053 s` | `tick[0]` → `MOUND`, `jog=true`, `best=None` | **Borderline return:** braking `-0.91 m/s` (`~0.11 s`) leaves `~255 ms` to step `~1.0 m` back to third; tight physically (not guaranteed), aborted on `tick[0]`. |
| **`1263 / 153`** | `1B -> 3B` (swing) | `1.290 m` (`t=2.741`) | `3.194 m` / `3.009 m` | `1.67` / `-0.83 m/s` | `0.150 s` (`1.07 m`) | `-0.793 s` (`p=0.000`) | `3.73 m` / `+0.269 s` | `tick[0]` → `MOUND`, `jog=true`, `best=None` | **Physically impossible:** wild throw `3.01 m` off the bag; no fielder can return `3.19 m` or tag from `3.73 m` in `150 ms`. Safe call is physically right. |

#### Group C — 5 Successful Off-Bag Catches (`d3 > 0.60 m`, All `P -> 3B`)

| Seed / Play | Feed | `d3` at Release | At Control: `d3` / `dball3` | Speed & `v_to3` at Control | `R2` Rem. Dist at Control | `carry:3B` on `tick[0]` | `BaseTouched` Delay (`t_touch − t_ctrl`) | Post-Control Sequence |
|---|---|---:|---:|---:|---:|---:|---:|---|
| **`67 / 93`** | `P -> 3B` | `4.369 m` | `0.721 m` / `0.403 m` | `4.88` / **`+4.88 m/s`** | `7.45 m` | `+0.880 s` (`p=1.000`) | **`+0.033 s`** (2 ticks, `d3=0.562 m`) | `carry(3)/Brake` → `BaseTouched` → `throw:1B` (**1-5-3 DP**) |
| **`155 / 105`** | `P -> 3B` | `4.586 m` | `0.802 m` / `0.500 m` | `4.95` / **`+4.95 m/s`** | `7.77 m` | `+0.903 s` (`p=1.000`) | **`+0.050 s`** (3 ticks, `d3=0.562 m`) | `carry(3)/Brake` → `BaseTouched` → `throw:1B` (**1-5-3 DP**) |
| **`205 / 263`** | `P -> 3B` | `4.261 m` | `0.884 m` / `0.690 m` | `5.03` / **`+5.03 m/s`** | `7.53 m` | `+0.857 s` (`p=1.000`) | **`+0.067 s`** (4 ticks, `d3=0.562 m`) | `carry(3)/Brake` → `BaseTouched` → `throw:1B` (**1-5-3 DP**) |
| **`1003 / 53`** | `P -> 3B` | `4.157 m` | `0.937 m` / `0.587 m` | `5.09` / **`+5.09 m/s`** | `5.30 m` | `+0.583 s` (`p=1.000`) | **`+0.067 s`** (4 ticks, `d3=0.588 m`) | `carry(3)/Cross` → `BaseTouched` → `RunOn` (1 out; `1B` `-0.22 s`) |
| **`1159 / 15`** | `P -> 3B` | `3.805 m` | `0.853 m` / `0.254 m` | `5.01` / **`+5.01 m/s`** | `4.96 m` | `+0.557 s` (`p=1.000`) | **`+0.050 s`** (3 ticks, `d3=0.597 m`) | `carry(3)/Cross` → `BaseTouched` → `RunOn` (1 out; `1B` `-0.24 s`) |

*(Note: Official Standard Set 2 added 9 more successful off-bag catches with the exact same mechanics: 6 `P -> 3B` on-the-run catches at `5.26–5.48 m/s`, 1 `SS -> 3B` approaching catch `1000003063/85` at `2.59 m/s`, 1 `1B -> 3B` approaching catch `1000003201/34` at `1.40 m/s`, and 1 pulled-off `P -> 3B` return `1000003166/214` that touched third `517 ms` after control.)*

---

## 5. Fact Provenance Audit: What Is Proven vs. Approximated vs. Unknown on `main`

Under D28, we never infer a touch from a call and never mistake a proxy check for physical contact. Rust owns the coordinates; the viewer cannot supply a missing foot, glove, or tag.

| Fact / Field | Source on `main` (`3bdbf7d`) | Provenance Tier | What It Does **Not** Prove |
|---|---|---|---|
| Base occupancy & outs at delivery | `Game::bases()`, `Game::outs()` before `step_pitch` | **Exact rules state** | — |
| Batted ball (`EV`, `LA`, spray, bounces) | `PitchStep.facts` (`BatContact`, `BallTouched(Ground)`) + `viz.batted` | **World physics** (3D ball kinematics) | — |
| `GloveSecured` (gather & feed catch) | `live.rs:10769–11120` radial `REACH` / `RECEIVE_REACH` (`1.5–2.1 m`) + Gaussian `POCKET`/`RIM` draw | **Approximation** (radial catch sphere + RNG draw) | Does not prove 3D hand/glove pocket entry, 25 ms closure, or fixed-bone reachability. |
| `BaseTouched { holding_ball: true }` | `live.rs:14333`: `(base_pos(3) - fd.pos).norm() < BAG_TOUCH_M` (`0.60 m`) | **Approximation** (2D body-center circle) | Does **not** prove where a shoe/cleat was, which foot touched third, whether a heel stayed anchored during a stretch, or whether a shoe clipped a corner while hips were `0.61–1.2 m` away. |
| `BaseTouched { holding_ball: false }` (`R2` at 3B) | `live.rs:13591`: 1D basepath `r.s >= 3 * 27.432 m` | **Approximation** (1D arc-length crossing) | Does **not** prove lead cleat vs. hand touch, slide pop-up/overslide, or slide-lane clearance around 3B's legs. |
| `TagContact` | `live.rs:14298`: `tag_distance < tag_reach_m` (`1.2 m`) after `catch_to_tag_s` (`~0.41–0.42 s`) | **Approximation** (center-to-runner distance + flat delay) | Does **not** prove glove-to-body sweep contact or explain why a receiver `0.78–0.81 m` from `R2` cannot drop a quick tag in `< 0.42 s`. |
| `ChoiceTrace` (`options`, `runners`, `margin`, `p_out`) | `live/choice_trace.rs` + `live/holder.rs` | **Player internal estimate** (separates holder `seen_goal` from runner `audit_intended`) | Not emitted when `holder_act` hits `no_play_jog_in` (`live.rs:14496`), hiding `carry:3B` rejections on all 8 failed feeds unless instrumented. |
| Fielder & runner positions / velocities | `PitchStep.viz.actors` (`60 Hz` sampled centers) | **Recorded body-center track** | Center-of-mass trajectory only; no joints, footfalls, shoe boxes, torso facing, or sightline. |
| Cover assignment (`Role::Cover(3)`) | Internal `live.rs:10405` (`[3B, SS, P]`) | **Internal only / inferred** | Not exported on `PitchStep` when no throw to 3B occurs. |

### Smallest Future Read-Only Changes to Expose Missing Facts

1. **Emit a `choice_trace` entry on `no_play_jog_in` (`live.rs:14496`, ~1 line):** Calling `self.trace_choice(by, "hold", 0, false, None, &options)` (already a no-op outside `choice_trace::capture`) exposes the exact rejected `options` table on `no_play_jog_in` plays — including all 8 off-bag feeds — without needing temporary instrumentation.
2. **Export active `Role::Cover(1..=4)` in `choice_trace` or optional debug metadata:** Lets any study verify who broke to cover third even when the ball went elsewhere.
3. **Share PR #1133's physical body telemetry when extended to 3B:** Cleat-to-bag contact intervals, back-foot lift time, 25 ms glove closure timestamps, and runner-vs-fielder torso/leg clearance.

---

## 6. Third-Base Research (Repository Footage, MLB Video, and Coaching Mechanics)

### Existing Repository Calibration & Footage References

- **[`docs/calibration/2026-12-08-double-plays.md`](2026-12-08-double-plays.md) (§13):** MLB 2024 1st-&-2nd pitcher-throw-to-third benchmark (~4%). Our 900-game data (`17.2%` across all 3 standard sets) shows the earlier 63–65% bug is gone, but `P -> 3B` remains elevated by zero-interference `1-5-3` turns and effortless `+5.3 m/s` on-the-run catches.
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
| **1a. Clean 3B Carry Force** | `npm run export -- 65 --inning 9 bottom` | **Exh Seed 65, Play 312** (B9, 2 out) | 3B gathers `5.62 m` out moving toward third (`+2.13 m/s`), carries across bag (`t = 3.205 s`), `R2` out (`+0.362 s`). | 68-tick carry choice, body center `< 0.60 m` (`0.566 m`) before `R2`. | Exact cleat touch, which foot, slide-lane clearance (`R2` slide `t_leave = 3.171 s`). |
| **1b. Clean SS → 3B Force Feed** | `npm run export -- 5 --inning 7 bottom` | **Exh Seed 5, Play 240** (B7, 1 out) | SS skips `-0.028 s` 2B option, feeds set 3B (`d3 = 0.00 m`, `0.24 m/s`), `R2` out (`+0.362 s`). | SS choice table, release, 3B center on bag, `GloveSecured` + `BaseTouched` at `3.426 s`. | Ball secured `1.52 m` from bag while 3B center is `0.00 m` (radial reach proxy, no 25 ms closure). |
| **2a. Pulled-Off SS → 3B Feed (Tag Lockout)** | `npm run export -- --average-players 260 --inning 7 bottom` | **Std Seed 260, Play 230** (B7, 1 out) | SS throws offline (`1.19 m`); 3B pulled `1.02 m` off bag (`-0.97 m/s`), catches `133 ms` before `R2` (`tag_d = 0.81 m`), immediately jogs toward mound on `tick[0]`. | `d3 = 1.02 m`, `v_to3 = -0.97 m/s`, `tgt = MOUND` on `tick[0]`, `tag_ready` `+286 ms` late, `R2` safe. | Whether anchored cleat could reach `1.19 m` or quick tag sweep could reach `R2` in `< 133 ms`. |
| **2b. Pulled-Off 1B → 3B Feed (Ball 78 cm from Bag)** | `npm run export -- --average-players 174 --inning 3 top` | **Std Seed 174, Play 59** (T3, 0 out) | 1B throws `0.78 m` from bag center; 3B pulled to `1.31 m` (`-0.16 m/s`), catches `350 ms` before `R2`, immediately jogs toward mound on `tick[0]`. | `d3 = 1.31 m`, `dball3 = 0.78 m`, `dt_avail = 350 ms`, `tgt = MOUND` on `tick[0]`. | Whether anchored back cleat (`dball3 = 0.78 m`) or 1-step foot return in `350 ms` beats `R2`. |
| **2c. Successful Off-Bag P → 3B Catch on the Run** | `npm run export -- --average-players 67 --inning 3 bottom` | **Std Seed 67, Play 93** (B3, 1 out) | P feeds straight over third; 3B sprints in at `+4.88 m/s`, catches `0.72 m` short, crosses `0.60 m` **33 ms later**, turns **1-5-3 DP**. | Approach `+4.88 m/s`, `carry:3B` kept `tgt = 3B_BAG`, `BaseTouched` `+33 ms`, 1-5-3 DP. | Exact stride footfall timing on the corner and throw alignment across diamond. |
| **2d. Pulled-Off Receiver Who *Did* Return (Std Set 2)** | `npm run export -- --average-players 1000003166 --inning 7 top` | **Std Set 2 Seed 1000003166, Play 214** (T7, 1 out) | P feeds third; 3B pulled off to `0.83 m`, has enough margin (`+0.465 s`) so `carry:3B` clears `0.30`, returns to touch 3B `517 ms` later (`Force` out). | `d3 = 0.83 m`, `pulled = true`, `touch3 = ctrl + 0.517 s`, `Force` out. | Real footwork and braking/re-acceleration geometry vs. `carry_step`. |
| **3a. Difficult Plant-and-Reverse Return** | `npm run export -- 83 --inning 5 bottom` | **Exh Seed 83, Play 133** (B5, 0 out) | 3B gathers `10.03 m` out moving away (`-2.67 m/s`), plants, reverses, beats `R2` (`+0.660 s`). | Gather velocity away, 128-tick carry, center `< 0.60 m` at `3.196 s`. | Real footing/deceleration from `-2.67 m/s` and slide-lane clearance. |
| **3b. 61 cm Near-Miss & Settle Slide** | `npm run export -- --average-players 16 --inning 6 top` | **Std Seed 16, Play 154** (T6, 1 out) | 3B gathers `0.61 m` from bag at `7.09 m/s` (1 cm outside `0.60 m`), slides 5+ m during `0.90 s` settle, throws wildly to 1B off RF wall. | Gather `0.61 m`, no `BaseTouched`, choice delayed `0.90 s`, wild throw. | Whether a real cleat crossed the `0.38 m` base at gather. |
| **4. Decisions to Go Elsewhere** | `npm run export -- 29 --inning 3 bottom` & `npm run export -- 26 --inning 6 top` | **Exh 29/61** (B3, 0 out) & **Exh 26/136** (T6, 1 out) | `29/61`: 3B charges slow roller `18.07 m` out, rejects `-1.754 s` SS cover, throws to 1B. `26/136`: SS passes up `+1.646 s` at 3B for a 6-4-3 DP. | Explicit `choice_trace` comparisons in both plays. | Barehand pickup physics (`29/61`); 2B pivot timing (`26/136`). |
| **5. Force Removed → Tag Required** | `npm run export -- --average-players 30 --inning 5 top` | **Std Seed 30, Play 165** (T5, 0 out) | SS steps on 2B first (`Force` on `R1`), throws to 3B (`force = false`); 3B catches on bag (`0.38 m`), gets no force out, tags sliding `R2` out (`OutKind::Tag`). | `force = false` in `choice_trace`, no erroneous force out, `TagContact` → `OutKind::Tag`. | Exact 3D tag sweep geometry onto slide. |

---

## 8. Focused Tests (Parity, Invariants, and Classification Logic)

[`sim/crates/bb_game/tests/third_base_force.rs`](../../sim/crates/bb_game/tests/third_base_force.rs) runs **8 focused tests** (`4` live behavior/parity tests finding plays dynamically with zero hardcoded seed/play expectations per `AGENTS.md` rule 9, plus `4` unit tests directly exercising the report's shared [`classify.rs`](../../sim/crates/bb_game/examples/third_base_force/classify.rs) code):

1. `observing_third_base_forces_leaves_standard_games_unchanged` — Byte-for-byte identical `digest` and `log` between `record=false` and `record=true` + `choice_trace::capture` across standard games containing carries, feeds, and decisions elsewhere.
2. `observing_third_base_forces_leaves_exhibition_games_unchanged` — Same parity assertion on exhibition games (`exhibition(seed)`).
3. `third_base_force_calls_match_recorded_facts_and_force_status` — Verifies choice trace structural consistency, matching `BaseTouched`/`TagContact` fact for every `OutKind::Force` on `R2`, and zero force outs credited after a trailing runner is already retired.
4. `third_base_study_is_repeatable_for_same_seed` — Verifies deterministic `digest`, `log`, and observed summaries across repeated runs.
5. `classify_third_rejection_preserves_missing_estimate_and_dp_cutoff` — Exercises `classify_third_rejection`, `best_third_option`, `chosen_option`, and `ThirdRejectionReason::as_str`, proving `p_out: None` and `NaN` map to `MissingEstimate` (never `BelowGate`) and verifying the unified `DP_SECOND_OUT_MIN_P = 0.30` cutoff (`0.29` → `LostToHigherValue`, `0.31` → `LostToDoublePlay`).
6. `classify_feed_reception_handles_planned_receiver_who_never_gets_ball` — Exercises `classify_feed_reception` for an unrecovered wild throw (`None`), an errant throw backed up by `LF` far from third, a different fielder catching at third (`SS` instead of planned `3B`), and a clean planned reception.
7. `classify_holder_decisions_tracks_changed_decision_after_catch` — Exercises `classify_holder_decisions` for an abandoned 3B carry switched to a 2B throw (without touching 3rd), a completed 5-3 DP carry-then-throw (touching 3rd), an SS carry-to-2B switched to throw-to-3B, and an unchanged direct feed.
8. `cli_seed_matches_bb_cli_standard_second_set` — Verifies `cli_first_seed(0) == 0` and `cli_first_seed(1000) == 1_000_003_000`.

**Focused test result:** `8 passed; 0 failed; 0 ignored` (`cargo test --locked -p bb_game --test third_base_force`); `0` warnings from `cargo clippy --locked --no-deps` on both new targets; `rustfmt --edition 2024 --check` passed on all 3 Rust files.

---

## 9. Recommendation: The Smallest Physical Case at Third Base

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
