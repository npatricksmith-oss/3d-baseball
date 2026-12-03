# First to home on a double (2026-12-03)

Branch `claude/project-thread-8kyw3z`, from main `1d62884`. Task: "runners score from first on a double too often: 53% in the game, 38% in MLB" (TASKS, ledger §5). Goal (owner, 2026-12-03): find the physical cause, with a source; MLB's numbers are the check.

## 1. MLB 2024, split by outs

Counted from Retrosheet's 2024 event files (2,429 games; [`analysis/retrosheet/first_to_home_double.py`](../../analysis/retrosheet/first_to_home_double.py), the same base-state parser as `first_to_third.py`; files from the Chadwick mirror, see the extra-base-race note §7):

| Runner on first, scorer's double | 0 out | 1 out | 2 out | All |
|---|---:|---:|---:|---:|
| Chances | 601 | 847 | 943 | 2,391 |
| Scored | 28.6% | 32.0% | 52.3% | 39.1% (B-R 38.1%) |
| Put out | 1.5% | 2.4% | 3.5% | 2.6% |

By fielder: left 36.5%, center 51.3%, right 35.2%. Second base also taken: 43.0%, open: 37.6%.

**Doubles per single, by outs** (a measure of how often a hit becomes a double): with a runner on first 0.264 / 0.284 / 0.295; with the bases empty 0.286 / 0.276 / 0.299. A runner on first does not change it.

## 2. The sim on main: the high rate is mostly the mix of outs

