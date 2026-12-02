# Review: runners lose time rounding a base (owner Q88)

Reviewer: Opus, high effort, cloud thread. Independent: I wrote none of this change.
Change: `aa4e339..c78782e` (pushed as branch `claude/project-thread-3lzhkc`; "work/first-to-third" in the brief).
Brief: `REVIEW-base-rounding.md`.

## Result

Do not merge as it is. Two `bb_game` unit tests fail on `c78782e` (P1-1). The physics of the curve is sound and the fit reproduces. But a runner who re-plans inside his braking zone, and every fielder who times him there, counts the curve twice: up to 0.4 s too slow (P2-1). On a new seed set the change makes first to third and second to home on a single less frequent, not more (P2-2). Triples fall from far too many to about the MLB rate.

## Findings

### P1-1. Two unit tests fail on the commit under review

`cargo test -p bb_game --lib` on `c78782e`: 325 passed, 2 failed.

1. `a_runner_rounds_second_on_the_curve_and_pays_what_is_planned` (new): "the curve cost 0.463 s", against the bound `< 0.45`. The closed form `round_cost_s(8.2, 0.76)` is 0.476 s, so the bound cannot hold at `ROUND_RADIUS_M` = 3.2 m. (At 3.8 m, the radius the comment also names, the cost is lower; the bound probably dates from that radius.)
2. `a_batter_runner_waits_on_his_turn_until_the_runner_ahead_clears_second` (existing, passes on `aa4e339`): "farthest 41.2 m, goal 1". The batter-runner goes back to first.

Cause of 2 (probe, decision trace): the runner ahead starts from rest 6 m short of second. Before, he reached second at 6.87 m/s; his margin to third was +0.42 s, +0.26 s after his timing draw, and he went on (and later scored). Now the curve holds him to 4.76 m/s through second; his margin is +0.23 s, +0.06 s after the same draw, and he holds. The batter-runner sees him stand on second and goes back. With the world cap removed (beliefs kept) the test passes again; with the belief cost removed (cap kept) it still fails. So the world's curve, not the belief, flips it. The new behaviour is physical (a runner rounding second does lose about 0.2 s here), but the test scenario now sits at a different decision. The test setup needs a change that keeps its purpose (for example a ball farther from third), or the author must show the hold is wrong.

Fix: correct both tests, then run the full `bb_game` suite once on the final commit (CLAUDE.md "Merging").

### P2-1. A runner inside his braking zone is charged for the curve twice

`runner_eta_to`, the tag-up plan (`on` in `tag_up_worth_leaving`), `base_uncleared_ahead` and the holder's runner time all compute `run_time_from(d, v_now) + bags_between(s, to) × round_cost_s(v_max)`. `round_cost_s` is the full cost from full speed: braking to v_r, then back up. A runner already inside the braking zone of the bag he will round (4.72 m for the league runner) is already slowed. `run_time_from` from his low speed already counts the climb back up, and the full cost is then added again.

Probe (my own test in a scratch copy; runner from second-to-be, goal third, ball deep; time to a point before the braking zone of third; legs against the formula):

| Distance short of second | Speed now | Legs | Formula | Formula too slow by |
|---|---|---|---|---|
| 0.0 m (on the bag) | 4.73 | 3.033 s | 3.024 s | −0.009 s |
| 0.5 m | 5.21 | 3.117 s | 3.517 s | +0.401 s |
| 1.0 m | 5.65 | 3.217 s | 3.539 s | +0.322 s |
| 2.0 m | 6.43 | 3.383 s | 3.589 s | +0.206 s |
| 3.0 m | 7.13 | 3.533 s | 3.648 s | +0.114 s |
| 4.0 m | 7.77 | 3.667 s | 3.711 s | +0.045 s |

So in the last 3 m before a bag he rounds (about 0.5 s of running), every estimate of him is 0.1–0.4 s too slow. Who it affects: a fielder choosing where to throw (`holder.rs`, the value at line ~8161, `play`) thinks a runner rounding second is slower to third than he is; the runner's tag-up plan when it is made off the bag; the batter-runner's "has the runner ahead cleared" check. `runner_decide` itself does not add the cost (it plans only to the next base), so the first-to-third decision at the bag is not affected.

