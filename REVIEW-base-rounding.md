# Review brief: runners lose time rounding a base (owner Q88)

You are an independent reviewer. You wrote none of this change. Rules: AGENTS.md and this file.

## The change

Branch `work/first-to-third`, commits `aa4e339..HEAD` (base on main: `aa4e339`; earlier main commit `c7ec1ee` holds the "before" measurements). Files: `sim/crates/bb_game/src/live.rs`, `sim/crates/bb_game/src/live/holder.rs`, `docs/agent-models.md` §6.2 (paragraph "Built 2026-12-02: rounding a base"). Background: `docs/calibration/2026-12-01-extra-base-race.md` §7–§7.2 (on main).

Before: a runner passing a bag kept full speed, as if he ran a sharp corner. Statcast 2016 home-to-third 12.01 s; sim 11.02 s. Now a runner approaching a bag he will round is capped at `sqrt(v_r^2 + 2*BRAKE*d)`, `v_r = sqrt(a_lat * R)` (a_lat 7.0 like fielders, R 3.2 m fitted to home-to-third minus home-to-first = 7.41 s). He rounds every bag he passes, and his goal bag when the ball is deep (beyond the infield break) and no throw is coming to that bag. Beliefs (the runner's own time, the holder's, the tag-up choice, scoring checks) add `round_cost_s` per bag passed.

## Questions, by risk

1. **Invariants.** No new randomness, no outcome roll, no `bb_world` read from agent code, no non-`m::` transcendental math, determinism kept. `RUNNER_A_LAT` and `ROUND_RADIUS_M`: are they named [E] parameters as AGENTS.md asks?
2. **World against beliefs.** The world cap applies when `nb < goal`, or `nb == goal` with the ball deep and not thrown to that bag. Beliefs add `round_cost_s` only for bags strictly between `s` and the target. Are these consistent in every case a runner decides on (going for an extra base, tag-ups, retreat, a batter-runner rounding first, a runner whose goal changes mid-run)? Find a case where a runner's plan is wrong by more than ~0.1 s because of this change, and check it with a probe.
3. **Retreat and direction.** The cap uses `signed > 0`. Check that a runner going back, or one who passed the bag and turns back, is never capped or stuck. Check the `prev` used for `nb` when a runner is exactly on a bag.
4. **Is "round the goal bag when the ball is deep" a thing a real runner does?** And when the throw comes to his bag, he runs straight in at full speed. Is that physical (he must still stop on the bag; the old stop rules apply)?
5. **The fit.** Reproduce the sim home-to-third and first-to-third times with a probe of your own (not the author's), against Statcast 2016 (home to first 4.6 s, first to third 7.92 s, home to third 12.01 s). Is the 3.2 m radius plausible against published base-path geometry?
6. **Tests.** The two new tests in `live.rs` (`a_runner_rounds_second_on_the_curve_and_pays_what_is_planned`, `the_curve_does_not_slow_a_runner_in_the_middle_of_the_baseline`): do they check against something independent, or restate the code?
7. **Effects.** Measure first to third by fielder (LF/CF/RF; MLB 2024 17.5/36.5/45.7%, all 30.9%), second to home on a single (MLB 61.7%), triples, and first to home on a double (MLB ~38%) on a seed set the author did not use (for example `runner_timing 300 2000`), before (`aa4e339`) and after. The author's numbers will be in the calibration note §8 and the metrics ledger on this branch.

## How

- Build in the checkout's `sim/target`; probe builds use `CARGO_TARGET_DIR=sim/target/review-probes`. In the cloud, build `bb_cli` with `--no-default-features` (docs/cloud.md).
- Verify claims by running tests or probes. Run long jobs in the background.
- Edit no source, test, spec or TASKS file, and commit nothing except your review file if the thread's rules allow; otherwise give its path.
- Write only `docs/reviews/2026-12-02-opus-base-rounding-review.md`: findings ranked P1–P3, a Verification section, and `## Resolution` set to "Open."
