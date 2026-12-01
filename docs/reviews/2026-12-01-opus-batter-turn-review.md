# Review: the batter-runner's turn at first

Reviewer: Opus, independent cloud thread (wrote none of the change). Branch `claude/project-thread-od1smq`, `de10404..2e5955e`. Brief: `REVIEW-batter-turn.md`.

## Summary

The turn itself is sound. It reads only what a runner can see, it never leaves a play unsettled in 600 games, and it does not mix with the overrun. The headline holds on seeds the author did not run: first to home on a double falls and doubles rise. The change in first to third on singles comes from deep singles that became doubles, not from a change in the runner from first's decisions (checked by depth of the ball, not only by totals).

The 22 extra batter-runner outs are **not** believable decisions. Nearly all of them come from the new "following" rule: the batter-runner goes for second behind a runner from first who is only running *to* second, that runner stops on second, and the batter is tagged on his way back to first. See P1-1.

## Findings

### P1-1. The batter follows a runner ahead who then stops on second, and is tagged going back to first

The `through` clause in `base_uncleared_ahead` for base 2 clears second for the batter-runner when the runner ahead is off first, moving forward faster than `SEEN_MOVING_MPS` (0.5 m/s), and his typical-legs time to second plus `FOLLOW_GAP_S` beats the batter's own. At home this is correct, because nobody stops at home. At second it is not: the runner from first can stop on second, and often does. The clause reads that runner's speed toward second as if he will run on past it.

