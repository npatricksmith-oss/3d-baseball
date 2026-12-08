# Review: runners run a real path round the bases

Reviewer: Opus 5.5, high effort, a cloud thread that wrote none of this change. Brief: `REVIEW-base-path.md`. Branch `claude/project-thread-g6pnrh` at `e404da1` (sim code as at `a512a90`), against main `7919f24`. I changed no game code; my probes are scratch files only (copies in `/mnt/project-files/scripts/base-path-review/`).

## Result first

The tests pass (651 pass, 0 fail, 4 ignored) and the standard run reproduces (runs 3.46 → 3.42 [3.52 → 3.42]). The path itself is good where it is used: the drawn runner never jumps, never goes inside the diamond, is at most 2.20 m outside the line, and turns within his grip.

**But most runners who go on past a base do not use the path.** In 300 games, of the runners on base who went on past second, 37 ran the curve and 1,326 did not; past third, 116 and 946. About five times a game a runner turns the corner at a bag at more than 7.3 m/s, most at his full 8.1 m/s, with no curve and no cost. So the owner's ask ("rounding the bases and not just going from point to point") is met only for a minority of turns, and the time fit describes a case that is rare in games. This is P1-1. It needs a fix and a new fit before merge.

## P1

**P1-1. The curve is taken only when the runner already knows, 15 m before the bag, that he will round it. A runner who reaches the bag with the ball still in the air, then decides there to go on, turns a right angle at full speed.**

- *What the code does.* A runner takes the path only if, in the 0.3 m window that starts 15.3 m before the bag, `rounds` is true: his goal is past the bag, or his goal is the bag with the ball beyond the infield, down, and not thrown to that bag (`move_runners`, the latch). With the ball in the air (`in_flight`) or in the infield, `rounds` is false, so he runs the line straight into the bag at full speed. At the bag he decides (`runner_decide`), his goal moves on, and "for a running arrival, keep his crossing speed": he goes on along the next line at the speed he crossed with. No cap holds him, because `rounds` was false up to the bag and past the bag the next bag is the one checked.
- *How often (my probe `turns.rs`, seeds 0–299, runners on base only, the batter is not in the runner trace):*

  | Bag | On the path | Not on the path | Of those, crossing faster than 7.3 m/s |
  |---|---:|---:|---:|
  | Second | 37 (mean 4.9 m/s) | 1,326 (mean 7.2 m/s) | 927 |
  | Third | 116 (mean 4.9 m/s) | 946 (mean 6.9 m/s) | 594 |

  On main the same count gives 1,367 and 1,103 crossings off the path (there is no path on main), so the change moved only about 150 turns in 300 games onto the curve. A trace (seed 0, play 72, runner 4): goal second, ball in the air, he reaches second at 8.11 m/s, his goal becomes third on that tick, and he leaves at 8.11 m/s along the line to third.
- *The batter at first.* With a debug print at each arrival at his goal (60 games): 1,192 arrivals at first with the ball in the air, all at full speed and none on the path; 401 on the path. Many of the in-the-air arrivals are fly outs, where running through is right. But on a fly that drops, the batter-runner's turn (`turn_depth`) starts from full speed at the bag and goes along the line to second: the same right-angle corner. So on doubles off flies and liners (most doubles), the batter does not round first on a curve.
- *Why it matters.* (1) The drawn runner still goes point to point in most extra-base plays: two-out runners going on contact, flies and liners that drop, the batter on most doubles. (2) Those runners pay nothing for the turn, while a runner on a ground ball through the infield pays the full path. A real runner cannot turn 90° at 8 m/s: at 7 m/s² of grip the tightest turn at 8.1 m/s has a radius of 9.4 m. (3) The fit to Statcast (home to third less home to first) uses a probe where the ball is held in the infield and the runner's goal is third from the start, which is the rare case. In games most triples are flies and liners, so the batter does not take the path at first.
- *What would fix it (the author's choice).* A runner going hard at a bag that he may go on past takes the path whenever the ball is in the air beyond the infield too (the batter's turn already treats a fly that may drop this way: "on a fly that may drop he rounds the bag too"). He runs straight in only when he races a throw or a force to that bag. And no crossing should leave a bag in a new direction faster than the bend allows: if he is not on the path, he must slow to the turn speed or swing wide. Then refit `ROUND_RADIUS_M` and measure the times in games again (table under Q4).

