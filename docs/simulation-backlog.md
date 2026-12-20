# Older simulation work

These open items were recorded between October 31 and November 12, 2026. The last spot check was November 23. The [current simulation priorities](../TASKS.md#open-sim-work-in-order) come first.

Check the code again before starting one.

- [ ] Composure (leverage-scaled noise, agent-models §1.5): `sim/crates/bb_agents/src/motor.rs` takes the factor; nothing feeds it game state.
- [ ] Hit-by-pitch evasion (agent-models §3.7): let the batter move the body capsule away from the pitch.
- [ ] SpinCapacity has no effect; SpinRecognition is weak; QuickHands is flat between 30 and 50 ([M3 report, adaptation and sensitivity addendum](calibration/2026-10-31-m3-interim.md#addendum-in-game-adaptation-and-sensitivity-later-the-same-night)).
- [ ] `criterion` benchmarks for the per-pitch budget (not in any `Cargo.toml`; the timing harness is `sim/crates/bb_game/examples/perf.rs`).
- [ ] Rules corpus: 146 scenarios, toward 150 (rules-spec §12.3). Implement interference (rules-spec §5.7); time retouches on a deflected fly from the first touch (`Touch::Fielder`, sent since 2026-12-06). Missed-base appeals and passing during awards are open (rules-spec §5.5–§5.6).
- [ ] Live play: deliberate one-hop throws (the double cut is built, 2026-11-22).
- [ ] **R8:** Check Savant `spin_axis` and `pfx_x` signs on real right- and left-handed four-seamers (data-formats §9.2–§9.3).
- [ ] **R9:** Source angular perception error, velocity Weber fraction and the near-plate blanking distance from interception and time-to-contact studies (agent-models §3.2–§3.3).
- [ ] **R10:** Refresh the calibration spec’s league reference values against the latest complete season and record the sources.
- [ ] **R11:** Audit OBR citations and interpretations, including three-batter minimum at inning boundaries, mound visits, the infielder definition on throw awards and walk-off base credit.
- [ ] Compare the flight coefficients to the current Trajectory Calculator spreadsheet, including total vs transverse spin in drag (physics-spec §4.2).
- [ ] Source the wood-bat COR by contact station and impact speed, baseball inertia factor, and turf/dirt bounce and rolling parameters (physics-spec §2, §8.2, §9.1).
- [ ] Validate the existing A10 undercut spin sweep against published measurements over its offset range (physics-spec §14.2).
- [ ] Add lighter/longer and heavier/end-loaded stock bats and revisit the typical 34-inch bat mass (physics-spec §6).
- [ ] Revisit tangential restitution between 34 and 65 m/s if direct measurements become available (physics-spec §8.2.1).
- [ ] Fit correlated release and swing execution noise if supported by measurements (release elevation with speed and swing timing with plane).
- [ ] Refit provisional agent estimates and elasticity gates as mechanisms and player ratings land (agent-models §10 and calibration-targets §7.2, §11).
- [ ] When fielding errors land (A17), audit ordinary-effort thresholds and the reference-fielder model against watched plays (rules-spec §10.1).
- [ ] Check first-base attempt and passed-infielder geometric thresholds against replay cases when their rulings are available (rules-spec §5.5, §5.7).
- [ ] Log runner passing with its own event/out kind so the scorer can show the actual ruling (rules-spec §5.5). Complete the schema-backed log producers for timeout detail, liveness and umpire signals, and deciding evidence for batted-ball rulings (rules-spec §15).
- [ ] Add infield fly and check the declaration time against runners’ hold behavior (rules-spec §13).
- [ ] Finish catcher receiving/blocking, uncaught third strikes, and caught foul tips (agent-models §4, rules-spec §4.4), plus bunts and balks (rules-spec §8, §13).
- [ ] Validate the dead-ball cut on a throw into the seats and a ground-rule double (physics-spec §9.5).
- [ ] Fill in depth anticipation and cut-off throws to hold a trailing runner when those models are specified (agent-models §5.10, §6.4).
- [ ] Add the real-sample Savant export and schema compatibility fixtures; wire up the machine-readable calibration bands, regression reports and gate runs (data-formats §8, §9.4 and calibration-targets §12).
