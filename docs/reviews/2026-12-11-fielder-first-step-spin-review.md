# Independent Review: Fielder First-Step Reversal Spinning (`work/fielder-first-step-spin`)

Date: 2026-12-11
Scope: `git diff main..HEAD` on `work/fielder-first-step-spin` (`sim/crates/bb_game/src/live.rs`, initial commit `5c38583`).

## Findings (on `5c38583`)

### P1 (Must fix before merge)

1. **P1-1: Oblique reversals braked at up to `hypot(a_lat, BRAKE)` (8.46–10.53 m/s²) and had a discontinuity at `w = 1e-6`** (`sim/crates/bb_game/src/live.rs:4654-4663`):
   In the initial target-frame `u < 0` branch, both `dir * a_lat` and `-w_hat * BRAKE` opposed `vel`, violating the sourced braking limit (`BRAKE = 4.75 m/s²`, Harper et al. 2020), allowing faster stops when sideways speed was added, and jumping discontinuously at `w = 1e-6` (and still applying `a_lat` when `want == 0`).

### P2 (Should fix before merge)

1. **P2-1: Spec drift in `docs/agent-models.md` §5.3**:
   §5.3 did not yet document the reversal change.

### P3 (Minor)

1. **P3-1:** Dead `else` arm in `acc_u` (eliminated by P1-1 rewrite).
2. **P3-2:** `a_fielder_reversing_direction_does_not_spin_in_a_circle` did not assert `decel <= BRAKE` per tick.
3. **P3-3:** Duplicate `speed = vel.norm()` in `step_toward`.

## Resolution

- **P1-1 (fixed):** Replaced the target-frame `u < 0` branch with a velocity-frame low-speed straight-stop rule: when `cos θ < STOP_REVERSE_COS` (`−0.7`, >135°) and `speed <= STOP_REVERSE_MPS` (`3.0 m/s`), `want = 0.0` so `delta = -vel`, braking strictly along `-vh` at `BRAKE` (4.75 m/s²) with zero sideways `perp` and zero violation of `BRAKE` (exact pure stop at `want == 0`, no `w = 1e-6` discontinuity). Added the matching analytical straight-stop branch to `closed_gap` so `reach_estimate_tracks_the_movement_step` and `the_plan_costs_a_rounded_take_as_the_movement_runs_it` both pass cleanly.
- **P2-1 (fixed):** Updated `docs/agent-models.md` §5.3 in the same branch.
- **P3-1, P3-2, P3-3 (fixed):** Dead arm and duplicate `speed` removed by the P1-1 rewrite; added a per-tick `decel <= BRAKE + 1e-6` assertion to `a_fielder_reversing_direction_does_not_spin_in_a_circle`.