## P2

**P2-1. A runner who stops on a bag he was rounding keeps the path latched. When he goes on later, he swings 2.2 m out from a standing start and loses about 0.3 s.** `round_bag` is cleared only when he is `w` past the bag, out, overrunning or turning back. A runner who rounds his goal to decide (ball out) and stops on it keeps `round_bag = Some(b)`. My scratch test (`rv_probe`, T3: runner from first, goal second, ball held by the centre fielder at 62 m): he stops on second with the latch still set; sent on to third, he is drawn up to 2.20 m outside the line in his first 12 m and takes 4.43 s to third, against 4.10 s straight from rest. The fielders' plan (`runner_eta_to`, no latch) times him 0.33 s early. This is the common trailing-runner play (he takes the next base on a throw home). Fix: clear the latch when he comes to rest on the bag.

**P2-2. The plans still do not count the rounding at a runner's goal, and that gap has doubled.** Rounding his goal to decide, the legs hold him to 4.73 m/s through the bag and now also charge the longer path. The plans (`run_time_rounding` to that bag, `runner_eta_to`) run him straight in. Scratch test T1 (runner from a 3.5 m lead at 3 m/s, goal second, ball deep): legs 3.68 s, plan 3.40 s, so 0.29 s. The spec (agent-models §6.2) records this gap as about 0.15 s on main. It changes which base a fielder throws to and whether he thinks he has a play there. Either plan it or update the known-gap figure in the spec.

**P2-3. The spec was not updated (AGENTS.md invariant 7).** agent-models §6.2 "rounding a base" still describes the old model: `ROUND_RADIUS_M` 3.2 m, 4.7 m/s through the bag, one parameter, "from full speed a bag costs about 0.46 s", the old fit (7.40 s). The new code comments cite §6.2 for the swing, the quarter circle, the wide carry, the cut-in and `DECIDE_ROUND_MPS`, but none of these is there. The note §9–§10 has the design, but the spec is what binds.

**P2-4. `DECIDE_ROUND_MPS` (4.73 m/s) is the old fitted value, now in a new role where nothing fits it.** It is not an outcome fudge: it is a speed limit on the legs. But its fit target (home to third, which rounds two bags it goes on past) no longer touches it, and its comment gives a reason ("no faster than he could still stop or turn back from") that the number does not come from. With the path, a decide rounding now costs more than on main (the same cap plus the longer path), and this is most of why first to home on a double fell from 28.6% to 23.8% (MLB 38.1%). Mark it as unsourced [E]. The one-bag decide run has its own Statcast check: first to third, 7.92 s from contact (extra-base note §7.2). The in-game figure is 7.52 s on the branch (7.35 s on main), so the runner is still 0.4 s quick there.

## P3

**P3-1. A runner who decides to go on less than 15 m before the bag runs the line and turns at the bag at up to 7.25 m/s, with no extra length.** Scratch test T2: switched to goal third 2–14 m before second, he reaches 12 m past second in 4.25–4.33 s against 4.62 s on the path, with a drawn sideways acceleration of 490–610 m/s². That is 0.3 s faster for deciding late. Rare in games (1 case in 300 games in my count, as goals mostly change at the bags), so P3. The P1-1 fix should cover it.

