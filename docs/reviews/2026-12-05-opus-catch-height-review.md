# Review: fielders plan to take a ball in the air at their eyes (hard liners at an outfielder)

Reviewer: Opus 5.5, high effort, a separate cloud thread that wrote none of this change. Brief: `REVIEW-catch-height.md`. Branch `claude/project-thread-f88zjj`, commits `7137e3e..cf948b6`. Nothing in the branch was edited. All probes ran in scratch worktrees and were thrown away.

## Verdict

The change does what the note says, and the gain repeats on new seeds. On seeds 2000–2299 the hard liners level with or behind the outfielder, within 6 m to his side, were caught 89.5% before and 93.3% after. The catches moved from the top of his reach to his eyes: before, 124 of 162 catches were 2.0 m up or more; after, 6 of 181. All 617 tests pass. Games are deterministic.

But the scan has two faults in how it returns the overhead take. Neither one changes the games much today, but one of them (P2-1) means that most "overhead only" plans are not what the spec says, and the existing wall test passes only because of that fault. No P1.

## Findings

### P2-1. The scan returns the overhead take before it looks at the last interval, so on a steep ball it skips the take at his eyes

In `scan_from`, the check `if high.is_some() && t >= first_down { return (high, dive) }` is at the top of the loop. It runs before the sub-samples between the previous sample and `t` are made. A ball that comes down steeply goes from 2.4 m to the ground in about 0.1 s, which is less than one 0.12 s step. So the sample after the overhead take is often already past the bounce, the loop returns the overhead take, and the point where the ball passed his eyes (in the interval just skipped) is never looked at.

How often (seeds 2000–2149, a counter in a scratch copy): the overhead take was returned from that check in 29,312 scans. In 27,028 of them (92%), a sub-sample in the skipped interval had the ball at or below 1.7 m, in his reach, before it came down. So most "he can only take it overhead" plans are wrong by the spec's own rule. Which plan he gets depends on where the 0.12 s grid falls, and the grid moves with each re-read. So a fielder's plan can jump between the overhead point and the eye point from one read to the next. The same applies to `seen_intercept`, so a fielder and a teammate who judges him can use different rules for the same ball.

**The wall test passes only because of this.** `a_fielder_plans_a_leaping_catch_at_the_wall` puts the centre fielder at rest on the line of a steep fly, where it passes 2.7 m. Under the new rule he can take it at his eyes, so he should never plan the leap. With the skipped interval checked (scratch build), the test fails: all 24 planned heights are 1.18–1.69 m, none above 2.4 m. So the test no longer checks the leap; it checks the grid fault.

Effect on games is small. With the interval checked (same seeds, 150 games): balls in the air with launch 10° or more caught 36.6% → 37.1%; infield pop-ups 94.2% → 95.0%; the hard-liner cell 92.2% → 92.4%; runs 1025 → 1022. All within noise. Standing plans above 1.7 m fall from about 30,000 scans to about 2,900.

Fix: check the sub-samples of the last interval before the overhead take is returned. For example, remove the top-of-loop return. In the inner loop, put `if t >= first_down && high.is_some() { return (high, dive) }` before the ceiling `continue`. Then rewrite the wall test so that its premise holds under the new rule: a ball that strikes the wall above his eyes, so he can take it only with a leap.

### P2-2. "First comes down" ignores a wall touch, so a ball off the wall can become the plan

`first_down` is `pred.first_bounce()` only. A ball that strikes the wall in the air keeps its first flight in the read until it touches the ground. If the leap point is reachable and the ball then strikes the wall above 1.7 m, the scan keeps going. It can return a point on the rebound, under 1.7 m, before the ground bounce. A ball off the wall is not a catch for an out. `dive_pays` already counts a wall touch as a bounce ("A wall touch is a bounce: a ball off the wall is no catch for an out"), and the spec says "before it first comes down".

Count (seeds 2000–2299, the chaser's own plan, a time after the read's first wall touch and before its first bounce): 431 plan updates before, 872 after. So the change doubled it. But it did not change one game. A scratch build with `first_down` set to the earlier of the first bounce and the first wall touch gave the same output, line for line, on 150 games. On all 300 games, balls that strike the wall in the air were caught 17.8% before and 18.4% after, and balls landing within 3 m of the wall 59.8% before and 58.6% after. So no catch at the wall is lost today.

