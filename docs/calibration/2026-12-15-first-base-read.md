# Reading throws to first, 2026-12-15

For a force or a return after a catch, the receiver now plans for the reach he expects when the throw arrives. He can stretch up to 2.10 m in 0.25 s once set. High throws shorten the stretch. An early, noisy read alone no longer pulls him off first when his weighted estimate is within the old 1.35 m margin. See [agent models §§5.5 and 5.8](../agent-models.md).

| Ground balls below 10° | Main 5142c3de | New read | Reference |
|---|---:|---:|---|
| Ground balls in 600 games | 16,266 | 16,156 | |
| Infield hits | 1,355 (8.33%) | 1,205 (7.46%) | MLB estimate 5–6% |
| Ground-ball BA | ~.240 | ~.233 | MLB 2024 .245, project ~.240 (.200–.280) |
| First baseman caught in time but bag touch late or missing | 328 (2.02%) | 182 (1.13%) | No direct target |
| Runs per team-game | 3.49 | 3.44 | MLB 2024 4.39 |

From `sim/`, run `cargo run --release -p bb_game --example run_env_diag -- 120 START` with START 0, 120, 240, 360 and 480 on each version. Sum Q3 counts and weight the rounded `classify_bip hit` rates by ground balls. The infield-hit count uses no-out plays first secured by positions 1–6. BA accounts separately for outs elsewhere. Same seeds can produce different later plays.

The missed-touch count uses `1B_sec<=1b_but_touch_late_or_miss` on infield hits. It includes genuinely wide throws. Some catches remain close to first (seed 122, play 240), and catch location alone cannot establish whether the receiver was set. The [sim](../../sim/crates/bb_game/src/game.rs) does not score official errors. The [calibration targets](../calibration-targets.md) give 0.55 errors per team-game (0.30–0.90) across all plays, so this count cannot be compared directly.

The [previous ground-ball study](2026-12-14-ground-ball-hits.md) supplies the MLB comparisons and the infield-hit estimate. Infield hits remain high while overall BA moved lower. The spray and through-the-infield gaps remain open.