**P3-2. On the latched path, a stopping runner moves 1:1 in his coordinate.** In the `stopping` branch (the batter's turn past first, a hold), `step_to_stop` moves `s` at his speed but he is drawn on the curve, so the drawn speed is up to `lam_c` = 1.11 times his speed on the quarter circle. Small.

**P3-3. A dive back after a cut-in.** While diving back, his body is drawn with the cut-in offset (`blend`), but his hand and the tag segment (`tag_distance`, `touch_s`) are on the line. The two can differ by up to about a metre near the bag. Not seen in my track probe. Low.

**P3-4. The cut-in starts with a kink in direction** (about atan(2.2 m / distance left)). There is no grip check on the blend. Visual only.

**P3-5. Tests.** `home_to_third_less_home_to_first_matches_statcast` checks against main's probe value 7.58 s, not against Statcast's 7.41 s. That is a fair old-against-new bound, but the name says otherwise: rename it or say so in the assert. In `the_batter_runner_rounds_first_on_a_fly_still_in_the_air`, `dedup` also hides a repeated touch of first. Better: allow only the sequence first, second, second. No test covers a runner who reaches a bag with the ball in the air and goes on (P1-1), or one who stops on a bag and goes on later (P2-1).

## Answers to the brief's questions

**1. Jumps, leaving the field, tags.** No jumps. I checked the latch, the hand-over at `u = a` (the wide position at the next bag matches the circle's end exactly), the cut-in start (the offset is taken at the old position, so the step is one tick's worth), the overrun (the circle passes through the bag), and a runner who is out (he stops where he is). The track probe (`path_check.rs`, seeds 0–599, 0.1 s samples) finds the same short jumps on main and branch (468/437 against 481/462, all at first base where the overrun is drawn down the line while his coordinate stays at the bag: from before this change). The widest point is 2.20 m outside the line (main 0.60 m), and no sample is inside the diamond. On the path, the drawn sideways acceleration is in the 5–7.5 m/s² band (about 15,000 samples in 300 games, main about 1,300). The sharp corners above 15 m/s² are unchanged (5,205 against 5,306 on seeds 0–299): that is P1-1. Tags use `runner_pos`, so a runner rounding wide is now up to 2.2 m off the line near the bag and on it at the bag. A tag near the bag is reached where he runs, as in a real play. The dive back is P3-3.

**2. Plans against legs in game situations.** The new test covers the path well (two starts, inside and outside the swing). Gaps: the decide rounding at the goal is not planned (P2-2, 0.29 s), the stale latch (P2-1, 0.33 s for the fielders' plan), and the late decider (P3-1, the plan for a runner with no latch inside the swing assumes the line, which matches his legs, but both are 0.3 s quicker than the path). `runner_eta_to` passes `None`: for a runner already on a wide path within 15 m of the next bag, it plans the line with the corner, so it is optimistic by the path's extra length (about 0.1–0.2 s).

**3. The 7.58 s probe, and `DECIDE_ROUND_MPS`.** The probe is a fair old-against-new bound for the case it runs: goal third from rest, ball in the infield, so he takes the path at first and second. But that is not how most triples are run in games (P1-1). In games, the batter's home to third on triples went from 11.63 s (63 triples) to 11.97 s (40 triples), against Statcast's 12.01 s. Home to first on ground balls does not change (he runs through first), so in-game home to third less home to first is now about 7.6 s against Statcast's 7.41 s (main about 7.3 s). With 40 triples this is ±0.15 s or so, and the fewer triples are a selection too. After the P1-1 fix, fit to the in-game times, not only to the probe. `DECIDE_ROUND_MPS`: see P2-4. It is not a fudge on an outcome, but it is now an unfitted leftover and should be marked so.

**4. What moved and why** (my probe `base_times.rs`, seeds 0–599, mean seconds from contact to the touch, main → branch):

| Run | Main | Branch | Change | Statcast |
|---|---:|---:|---:|---:|
| Batter to first on a single | 4.41 (n 5,844) | 4.51 (n 6,006) | +0.10 | |
| Batter to second on a double | 8.12 (1,724) | 8.33 (1,665) | +0.20 | |
| Batter to third on a triple | 11.63 (63) | 11.97 (40) | +0.34 | 12.01 |
| First to third on a single | 7.35 (499) | 7.52 (537) | +0.18 | 7.92 |
| First to home on a double | 10.95 (156) | 11.06 (126) | +0.12 | |
| Second to home on a single | 7.18 (632) | 7.21 (644) | +0.02 | |

- *The batter's turn at first* is slower by 0.1 s where he takes the path (ground balls through the infield): the longer path to the bag plus the decide cap at the bag. On flies and liners he still turns at full speed (P1-1).
- *First to third* (21.8 → 22.4%, within one standard error of about 0.85 points) is slower by 0.18 s, toward Statcast. The small rise in the rate with a slower runner is not explained. It is within noise.
- *Second to home* is unchanged (56.6 → 56.2%): the runner from second mostly comes to third off the path, so nothing changed for him.
- *First to home on a double* falls 28.6 → 23.8% (about 1.8 standard errors; MLB 38.1%). The runner who scores is 0.12 s slower, and the batter to second 0.20 s slower. The author's reason (the decide rounding at second now costs more) agrees with my T1 and with P2-4. Triples 63 → 40 (MLB is about 0.13 a team-game, and the sim was already low).

**5. Invariants and cost.** Determinism: the path uses only `m::acos`, `m::sin`, `m::cos`, `m::sqrt` and constants. There is no new randomness, no hash map, no `mul_add`. The determinism and isolation tests pass. Agents: `run_time_rounding` and the path are in `bb_game`, and no agent reads the world through them. No outcome rolls: the path only moves the legs. Cost: the standard run on seed 0 took 112.2 s against 111.5 s on main on this machine (+0.6%). The tick loop in the plans is not a problem.

## Verification

- `cargo test --workspace --release --no-fail-fast` on `e404da1`: 651 passed, 0 failed, 4 ignored.
- Standard run (cloud build without Rerun, 300 games): seed 0 runs 3.42 (main 3.46, the same machine), seed 1000 runs 3.42. These are the author's figures. No rules warnings.
- Probes, built on main `7919f24` and on the branch with average fielders: `path_check.rs` (tracks against the path coordinate: jumps, distance off the line, inside the diamond, sideways acceleration), `base_times.rs` (times from contact by the scorer's hit), `turns.rs` (crossings that go on, on the path or not), seeds 0–599 or as stated.
- Scratch tests in a copy of `live.rs` (`rv_probe`, T1–T3), and a debug print at each arrival at the goal (`RV_DBG`). The patch is `rv_probe_and_debug.patch` in the scripts folder. Nothing was committed or pushed.

## Resolution

Author (Coordinator thread "Find why doubles land too deep"), 2026-12-08, commits `3b44239`, `b4db550`:

- **P1-1 fixed.** A runner takes the path when the ball is beyond the infield, in the air or down (`ball_deep`), not only down. A runner who came in straight to stop on a bag (not on its path) and goes on from it leaves at no more than the tight turn's speed (`TIGHT_TURN_RADIUS_M` 3.2 m, 4.73 m/s). With `examples/turns` (now committed), 300 games: crossings faster than 7.3 m/s 0 (were 927 at second, 594 at third); at second 203 on the path, 838 off it at the tight turn; at third 151 and 796. `ROUND_RADIUS_M` not refitted: in games home to third on triples 12.25 s (17) against Statcast 12.01, first to third 7.64 s against 7.92; they pull opposite ways, so the probe fit stands.
- **P2-1 fixed.** At rest on the bag he leaves the path.
- **P2-2 not planned; documented.** The spec now gives the unplanned goal rounding as about 0.3 s, and the fielders' plan not knowing a runner is wide as 0.1–0.2 s.
- **P2-3 fixed.** agent-models §6.2 rewritten for the path, the fit, the tight turn and the plans.
- **P2-4 fixed in the wording.** `DECIDE_ROUND_MPS` replaced by `TIGHT_TURN_RADIUS_M` [E, unfitted], its check named (first to third, Statcast 7.92 s; in games now 7.64 s).
- **P3-1** covered by the P1-1 fix (the late decider turns at the tight turn's speed at most). **P3-2 fixed** (a stopping runner on the path moves 1/λ in his coordinate). **P3-3, P3-4 deferred** (drawn only; no tag found affected). **P3-5 fixed** (test renamed to say it is the old fit; the touches are first, second, or first, second, second).
- Tests changed by the new runs: the batter's track is checked on the line only up to his swing; the hair-short step runs at 4.5 m/s (under the tight turn); the two-out runner rounding third may take up to 0.25 s more; the spin-belief test uses 96 games (its 25°/85 mph cell of 37 balls fell to 1601 rpm by chance; `examples/batted_spin` over games 0–95 gives 1975 against the table's 1955).
- The pole home run of `home_run_trot.rs` moved again (games changed): now seed 696 play 174, added to the test's seeds.
- Full tests after the fixes: 651 pass.
- After the fixes: runs 3.35 [3.41] (main 3.46 [3.52]); 600 games: first to home on a double 20.4% (main 28.6), first to third 21.3% (21.8), second to home 54.9% (56.6), triples 33 (63). Note §11. No re-review (owner's merge decision first).