Fix: take the earlier of the first bounce and the first wall touch for `first_down`. Do this together with P2-1. With only the wall fix, the inner `t >= first_down` branch then returns the rebound point even when an overhead take exists (seen: 364 scans in 150 games). That branch must return `high.or(here)`. Add a test: a ball he can take only with a leap at the wall, which rebounds to his eyes.

### P3-1. The saved-play test 264/109 was loosened to accept the old symptom

The old test asserted that the left fielder catches the sinking liner. The new one asserts that he never goes back from where he stood, and that he fields it on the fly or within 0.15 s after the bounce. The first part still guards the old fault (he went back on a wrong first read). But the second part now accepts the old symptom (a short hop just late), so a regression from a catch to a hop on this play can no longer be seen.

The author's cause is plausible. With the take planned at his eyes, his deadline is later. His early read still has the ball deep, so his set-up pace (`paced_speed` against `t_int`) is a little slower. When the read comes in he is 0.2 m short. Over many games this does not show as a loss: balls in front of the outfielder were caught 53.8% before and 55.7% after on my seeds (the author: 58.8% and 57.7%). So I do not see a general fault. It is one play where a step decides it. I accept the change. But the test name and comment should say plainly that this play is now a hit, and why.

### P3-2. The note's catch-height counts use different sets of balls

The note's §2 and §5 say that "116 of 154" catches were 2.0–2.4 m up before, and "38 of 335" after. But the cell has about 323 catches before (92.8% of 348), not 154. So the two figures do not count the same set of balls. The claim itself holds. On my seeds, for catches in the cell (level and behind, within 6 m to his side):

| Catch height | Before | After |
|---|---:|---:|
| Under 1.2 m | 6 | 23 |
| 1.2–2.0 m | 32 | 152 |
| 2.0 m and up | 124 | 6 |

The note should say what set the 154 is, or use the full cell.

### P3-3. The source supports eye height, but for high balls, and as a coaching preference

McLeod & Dienes 1996 (read in full): the abstract says fielders "run through the place where the ball drops to catch height at the precise moment that the ball arrives there". "Catch height" is not given a value there. The value comes from footnote 7: "fielders prefer to catch a ball that has been hit high in the air just in front of their eyes (see, e.g., Richards & Murphy, 1988, p. 127)", with a stretch "as a last moment adjustment only if they have failed to get to the right place". So:

- Eye height (not chest) is the right reading of the footnote. The paper measures gaze angle from the eye, and the footnote says interception at the eye is the strict case.
- The preference is a claim taken from a cricket coaching book. It is not something the authors measured. The balls in the experiments were lofted from a bowling machine, not line drives. The note's §3 says "Skilled fielders filmed ... prefer to catch a ball just in front of their eyes". That puts the filmed result and the footnote's claim into one sentence. It should say that the preference comes from the footnote and its coaching source, and that applying it to line drives is our step.
- The fallback (the overhead take only when he cannot meet the ball at his eyes in time) agrees with the footnote's "last moment adjustment".

### P3-4. Tests

- `a_liner_he_can_meet_anywhere_is_planned_at_his_eyes` checks the plan against the source's rule. It also checks, in the fixture, that the old rule gives a point close to the top of his reach. This is not a restatement of the code. It is acceptable.
- `a_liner_he_can_reach_only_overhead_is_still_planned_in_the_air` is acceptable. It still passes with P2-1 fixed.
- Neither test covers a steep ball (P2-1) or a ball at the wall (P2-2). See the fixes above.

## Answers to the brief's questions

