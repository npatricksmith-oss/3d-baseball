# Review: the rundown (Q11) and the runner stopped short of his bag (2026-12-06)

Reviewer: Claude Opus 5.5, independent cloud thread; wrote none of the change. Brief: `REVIEW-rundown.md`. Code reviewed: `3791f4f...b056417` (`live.rs`, agent-models §6.3–§6.4, `examples/rundown_probe.rs`); the later commit `8ee0381` adds only the note, ledger, TASKS and checklist, and its note was read too.

## Summary

The invariants hold. No rundown decision reads a teammate's private state (isolation harness run on nine rundown plays with every call during the rundown checked: 7.66 million checks, no leak). No play runs to the time limit in 1,200 games. The stuck-runner fix works, and its test fails on the old code. All 629 tests pass.

The fault is in the fielders' choices, not in the rules or the physics. Two choices make the defense give away outs that a real player takes, and they move games (P1-1, P1-2). Both come from one design point: the rundown has no value and no "is he committed" test of its own; it borrows them from the base-throw table, which models a different action. A third point (P2-1) is the throw race, which counts an out from a long chase that the receiver then does not run.

| Question | Answer |
|---|---|
| 1. Visibility | No leak found (Verification 3). One small private read: P3-1. |
| 2. Endless plays | None: 0 time limits in sets 0, 1000, 7 and 2000 (300 games each). Longest play 21.2 s. |
| 3. Decision quality | Two P1 faults: the catcher gives up a runner coming at him and a run scores (P1-1); a fielder 1–2.5 m from a slow runner throws instead of tagging (P1-2). |
| 4. Physics of the races | Signs and times are right. But the throw race finds most of its outs 1–2 s after the catch, by a chase the receiver does not then run (P2-1). The +x-only receiver: P3-5, low effect. |
| 5. Stuck-play fix | Safe for a runner going back and for home; at most one touch per stop. It skips the rest of the arrival work (P3-2). |
| 6. Tests | The helper tests use independent bounds. The decision test's throw assertion also passes on the old code; no test covers P1-1 or P1-2 (P3-6). |
| 7. Spec match | Mostly. "Running hard" is coded as 0.5 m/s (cause of P1-2); a 25° literal; "only on his line" also lets a man running at him in (P3-3). |

## Findings

### P1-1. The catcher leaves a runner who is coming home at him, throws to first, and the run scores

**What happens.** Seed 13 play 105 (set 0): runners on second and third, ground ball, throw home. The catcher catches it on the plate. The runner from third is between third and home. At 3.66 s the runner is 3.6 m from home, running home at 8.1 m/s, and the catcher, 0.7 m from the plate with the ball, throws to first for the force on the batter. The run scores. Seed 75 play 29 is the same play: on main the catcher holds the plate and tags the runner; on the branch he takes a step at the runner, then throws to first while the runner, 7 m away, runs home.

**How often.** In sets 0 and 1000 (my probe, 300 games each), of the non-batter runners in a rundown between third and home, 10 and 9 score while the defense takes a force at first. At the first play where each game differs between main and the branch, 7 games in set 0 change from "runner from third tagged out, batter safe at first" to "batter forced at first, run scores". Over all first-differing plays the branch gives 34 fewer outs and 15 more (sets 0 + 1000), and 20 more runs against 2 fewer. This is the MLB check's commonest rundown (the runner from third, out at home: 16 of 43), given away.

**Why.** `holder_act` gives the rundown the value of the best base play on that runner (`*value = options...max`). For a runner coming home, that play is the catcher's carry to the plate, at p_out ≈ 1 while he stands on it (value 1.285 at the catch). `rundown_act` then runs the catcher at the runner. Off the plate, the carry play's estimate (back to the plate plus the 0.55 s tag at home) loses to the runner, and its p_out falls from 0.99 to 0 in 0.35 s (instrumented, seed 13 play 105). The rundown's value falls with it, below the force at first (0.89), and the catcher throws to first. The action the rundown takes destroys the value it was chosen on. Nothing in the rundown's value models its own action: the chase and the tag in the base path.

**Fix (suggested).** Value the rundown by its own estimate, for example `out_weight × p²` with `p` the trapped chance that `rundown_option` already computes, or p = 1 when `rundown_chase_catches` says he catches the runner. At least hold the value fixed while the same rundown lasts. Test: catcher with the ball 0.5 m from the plate, runner from third 4–7 m away running home at 5–8 m/s, force open at first, 0 or 1 out: he tags the runner and does not throw.

### P1-2. A fielder 1–2.5 m from a slow runner in a rundown throws to a base instead of tagging him

**What happens.** Seed 46 play 93 (set 0): single to right, the batter rounds first and is caught. The first baseman catches a throw at first. At 10.25 s he is 2.07 m from the batter-runner, who has just turned toward second and moves at 0.53 m/s. He throws to second. The runner turns back and is safe at first. On main he was tagged out.

**How often.** Sets 0 and 1000: 44 and 59 times the holder's best play is a base throw on a runner who is in a rundown. In 41 and 47 of them the holder is within 4 m of the runner when that play first becomes his best; in 37 and 45, within 2.5 m. Of the 84 runners for whom it happened within 2.5 m, 16 end the play safe; the rest are put out after more throws. This is part of the note's excess throws (median 5 against MLB 3).

