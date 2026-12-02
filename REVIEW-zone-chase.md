# Review brief: pitchers' zone targets and the batter's chase lean (owner Q87 step 2, Q94)

Branch `claude/project-thread-dk1ks2`, with main `daca86e` (ground bounce) merged in at `dd57787`: review `git diff daca86e..HEAD` (the change's own commits are `e2e89f0..8c8aaab` plus docs). In `timeline.rs` main had already fixed the same repeated knot; this branch keeps main's fix and adds only the chord-sag test bound. A sim change that alters games: review at Opus, high effort. Read AGENTS.md (invariants: no outcome rolls; agents never see world state; determinism; [E]/[S] parameters named; no tautological tests), CLAUDE.md, docs/cloud.md.

## What changed

1. `sim/crates/bb_game/src/pa.rs` `choose_pitch`: the share of in-zone aims is now per pitch type and count group (`aim_in_zone_share`), so the expected arrival share is MLB's count target (`ZONE_TARGET_BY_COUNT`) plus a type offset (`zone_offset`), converted through the pitcher's belief of arrival rates (`zone_arrive_if_in`, `ZONE_ARRIVE_IF_OUT`). Chase aims moved from 3–13 cm to 5–17 cm outside the edge (`CHASE_NEAR_M`, `CHASE_DEPTH_M`).
2. `sim/crates/bb_agents/src/batter.rs` and `attributes.rs`: grade-50 Discipline bias b 0.9 → 1.4 (`DISCIPLINE_B50`); the grade spread is unchanged.
3. `sim/crates/bb_game/src/timeline.rs`: a runner jogging to an awarded base no longer gets a knot at the same time as the previous one; two timeline tests now allow the award jog after the call and a chord-sag bound (1 mm) instead of 0.1 mm. These failed only because the new pitch sequences produced situations (a walk with a runner on, seed 3 play 10; seed 2 play 87) the old seeds did not.
4. New tests and probes: `tests/zone_targets.rs`; examples `zone_target_probe`, `chase_band_probe`, `kidokoro_probe`, `shimura_probe` (the last two are the Q92 diagnostics, no game effect).
5. Docs: agent-models §2.4 and §10 table, plate-discipline note §6.6–§8, ledger row.

## Questions, by risk

1. **Is the zone-share mechanism a decision, not an outcome roll (D1)?** The pitcher samples an aim; the arrival is the physical release with command noise. Check that `zone_arrive_if_in`/`ZONE_ARRIVE_IF_OUT` are only the pitcher's belief and that nothing reads world state.
2. **Are the MLB targets read correctly from the sources** (note §7: Pebble Hunting 2026, FanGraphs 2021, Pitcher List 2019; FanGraphs 2024 by type), and is the sim's zone (ball radius counted) comparable to Statcast's? Check the count groups' meaning (`count_group`: 0 = pitcher ahead, 2 = behind) against the targets.
3. **Headline claim to test independently:** with the new aims, the share of pitches by attack band matches MLB (heart 28.6 / shadow 41.3 / chase 23.9 / waste 6.3 vs MLB about 26 / 42 / 22 / 9), and raising b to 1.4 brings chase-band swings from 17% to about 22% (MLB 23%) and walks from 13% to about 9%. Re-run `chase_band_probe` and `run_env_diag` on a seed set the author did not use (e.g. `run_env_diag 100 5000`), and say whether the waste-band swing rate (12.8%, MLB 5%) is a new fault this change creates or the perception scale's (2.9) as the note says.
4. **Is b 1.4 a compensating pair** (calibration-targets §2.4) with the pitchers' change, or does each move its own measure? Is Z-Swing (71% vs MLB about 67%) a cost the note should state?
5. **Timeline fix**: is skipping the knot right for the client sampler (linear interpolation of root tracks), and are the relaxed test bounds derived, not fitted?
6. Determinism: no `HashMap` iteration, no new RNG purpose, draw order in `choose_pitch` (it changed; acceptable since games change anyway, but confirm no other stream shifts).

## Rules for the reviewer

Verify by running tests or probes; build with `CARGO_TARGET_DIR=sim/target/review-probes`. Edit no source, test, spec or TASKS file; commit nothing except the review file. Write only `docs/reviews/2026-12-02-<reviewer>-zone-chase-review.md` with findings ranked P1–P3, a Verification section, and `## Resolution` set to "Open.", then push it to the same branch.
