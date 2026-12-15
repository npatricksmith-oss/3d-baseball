# Ground-ball hits: reproducing TASKS `.308` on main `29372529` (2026-12-14)

First-pass measurement and diagnosis on branch `agy/ground-ball-hits` from `origin/main` (`29372529`). **Measurement only: no sim code changed.**

## 1. Summary

1. **The `.308` headline gap in `TASKS.md:65` is stale and already closed on `main`.** Standard 300-game runs on `29372529` give a ground-ball hit rate (`LA < 10°`, `classify_bip`) of **`.241` on `--seed 0` and `.241` on `--seed 1000`**, slightly *below* MLB 2024's `.245` (`calibration-targets.md` target `~.240`, envelope `.200–.280`). The `.308` line in `TASKS.md:65` dates from `2026-11-17` (`1326c1d1`); five physical/fielding updates landed since then (Brosnan/McNitt ground ploughing `2026-12-02`, viewing-time glove muffs `2026-12-05`, pitcher chest-start glove `2026-12-06`, infielder `0.15 s` reaction `2026-12-08`, ground air drag and grass `μ_r = 0.10` `2026-12-13`, and outfield `0.20 s` reaction `2026-12-13`).
2. **However, `.241` is right for the wrong reasons — four opposing gaps cancel out:**
   - **Too many infield hits (`8.8–8.9%` of GBs vs MLB `~5–6%` [est]):** `28%` of all IFHs (`68/241` in 100 games = **`2.5%` of all ground balls**) are throws that `1B` secures **at or before** the batter touches first base (`0.20–0.59 s` early in traced plays), yet no force out is recorded because `receiver_reads` (`live.rs:9512–9514`) pulls `1B` off the bag. Another `29%` (`71/241`, `70` no-throw) are diving stops followed by `DIVE_GETUP_S = 1.5 s`.
   - **Wrong spray direction (`+2.5 to +3.5 pp`):** Only `31.6%` of sim grounders are pulled `≥ 20°` (MLB `52%`), and `21.1%` go up the middle `±8°` (MLB `11%`). Against Savant 2024 pull-shaded infielders, pull GBs (`≥ 20°`) hit only `.170` (`Pull-mid +8..+20°`: `.098`), while opposite-field GBs hit `.377` (`-20..-8°`) to `.500` (`-50..-30°`). On MLB's direction mix, sim GB BA is already ~`.205–.215`.
   - **Too few grounders through the infield (`15.1%` vs MLB `~18–20%` [est]):** Center (`-8..+8°`) hits only `.268` vs MLB `.390` (`−12.2 pp`), and `100+ mph` GBs hit `.413` vs MLB `.441` (`−2.8 pp`). The pitcher still fields `10.6%` of all GBs (MLB `6.9%`) and `28.7%` of center GBs, with near-zero deflections to other infielders, while `0.15 s` infield reaction and forward-run `1.5 m` dives convert through-balls into outs or diving IFHs.
   - **Excess negative-LA choppers (`−2.1 pp`):** `< 0°` is `75.8%` of sim GBs (Savant 2025 `69.5%`), and `0–10°` hard grounders are only `24.2%` (Savant `30.5%`), while overall GB share of BIP is `54.5%` (MLB `42.7%`).
3. **Why no code was changed here:** Fixing the clearest fielding bug (`1B` stepping off the bag on reachable throws) alone would drop headline GB BA from `.241` to ~`.220` and runs/team-game from `3.33 [3.40]` to ~`3.1–3.2` (further below MLB `4.39`), because the batting direction/LA mix and through-the-infield shortfall are separate mechanisms.

---

## 2. Measurements

### 2.1 Standard 300-game runs (`sim-cli games --n 300`, `29372529`)

Commands: `cargo run --release --no-default-features -p bb_cli -- games --n 300 --seed 0` and `--seed 1000`.

