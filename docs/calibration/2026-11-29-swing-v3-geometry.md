# Swing v3 geometry, launch budget, and spin-table refit (2026-11-29)

Calibration record for PLAN D23 (`work/base-swing-visuals`, Swing v3 continuous per-batter 3D Stance → Follow-Through swing, with Opus 5.5 review fixes).

## 1. Motivation and sources

Swing v2 placed the batter's box pivot at `(pivot_x = −0.95 m, pivot_y = +0.30 m)` and middle-plate contact at `contact_y0 = +0.35 m`, only `0.05 m` ahead of the torso. In 3D that placed the batter standing forward of the front edge of the plate and forced the hands almost directly beside the ribs at contact.

Source measurements:
- **Statcast bat-tracking** (`docs/research/swing/9-step0-data.md` §3, `docs/research/swing/11-stance-depth.md` §3): mean lateral intercept `|x| = 36.9 in` (`0.94 m`; `0.918 m` off-plate mean), mean forward intercept `y = 30.5 in` (`0.775 m`) ahead of the batter's center of mass; plate-relative middle contact near `+0.505 m` (front edge of home plate is `y = +0.432 m`).
- **Official batter's box** (`client/Source/BaseballClient/BbPark.cpp`): chalk lines span `y ∈ [−0.70 m, +1.13 m]`, `|x| ∈ [0.37 m, 1.59 m]`.
- **Fortenbaugh (2011) [4] and Welch et al. (1995) [3]** (`docs/research/swing/swing-synthesis.md`): launch bat elevation `39–44°` (base `+41°`), launch azimuth `−218°`, post-contact high extension `+28°` at `+150 ms`, and ~`42–55°` 3D arm-to-bat lag at contact with bent elbows.

## 2. Parameter changes

| Parameter | Swing v2 (`f9da8a3`) | Swing v3 (D23) | Why and why it stops here |
| :--- | :---: | :---: | :--- |
| `pivot_x` [E] | `−0.95 m` | `−0.92 m` | Aligned to Statcast's `0.918 m` off-plate mean while staying centered in the batter's box. |
| `pivot_y` [E] | `+0.30 m` | `−0.05 m` | Moved `0.35 m` deeper toward the catcher. `11-stance-depth.md` §3 suggested `−0.28 m` (0.78 m behind a `+0.50 m` contact), which exceeded the UE5 mannequin's arm reach (`55.1 cm` upper+forearm + `7 cm` grip) on outside low pitches during stride/contact. `−0.05 m` keeps both feet cleanly inside the official box and holds `0.0 cm` handle-lock error with naturally bent elbows across all logged LHB/RHB swings. |
| `contact_y0` [E] | `+0.35 m` | `+0.44 m` | Moved `+0.09 m` forward to the front edge of home plate (`0.432 m`), giving `0.49 m` torso-to-contact depth (vs v2's `0.05 m`) and natural ~42–55° 3D lag without over-reaching outside pitches. |
| `bat_peak` (`τ_b`) [E] | `+0.010 s` | `+0.008 s` | Slight shift in the bat angular-rate peak inside the ±25 ms contact window to keep contact-speed timing crisp with the 3D pre-contact blend joining at `t_join_pre = −0.020 s`. |
| `launch_speed_budget` [E] | — | `0.72` | Closed-form ceiling on peak launch-blend speed as a fraction of effective `BatSpeed` (Opus review P2-1). Leaves average MLB batters (`32 m/s`, `0.150 s`) unattenuated (`scale = 1.000`) while guaranteeing zero pre-contact speed surge (`≤ 1.00×`) across all extreme stance corners (`±1`), aims, slow batters down to `26 m/s`, and `QuickHands` (`0.130–0.174 s`). |
| `check_swing_azim_rad` [E] | `a.y ≥ 0` | `0.0 rad` | Unwrapped forward azimuth threshold (`rules-spec §4.5`), so a wrapped bat at launch (`az < −180°`, where `axis.y > 0`) is never ruled a swing before unwinding past the catcher. |
| `HBP_BODY_Y_OFFSET_M` [E] | literal `y = 0.25 m` | `pivot_y + 0.12 = +0.07 m` | Keeps the HBP torso capsule centered on the batter's standing spot (`pa.rs::body_hit`) after the `0.35 m` deeper box shift. |

## 3. Downstream effects on games

1. **Run to first base (`live.rs::batter_start_s`):** Moving the batter's standing spot from `(±0.95, +0.30)` to `(±0.92, −0.05)` lengthens the straight-line run to the `BOX_EXIT_M = 4.0 m` merge point on the first-base line from `27.98 → 28.16 m` (`+0.18 m`) right-handed and from `26.58 → 26.89 m` (`+0.31 m`) left-handed (~`+0.02–0.04 s` home to first). `BATTER_START = 0.20 s` is left unchanged pending a dedicated baserunning refit (TASKS §1).
2. **Spin-belief tables (`live.rs::SPIN_BACK_RPM`, `SPIN_REST_RPM`):** Moving `contact_y0` (`0.35 → 0.44 m`) and introducing 3D entry inside `−25..−20 ms` shifted batted-ball spin slightly (enough to fail `live::tests::the_typical_spin_belief_follows_the_contact_model` at `LA 15°, 95 mph`: median moved `764 → 702 rpm`). Both tables were refitted with `cargo run --release -p bb_game --example batted_spin` (5 sweeps, final-sweep convergence residual `18 rpm`, median carry miss `±0.00 m`). Largest individual cell changes occurred in sparse low-EV cells (`SPIN_REST_RPM` at `+15°, 65 mph`: `4067 → 8380 rpm`, `+4313 rpm`; `+5°, 75 mph`: `0 → 3069 rpm`; `SPIN_BACK_RPM` at `−15°, 65 mph`: `−3575 → −2768 rpm`, `+807 rpm`), while high-volume fly/liner cells (`85–105 mph`, `15–45°`) moved by `~50–150 rpm`.
3. **Global knobs (`Knobs::calibrated_m3`):** Unchanged (`perception = 2.9`, `command = 0.8`, `swing_miss = 1.4`, `swing_effort = 1.0`). Standard 300-game runs land directly on MLB run/K/BB/HR bands (see [docs/metrics-ledger.md](../metrics-ledger.md)).
