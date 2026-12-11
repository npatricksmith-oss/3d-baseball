# Independent Review: RF Fly-Ball Route — Spin + Drag Flight Tracking (`work/rf-fly-route`)

Date: 2026-12-11
Scope: `git diff main..HEAD` on `work/rf-fly-route` (`sim/crates/bb_game/src/live.rs`, commits `1fbfcde`..`fbca941`; branched from `main` at `de822ed`).

## Summary

- **P1 (Must fix before merge): None.**
  - All `AGENTS.md` invariants hold: no outcome rolls (D1), no world-state leakage into `Track`, `flight_spin_env`, `spin_accel_jac`, `drag_accel_jac`, `fly_estimate`, `track_doubt`, or `take_looks`, deterministic math via `bb_math::m` with no `mul_add` or `HashMap` iteration, and unchanged RNG draw order.
  - The 14-state EKF covariance propagation (`F P Fᵀ + Q` in `Track::run_to`) and first-look `A D Aᵀ` initialization in `Sim::take_looks` are algebraically sound and PSD across all 14 states (`0..3` pos, `3..6` vel, `6..9` `dw`, `TD = 9` `dcd`, `TB = 10..14` `b`). `pin_ground`, `at_rest`, `roll_to`, `bounce`, `see`, and `let_go` handle `dcd` and `TD` consistently. Edge cases (`u == 0`, `rho == 0`, `w == 0`, `|dw| > unseen_spin`, `cd0` floor) are free of NaN/Inf.

## Findings

### P2 (Should fix before merge)

1. **`a_tracked_doubt_carries_the_learned_acceleration` nearly vacuous on `dw` and missing `dcd`** (`sim/crates/bb_game/src/live.rs:17496-17537`):
   `tr.p[6..9][6..9]` was still set to `unit * unitᵀ` with `|unit| = 1.0`. In rad/s that is only ~9.55 rpm (~0.5% of `SPIN_PRIOR_RADPS`), moving the landing spot by ~3–5 cm, at or below the 4.5 cm tolerance floor. `tr.p[TD][TD]` (`dcd`) was not tested.
2. **Spec drift in `docs/agent-models.md` §5.1** (`docs/agent-models.md:437-449`):
   §5.1 still documented the 13-state `[r̂, v̂, â]` filter with constant acceleration `CURVE_PRIOR` / `CURVE_DRIFT` / `FlightEnv::extra`.

### P3 (Minor / follow-up)

1. **Stale comments in `sim/crates/bb_game/src/live.rs`**:
   Lines 268 (`CURVE_PRIOR`), 1825–1827 (`Track::bounce`), 2102 (`Track::see`), 2159 (`Track::let_go`), and 4885 (`Sim::fly_estimate`) still referred to constant learned acceleration.
2. **Small Jacobian approximation in `spin_accel_jac` when `0 < |dw| < unseen_spin`**:
   `spin_accel_jac` holds `env1.unseen_spin` fixed while perturbing `w`, differentiating `|w_base + dw|²` instead of `|w_base|² + 2 w_base·dw` in the drag term (~5–6% of Magnus in the intermediate range; exact at `dw = 0` and `|dw| >= unseen_spin`). `drag_accel_jac` does not zero out below the `cd0 >= 0.05` floor (only reachable past −5σ). Harmless in practice.
3. **Minor unnamed numeric literals**:
   `44.704` (`live.rs:1947`, same as `V100` in `bb_physics::flight`), `0.05` minimum `cd0` clamp (`live.rs:1743`), `0.5 * CD_PRIOR` hop drag prior (`live.rs:1899, 2172`), `hw = 5.0` / `hcd = 0.02` in `track_doubt` (`live.rs:5151-5152`).
4. **Unused `FlightEnv::extra` field** (`sim/crates/bb_physics/src/flight.rs:31`):
   Now always `Vec3::ZERO` across the workspace.

## Test Review

- `spin_tracking_reverses_magnus_past_the_apex`: non-tautological; tests the Magnus reversal past the apex directly against true flight and resets `LOOK_NOISE` before asserting.
- `outfielder_route_on_seed_67906_play_10_does_not_circle`: honest end-to-end regression test on the owner's saved play.
- `the_tracking_read_is_harder_on_a_high_fly_early_and_converges_late`, `the_batter_runner_rounds_first_on_a_fly_still_in_the_air`, `an_outfielder_with_time_sets_up_and_comes_through_the_catch`: honest premise updates.

## Resolution

- **P2-1 (fixed):** Renamed to `a_tracked_doubt_carries_the_learned_spin_and_drag`, perturbed `dw` at `SPIN_PRIOR_RADPS` (188.5 rad/s) with a non-vacuity premise check (`> 1.0 m`), and added a `±CD_PRIOR` check for `dcd` (`> 0.5 m`).
- **P2-2 (fixed):** Updated `docs/agent-models.md` §5.1 in the same branch to document the 14-state `[r̂, v̂, Δω, ΔC_D, b]` tracking filter.
- **P3-1 (fixed):** Cleaned up all five stale comments in `sim/crates/bb_game/src/live.rs`.
- **P3-2, P3-3, P3-4 (deferred):** Minor/cosmetic items with no gameplay impact; `FlightEnv::extra` can be removed in a future physics cleanup if no other caller needs it.
