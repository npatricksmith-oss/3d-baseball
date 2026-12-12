# Independent Review: Carrier Double-Play Continuation and Post-Touch Plant (`work/carry-dp-choice`)

- **Branch / commits reviewed:** `work/carry-dp-choice` (`6ce59cb`, `40a8354`) against `origin/main` (`fd4baf6`)
- **Files changed:** `sim/crates/bb_game/src/live.rs`, `sim/crates/bb_game/src/live/holder.rs`, `docs/agent-models.md`, `docs/metrics-ledger.md`, `observations.md`, `TASKS.md`
- **Verdict:** Ready to merge after addressing P2-1 (no P1 blockers).

## Summary

The change fixes two coupled defects:
1. In `Sim::force_continuation`, a fielder carrying the ball to second base (`option.carry && !fd.pivot_wait_bag`) no longer falls through into `pivot_release` (which charged a phantom ~0.80 s catch-and-transfer pivot after the touch, causing the shortstop on 7855/141 to throw to third for a single out instead of turning 6U-3).
2. Both `force_continuation` and the world (`carry_touch` + `carry_touch_ready` in `holder_act` and `throw_race`) now apply the same post-touch plant-and-turn model (`carry_touch_extra_s`: `CARRY_THROW_S` + `away_mps / BRAKE_MPS2` + `turn_extra_s.max(0.0)`), addressing Opus dp-cover review P2-2 so a carrier running away from first (4U-3) cannot release instantaneously on the touch.

## Invariant & Spec Audit

- **No outcome rolls (D1):** Pass. No randomness added.
- **Agents never see world state:** Pass. `bb_agents` is untouched; `force_continuation`, `throw_race`, and `holder_act` read only the holder's own state and public runner kinematics.
- **Determinism / `bb_math::m` / no `HashMap`:** Pass. New math uses `m::hypot`, `m::sqrt`, and `throwing::away_mps` / `throwing::turn_extra_s` (which use `bb_math::m`). `Fielder::carry_touch` is added to both `field_snapshot` and the field-mutation test vector in `live.rs`.
- **Named `[E]` parameters & spec consistency:** Pass. `CARRY_THROW_S = 0.25` is tagged `[E, biomechanics: ...]` and documented identically in `docs/agent-models.md` (§5.6). `carry_touch_extra_s` handles `vel == 0` (falls back to `face`) and `to_target == 0` (`away_mps` and `turn_extra_s` guard `tl < 1e-9`) without NaN.
- **Pivot vs. carrier split:** Pass. A feed receiver stepping onto second (`fd.pivot_wait_bag == true`) still enters `else if option.base == 2` (`pivot_release`) in `force_continuation`, and in `holder_act` (`live.rs:11204-11213`) transitions to `fd.pivot = true` before the force-touch block (`live.rs:11253`), so `!self.f[by].pivot` prevents `carry_touch` from double-charging him.
- **Hurry vs. set agreement:** Pass. Both `throw_race` (`release` and `at_set`) and `holder_act` (`live.rs:11397`) gate on `carry_touch_ready(by, leg)` alongside `su.earliest_s` / `su.set_s`.
- **Tests (non-tautological):** Pass. Both new tests exercise the full `holder_act` + `world_tick` loop against independent behavioral and physical expectations (choosing 6U-3 over throwing to 3rd on 7855/141 geometry; 4U-3 planting >0.15 s longer than 6U-3, both well below a 0.80 s pivot, and world arrival at first matching `force_continuation` within 0.15 s). One minor note: `carrier_at_second_with_runners_on_1st_and_2nd_turns_unassisted_dp_instead_of_throwing_to_third` stops on throw release to 1st without stepping to the catch/out at 1st (the second test does step to `Ball::Held { by: B1 }`).

## Findings

### P1 (must fix)

None.

### P2 (should fix)

#### P2-1. `carry_touch` can go stale when a carrier touches a force base and does not throw

