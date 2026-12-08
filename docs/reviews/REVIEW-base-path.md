# Review brief: runners run a real path round the bases

Reviewer: Opus, high effort (a sim change that alters games). You wrote none of this change. Write your findings to `/mnt/project-files/reviews/2026-12-08-opus-base-path-review.md` (P1/P2/P3, then answers to the questions below, then Verification). Edit nothing else.

## What to review

Repository `npatricksmith-oss/3d-baseball`, branch `claude/project-thread-g6pnrh` (head `6581fb0` or later), against main `7919f24`: `git diff 7919f24...origin/claude/project-thread-g6pnrh -- sim`. Read `AGENTS.md` (invariants: determinism, agents never see world state, no outcome rolls, no fudge factors, no tautological tests) and `docs/cloud.md` (`cargo test --workspace --release --no-fail-fast` takes ~15 min; run it in the background). Note: `docs/calibration/2026-12-08-double-race-home.md` §9-§10.

Background. Owner (2026-12-08): "make sure runners are rounding the bases and not just going from point to point." Before, a runner rounding a bag was only held to 4.7 m/s through it (√(7 × 3.2), fitted to Statcast home to third less home to first, 7.41 s) and drawn on the straight line. A drawn-only curve was reverted after the last review (it turned 13-27 m/s² and was not drawn at the goal base). Owner chose (card, 2026-12-08): build a real path and fit the turn to MLB times, though lab sprint data (Chang & Kram 2007; Diaz et al. 2024) show less grip near top speed (with that grip no path matched Statcast: 8.2 s against 7.58 s).

The change (`live.rs`):
- `RoundPath` (`ROUND_RADIUS_M` 7.5 fitted, `SWING_RADIUS_M` 12 [E]): from `w` = 15.3 m before the bag he bends out and back (radius 12) to 2.2 m outside the line, a quarter circle of 7.5 m crosses the bag, then the mirror image back onto the next line. Path coordinate `s` keeps the bases at k·BASE_L; on the path it moves `1/lam` as fast as he runs (length charged).
- `RoundPath::cap`: the most speed that still takes every bend ahead at `RUNNER_A_LAT` 7 m/s² braking at `BRAKE`; checked at the tick's start and end.
- `Runner::round_bag` latched when he enters the swing (`u` in [−w, −w+0.3)) of a bag he rounds (`rounds`, as before, includes his goal with the ball out). At the circle's end, if he rounds the next bag too, he stays wide (`wide_in`) and skips swing back/out. Stopping at a bag he came to wide, or turning back, he cuts in on a straight blend (`Runner::blend`). A runner who decides to go on inside the swing runs the line with the cap.
- `DECIDE_ROUND_MPS` 4.73 [E, the old fit]: rounding his goal only to decide there (and the batter's turn), he comes through no faster.
- `run_time_rounding(…, path)` now ticks his legs through each path (straight runs analytic); callers pass the runner's latch.
- Tests: `a_runner_rounding_bases_runs_his_drawn_path_within_his_grip` (crosses bags, outside diamond, sideways ≤ 7.35 from drawn positions), `home_to_third_less_home_to_first_matches_statcast` (7.58 ± 0.1, legs = plan), planning test now from two starts on to home; `the_batter_runner_rounds_first_on_a_fly_still_in_the_air` now allows two touches of second (he starts for third and comes back on the relay).

Claimed: 651 tests pass. Standard run (300 games, seeds 0 [1000]): runs 3.46 → 3.42 [3.52 → 3.42]; hit rates level. Extra-base rates (600 games, `examples/extra_base_rates -- 600 0`): see note §10.

## Questions

1. Does any runner's drawn position jump (latch, carry hand-over at `u = a`, blend start/end, overrun, dive back, a runner out) or leave the field of play? Do tags (they use `runner_pos`) change in a way a real play would not?
2. Do the plans (`run_time_rounding`, `runner_eta_to` with `None`) still match the legs in game situations the tests miss (goal changes mid-path, decide cap, wide carry the planner assumes from `to`)?
3. Is the 7.58 s probe a fair stand-in for the Statcast fit (main's games gave 7.40 for the same model)? Is `DECIDE_ROUND_MPS` a hidden fudge?
4. The batter's turn at first, first to third, second to home, first to home on a double: what moved and why?
5. Invariants: determinism, isolation tests, no outcome rolls; cost of the tick loop in planning.