**Why.** `rundown_option` skips a runner it judges committed: `v_fwd > SEEN_MOVING_MPS` (0.5 m/s) unless the holder is ahead of him. Inside a rundown a runner who has just turned passes 0.5 m/s within a few ticks, so he counts as committed to the next base and drops out of the rundown, and the base-throw table's tag play ahead wins (p_out 1.0: the table assumes he keeps going). The spec says "running hard at the base ahead"; 0.5 m/s is the fielders' "seen to be moving" threshold, not running hard.

**Fix (suggested).** Do not apply the committed test to a runner already in a rundown (`r.rundown.is_some()`), or judge "committed" by whether the holder can run him down before the base (`rundown_chase_catches`) or whether he can still stop short of the receiver. Test: holder 2 m behind a runner in a rundown who has just turned at 0.5–2 m/s toward the next base, receiver at that base: the holder chases and tags; no throw.

### P2-1. The throw race counts outs from a late chase that the receiver does not run

`rundown_throw_outs` counts an out if the receiver gets within reach at any time up to `RUNDOWN_TAG_WINDOW_S` (2 s, unsourced) after his catch. In the five failed throws I replayed through the same formula (seed 18 play 79, 46 play 93, 35 play 25, 75 play 258, 51 play 61), the out falls 1.2–1.9 s after the catch in four, and 0.26 s after it in one. The runner has seen the throw, stopped, and started back, and the receiver runs him down from rest. In the world the receiver's own rule often does not chase. The runner is now moving away from him toward the next base, which P1-2's committed test reads as a tag play ahead, so the receiver throws again. Across 600 games, 129 of the 380 plays with a rundown throw end with no tag out at all. Split by where the receiver stood: 9 ft in front of his bag, 152 out against 20 safe; still on his bag (front < 0.5 m), 99 out against 109 safe. More than half of the rundown throws (218 of 397) go to a receiver who is still on his bag. The rundown flag starts only when the holder is seen running at the runner, so the receivers have had no time to step out.

The coaching rule the spec cites is "throw when he is committed and cannot change direction". As a race that is "the runner cannot stop short of the receiver's reach", an out within a fraction of a second of the catch, not a 2 s chase. Suggested: shorten the window, or require the out before the runner can stop. Make the receiver who took a rundown throw chase the runner it was thrown for (fixing P1-2 may do most of this). Then measure again: share of rundown throws with an out, and throws per rundown against MLB's median 3.

### P3-1. A private read in `rundown_option`

The rundown candidates are ranked by `out_weight(k, r.goal)`. `r.goal` is the runner's intended base; the holder's table uses the visible target (`visible_target`; the choice trace prints both as "goal(seen)" and "intended"). It only ranks two rundown candidates, and the value is then replaced, so the effect is small. Use the visible target. `rundown_look` also reads `tag_up` and `retouch`. These are intentions, but a runner going back to his bag after a catch shows them, so I do not count them as leaks.

### P3-2. The stuck-play fix touches the base but skips the rest of the arrival

The new branch in `move_runners` puts the runner on the bag and sends `BaseTouched`. It does not do what the crossing path does on arrival: reset `turns`, clear `retouch` after a retouch, and decide at the bag (`runner_decide`). A retouching runner who stops a hair short now touches (the rules record the retouch) but keeps `retouch` set, so he never looks again on that play. This is rare and better than the time limit. A cleaner fix: snap `r.s` to the bag in the "end the physical stop" block, where `v` is set to 0 within 1e-6, so the ordinary arrival code runs. A repeat touch after an overshoot within 1e-6 is possible; `base_touched` in the rules engine treats a repeat touch of the same base as harmless.

### P3-3. Spec and parameter details

- The 25° cone of "running at him" in `rundown_look` is a literal in the logic; [E] values must be named constants.
- Spec: "an infielder considers him from wherever he is, anyone else only on his line". Code: `by < 6 || line || at`, which also lets in an outfielder running at him off the line.
- The throw race takes the receiver's place along the base line and ignores his distance off it: 11 of 397 rundown throws went to a man more than 3 m off the line (seed 32 play 189: 13 m off).

### P3-4. The home-plate tag time on a tag in the base path

The throw race and the chase use `tag_extra_at(far)`: 0.30 s more when the far base is home. The world's tag uses it when `r.goal == 4` (code that was there before). Q86's reason is a catcher taking a long throw and sweeping a tag on a sliding runner at the plate, not a tag on a runner standing between third and home. This may be the owner's to decide (it touches Q86). Mention it in the note at least.

### P3-5. The receiver in the throw race only moves toward where the runner started

When the runner has passed him (between the receiver and his bag), the race moves the receiver away from the runner and gives no out. This errs toward no throw and matters little: receivers stand 0–2.74 m from their bags.

### P3-6. Tests

