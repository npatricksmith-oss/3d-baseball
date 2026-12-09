# Review: a runner decides before the bag; his read of a loose ball

Reviewer: Opus 5.5, high effort, cloud thread. Branch `claude/project-thread-c5rcl8` at `522120a`, from main `804ea45`. Brief: `REVIEW-decide-before-bag.md`. I wrote none of this change.

## Result

- **One P1.** Most runners who go on after the look before the bag are not on the curved path. They run the straight line and take the bag as a square corner at the path's full speed, 7.25 m/s. Legs cannot do that. It is about 40% of the gain in "runner from first scores on a double" (trial: 27.5% → 23.7%, main 17.6%).
- **One P2.** The extra outs at third (2.6% against MLB 1.1%) come from the runner's own read of the ball, not from the 0.20 s spread. About 0.1 s before the outfielder gloves a single, the runner's read has the ball roll about 1 m past him. The read then has the ball fielded where it stops, 3–5 s late. 18 of the 23 runners put out at third made such a look. On the true path the same read is correct.
- The new loose-ball read is closer to the real pickup than the old one, for the batter at first too. The fall in doubles removes a real hopeful bias. It is not a new pessimistic bias (question 1).
- The two test changes are honest. The umpire allowance is wider than it needs to be (P3).
- Tests: 656 pass, 0 fail, 4 ignored, on `522120a`.

## Findings

### P1-1. Runners off the path take second and third as a square corner at 7.25 m/s

**What happens.** A runner takes the curved path only if, at the swing start (15.3 m before the bag), he already rounds that bag: his goal is past it, or the ball is beyond the infield (`INFIELD_BREAK_R`). On a ground-ball single the ball is often still inside that radius when the runner from first is 15 m from second. So he runs the line. The ball then goes deep, he looks about 3.4 m before the bag, and he goes. From that point only `RoundPath::cap` on the line holds him: 7.25 m/s at the bag. He crosses the bag on the straight line at 7.25 m/s and leaves along the next line. That is a 90° turn with no radius.

Before this branch, the same runner decided on the bag and came through it at the tight turn, 4.73 m/s (the fix for P1-1 of the base-path review). Now he does not.

**How often** (probe `rv_cross`, 300 games, seeds 0–299, average fielders; each bag passed with the goal past it):

| Bag | On the path | Off the path, crossed at 7.25 m/s |
|---|---:|---:|
| Second | 227 | 734 |
| Third | 150 | 776 |

1,510 of the 1,511 off-path crossings came after a look before the bag. Seed 0 play 72 shows one case. The runner from first is on the line at 15.3 m before second at 1.77 s; the ball goes beyond the infield at 3.0 s, when he is 6 m from the bag; he looks at 3.35 s, 3.4 m out, and goes; he crosses second at 7.25 m/s.

**What it is worth.** Trial (`RV_TRIAL` in the probe patch): an off-path runner who goes on after his look comes through that bag no faster than the tight turn (the same braking cap as for a runner rounding his goal). Same 300 games, `extra_base_rates 300 0`:

| | Branch | Trial | Main (note) | MLB 2024 |
|---|---:|---:|---:|---:|
| First to third on a single, taken / out | 27.7 / 2.6% | 25.1 / 2.1% | 22.1 / 1.1% | 30.9 / 1.1% |
| Second to home on a single | 59.1 / 1.3% | 55.9 / 2.5% | 52.6 / 2.9% | 61.5 / 1.8% |
| First to home on a double | 27.5 / 2.4% | 23.7 / 3.1% | 17.6 / 4.4% | 39.1 / 2.6% |
| Doubles | 824 | 822 | 902 | |

The changes are within about two standard errors each, but all three go the same way on the same games.

**The belief has the same fault.** In `runner_decide` a runner off the path is timed with `run_time_from` along the line. That has no turn at all. `run_time_rounding` with no path also lets a runner past the swing start run the line and turn at the bag at the path's speed ("held to the bends' speed up to it"). So the runner's decision and the fielders' read of a runner both count this corner as free.