| Metric | `--seed 0` | `--seed 1000` | MLB 2024 / Target |
|---|---:|---:|---:|
| Runs / team-game | 3.33 | 3.40 | 4.39 (env 3.5–5.5) |
| PA / team-game | 38.3 | 38.2 | — |
| Pitches / game | 282 | 282 | ~294 |
| K% / BB% / HBP% | 19.4 / 11.8 / 0.7 | 19.6 / 11.9 / 0.7 | 22.6 / 8.2 / 1.1 |
| HR / PA | 2.17% | 2.28% | 2.99% |
| Reached on BIP | 28.8% | 29.2% | — |
| **GB (`<10°`) share / hit** | **54.8% / .241** | **54.1% / .241** | **42.7% / .245** |
| GB FC / 2+ outs | .050 / .074 | .054 / .078 | — |
| LD (`10–25°`) share / hit | 17.5% / .632 | 18.1% / .610 | ~21% / .680 |
| FB (`25–50°`) share / hit | 18.2% / .067 | 18.6% / .078 | ~29% / .130 |
| PU (`>50°`) share / hit | 9.5% / .001 | 9.2% / .001 | ~7% / .020 |
| Rules warnings | none | none | none |

### 2.2 Breakdown of 8,301 ground balls (`pitcher_gb_probe`, 300 games, seeds 0–299)

Total GB (`LA < 10°`): **8,301** — Hits **1,995 (`.240`)** = **1,253 Through (`15.1%`)** + **742 Infield-touch hits (`8.9%`)**; FC **411 (`.050`)**; Outs **5,895 (`.710`)**.

