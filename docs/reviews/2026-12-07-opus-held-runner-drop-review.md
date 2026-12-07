# Review: a runner holding partway goes when he reads the ball dropping (2026-12-07)

Reviewer: Opus 5.5, high effort, a separate cloud thread that wrote none of the change. Brief: `REVIEW-held-runner-drop.md`. Branch `claude/project-thread-gnvdcd`, `782a888..719639a` (`05475b0` code, `4e16f93` docs, `719639a` test).

## Summary

The change is right in kind for the case it was built for. A runner on first who holds on a liner into the gap now runs when his look reads it dropping. The headline holds on 1,800 games (six seed sets): first to home on a double with none / one out goes 14.8 / 23.3% → 21.4 / 28.4%. The fall in line-drive fielder's choices is, as the note says, mostly runners from first no longer forced at second on liners that drop in front of an outfielder.

But most runners the rule frees are not on hits. **About 70% of the holds it ends are on foul balls**: the runner reads the ball going into the stands (or landing in foul ground), the catch score falls to near 0, and he sprints for second on a dead ball. Another 4% are home-run reads. On the foul pop-ups that the catcher or a corner man then catches, a few runners are doubled off. A real runner does not do this (P1-1). The full test run also has one failure: the home-run test's pinned pole home run moved (P1-2).

## Findings

### P1-1. A held runner now runs on a foul ball (and on a ball he reads leaving the park)

`fly_relook`, holding branch: a relook score at or below 0.2 ends the hold and calls `runner_decide_with_contact`. The catch score is the mean of the best catch chances on eight paths, and a path that leaves the park (or comes down where no fielder can reach it) scores 0. So a ball the runner reads going **into the stands** reads as "dropping". A runner on first is forced while the batter is a runner, so `must` is true and he always goes.

Measured with an instrumented copy of the branch (a print at the new `else` branch, games unchanged), 600 games (direct seeds 0–299 and 1000–1299), every runner whose hold this branch ends, first event per runner and play:

| What he read, what the ball did | Holds ended |
|---|---:|
| Read out of play; foul ball | 2,494 |
| Read in play; foul ball (comes down in foul ground) | 159 |
| Read out of play; home run | 152 |
| Read out of play; caught (mostly foul pop-ups) | 94 (1 doubled off) |
| Read in play; caught | 58 (3 doubled off) |
| Read in play; hit or fielder's choice (the intended case) | 794 |
| Read out of play; hit in play | 31 |
| **All** | **3,784** |

So 2,653 of 3,784 (70%) are on fouls: about 4.4 times a game a runner on first who held on a foul fly then sprints toward second and comes back. Only 825 (22%) are the hits the change is for. A real runner does not run on a foul fly going into the seats: the ball is dead when it lands there, so going gains nothing, and if it is caught he must get back.

Doubled off after a foul pop-up behind the plate, all on the branch, all after leaving a hold on a look that read the ball into the stands (central projection with no ground or wall touch; most of the eight paths unscored):

- seed 2243 play 236 (0 out, R1 and R2, ~80°, caught at about (−7, −14) m)
- seed 3041 play 201 (1 out, R1, 84°, caught at (−7.6, −13.0) m, runner 18 m off first at the catch)
- seed 2237 play 43 (1 out, R1 and R2, 82°, caught near (7, −14) m)

And one deep fly: seed 177 play 284 (1 out, 30°, caught at the right-field wall at (61.6, 89.1) m). His looks read "over the fence" (0.087 at 3.25 s after contact, most paths unscored); he left his hold, was 18.5 m off first at the catch and was doubled off.

The first look already handles this case. `read_contact` sends a ≤ 0.2 read through `tag_up_worth_leaving`, which treats a ball read out of play as "only the catch decides" (`v_drop = v_now`), so a runner on his bag stays. The holding branch skips that weighing.

*Suggested fix (the author's choice):* end the hold on a drop read only when going now is worth more than keeping the hold, with the same values as `tag_up_worth_leaving` but from the hold (V_back from where he is, V_drop from the hold at the ball's first touch). At the least, keep the hold when his central projection does not come down in play (no first bounce or wall touch), or comes down in foul ground. Add a test: a runner holding on a foul fly into the stands, and on a ball he reads as a home run that is caught at the wall, keeps his hold.

### P1-2. Full test run fails: the pinned pole home run moved

`cargo test --workspace` on `719639a`: `home_run_trot::a_home_run_ball_flies_on_past_the_fence_to_where_it_comes_down` fails ("11 home runs, 11 that touched nothing, 0 over the wall beside a pole"). Seed 88 play 265 is no longer a pole home run because the change alters seed 88's game. The note and the ledger row do not say a full test run was made on the branch. Fix: re-pin with `examples/pole_hr_scan` and update the comment's history (`pole_hr_scan 80 200` found none in seeds 80–279 on the branch, so scan more widely). All other test binaries: see Verification.