**What to do.** Hold the off-path runner who goes on to a turn his legs can make at the bag. The model already has one: the tight turn (`TIGHT_TURN_RADIUS_M`). Put the same rule in `run_time_rounding` for a runner off the path, so that legs and beliefs agree. Another option is to let a runner take the path when the ball goes deep while he can still swing out. But a runner 6 m from the bag cannot swing 2.2 m wide. Re-measure the rates after the fix. Spec §6.2 says "Going on, he rounds the bag at the path's speed". That is true only for runners on the path. Fix it with the code, and fix the observations line "he never turns harder than his legs allow".

### P2-1. The extra outs at third come from the runner's read of a ball near the fielder (question 3)

Probe `rv_pick_bias` (300 games): at each `pickup_time_to` call it logs the believed fielding time (new and old read). It logs the time on the runner's own projection and on the world's true path. It then compares each time with the first `GloveSecured` on balls that came down before the catch.

Runner from first, looks while he comes to second (1.3–2.05 bases), balls fielded in the outfield (904 looks). Believed time less true time, s, at the 5 / 25 / 50 / 75 / 95% points:

| Read | 5% | 25% | 50% | 75% | 95% |
|---|---:|---:|---:|---:|---:|
| New, his projection | −1.12 | −0.33 | −0.13 | +0.05 | **+3.30** |
| Old, his projection | −0.59 | +0.15 | +0.37 | +1.00 | +3.95 |
| New, true path (the 777 looks where his read found a fielder on the path) | −0.57 | −0.30 | −0.18 | −0.07 | −0.03 |

The long tail is all from his projection. The tail cases share one pattern. The look is 0.02–0.4 s before the outfielder (75–87 m out) gloves a single. His projection has the ball pass outside the fielder's reach and run. The median miss is 1.0 m (25–75%: 0.0–2.0 m). After the miss, the read has the ball fielded at its rest point 3–5 s later. On the true path the same read gives the right time to within 0.1 s.

Single to the outfield with a runner on first (957 plays; 23 runners put out at third): **18 of the 23** made a look before second in which the ball's believed time was more than 1 s late. Of the 328 runners who reached third or scored, 70 made such a look too. So this tail also lifts the first-to-third rate. A fix will lower both the outs and the rate.

The race's 0.20 s spread cannot cover a 3–5 s error. The cause is that the read is all-or-nothing. He sees the fielder's place exactly, but he sees the ball with about 1–2 m of error at 50–60 m. One central projection then decides "in the glove" or "to the wall". His catch read already has doubts for this: `RUNNER_CATCH_SIGMA_M` (glove reach) and `FIELDER_SPEED_SPREAD_MPS`, scored as a chance. Suggested ways, in order:

1. Score the pickup like the catch read. Use a margin to the fielder's reach in the same spreads. Take the fielding time where his chance passes one half, or weigh the two outcomes.
2. Judge the gap between the ball and a fielder near it from their gap as he sees it, not from two absolute positions. When the two are close in his view, a real watcher judges that gap much better than either position.

Your trial with the stretch (reach 1.4 m) covered only about a third of these misses, and it broke the tag-up test because the two reads were different. A shared spread in both reads keeps them the same.

### P3-1. The umpire allowance is wider for every runner, not only for runners on a curve

`umpire_calls`: the tolerance becomes 3.7 m for every checked out. The case (seed 5 play 90, the batter cutting back in from his turn) is honest: the drawn place is up to h = 2.2 m off the line, and the margin counts along the line. But a runner on the line now also gets 3.7 m. Add the 2.2 m only when the drawn sample is off the base line (its distance from the line is more than a few cm). Then a real fault on the line still fails.

### P3-2. `throw_choices`: one play left out, one turned fixture left