- **Where:** `sim/crates/bb_game/src/live.rs:11253-11255` (set), `live.rs:8888` and `live.rs:11905` (only clear sites), `live.rs:11784-11790` (`carry_touch_ready`).
- **Issue:** `carry_touch` is cleared only on `throw_to` or on a subsequent catch. If a carrier touches a force base (`carry_touch = Some((t_touch, vel, face))`) and then does *not* throw — because there is no play (`jog_in` at `live.rs:11351-11365`, or no-play idle at `live.rs:11370`), because he enters a rundown (`rundown_act` at `live.rs:11311`), or because he starts carrying to another base (`live.rs:11322`) — `carry_touch` remains populated. If a runner breaks or a rundown throw is needed within the ~0.25–1.5 s post-touch window, `carry_touch_ready` evaluates the stale `(vel, face)` from the earlier bag touch against the new `tgt - fd.pos`, holding the throw even though the fielder already abandoned the post-touch plant and began moving elsewhere.
- **Suggested fix:** Clear `self.f[by].carry_touch = None` when committing to a non-throw action after the touch: in `rundown_act`, in the no-play `jog_in` and idle branches, and when starting a new `carry_to` (`o.carry` at `live.rs:11322`). Keep `carry_touch` intact in `abandon_carry` (`live.rs:11776`), since `live.rs:11381` calls `abandon_carry` on the normal transition from carry touch to continuation throw.

### P3 (minor)

#### P3-1. `force_continuation` computes `throw_speed` from `fd.pos` rather than `bag`

- **Where:** `sim/crates/bb_game/src/live/holder.rs:144`.
- **Issue:** `self.throw_speed(by, base_pos(1), ...)` passes `tgt - fd.pos` into `throwing::momentum_gain_mps(fd.catch_vel, ...)` using the carrier's current pre-carry position instead of `to = base_pos(1) - bag` (computed at line 132). Impact is small (only affects the angle of `catch_vel` momentum gain when `fd.pos` is several meters from `bag` and speed toward 1st exceeds `HOP_MPS = 3.0 m/s`).

#### P3-2. `CARRY_THROW_S` and `carry_touch_extra_s` live in `bb_game/src/live.rs` instead of `bb_agents::throwing`

- **Where:** `sim/crates/bb_game/src/live.rs:2973-2986`.
- **Issue:** All sibling throwing-biomechanics constants and pure timing helpers (`PIVOT_S_50`, `RELAY_S_50`, `TURN_S`, `BRAKE_MPS2`, `away_mps`, `turn_extra_s`, `exchange_footwork_s`) live in `sim/crates/bb_agents/src/throwing.rs`. Moving `CARRY_THROW_S` and `carry_touch_extra_s` there would keep the throwing model together and allow direct edge-case unit tests (`vel = 0`, `to_target = 0`, left/right-handed turn clamping) in `bb_agents`.

#### P3-3. `vel_at_bag` assumes full braking speed `sqrt(2 * BRAKE * BAG_TOUCH_M)` for any carry starting outside `BAG_TOUCH_M`

- **Where:** `sim/crates/bb_game/src/live/holder.rs:137-141`.
- **Issue:** Matches the existing `pivot_wait_bag` approximation at line 158 (~2.39 m/s), which is accurate for typical 3–7 m carries braking onto the bag, but overstates touch speed for a very short carry from rest (e.g. 0.8 m out) and understates it for a fielder already sprinting past braking distance. Low impact in normal infield plays.

## Verification

Commands run on `work/carry-dp-choice` (`40a8354`):

- `cd sim && cargo test -p bb_game --lib carrier` — **5 passed, 0 failed** (including both new carrier DP tests and `carry_non_second_force_dp_uses_carrier_post_touch_setup_clock`).
- `cd sim && cargo test -p bb_game --test throw_choices` — **40 passed, 0 failed** (including `seed_51001_play_168_the_covering_shortstop_turns_the_double_play`).
- `python3 bin/check-docs.py` — **exit 0** (no dead links, anchors, or paths).

## Resolution

- **P2-1 (fixed):** Cleared `self.f[by].carry_touch = None` in `holder_act` when committing to a non-throw action (`rundown_act`, a new `carry_to`, no-play `jog_in`, and no-play idle), while keeping `carry_touch` intact across `abandon_carry` on the normal continuation-throw path.
- **P3-1, P3-2, P3-3 (deferred):** Minor cleanups (evaluating `throw_speed` momentum gain from `bag` vs `fd.pos`, moving `CARRY_THROW_S`/`carry_touch_extra_s` to `bb_agents::throwing`, and refining short-start `vel_at_bag`). Skipped re-review per CLAUDE.md "Pace" for this 4-line P2-1 fix, re-ran targeted carrier and `throw_choices` tests and `check-docs.py`.