1. **Every caller.** `intercept` (the chaser's plan), `seen_intercept` (teammates' view, `first_by_own_estimate`, calls), `dive_gains`, `dive_pays` (and its `have` from where he lies), and the set-up and approach pacing against `t_int` all take the new plan the same way. `dive_gains` still sees an in-air take as "no dive needed", as before. I found nothing that treats the plan time differently from the capture. Capture is unchanged. The inconsistencies are P2-1 (the plan depends on the sample grid) and P2-2 (a carom can be a plan). The later plan slows set-up pacing a little (P3-1).
2. **The fallback.** The overhead take is not lost to a hop in practice. A counter for "a hop returned when an overhead take existed" gave 0 in 300 games. But the code can do it in one case (P2-2's fix alone makes it happen). At the wall: see P2-2, no catch lost. Infielders (seeds 2000–2299): pop-ups landing within 45 m caught 94.3% → 93.7%, at 45–65 m 91.1% → 91.5%; liners within 45 m 8.4% → 7.9%. All within noise (n about 240–330 per cell).
3. **The headline claim, on new seeds** (2000–2299, 300 games, before `7137e3e` and after `cf948b6`, cells as in the note):

   | Lands near his spot | Before | After | MLB (note) |
   |---|---:|---:|---:|
   | Level and behind, side < 6 m | 89.5% (181) | 93.3% (194) | 97.2% |
   | … 85–95 mph | 91.7% (109) | 92.0% (112) | |
   | … 95–105 mph | 86.1% (72) | 95.1% (82) | |
   | Level and behind, side 6–15 m | 83.2% (196) | 84.0% (200) | 94.4% |
   | In front | 53.8% (119) | 55.7% (122) | 58.4% |
   | Runs per team-game | 3.25 | 3.22 | |

   The gain repeats (+3.8 points here, +1.7 in the note; one standard error of the difference is about 3 points). Almost all of it is on 95–105 mph balls. Catch heights: see P3-2.
4. **The source.** See P3-3. The remaining gap is fairly stated. In the note, 9 of 361 balls were glove failures (2.5%) against MLB's 1 error in 290 (0.3%). That is about 2.2 points, which is most of the 2.7-point gap. The other misses (11 of 361, 3.0%) are close to MLB's non-error misses (2.8%).
5. **The changed saved-play tests.** See P3-1. The change is justified, but the test no longer catches the play going from a catch to a hop.
6. **Tests and determinism.** See P3-4. The change adds no randomness and no new draws. Two separate runs of the probe on seeds 2000–2299 gave identical games. The determinism tests pass.

## Verification

- `cargo test --workspace` on `cf948b6` (fresh worktree, cloud): 617 passed, 0 failed, 4 ignored, exit 0.
- A probe in scratch worktrees of `7137e3e` and `cf948b6` (catch rates by kind of ball in the air, catch height in the note's cell, runs; counters inside `scan_from` and at the chaser's plan update). Seeds 2000–2299 for before and after, plus 150-game trial builds with the P2-1 fix, the P2-2 fix, and both. The counters only count. With no fix switched on, two runs gave the same cells.
- `a_fielder_plans_a_leaping_catch_at_the_wall` run in a scratch build with the P2-1 fix: it fails, with planned heights 1.18–1.69 m.
- McLeod & Dienes 1996 read in full (the author's copy at users.sussex.ac.uk/~dienes). No Statcast data was downloaded. The MLB figures are the note's.

## Resolution

Fixed on `claude/project-thread-f88zjj` `0755cd3` (2026-12-05, by the author thread).

- **P2-1, fixed.** The overhead take is returned only from inside the sub-sample loop, after the samples of the last interval before the ball comes down are searched. `a_fielder_plans_a_leaping_catch_at_the_wall` was rewritten as the review asked: a fly that crosses the centre-field fence 2.7 m up, over the 8 ft wall, with him 0.5 m short of the fence. All 24 grid phases plan the leap (2.4–3.0 m).
- **P2-2, fixed.** `first_down` is the earlier of the first bounce and the first wall touch, and the branch at or past it returns `high.or(here)`. New test `a_ball_he_can_take_only_above_his_eyes_before_the_wall_is_not_planned_off_the_wall`: a fly that strikes the wall 2.1 m up. It is planned before the wall, above his eyes (a leap there). With the wall touch left out, the test fails (the rebound at 1.63 m is planned).
- **P3-1, fixed.** The test is now named `seed_264_play_109_the_sinking_liner_is_now_a_short_hop_single_and_he_only_comes_in`, and its comment says that this play is now a hit and that the test no longer tells a catch from a hop.
- **P3-2, fixed.** Note §2 says what the 154 are (catches where the probe recorded the ball's height near him before the catch) and quotes the review's full-cell counts.
- **P3-3, fixed.** The note §3 and agent-models §5.2 separate the filmed result (abstract) from the footnote's coaching claim, and say that using it for line drives is our step.
- **P3-4.** Covered by the two wall tests above.

Standard run on `0755cd3` against `66fb927`: runs 3.06 → 3.08 [2.88 → 2.87], LD hits .672 → .671 [.655 → .653]: within noise, as the review's trial found. `cargo test --workspace` on `0755cd3` after a touch: 618 passed, 0 failed. No re-review: the fixes are small and test-covered.