`runner_timing` and a new probe, `double_mix` (one row per scorer's single or double: outs, runners, batted ball, where it was first secured, where the runner from first and the batter ended), 600 games (seeds 0–299, 1000–1299), main `1d62884`:

| Runner on first, scorer's double | 0 out | 1 out | 2 out | All |
|---|---:|---:|---:|---:|
| Chances (per 600 games) | 100 | 133 | 323 | 556 |
| Scored | 22.0% | 24.8% | 65.0% | 47.7% |

- **With 0–1 out the sim's runner scores *less* often than MLB's** (22–25% against 29–32%); with two out more often (65% against 52%).
- **The overall rate is high because 58% of the sim's chances come with two out** (MLB 39%). Weighted by MLB's mix of outs, the sim's rates give 39.9%, MLB's 39.1%.
- **The mix is wrong because the sim loses doubles with a runner on first and 0–1 out.** Doubles per single: bases empty 0.40 / 0.40 / 0.42 by outs (MLB 0.29 / 0.28 / 0.30: the sim's doubles are high overall, the known excess of balls to the wall); runner on first 0.20 / 0.16 / 0.37. With two out it equals the bases-empty value; with 0–1 out it is half of it. On balls first secured 95 m or more from home the share that are doubles is 81–86% with the bases empty or two out, 43–45% with a runner on first and 0–1 out.

## 3. Why: the batter-runner ran through first on a ball still in the air

With 0–1 out a runner on first holds partway on a ball in the air that may be caught (agent-models §6.3). The batter-runner who reached first while it was still in the air ran through the bag (the turn of 2026-12-01 was only for a ball that had come down) and walked back; when the ball fell in, he was on his way back to first, and the runner ahead's progress gave him nothing. With two out the runner ahead runs on contact, and the batter is not held up.

Coaching has the batter round first on every ball to the outfield, farther the farther the ball (the turn's source, [Hitter Turned Base Runner Points](https://s3.amazonaws.com/assets.ngin.com/attachments/document/0011/2207/Hitter_turned_Base-runner.pdf), points 1 and 6), and the runner on first "assume it will drop for a base hit and anticipate" ([Base Running Fundamentals and Coaching Tips](https://cdn4.sportngin.com/attachments/document/28c5-2360751/Base_running_Fundamentals_and_Coaching_Tips.pdf), runner on first, fly balls).

## 4. What was built

1. **The turn on a ball in the air** (agent-models §6.2, revised): the batter-runner who does not go on at first rounds the bag whenever the ball is beyond the infield, down or still in the air. The turn's depth already stops `TURN_CLEAR_M` short of a runner ahead holding partway, so he cannot pass him; if the ball is caught he is out wherever he stands.
2. **A turn is not a place to stand:** (spec: agent-models §6.2) a batter-runner stopped on his turn, with no runner ahead to wait for, goes back to the bag. Found in the standard run: with (1), seed 1000003239 play 73 (a grounder through to right, held by the right fielder before the batter reached first, the runner ahead on third) left the batter 3 m off first until the play timed out, because nothing new (a secure or a throw) ever made him look again. The case is also on main (the review found 3000009067 play 33; `find_warnings` on main finds 1000003239 play 73 and 1000003378 play 254 in its own games).

Tests (`bb_game` live): `the_batter_runner_rounds_first_on_a_fly_still_in_the_air` (a fly off the left-center wall 0.5 s after he reaches first: he touches first once, then second, and stands on second; on main he touched first twice and stayed there); `a_batter_runner_stopped_on_his_turn_goes_back_to_the_bag` (on main he stood on his turn).

**Tried and dropped: a runner holding partway goes on as soon as a look reads the ball dropping**, instead of when it comes down (the coaching line above). It closed more of the gap (doubles per single with a runner on first and 0–1 out 0.18 → 0.27; first to home with 0–1 out 24% → 25%), but on a liner the left fielder catches 11 m in front of where he stands (`a_runner_is_not_doubled_off_on_liners_the_left_fielder_reaches`) the runner was doubled off on 5 of 20 catches. His catch read at one look is too noisy for it: successive looks 0.5 s apart read 0.43 then 0.01, or 0.33 then 0.05. Requiring two looks in a row, and a run-value check like the tagging runner's, still left 4 of 20. It needs a runner who combines his looks (a filtered catch read) first.

## 5. Results

Main `1d62884` → branch `2b60787` (the review fixes, `ddd49f0`, below), same seeds. `double_mix` and `runner_timing`, 600 games (game seeds 0–299 and 1000–1299 directly; the standard run's `--seed 1000` set is game seeds 1,000,003,000 + i, a different set: review P3-3):

| Measure | Main | Branch | MLB 2024 |
|---|---:|---:|---:|
| First to home on a double, all | 47.7% (265/556) | 44.6% (258/579) | 39.1% |
| … by outs 0 / 1 / 2 | 22.0 / 24.8 / 65.0% | 19.3 / 22.7 / 64.1% | 28.6 / 32.0 / 52.3% |
| Chances by outs 0 / 1 / 2 | 100 / 133 / 323 | 114 / 150 / 315 | 601 / 847 / 943 (per 2,429 games) |
| Doubles per single, runner on first, 0–1 out [seed set 1000] | 0.180 [0.169] | 0.217 [0.189] | 0.28 |
| First to third on a single | 23.7% (522/2207) | 22.7% (492/2168) | 30.9% |
| Second to home on a single | 53.4% | 53.4% | 61.7% |

The standard run (300 games each): runs 3.52 → 3.54 [3.60 → 3.59]; GB/LD/FB/PU hits .261/.670/.098/.007 → .261/.668/.098/.009 [.255/.685/.106/.003 → .255/.686/.106/.006]; HR/PA 2.78% → 2.81% [2.76% → 2.77%]; K% 21.6 → 21.6 [21.1 → 21.1]; BB% 8.6 → 8.6 [8.8 → 8.8]; reached on BIP 31.8% → 31.8% [31.8% → 31.8%]; rules warnings {} in both. `cargo test --workspace` 609 passed, 0 failed, after a touch.

**Reading.** The change is right in kind and small in size. About 30 singles in 600 games become doubles with a runner on first and 0–1 out: deep balls on which the runner from first stops at third, so first to home with 0–1 out falls 2–3 points (further from MLB) and the overall rate falls 3 points through the mix. First to third on singles falls 1 point for the same reason (those deep singles were easy first-to-thirds), as with the turn of 2026-12-01. Most of the lost doubles are still lost: the runner from first, held partway, starts only when the ball comes down (§4, dropped part).

## 6. Open

- **Two out: 63–65% against MLB's 52%.** The sim's doubles are mostly balls fielded at the wall (95 m or more: 513 of 556 on main), where any runner going on contact scores; MLB's include more doubles cut off in the gaps and down the lines. This is the excess of doubles (doubles per single 0.40 against 0.29), a batted-ball and fielding matter.
- **The early go from a partway hold** (§4) waits for a combined catch read.
- Doubles with a runner on first and 0–1 out are still fewer than with the bases empty (§5).

## 7. Review fixes (2026-12-03, [Opus review](../reviews/2026-12-03-opus-first-home-double-review.md))

**P1-1: the batter-runner passed the runner from first** on high flies to the shallow outfield (9 in 1,200 games the author had not run; main 0). Two causes, both fixed in `ddd49f0`: (a) the turn was judged from its target, not from where he stops: braking from 8 m/s takes 6.7 m, more than `TURN_M`, so a 4 m turn short of a runner holding 6 m off the bag carried him past; now the stop point (the larger of the turn and his braking distance) must be `TURN_CLEAR_M` short of the runner ahead, and his way back is judged from it (test `a_batter_runners_turn_leaves_room_for_his_braking`). (b) A batter on his turn who yielded to a runner coming back to second was remembered as turned back and went on again the moment that runner left; on his turn the yield is now final (test `a_batter_runner_yielding_on_his_turn_does_not_go_on_again`). `find_warnings` (passing and rules warnings) on 2,400 games, seed sets 0, 1000, 2000, 3000 (standard formula): branch 1 pass (game 255 play 149, a ball down before the batter reached first; the same pass is on main) and no rules warnings; main on sets 0 and 1000: the same pass and 2 play timeouts.

After the fixes (same seeds as §5): first to home on a double 44.6% → 44.8% (257/574); by outs 19.5 / 22.3 / 64.1%; first to third on a single 22.8%; second to home 53.5%. Standard run: runs 3.53 [3.59], every other figure within 0.1 of `2b60787`'s, rules warnings {} in both. `cargo test --workspace` 611 passed, 0 failed, after a touch.

**P2-1 (deferred, TASKS):** a batter put out for passing before a fly is caught was scored a single on 4 of the 9 plays; check the scorer against OBR 9.05 and 5.09(b)(9). **P2-2:** on main, 182 of 603 deep singles with a runner on first and 0–1 out had the batter on first before the ball came down and touching first twice; after the change 112 remain: cause not traced (likely the runner from first who starts only when the ball comes down, §4). **P3-1, P3-2:** spec sentence added (agent-models §6.2), including that the turn on a ball in the air helps only when a runner ahead holds him up. **P3-3:** seed sets named in §5 and the ledger.