### P2-1. Doubled off after a catch: +21%; about a third of the runner-from-first rise is P1-1

Six sets of 300 games each (direct seeds 0, 1000, 2000, 3000, 4000 and the standard set's 1000003000; main `782a888` against branch `719639a`):

| Set | Outs after a catch (all runners) | Runner from first, on a 10°+ ball |
|---|---:|---:|
| 0 | 20 → 24 | 0 → 4 |
| 1000 | 16 → 17 | 0 → 0 |
| 2000 | 18 → 24 | 0 → 6 |
| 3000 | 19 → 20 | 2 → 7 |
| 1000003000 | 20 → 22 | 4 → 8 |
| 4000 | 22 → 32 | 2 → 4 |
| **All (3,600 team-games)** | **115 → 139 (0.032 → 0.039 a team-game)** | **8 → 29** |

The rise is real across sets, and seed 0's 0.033 → 0.040 is typical, not a lucky set. Of the 14 runners doubled off after leaving a hold in sets 0–3000 (traced by seed and play), 4 are P1-1 cases (3 foul pop-ups, 1 wall catch read as a home run). The other 10 are a misread of a fielder's reach late in the flight. For example, seed 260 play 77: his look 0.48 s before the center fielder catches a liner at 87 m reads 0.097. His central projection lands 0.6 m from the catch point, but six of the eight ±2σ paths score 0.00. A real runner can misjudge a fielder's range on a liner, so I judge these possible mistakes, at a rate of about 1 in 240 team-games (10 in 2,400). Fixing P1-1 should remove about a third of the rise. I did not find an MLB count of runners doubled off after a catch to compare with. The note's "outs on the bases, all, 0.270 against 0.268" is the only league check, and it does not test this part.

The synthetic check points the other way. Liners at 14–24° from 36–46 m/s, at the left, center and right fielder and 8° to each side, 100 draws each, none and one out: in caught runs main and branch both double off almost nobody (branch: 1 in 100 at 37 m/s, 24° at the center fielder 8° off). On balls that drop, the runner from first put out falls a lot: for example 36 m/s at 14° straight at the center fielder, 99 of 100 out on main (forced at second from his hold), 0 on the branch.

### P2-2. The note's double-off evidence is one test that does not show he held

§2 says the 2026-12-03 failure (5 of 20 doubled off) is gone because `a_runner_is_not_doubled_off_on_liners_the_left_fielder_reaches` passes. That test does not check that the runner held and then left the hold, so it may pass without using the new branch. It covers two balls at one fielder. The extended check above (P2-1) supports the claim more strongly. The note should cite the game counts instead, and say that most of the new outs after a catch come from the cases in P1-1 and late range misreads.

### P3-1. "Keeps him at his base → back to tag up" throws away the partway start

If the decision keeps a runner on second or third at his base, he now goes back to the bag tagging, from 4–14 m off, on a ball he reads dropping. Before, he kept his hold and decided from there when it came down. A tag-up has value only if the ball is caught, and he has just read that it will not be. Keeping the hold (`set_catch_hold`) fits his read better. It is rare: 4–5 runners from second and 0–2 from third per 300 games, mostly on foul pops (P1-1). The fix for P1-1 will remove most of these. No test covers this branch.

### P3-2. Spec wording

agent-models §6.3 says "from where he is and at his speed now". The code agrees (`run_time_from(d_run, direction·v)`, `set_start` is `None` in a hold). Add one clause saying that a ball read out of play or foul keeps the hold, once P1-1 is fixed.

## Questions from the brief

1. **Doubled off and odd outs.** See P2-1. Rules warnings: 0 on both, all six sets. Play timeouts (`play_timeout` warning): 0. Runners passed: 1 on main (seed 105 play 322), 1 on the branch (seed 4047 play 283), different plays; nothing systematic.
2. **The decision call from a hold.** The race is computed right from the partway point: `d_run` from `r.s`, start from his signed speed now, `set_start` is `None`, the pickup race uses this look's central projection, and the runner's timing draw uses `RunnerPerception` sub-index `2n` with the decision count. A runner on first is forced (`must`), so he always goes and never reaches the race. Runners on second and third go through the race; for the stay branch see P3-1. `runner_yields` and `runner_relook` skip a runner while `hold_s` is set and act normally once it is cleared. `settle_guard` runs on final goals as before. A runner on first who goes while a runner on second still holds can reach second while that runner is off it. That is the normal force play, and no warnings or passes come from it. `waiting` can be set together with `tag_up` on the stay branch (blocked by a runner ahead), the same combination the tagging branch already makes. I found no case of the batter-runner's turn being changed other than by the runner ahead leaving sooner.
3. **The headline.** Confirmed on 1,800 games (sets 0, 1000, 2000, 3000, 4000, 1000003000), with my own counter (scorer's double, runner from first reached home): none out 14.8% → 21.4% (n 264 → 360), one out 23.3% → 28.4% (n 399 → 573), two out 58.3% → 58.6%. MLB 28.6 / 32.0 / 52.3%. Put out: 3.8 / 2.0% → 3.1 / 3.8%. The line-drive fielder's choice drop is confirmed and explained: line-drive fielder's choices fall 325 → 75 over the six sets, and uncaught liners with the runner from first forced out at second fall 268 → 78. That accounts for about three quarters of the drop. First to third on a single rises 14.6 / 15.2% → 17.3 / 17.4% (none / one out), and second to home 37.6 / 44.8% → 39.7 / 48.9%. Runs per team-game rise 0.08–0.22 by set, mean 3.79 → 3.93.
4. **The remaining gap.** On doubles with none or one out, about 65% of runners from first still held at their first look and later left the hold (sets 0–3000: 102, 96, 100 and 112 of 154–159). Those who held score 15–21%. Those who never held, or held until the ball came down, score 34–47%. The median time their hold ended is 1.25–1.75 s after contact, about 8–10 m off first. So the time spent in a hold on hits is still the main lever. Two causes are likely. The first look puts him in a hold on most gap liners. Then the catch score must fall to 0.2 over eight paths set at 2 spreads of his error, so one reachable error path keeps it above 0.2 for one or two more looks (each 0.5 s, `RUNNER_FLY_LOOK_S`, unsourced). I did not test either.
5. **Determinism and the crate graph.** No new `Purpose`, no new stream: the relook's look draws (`FLY_LOOK_SUB + n`) and the decision's timing draw (`2n`) are existing ones. No maps, no new transcendental calls. The determinism tests pass (Verification). `bb_agents` is not touched.

## Verification

- Worktrees of `782a888` and `719639a`. Probes built with `CARGO_TARGET_DIR=target/review-probes`. A scratch probe (not committed) counted, per play: outs after a catch by launch-angle band, runner base and outs; first to home on a double; first to third and second to home on a single; line-drive fielder's choices and runners from first forced at second on uncaught liners; rules warnings and passes. Seed 0 on main reproduces the author's figures (runs 3.80, outs after a catch 0.033, second to home 52.9%).
- An instrumented copy of the branch (a print in the new `else` branch, and a print of every in-flight look for one play) for the table in P1-1 and the traces in P1-1 and P2-1. Only prints were added. The copy gives the same games as the branch: the four runners its traces show doubled off in set 0 (seed 132 play 57, 135/16, 177/284, 260/77) are the four new ones in the branch probe's list.
- A scratch test (not committed) in copies of main and the branch: 7 liners × 6 directions × 2 out-counts × 100 draws (P2-1).
- `cargo test --workspace --no-fail-fast` on `719639a` (touched `live.rs` first): bb_game unit tests 362 passed, 4 ignored; one failure, `home_run_trot::a_home_run_ball_flies_on_past_the_fence_to_where_it_comes_down` (P1-2). In all: 59 test binaries, 646 passed, 1 failed, 4 ignored (main has 646 tests; the branch adds one). The same test passes on main `782a888`. Determinism tests (`same_seed_same_digest`, `same_seed_same_digest_across_threads`, `runners_looking_again_replay_from_the_seed`) pass.
- Not done: the standard `sim-cli games` run (the author's ledger row has it; my seed-0 runs match its 3.80 → 4.02).

## Resolution

2026-12-07, author thread.
- **P1-1 fixed:** the hold ends on a drop read only when the runner's central projection first comes down over fair ground (`reads_down_fair`); test `a_runner_holding_partway_does_not_run_on_a_foul_fly` (fails without the check). Not the full value weighing suggested: a ball read fair and dropping is the case the rule is for, and the weighing's V_tag is moot from a hold.
- **P1-2 fixed** before this review arrived (`f219b9c`, pole sample seed 610 play 90); full run on the final commit below.
- **P2-1, P2-2:** note §6 cites the six-set count and names the remaining doubled-off runners as late range misreads. Seed 0 outs after a catch 0.033 → 0.038 after the fix.
- **P3-1 fixed:** staying put keeps the hold. **P3-2 fixed:** spec clause.
- Remaining gap (question 4): recorded in note §6 as the next lead; not built.
No re-review: the fix is small and test-covered. Final commit (main `7d97df7` merged in): `cargo test --workspace` 648 passed, 0 failed, 4 ignored, after a touch; standard run 4.01 [3.85].