*(Raw Savant CSVs are not committed to the repo and this run is offline, so MLB comparisons below come from the repo's Savant 2024/2025 tables in [2026-12-06-pitcher-ground-balls.md](2026-12-06-pitcher-ground-balls.md), [2026-12-06-opus-pitcher-ground-balls-review.md](../reviews/2026-12-06-opus-pitcher-ground-balls-review.md), [2026-11-15-ev-la-bins.md](2026-11-15-ev-la-bins.md), and [2026-12-08-double-plays.md](2026-12-08-double-plays.md).)*

#### By exit velocity

| EV (mph) | Sim n (share) | Sim Hit | Thru / IFH | Sim P-1st | MLB P-1st (2024) | MLB Hit (notes) |
|---|---:|---:|---:|---:|---:|---:|
| `< 60` | 575 (6.9%) | .162 | 0.0% / 16.2% | 38.8% | 32.6% | — |
| `60–70` | 811 (9.8%) | .106 | 1.7% / 8.9% | 22.3% | 15.5% | — |
| `70–80` | 1,135 (13.7%) | .124 | 3.6% / 8.8% | 13.7% | 6.4% | — |
| `80–90` | 1,585 (19.1%) | .162 | 8.0% / 8.1% | 9.1% | 3.6% | — |
| `90–100` | 2,418 (29.1%) | .283 | 20.2% / 8.1% | 5.5% | 2.8% | — |
| `100+` | 1,777 (21.4%) | **.413** | 32.8% / **8.6%** | 2.7% | 2.6% | **.441** (review P3-6) |

Two anomalies jump out: (1) `8.1–8.6%` of **90–130 mph** grounders become infield-touch hits (nearly flat with exit speed!), and (2) `100+ mph` hit rate (`.413`) is now 2.8 points *under* MLB (`.441`), down from `.510` on 2026-12-06.

#### By launch angle

| LA (deg) | Mean EV | Sim n (share) | Sim Hit | Thru / IFH | MLB share of GB (Savant 2025) |
|---|---:|---:|---:|---:|---:|
| `< -15°` | 79.5 mph | 3,779 (45.5%) | .125 | 2.0% / 10.5% | — |
| `-15..−5°` | 91.1 mph | 1,563 (18.8%) | .164 | 8.4% / 8.0% | — |
| `-5..0°` | 92.6 mph | 951 (11.5%) | .297 | 20.1% / 9.6% | — |
| *Subtotal `< 0°`* | — | *6,293 (75.8%)* | *.161* | *6.2% / 9.9%* | ***69.5%*** |
| `0..+5°` | 94.5 mph | 1,020 (12.3%) | .404 | 33.1% / 7.3% | — |
| `+5..+10°` | 94.7 mph | 988 (11.9%) | .578 | 52.2% / 5.6% | — |
| *Subtotal `0..+10°`* | — | *2,008 (24.2%)* | *.490* | *42.5% / 6.5%* | ***30.5%*** |

#### EV × LA hit-rate grid (sim, n in parentheses)

| EV \ LA | `< -15°` | `-15..−5°` | `-5..0°` | `0..+5°` | `+5..+10°` |
|---|---:|---:|---:|---:|---:|
| `< 70 mph` | .135 (1,110) | .057 (123) | .119 (67) | .154 (39) | .170 (47) |
| `70–80 mph` | .113 (708) | .068 (190) | .141 (85) | .123 (81) | .366 (71) |
| `80–90 mph` | .101 (809) | .093 (289) | .220 (173) | .262 (183) | .466 (131) |
| `90–100 mph` | .128 (838) | .184 (539) | .316 (316) | .435 (347) | .603 (378) |
| `100+ mph` | .175 (314) | .261 (422) | .400 (310) | .532 (370) | .687 (361) |

#### By direction (pull-relative and field-angle)

Pull-relative (`+` = pull side, `−` = opposite field):

| Band | Sim n (share) | Sim Hit | Thru / IFH | P-1st |
|---|---:|---:|---:|---:|
| Pull line `[+30..+50°)` | 1,298 (15.6%) | **.111** | 2.4% / 8.7% | 3.1% |
| Pull hole `[+20..+30°)` | 956 (11.5%) | .251 | 12.0% / 13.1% | 3.0% |
| Pull-mid `[+8..+20°)` | 1,344 (16.2%) | **.098** | 5.1% / 4.7% | 8.7% |
| Center `[-8..+8°)` | 1,754 (21.1%) | **.268** | 20.2% / 6.6% | **28.6%** |
| Oppo-mid `[-20..−8°)` | 1,158 (14.0%) | **.377** | 26.7% / 11.1% | 6.6% |
| Oppo hole `[-30..−20°)` | 680 (8.2%) | .222 | 16.0% / 6.2% | 2.2% |
| Oppo line `[-50..−30°)` | 688 (8.3%) | **.500** | 38.7% / 11.3% | 2.5% |

- Pull `≥ +20°` share: **Sim `31.6%` vs MLB `52%`** (`2026-12-06-pitcher-ground-balls.md` §7). Pull / Center / Oppo (`±15°`): `38.4% / 39.4% / 22.2%`.
- Field-angle bands vs MLB (review P3-6, 4 Savant 2024 weeks):
  - Center `[-8..+8°)`: Sim **`.268`** (21.1% share) vs MLB **`.390`** (11% share) — **12.2 points too low**.
  - Left side `[-20..−8°)`: Sim **`.216`** vs MLB **`.169`** (was `.265` on 2026-12-06).
  - Right side `[+8..+20°)`: Sim **`.240`** vs MLB **`.230`** (was `.291` on 2026-12-06).

#### By first fielder to touch (`d ≤ RIM = 0.12 m`)

| Fielder | First-touch n (share) | Hits (Hit% of touched) | FC | Whiffed 1st attempt |
|---|---:|---:|---:|---:|
| P | 884 (10.6%, MLB 6.9%) | 70 (.079) | 17 | 1 |
| C | 8 (0.1%) | 1 (.125) | 1 | 0 |
| 1B | 1,254 (15.1%) | 92 (.073) | 63 | 6 |
| 2B | 1,572 (18.9%) | 139 (.088) | 111 | 6 |
| **3B** | 1,702 (20.5%) | **256 (.150)** | 119 | 12 |
| **SS** | 1,625 (19.6%) | **184 (.113)** | 97 | 3 |
| LF / CF / RF | 331 / 464 / 461 (15.1%) | 1,253 (.998) | 3 | 0 |

### 2.3 Infield-hit and routine-play diagnosis (`run_env_diag`, 100 games, seeds 0–99)

2,724 GBs: **Through 394 (`14.5%`)**, **IFH 241 (`8.8%`)**, **Outs 2,089 (`76.7%`, 209 2+ outs)**, Hit `.233`. Home-to-1B: RHB `4.563 s` (n=1,429), LHB `4.379 s` (n=1,151).

- **Routine GB (`< 95 mph, ≤ 3 m` of P/1B/2B/3B/SS):** `869/963` = **`90.2%`** out (target `≥ 96%`, envelope `≥ 93%`). Failures (`94`): `37` Through (predominantly balls passing within 3 m of the pitcher that his chest-start glove now lets by) and `57` IFH.
- **IFH breakdown (`241` plays = `8.8%` of all GBs):**
  - **Diving-caught IFHs:** `71` (`29%` of IFHs, `2.6%` of GBs) — **`70/71` (`98.6%`) have no throw**. Across all GBs, infielders attempted `118` dives (`1.18/game`): `96` (`81%`) caught clean (`71` IFH, `25` out = `21.2%` out conversion), `12` missed through.
  - **Non-diving no-throw IFHs:** `50` (`21%` of IFHs, `1.8%` of GBs) — slow choppers/rollers (`<-15°` has `11.2%` IFH).
  - **Thrown before batter touched 1B (`121` plays):**
    - **`68` (`28%` of all IFHs, `2.5%` of all GBs): `1B` secured the throw at or before `t_1b`, yet no force out was recorded (`1B_sec <= t_1b` with no timely `BaseTouched { holding_ball: true }`).**
    - `38`: threw to another base with 0 outs recorded.
    - `13`: `1B` secured after `t_1b` (beat out a clean throw).
- **Sampling the `1B_sec <= t_1b` plays** (80 printed `[IFH sample]` lines across the 10 chunks contained 25 such `pos3` plays, almost all thrown by `3B` and `SS`):
  - **`8/25` (`32%`)** were secured **`≤ 1.35 m`** from first base (`s=81/7`: `0.45 m`, `+0.29 s` early; `s=90/255`: `0.51 m`, `+0.27 s` early; `s=42/149`: `0.81 m`, `+0.27 s`; `s=10/216`: `0.82 m`, `+0.29 s`).
  - **`14/25` (`56%`)** were secured **`1.35–2.10 m`** from first base (inside `1B`'s `2.10 m` bag stretch: e.g., `s=20/127` `1.43 m`, `s=30/322` `1.41 m`, `s=81/82` `1.81 m` and `+0.59 s` early).
  - Only **`3/25` (`12%`)** were `> 2.10 m` from first base.
  - One additional sampled play (`s=72/356`) was a `3-1` feed to `P` covering first: `P` caught the ball `0.41 m` from first base `+0.54 s` early, but ran past the bag at full speed without touching it and turned around too late.

---

## 3. Root causes in the code

1. **First baseman stepping off the bag on reachable throws (`+2.2–2.5 pp` GB BA; primary cause of excess IFHs and `3B` 15.0% / `SS` 11.3% hit rates):**
   - `sim/crates/bb_game/src/live.rs:9512–9514` (`receiver_reads`):
     `let near = |p: &Vec3| m::hypot(p.x - bag.x, p.y - bag.y) <= BAG_REACH_FRAC * RECEIVE_REACH;`
     `let on_bag = !*relay && (1..=4).contains(to_base) && near(catch_at) && near(read_at);`
   - `BAG_REACH_FRAC` (`0.9`, `live.rs:1155`) × `RECEIVE_REACH` (`1.5 m`, `live.rs:907`) = **`1.35 m`**. It was never updated when `bag_stretch` (`live.rs:10024–10040`, `BAG_STRETCH_GAIN_M = 0.6 m` at `live.rs:1161`) expanded set-on-bag force reach to **`2.10 m`** (noted as an unmeasured planning limit in `2026-12-06-codex-stretch-review.md:37`).
   - Worse, requiring `near(read_at)` tests the **un-weighed noisy throw read** from `receiver_read` (`live.rs:9431–9485`), where `read_vel_frac` (`0.04`, `live.rs:1176`) and `DEPTH_STRETCH` (`3.0`, `live.rs:148`) create `~1.5–2.5 m` σ over a `35–44 m` (`~1.2 s`) throw from `3B` or `SS`. On traced plays `81/7` and `10/216` (`trace_play` + `throw_choices_play`), `1B` was already standing on the bag, then stepped `1.06–1.19 m` off it (`> BAG_TOUCH_M = 0.60 m`, `live.rs:1729`) during mid-flight to catch dead-center in-air throws (`0.45 m` and `0.88 m` from first) `0.28–0.29 s` before the batter arrived; he then missed the force check (`live.rs:11506`) and could not carry back to the bag in time (`live/holder.rs:276–290`).

2. **Batted-ball direction and launch-angle distribution (batting; `+2.5–3.5 pp` from spray, `−2.1 pp` from `<0°` choppers):**
   - `sim/crates/bb_agents/src/swing.rs:341–350, 391–408` and `sim/crates/bb_physics/src/contact.rs:164–215`: the known direction gap (PLAN D20; `2026-12-01-plate-discipline-remeasure.md` §6/§11) sends only `31.6%` of grounders `≥ 20°` pull (MLB `52%`) and `21.1%` within `±8°` of center (MLB `11%`), while producing `54.5%` GBs (MLB `42.7%`) with `75.8%` below `0°` (Savant 2025 `69.5%`).
   - `sim/crates/bb_game/src/play.rs:311–334` (`SAVANT_INFIELD_{RHB,LHB}_{STANDARD,DP}`) correctly uses MLB 2024 pull-shaded positions, so the under-pulled sim balls hit straight into the opposite-field holes (`Oppo line .500`, `Oppo-mid .377`) instead of the pull-side defenders (`Pull-mid .098`, `Pull line .111`).

3. **Too-tight through-the-infield defense (`−3 to −4 pp`):**
   - **Pitcher share and no deflections:** `sim/crates/bb_game/src/live.rs:86, 90, 97–100, 8895` (`PITCHER_GLOVE_Z = 1.1 m`, `GLOVE_SPEED_MPS = 2.3 m/s`) cut hard comebackers, but the pitcher still fields `10.6%` of GBs (MLB `6.9%`) and `28.7%` of `-8..+8°` GBs (`70–90 mph`: `9–14%` vs MLB `3.6–6.4%`), with zero deflected singles (`2026-12-08-double-plays.md` §9). Separately, `scan_from` (`live.rs:6001–6077`) and `seen_intercept` (`live.rs:6820–6829`) still omit `pitcher_glove_reaches` (TASKS §6 P2-1), letting `1B` (`grounder_break`, `live.rs:6761`) or middle infielders occasionally defer to a pitcher who cannot glove the ball.
   - **Infield range and dives:** `IF_REACTION_S = 0.15 s` (`play.rs:145`), `REACH = 1.0 m` (`live.rs:36`), `STRETCH = 0.4 m` (`live.rs:64`), and `DIVE = 1.5 m` (`live.rs:45`, applied even on forward runs where `2026-12-07-reach-and-dive.md` §2 P2-1 notes the goalkeeper lateral-dive source does not apply) hold through-the-infield hits to `15.1%`, center `-8..+8°` to `.268` (MLB `.390`), and `100+ mph` GBs to `.413` (MLB `.441`). Clean infield dive catches (`81%`) then turn into `DIVE_GETUP_S = 1.5 s` (`live.rs:47`) no-throw IFHs (`70/71`) instead of cleanly-through singles or outs.

4. **Other parameters checked and confirmed not the main driver:**
   - **Runner home-to-first:** `LEAGUE_TAU_S = 0.76 s` (`bb_agents/src/running.rs:14`) gives `4.56 s` RHB / `4.38 s` LHB (slightly *slower* than MLB average ~`4.30–4.35 s` RHB, `4.20–4.30 s` LHB — runners are not beating throws too easily).
   - **Ground bounce/roll:** `DIRT` / `GRASS` ploughing and `mu_r = 0.10` (`bb_physics/src/ground.rs:41–44`) already match MLB first-bounce distances (`2026-12-13-hard-grounder-pickup.md` §1); grass roll speed is within `~0.2–0.35 s` at the outfielder.
   - **Infield exchange:** `INFIELD_SET_TRANSFER_50_S = 0.93 s`, `INFIELD_TRANSFER_50_S = 0.65 s`, `RUSH_MIN_FRAC = 0.88` (`bb_agents/src/throwing.rs:48, 241, 252`) are sourced (`2026-12-07-runner-race.md` §8–10); only `13` of `241` IFHs in 100 games beat a clean throw to `1B` (`1B_sec_after_1b`).

---

## 4. What was changed

Nothing in `sim/`. Per the task brief, changing `receiver_reads` alone would move headline GB BA *away* from MLB (`.241 → ~.220`) and drop runs/team-game further below MLB (`3.33 [3.40] → ~3.1–3.2`), while the `.308` gap itself is already gone. Only this calibration note was added.

---

## 5. What to try next (in order)

1. **Close/update the stale `TASKS.md:65` entry** (`Ground-ball hits .308 against .245.`) and replace it with the real sub-component gaps (IFH vs through-the-infield split and `1B` step-offs).
2. **Fix `receiver_reads` (`live.rs:9512–9514`) on force throws to a bag** (after checking with the owner, as it will drop runs by ~0.2 and expose the through-the-infield deficit):
   - Use the set-on-bag stretch radius (`BAG_REACH_FRAC * (RECEIVE_REACH + BAG_STRETCH_GAIN_M) ≈ 1.89 m`, height-adjusted) when `force_pending_at(to_base)` is true.
   - Stop letting an un-weighed noisy `read_at` pull `1B` off first base when `catch_at` is inside reach — e.g. step off only once `read_at`'s uncertainty shrinks near arrival, or test `catch_at` alone until late in flight, while keeping `a_throw_passing_beyond_reach_of_the_bag_draws_the_receiver_off_it` (`live.rs:15924`) passing.
   - Separately inspect `3-1` pitcher-covering-first overrun (`s=72/356`).
3. **Investigate the center / through-the-infield deficit (`.268` vs MLB `.390` at `-8..+8°`; `15.1%` through overall):**
   - Model forward-run dives relative to the fielder's velocity (`2026-12-07-reach-and-dive.md` §5 P2-1) so infielders do not gain a full `1.5 m` lateral lunge on forward sprints.
   - Re-check `IF_REACTION_S = 0.15 s` on balls hit straight/near-middle (Kasai et al. 1970 noted slower onset on middle balls, `2026-12-07-infield-start.md` §5) and pitcher deflections/hand speed (`2026-12-08-double-plays.md` §9).
4. **Re-measure GB BA after the batting direction/foul work (TASKS §4):** once pull share moves from `31.6%` toward MLB's `52%` and `0–10°` GB share moves from `24.2%` toward `30.5%`, re-run `gb_hit_direction_mix.py` against fresh Savant CSVs to verify both headline GB BA and every spray/EV cell.

---

## 6. What could not be done

- **Direct Savant CSV reweighting (`analysis/statcast/gb_hit_direction_mix.py` and `pitcher_gb_by_speed.py`):** raw weekly Savant CSVs are not committed to the repo and this unattended sandbox has no network access, so MLB cell comparisons rely on the Savant 2024/2025 tables already published in `docs/calibration/` and `docs/reviews/`.
- **`TASKS.md` was not edited** to avoid merge conflicts on a shared root tracker (`AGENTS.md` rule 5).