Fix: charge only what is left of the curve. For example, for the first bag ahead, use the cost from the speed he will carry into the braking zone, `min(v_now, cap(d))`, and leave the climb back up to one term, not two. A test against the legs at several distances (as in the table) checks it without restating the formula.

### P2-2. On a new seed set, extra bases on a single fall further from MLB

Seeds 2000–2299 (300 games, not the author's sets), `aa4e339` against `c78782e`. Probes `extra_base_rates` (all hits, scorer's ruling) and `runner_timing` (outfield singles, eligible runners).

| Measure | Before | After | MLB |
|---|---|---|---|
| First to third, all singles | 263/1019 = 25.8% | 239/1159 = 20.6% | 30.9% |
| First to third, outfield singles | 254/762 = 33.3% | 225/835 = 26.9% | — |
| — to LF | 19.4% | 17.2% | 17.5% |
| — to CF | 47.7% | 32.8% | 36.5% |
| — to RF | 29.6% | 28.8% | 45.7% |
| Second to home, all singles | 333/527 = 63.2% | 344/628 = 54.8% | 61.7% |
| First to home on a double | 179/314 = 57.0% | 149/323 = 46.1% | ~38% |
| Hits 1B / 2B / 3B / HR | 2958 / 1368 / 270 / 639 | 3169 / 1324 / 78 / 640 | — |
| Put out at third (1→3, outfield singles) | 28 | 21 | — |

MLB rates: 2024, from the project's Retrosheet count and Baseball-Reference (calibration note §7; not re-checked by me). MLB triples were about 0.14 per team game in 2024 (my recollection, not checked); 600 team games gives about 84, so 78 is close and 270 was far too many.

Reading: the curve is physical and fixes triples and the speed of first to home on a double. But it lowers first to third further below MLB (−5 points; SE about 1.4 points), and second to home now falls below MLB. The right-field gap, which Q88 was about, does not move. P2-1 explains part of the fall (fielders and tag-up plans think runners slower; the throw choice changes). The rest is the true cost of the curve on runners who already lose the race elsewhere (note §7: the race to third is too quick for the throw in CF/RF). This is not a defect of the change, but the owner must see it: the change does not do what the thread's title says, and it makes the gap it was meant to close wider.

### P3-1. Rounding the goal bag is not in any plan

When the goal bag is rounded (ball deep, no throw to it), the runner reaches it about 0.155 s later than every estimate says (probe: second at 3.500 s against 3.345 s planned from first at full speed). A throw that starts after he enters the braking zone (≈0.6 s before the bag) meets a runner who has already slowed. The batter-runner also reaches first 0.13 s later on a ball beyond the infield (4.233 s against 4.100 s from rest). Small; note it in the spec or charge it.

### P3-2. The spec gives the wrong cost

agent-models §6.2 says `round_cost_s` is "0.4 s for the league runner". At 3.2 m it is 0.476 s (braking 0.157 s, back up 0.319 s). Fix the figure.

### P3-3. "The ball he sees" is the true ball

The spec says the rounding condition is on "the ball he sees". The code uses the true ball position (`ball_at(self.t)`), as the existing turn at first does. This is the world moving his legs in `bb_game`, not a `bb_agents` read, so invariant 2 holds; but the spec wording is wrong. Also, the condition is evaluated every tick, so the cap starts and stops as the ball changes state.

## Answers to the brief