Leaving out seed 3 play 63 is honest. The runner now stops at second on a single to center, and he reaches second 0.2 s before the fielder has the ball. That is ordinary baseball. But the rule ("a runner from first passing second keeps the first baseman at first") is now checked on one turned fixture only. Find a replacement play from the new games (a scan for a runner from first passing second with the first baseman's choice in play).

### P3-3. A look made while a runner ahead holds the next base sets `waiting` while he is still running

If `base_uncleared_ahead` is true at the look, `runner_decide` sets `waiting` while he is 3 m from the bag at speed. `runner_relook` then skips him until he reaches the bag, so a throw in those few tenths is not seen. At the bag he decides again, so the effect is small. A clean way: do not take the early look when the next base is not clear. Then he decides on the bag as before.

### P3-4. `early_look` is never reset

A runner who looked before second, went on, came back to second and then goes again does not look early at third if he had already looked there. He falls back to the old decision on the bag. That is safe, and it is rare. A comment is enough, or clear the field when he stands on a bag.

### P3-5. Two looks at one bag are two fresh noise draws

A runner told "no" at the look then looks again at the bag with a new `RUNNER_TIMING_SIGMA_S` draw. With new information that is fair. But part of the second chance is only a second draw. Count how often the bag look reverses an early "no" with no secure or throw between the two looks. If that happens often, the second look could keep the first draw.

### P3-6. The rest-point scan's cost and its fixed check

In the second loop of `believed_field_intercept`, `beyond_reach_over_wall(rest)` does not change. For a projection over the fence the loop runs 600 empty steps before it returns `None`. Test it once before the loop. The first fielder's arrival time at a fixed point can also be solved with `run_time_from` from his speed component (one call per fielder, no scan). The rest point is used in 41% of the batter's reads at first and in 4–13% of other runners' reads (probe), so this is not rare.

### P3-7. Between bases, the look again after a throw still uses the line

`runner_relook` times the way on with `run_time_from` along the line, not along the path. This was so before this branch. It now matters more, because more runners are going on past a bag when a throw is made. Note it with P1-1.

## Answers to the brief's questions

**1. Doubles −7%: is the new read closer to the true pickup, or pessimistic?** Closer. For the batter coming to first, on balls fielded in the outfield (809 looks): believed less true fielding time, median +0.02 s with the new read (mean +0.22) against +0.42 s with the old (mean +0.48). On the world's true path the new read is 0.18 s early. So the model itself favors the defense a little (it has no gather or slowing to field the ball, which the true secure has). His noisy projection adds about as much the other way. The old read was hopeful by about 0.4 s, and the drop in doubles removes that. The remaining doubles gap (2B per 1B 0.26 against 0.31) does not come from this read. The known lead is the outfielders' pickup, about 0.45 s quicker than MLB on balls in front of them (Q88). The batter does not read the ball at contact through this function. His first read through it is at first.

**2. The look before the bag.**
- The trigger is physical and matches the legs. The look is at the braking distance from his speed to 4.73 m/s, plus two ticks. That is the same `BRAKE` and the same distance (on the path, `run_len`; off it, along the line) that `move_runners` uses for the goal cap. It fires one or two ticks before the cap would slow him, at about 3.3 m from the bag at 7.25 m/s. Coaching material says "about 10 ft", which agrees. The look runs before the move in the same tick.
- A runner already inside the zone when the ball goes deep looks at once. That case is common, and it is P1-1. The look is fine; the corner after it is not.
- `early_look` never reset: P3-4. Safe.
- Goal 3 when `round_bag` is not 3: the distance falls back to the line, as in `move_runners`. Consistent.
- `settle_guard`, `runner_yields`: they act on the goals at the end of the tick, after the look, so they still have the last word. I saw no conflict.
- `base_uncleared_ahead`: P3-3.
- The two-out send: the look goes through `runner_decide`, so `send_two_out_z` applies as at the bag, timed from his speed on the path. Consistent.
- A throw made just after the look: he looks again between bases on the throw (`runner_relook`, `looked` differs), timed along the line (P3-7). He does not wait for the bag.

**3. Outs at third: belief bias or a spread that is too small?** A belief error. It is a tail of the projection near the pickup, made worse by the all-or-nothing read and the rest-point fallback. See P2-1. It is not a mean bias (the median is 0.13 s early) and not the 0.20 s spread.

**4. The rest-point fallback.** It is correct for balls that stop at the wall: the rest point is in play and reachable. In foul ground it is the same. Over the fence, the projected path ends where it leaves the field, nobody can reach that point, the loop runs empty for 10 s and `pickup_time_to` uses `end + 1.0` as before. A runner reads that ball as gone anyway. One improvement over the old code: when the projection is already at rest (`t_end` < now), the old `end + 1.0` could be in the past, and the new scan starts from now. Cost: P3-6.

**5. The test changes.** Both are honest; neither hides a regression. See P3-1 (the allowance is too wide) and P3-2 (coverage).

**6. Invariants.**
- Determinism: only `m::` math, no map iteration. The early look adds one decision, which shifts later noise sub-indices in a fixed, keyed way.
- Isolation and determinism tests pass in the full run.
- World state: the runner reads the fielders' true place and velocity. The catch read already does this (`runner_catch_read`, `fd.vel.dot(to)`), so this branch adds no new kind of access. It is still a noise-free read of the fielders. It is in `bb_game`, not `bb_agents`, so the crate rule holds.
- Stale text: spec §6.2 "Going on, he rounds the bag at the path's speed" and the observations line "he never turns harder than his legs allow" are untrue for off-path runners (P1-1). Spec §6.3 "Who gets there" matches the code. A compiler warning (`unused mut`, `live.rs` 21224, a test) is older than this branch.

## Verification

- `cargo test --workspace --no-fail-fast` on `522120a` (cloud, 4 CPUs, Rust 1.99.1): 656 passed, 0 failed, 4 ignored.
- `extra_base_rates 300 0` on `522120a`: equal to the note's "final" column (1st→3rd 337/1216, out 32; 2nd→home 353/597, out 8; 1st→home on 2B 70/255, out 6; doubles 824).
- Probe patch (local, not committed; copy in `/mnt/project-files/scripts/decide-before-bag-review/probe_and_trial.patch`, with `rv_pick_bias.rs` and `rv_cross.rs`). It adds thread-local logs to `runner_trace` (pickup reads with the old read computed beside the new, on the runner's projection and on the world's path; the miss margin; bag crossings with speed, path state and the early look), a debug print at the swing-start window (`RV_DBG=seed:play`), and the P1-1 trial (`RV_TRIAL`). All runs used 300 games, seeds 0–299, average fielders.
- I did not do a standard run. The trial is a measurement, not a proposed fix.

## Resolution

Fixed in `0a4d244` (author thread, 2026-12-09); no re-review (fixes are test-covered and measured, note §5).

- P1-1 fixed: off the path a runner going on turns tight at the bag (`tight_cap`), legs and `run_time_rounding` alike; the look's decision uses `run_time_rounding` on or off the path. Spec §6.2 and the observations line corrected.
- P2-1 fixed: the pickup read takes the first point a fielder plausibly reaches by the catch read's doubts (`RUNNER_CATCH_SIGMA_M`, `FIELDER_SPEED_SPREAD_MPS`, `RUNNER_CATCH_CONFIDENCE`). 600 games: first to third put out 2.4 → 1.5% (MLB 1.1), runner from first on a double put out 2.1% (2.6).
- P3-1 fixed (allowance only when drawn off the line). P3-3 fixed (no look while the next base is not clear). P3-4 fixed (reset at rest on a bag). P3-6 fixed (wall check once before the scan). P3-7 fixed (relook timed on the path).
- P3-2 deferred (TASKS): find a replacement play for the first-baseman rule. P3-5 deferred (TASKS): count early "no" reversed at the bag with nothing new seen.
- 656 tests pass on `0a4d244`; standard run runs 3.39 → 3.36 [3.43 → 3.46].