- `the_rundown_throw_outs_bounds` and `the_rundown_chase_catches_only_a_runner_who_cannot_get_away` test against bounds from the legs (stopping distance, the 2 s reach of the receiver, one band of outs). These are independent, not tautological. They do not bound when the out comes (P2-1).
- In `the_holder_runs_a_trapped_runner_down_and_throws_when_the_throw_puts_him_out`, the throw to the man at second would also happen on the old code (a tag play at second). Only the thrower's new cover role is new there.
- `a_runner_stopped_within_rounding_of_his_base_touches_it` fails on `3791f4f` as it should (`RulesWarning { code: "runner_between_bases" }`).
- Add the two scenario tests in P1-1 and P1-2.

## Verification

1. **Full tests** on `b056417` (cloud, 4 CPUs): `cargo test --workspace`: 629 passed, 0 failed, 4 ignored; 30 min 27 s with the build. The new tests and the isolation tests pass.
2. **Rundown probe** (`rundown_probe`, release, `BB_RUNDOWN_TRACE=1`), 300 games each:

   | Set | Runs/team-game | Rundown plays (outs) | Throws on them | Time limits | Longest |
   |---|---:|---:|---|---:|---:|
   | 0 | 3.678 | 8 | {3: 3, 5: 4, 7: 1} | 0 | 21.0 s |
   | 1000 | 3.708 | 8 | {4: 4, 5: 4} | 0 | 21.1 s |
   | 7 | 3.900 | 7 | {2: 1, 3: 1, 4: 2, 5: 3} | 0 | 19.0 s |
   | 2000 | 3.843 | 11 | {3: 3, 4: 3, 5: 3, 6: 1, 7: 1} | 0 | 21.2 s |

   Trailing runner took an extra base: 0 in all four sets (34 rundown plays).
3. **Isolation on rundown plays.** In a scratch copy (not committed), `isolation_run` was set to check every hook call while any runner is in a rundown or the holder is chasing, plus its usual stride of 50. It ran on seed:play 46:93, 13:105, 150:259, 0:361, 0:365, 1:66, 2:87, 75:29 and 70:42: 7,658,334 checks, 20,700 rundown snapshots, 0 violations. `rundown_jobs` and `holder_act` were checked on every tick of those rundowns.
4. **Main against branch, play by play.** A scratch probe (same games as `rundown_probe`: `Game::new(seed, false).with_fielders(average)`) printed every ball in play on `3791f4f` and on `b056417`, sets 0 and 1000. Totals: runs on balls in play 2127 → 2095 and 2142 → 2111, tag outs 287 → 256 and 273 → 253, time limits 0 → 0. At the first play where each game differs (192 and 194 games), the branch has 1 fewer out on 19 + 15, 1 more on 9 + 6; 1 more run on 12 + 8, 1 fewer on 2 + 0.
5. **Instrumented decisions** (scratch copy, prints only; the printed games are identical to the plain run). These printed the rundown's value and the runner's base plays at each holder tick (P1-1), each base throw at a runner in a rundown with distance and speed (P1-2), and each rundown throw's inputs (P2-1). Choice traces with `live::choice_trace` (`throw_choices_play` with average fielders).
6. **The throw race by hand.** A Python copy of `rundown_throw_outs` (`run_dist_from`, `BRAKE` 4.75, see 0.13 s, receiver 7.9 m/s τ 0.70, runner 8.2 m/s τ 0.76, reach 1.2 m, tag 0.25 s) on five failed throws gives the out at 1.02–2.67 s after the decision, that is 0.26–1.92 s after the catch.
7. **Stuck-play test on the old code:** the new test, copied onto `3791f4f`, fails with `RulesWarning { code: "runner_between_bases" }`.

## Resolution

Fixed on `ae6eca9` (author thread), with the tests and standard run on that commit ([note §4, §6](../calibration/2026-12-06-rundown.md)).

- **P1-1 fixed.** The rundown keeps the worth he took it on (`Fielder::rundown_value`) while he holds the ball and the runner stays caught. Test `the_catcher_tags_a_runner_coming_home_instead_of_throwing_to_first` (fails without the fix).
- **P1-2 fixed.** A runner in a rundown, or one the holder can run down before the base ahead (`rundown_chase_catches`), is not committed. Test `the_holder_tags_a_slow_runner_in_a_rundown_instead_of_throwing` (fails without the fix).
- **P2-1 fixed.** `RUNDOWN_TAG_WINDOW_S` 2 s after the catch → 0.5 s after the receiver can first tag [E, unsourced]. Not built: the receiver who took a rundown throw is the next holder and runs the runner down by the same rule; no separate chase for him. The receivers on their bags at the start: note §5.
- **P3-1 fixed** (visible target). **P3-2 fixed:** a stop within 1e-6 m of a bag ends on it in the step, so the ordinary arrival runs; the old branch stays as a fallback. **P3-3 fixed:** `RUNDOWN_AT_RAD` named; spec says "on his line or running at him"; receivers more than `RUNDOWN_LANE_M` off the line are skipped.
- **P3-4 deferred to the owner** (Q86 ruling): note §5.
- **P3-5 deferred:** errs toward no throw; note §5.
- **P3-6:** the two scenario tests added.

Not re-reviewed: the fixes are small and each is test-covered (CLAUDE.md "Pace").