Probe (author's seeds 0–299, a copy of the branch with a log line on each tag out of the batter-runner; same totals as the ledger: 119 batter tags):

| Batter-runner tag outs, 300 games | Main `de10404` | Branch |
|---|---:|---:|
| At first | 27 | 45 |
| At second | 42 | 44 |
| At third | 30 | 32 |
| At first, with the runner from first standing on second | **3** | **23** |

So about 20 of the 22 extra outs are one pattern. All 23 have the same shape: tagged 1.2 m past first, moving back at 3.3 m/s (braking onto the bag), 10–13 s after contact. Only 3 of the 23 came after a turn; in those 3 the turn lasted one tick, because the next tick's "blocked" check found second clear by the same clause.

Two traces:
- **Seed 22, play 189.** The runner from first went back toward first on a fly (34.7 m → 30.8 m), then went for second when the ball came down. When the batter reached first (t 4.9 s) that runner was at 34 m, 21 m short of second, at 5.7 m/s. The batter went on at once, with no turn. The runner ahead stopped on second at t 7.8 s. The batter was then 45.7 m out (18 m past first), turned back, and was tagged at t 11.1 s.
- **Seed 10, play 143.** The runner from first stood 11 m short of second, moving at 1.0 m/s, when the ball came down. The batter took a 6 m turn as "blocked", and on the next tick the clause found second clear. He ran to 46 m, saw second held, went back and was tagged at t 12.8 s.

A real batter does not run two thirds of the way to second while the runner ahead, still short of second, may stop there. He holds on his turn and watches that runner (and the coach) until the runner ahead has rounded second or is clearly going on.

Suggested fix: for base 2, count the runner ahead as "through" only when he is past second and still moving on, or when he visibly cannot stop at second (his braking distance at `BRAKE`, after `HOLD_READ_S`, carries him past the bag, as `return_crowded` already judges). Add a test with the runner ahead running hard toward second whose goal is second: the batter must not be past his turn when that runner stops. The existing following test gives that runner the goal of third, so it does not cover this case. Measure the headline again after the fix: some of the drop in first to home on a double may depend on this clause.

### P3-1. "It has come down" is read with no reaction time, and the ball's depth is read from the true position

`turn_ball` and the `through` clause use `self.no_catch_at.is_some()`. Other runner code waits for `no_catch_read()`, which adds `RUNNER_CATCH_CALL_REACT_S`. `turn_ball` also tests the depth of the true ball position (`ball_at(self.t)`) against `INFIELD_BREAK_R`, with no read error. Both are public facts (the ball is in view, and the ground touch is an event every runner sees), so this does not break invariant 1 or 2. It is a small inconsistency with the rest of the runner's perception: the batter knows the ball is down a reaction time sooner than the runner ahead does. The effect is small, but using `no_catch_read()` would make the batter and the runners ahead agree.

### P3-2. The 67% of first-to-thirds in the lost chances is arithmetic, not evidence

Note §6 and the ledger say the 140 chances that left the singles held 94 first-to-thirds (67%). Those figures are main's totals minus the branch's totals (330 − 236, 1106 − 966). The games diverge after the first changed play, so this subtraction assigns all of the change to the lost chances by construction. It cannot separate "deep singles became doubles" from "the runner from first decides differently".

The claim is still true. My probe (below) splits first to third by the depth where the ball was first secured. Below 95 m the rates of the two builds agree within noise on both seed sets. All of the change is in the balls secured 95 m or more out: singles there fall by about 95 a set, and the rate of the singles that remain falls from about 60% to 41–49%. Suggest that note §6 replace the subtraction with the depth table.

### P3-3. The doc comment of `base_uncleared_ahead` now sits on `turn_depth`

The new functions were inserted between the doc comment of `base_uncleared_ahead` ("Whether a runner ahead of runner `k` has not yet passed base `b`. Nobody stops at home. …") and its function. Rustdoc now joins that text to the doc of `turn_depth`, and `base_uncleared_ahead` has no doc. "Nobody stops at home" is also the reason the clause is not safe at second (P1-1). Move the comment back and say what changes for base 2.

## Answers to the brief's questions

1. **Invariants.** No new randomness. `turn_depth` reads the batter's own legs, the other runners' positions and speeds, and the existing believed ball time to first (`ball_time_to`, the same read stream as his decision at the bag). Nothing reads another runner's goal; the test sets the lead runner's goal only to drive that runner. `bb_agents` is not touched. See P3-1 for the two reads without delay or noise.
2. **Stuck plays.** None. Rules warnings (which include `unsettled_play`) were 0 in 600 games on the branch (seeds 0–299 and 1000–1299). By the code, a turn ends at the next secure or release, when second clears, when the runner ahead stands on second, or when he comes back toward first. A runner ahead who stands short of second keeps a blocked batter on his turn until that runner goes to a base; that runner decides again at each secure or throw, so this ended in every game I ran.
3. **Interaction with existing logic.** The turn and the overrun are exclusive: a turn sets no overrun, and the overrun is set only when `turn_depth` gives `None`. The turn runs along the straight path to second, so the rules see an attempt after 1.5 m (`overrun_attempt_m`), less than `TURN_MIN_M` (3.0 m): he is always liable to a tag on a turn, as the spec says. `turn_s` is cleared by every decision and by any goal other than 2 after `settle_guard`; `runner_yields` runs before that check. `turned_back` stays unset on a turn, so the return is final, as intended. I found no path where `turn_s` survives a change of goal.
4. **The 22 extra outs.** Not believable decisions: a mechanism fault (P1-1).
5. **Headline on other seeds.** Confirmed, table below. The change in first to third comes from deep singles that became doubles (P3-2).
6. **New tests.** All three fail on main (patched into main with `TURN_M` written as 6.0 and the `turn_s` check removed): "he ran through the bag" for the first two; "farthest 27.43 m" for the third (he overruns). They test behaviour (no overrun, takes second, not out, back on the bag), not the code's numbers, so they are not tautological. Gap: no test has the runner ahead stop on second (P1-1). The `throw_choices` premise change (3° → 4°) is a fixture angle; the test passes on the branch.

## Verification

All runs in the cloud, 4 CPUs, average fielders.

- `extra_base_rates 300 1000` (seeds 1000–1299; main built with the branch's version of the example):

  | | Main | Branch |
  |---|---:|---:|
  | Hits 1B / 2B / 3B / HR | 3149 / 1332 / 261 / 589 | 3013 / 1428 / 260 / 590 |
  | First to home on a double | 62.0% (184/297) | 49.2% (189/384) |
  | First to third on a single | 32.0% (372/1161) | 26.9% (272/1013) |
  | Second to home on a single | 65.2% (381/584) | 63.6% (368/579) |
  | Batter-runners tagged out | 107 | 130 |
  | Rules warnings | 0 | 0 |

  Doubles +7%, first to home on a double −13 points, 23 more batter tag outs: the same as the author's seeds 0–299.
- Probe copy of the branch with log lines (turn start; each batter tag out), `extra_base_rates 300 0`: the same totals as the ledger row (119 tags, 2888/1373/272 hits), so the log does not change the games. Main with the same log line: 97 tags. Table in P1-1. Traces of seeds 22/189 and 10/143 with a per-tick log of each runner's position, speed, goal and turn.
- Depth probe (my example; first to third on a single and first to home on a double, by the distance of the first secure from home), seeds 0–299 and 1000–1299, main against branch:

  | First secured | Seeds 0–299: 1B chances, 1st→3rd, main → branch | Seeds 1000–1299 |
  |---|---|---|
  | < 50 m | 173, 4.0% → 163, 4.3% | 174, 3.4% → 165, 4.2% |
  | 50–65 m | 41, 48.8% → 37, 48.6% | 37, 37.8% → 40, 35.0% |
  | 65–75 m | 89, 19.1% → 87, 19.5% | 74, 14.9% → 70, 14.3% |
  | 75–85 m | 308, 16.2% → 300, 17.0% | 348, 20.4% → 324, 19.1% |
  | 85–95 m | 251, 35.9% → 230, 35.7% | 258, 39.9% → 242, 38.8% |
  | ≥ 95 m | 243, 60.1% → 148, 41.2% | 270, 61.9% → 172, 49.4% |

  Doubles secured 95 m or more out: 230 → 307 and 214 → 293; first to home on them 71.3% → 53.4% and 76.2% → 57.0%.
- `cargo test -p bb_game --lib a_batter_runner` on the branch: 3 passed. On main with the tests patched in: 3 failed (messages in answer 6). `cargo test -p bb_game --test throw_choices a_throw_that_goes_by_the_double_cut`: passed on the branch. I did not run the whole workspace.

## Resolution

- **P1-1, fixed in `f5295aa`.** For the batter-runner, a runner from first counts as through second only if he visibly cannot stop at it (his speed over `HOLD_READ_S`, then `BRAKE`), as `settles_on` judges. New test `a_runner_ahead_clears_second_for_the_batter_only_when_he_cannot_stop_at_it` (12 m short at 8 m/s: not clear; 4 m short: clear; fails without the fix). Measured again (seeds 0–299): batter-runners tagged out 119 → 107 (main 97); first to home on a double 50.8% → 53.1% (main 65.5%); doubles 1373 → 1357 (main 1273); runs 4.08 [4.13]. 599 tests pass. Not re-reviewed: a small, test-covered fix.
- **P3-1, deferred** (TASKS §1): use `no_catch_read()` for "the ball is down" and a read of the ball's depth; it changes games and wants its own measurement.
- **P3-2, fixed** in note §6 and the ledger row: the subtraction is replaced by the depth split from this review.
- **P3-3, fixed in `f5295aa`:** the doc comment is back on `base_uncleared_ahead`, with a line on base 2.