1. **Invariants.** No new randomness, no outcome roll, no `bb_world` use, all roots through `m::sqrt`/`m::hypot`, no new collections. `RUNNER_A_LAT` and `ROUND_RADIUS_M` are named constants tagged [E] with a source line, like the other runner constants (`TURN_M`). OK.
2. **World against beliefs.** Consistent for bags strictly passed. Not consistent inside the braking zone (P2-1, up to 0.4 s) and at a rounded goal bag (P3-1, 0.155 s).
3. **Retreat and direction.** The cap only lowers a positive `signed`. A runner going back, turning (old-direction braking), holding, tagging up or returning has `stopping` true or `signed ≤ 0`; none is capped. On a bag, `nb` is the next bag ahead (`prev = b·BASE_L` gives `nb = b + 1`), so the cap does not hold a runner who stands on a bag. When the goal moves up inside the braking zone, the cap only brakes at `BRAKE`, so he is never stopped dead by it. No case found where a runner is stuck.
4. **Rounding the goal when the ball is deep.** Yes: coaches teach a runner to round the bag hard on a ball to the outfield and pick up the ball (the spec's existing turn sources). Running straight in when the throw comes to his bag is fair as a stand-in for a slide: a sliding runner reaches the bag close to full speed. Note a pre-existing shortcut: a runner who reaches his goal running and then holds stops dead on the bag in one tick (`gap < 1e-6 && !stopping → v = 0`). The curve makes that less bad (4.7 m/s, not 8), but it is still not physical. Not part of this change.
5. **The fit.** My probe, league runner from rest at home, ball deep: first 4.233 s (rounded), second 8.033 s, third 11.833 s (third also rounded). Straight into third would save the braking part, about 0.155 s: ≈11.68 s. Home to third less home to first ≈ 11.68 − 4.23 = 7.45 s (author 7.40 s, Statcast 7.41 s). From rest on first to third: 8.03 s rounded, ≈7.88 s straight in (Statcast first to third 7.92 s; the measurement definitions differ, so this is only a rough check). Reproduced within 0.05 s. On geometry: 3.2 m at 7.0 m/s² gives 4.7 m/s through the bag. Real runners take a wider path at a higher speed (they swing out before the bag). I did not find a published base-path radius to check. Treat 3.2 m as one fitted time loss, not as the shape of the path.
6. **Tests.** The first new test compares the legs against `round_cost_s`. Both apply the same braking and speed laws, so that part is near to a restatement. Its independent part is the 0.25–0.45 s bound, and it fails (P1-1). The second new test checks a physical invariant (no slowing outside the braking zone) and is good. Missing: a test against the independent target, for example home to third less home to first within 0.1 s of Statcast's 7.41 s, and a test of P2-1 at several distances.
7. **Effects.** See P2-2.

## Verification

- `cargo test -p bb_game --lib` on `c78782e` in a clean worktree: 325 passed, 2 failed (P1-1). I did not run the full workspace.
- Probes: a scratch copy of `live.rs` with my own test (`rv_probe_report`, `rv_turn_trace`) and a decision trace in `runner_decide_with_contact`, plus env switches to remove the world cap or the belief cost. Not committed.
- Measurements: `runner_timing 300 2000` and `extra_base_rates 300 2000`, release builds of `aa4e339` and `c78782e`, run one after the other.
- I did not run the standard run (`sim-cli games`); the author's ledger row covers it.

## Resolution

Fixed in `0fc486e` (author thread):

- **P1-1.** The new test's bound now rests on Statcast (0.35–0.55 s for a bag at full speed, from the 0.70 s for two bags). The turn test's ball is 8 m deeper, so the runner ahead still goes on after rounding second; the hold the reviewer traced is physical.
- **P2-1.** Plans no longer add a fixed cost: `run_time_rounding` runs the legs' own law through each bag (speed law until the cap, braking to v_r), so a runner inside a braking zone pays only what is left. New test: legs against plan from 8 m to 0 m short of second, within 3 ticks. The standard run on seed 0 did not change; seed 1000 moved one figure.
- **P2-2.** Shown to the owner with the author's own seed sets (note §8); the owner chose to merge and measure the outfielder's charge and throw next (2026-12-02).
- **P3-1.** Deferred: in the spec and TASKS.md.
- **P3-2, P3-3.** Spec corrected.

Not re-reviewed: the fixes are test-covered and small (CLAUDE.md "Pace").
