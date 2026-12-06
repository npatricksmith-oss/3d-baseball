# Review: runners caught off second on ground balls

Reviewer: Opus 5.5, a separate cloud thread that wrote none of this change. Brief: `REVIEW-caught-runners.md`. Branch `claude/project-thread-kxqhdg`, commits `ae6eca9..a503055`. I edited nothing in the branch. All trial builds ran in scratch worktrees (`git worktree add`) that are not pushed.

## Verdict

The code is correct and keeps the invariants. I found no P1. The runner reads only what he can see, no new random draw is added, and the two new tests fail on the old code, as they should.

The fix does what it says for the runner on second: far fewer outs at third and at second. But it changes outs into holds, and it changes the play of other runners too:

- **Runner on second (P2-2).** Outs at third and second fall from 30% to 10% of these plays (MLB 3%). Holds rise from 24% to 51% (MLB 23%), and the runner now often stays on balls to the right side, which MLB runners almost never do. As a whole the result is not closer to MLB than before. The fewer outs are worth more in runs, so runs go up.
- **Runner on third (P2-1).** The "ball in front of him" rule applies to every runner, but the source speaks only of the runner on second. On infield grounders with 0–1 out, the runner on third now scores less often than in MLB (50% against 57%). Before the change, he scored 63%. With the rule kept to the runner from second, it was 57%.
- **Fly balls to the outfield (P2-3, an older fault).** On deep fly outs, runners on second go for third on the outfielder's throw to the cutoff man, about 1.5 s after the catch, and are put out: 40 such outs before and 47 after in 600 games, against at most about 29 runner outs of all kinds on MLB outfield fly outs. Before the change they were tagged in a rundown back near second; now they are tagged at third. So part of the note's "tag outs going back 43 → 10" is these same runners, now counted as out ahead.
- **Liners and pop-ups to infielders (better).** Runners doubled off fall from 76 to 37 in 600 games (MLB 47). The trial with the read at 0.5 s gives 41 in 300 games, so the 0.25 s read is the cause.

## Findings

### P2-1. The "ball in front of him" rule also holds the runner on third

`in_front_of_runner` is checked in `with_expected_play` for every runner. The source (Roberts, *Baserunning*) and the spec's reason speak of the runner on second with first base open. For a runner on second or first who is forced, the rule changes nothing (he has no choice). But a runner on third who is not forced now treats a ball fielded on the left side or up the middle as a throw home that he must beat. He holds.

Probe (`caught_probe`, seed sets 0 and 1000, 300 games each, 290–295 plays; the trial "rule for the runner from second only" is seed set 0 only, 150 plays). Runner on third, not forced, 0–1 out, infield ground ball:

| | Scored (or advanced) | Held | Out ahead | Out going back |
|---|---:|---:|---:|---:|
| MLB 2024 (Retrosheet, `runners_on_bip.py`) | 56.7% | 31.3% | 11.6% | 0.4% |
| Before (`ae6eca9`) | 62.8% | 25.2% | 8.3% | 3.8% |
| After (`a503055`) | 49.8% | 44.1% | 6.1% | 0% |
| Trial: rule only for a runner who started on second | 56.7% | 34.7% | 8.7% | 0% |

On balls to the left side (third baseman, shortstop, pitcher) the runner on third now holds 53.5% (before 28.5%).

Request: keep the rule to the runner from second, as the source says, or find a source for the runner on third. (My own understanding, not sourced here: with the infield back, a runner on third often goes on a ground ball, and the defense takes the out at first.) The spec line "A ball in front of him" should then say which runner it is for.

### P2-2. On the plays the fix is for, outs become holds; the whole result is not closer to MLB

Runner on second, first and third open, 0–1 out, infield ground ball (the note's §1 classes; 600 games, both seed sets):

| | Batter out, runner to third | Batter out, runner stays | Infield hit | Runner out ahead | Runner out going back |
|---|---:|---:|---:|---:|---:|
| MLB 2024 | 47.2% | 22.9% | 20.3% | 2.9% | 0.3% |
| Before | 34% | 24% | 12% | 20% | 10% |
| After | 29% | 51% | 11% | 7% | 3% |

If you add the differences from MLB and halve the sum, it is 25 points before and 31 points after. So on these plays the sim is farther from MLB in share of plays. It is closer in what matters most for runs (outs on the bases). The note's headline (out at third 21 → 6%) is true, but the note and the ledger row should also show the stay share: 20–24% → 49–51% against MLB 23%.

By fielder (advance / stay / out ahead, 600 games): first baseman MLB 64 / 1 / 0, after 60 / 26 / 5; second baseman MLB 76 / 3 / 0, after 56 / 36 / 1; pitcher MLB 49 / 28 / 8, after 2 / 77 / 14. The note lists the right side and the pitcher as open (§5). I agree with that list.

For the owner's open choice on the first read time, a trial with the read put back to 0.5 s and the other three fixes kept (seed set 0, the same 203 plays):

| First read | Outs ahead + back | Stays | First baseman stays | Second baseman stays |
|---|---:|---:|---:|---:|
| 0.5 s (trial) | 19% | 37% | 15% | 26% |
| 0.25 s (branch) | 9% | 49% | 28% | 37% |

So 0.25 s halves the outs and adds about 12 points of stays. Even at 0.5 s, the other three fixes give stays far above MLB on the right side. The owner's card should say this.

### P2-3. On deep fly outs, runners from second still go on the throw to the cutoff man and are put out; now at third

Runner outs on a fly ball caught by an outfielder, 0–1 out, 600 games:

| | Out ahead (mostly at third) | Out going back (at or near second) | Total |
|---|---:|---:|---:|
| MLB 2024 | at most 15 | about 14 (7 on flies, 7 on liners) | at most 29 |
| Before | 14 | 26 | 40 |
| After | 47 | 0 | 47 |
| Trial: read at 0.5 s, other fixes kept (300 games) | 17 | 0 | 17 |

(The MLB "out ahead" count includes runners thrown out on fly balls that fell for hits, so the caught-fly figure is lower.)

What happens (traced on both builds: seed 81 play 38 and seed 89 play 193 are the same play before and after; also seed 9 play 99, seed 251 play 98, seed 260 play 87, seed 38 play 41 after). With 0–1 out the runner on second goes at his first read, turns on a later look, and is back on second at the catch. He does not tag and go at the catch. The outfielder throws to the cutoff man about 50 m out. The runner leaves second 0.5 s after that release (his look from the base, `base_relook`). The cutoff man throws to third.

- Before: at that throw he was trapped, and the old rule sent him away from the ball, back toward second. The third baseman threw to second and he was tagged in a rundown near second (counted as out going back).
- After: the better-margin rule sends him on toward third, and he is tagged there by 0.2–0.6 s.

So the change only moves where he is put out (and adds a few outs). The fault is older: a runner who did not go at the catch runs on the outfielder's throw to a cutoff man and loses the race. In MLB a runner who tags goes at the catch. He does not wait to see where the throw goes. The 0.5 s trial shows the same, so the read time is not the cause.

Requests: (a) say in the note and the ledger row that part of "tag outs going back 43 → 10" is these runners, now put out at third; (b) add a TASKS line for the runner on second who goes on the outfielder's throw to the cutoff man after a fly out (about 47 outs in 600 games against MLB at most 15).

### P3-1. Old text about the first read at 0.5 s

- agent-models §6.1 (line 804): "with fewer he coasts at the shuffle's speed through `RUNNER_READ_DELAY_S` and decides". It is now `RUNNER_CONTACT_REACT_S` for all outs.
- `RUNNER_FLY_LOOK_S` doc: "[E, unsourced: the first look's own read time, `RUNNER_READ_DELAY_S`]". The first look is no longer that time.
- The test `a_zero_error_first_look_reads_deep_flies_without_bias` says "a runner's first look 0.5 s off the bat" and puts the look at `RUNNER_READ_DELAY_S`. Several catch-read tests do the same ("as a sure read at his first look leaves him"). I ran the deep-fly test with the look at 0.25 s (it uses only `ContactLook::project`, which did not change): it passes. 173 deep flies, median miss −0.66 m, 38% read deeper, none read over the fence. So the behaviour holds at 0.25 s. Put the look at `RUNNER_CONTACT_REACT_S` in the test and fix the comments.

### P3-2. No test holds the new first read time

The edited test `an_early_bounce_does_not_skip_the_contact_read` now checks only that he reads up to 0.24 s. By reading, it passes on the old code too, where he read up to 0.5 s. No test fails if the first read with 0–1 out goes back to 0.5 s. Add a check that a runner with 0–1 out has made his first decision by 0.25 s (for example, his goal or his cause changes before 0.3 s on a ground ball).

### P3-3. A check that is always true

In `with_expected_play`, `!matches!(self.ball, Ball::Thrown { .. })` is always true: the two callers are the held-ball branch and the loose-ball branch of `ball_time_to`. A thrown ball never reaches this function. Remove it, or say in the comment that it only guards future callers.

### P3-4. The front/behind line on the right side

The line "x ≤ 0, or no deeper than the rubber" counts a first baseman or catcher who fields a slow roller in front of the rubber on the first-base side as "in front". The source puts balls to the first baseman behind the runner. A second baseman who fields left of second (x ≤ 0) counts as in front; that agrees with "up the middle". I did not count how often the first case happens. It is probably rare. A note line is enough.

### P3-5. The turned test play has a narrow window

`a_runner_from_first_passing_second_keeps_the_first_baseman_at_first` now turns seed 6 play 6 by 9°. By the commit's own note, 8° and less fails one way and 11° and more fails the other. The next change to runner timing will probably break it again. When it does, think about a play with more room, or a constructed play.

## Answers to the brief's questions

1. **Visibility.** No world truth is read. `in_front_of_runner` gets the runner's own believed fielding point (`believed_field_intercept` on his own noisy projection, `runner_predict`) or the holder's position from `observe_holder`. Fielders' positions are visible to everyone, and the old code already used them there. `held_at` reads `Ball::Held` and the holder's position. A runner between bases relooks only after a `GloveSecured`, so he has seen the catch. Note: the isolation tests check fielders' private state, not runners. So this answer is from reading the code. They pass (below).
2. **Side effects of the 0.25 s read.** On infield liners and pop-ups, fewer runners are doubled off (76 → 37 in 600 games; MLB 47): better, and the 0.5 s trial shows it is the read time. On outfield fly outs, see P2-3; the read time is not the cause there. Ground balls through to the outfield: runners held 1.3% → 1.8% (MLB about 0). No `TIMEOUT` in 1,200 probe games (before 0, after 0) or in the two trials.
3. **Front/behind line.** For the runner on second: as the source says. For the runner on third: P2-1. For a runner on first: no effect, because he is always forced on a ground ball (forced runner on first, infield ground ball: advanced 16.3% → 17.5%, force out 46.2% → 45.0%, within noise). P3-4 for the right side.
4. **Trapped exception.** `held_at` is true only when a fielder holds the ball within `RECEIVE_REACH` (1.5 m) of the bag. At home, `base_pos(4)` is home plate, so a catcher with the ball at the plate counts. A fielder who is near a bag but waits for a throw does not count. Then the runner chooses by margin, and the margin already includes the throw's arrival. So the rule does not send him into a tag that he can see coming. A fielder with the ball 2 m from the bag does not count. I found no play where that mattered: going-back outs fell from 43 to 10 (author's figure; mine: 0-1 out, all runners, 0.7% → 0.1% of chances). P2-3 is the one side effect of this rule that I found.
5. **Tests.** Both new tests fail on `ae6eca9` (I added them to a scratch copy of the old code; I wrote the rubber depth as a number there):
   - `the_runners_read_finds_the_pitcher_on_a_comebacker`: on the old code 5 of the 15 phases find no fielder at all, and 2 read the ball fielded behind the pitcher (y 19.6 and 19.9 m). It is independent: the pass band comes from the pitcher's position and reach, not from the code's step.
   - `a_runner_on_second_waits_for_the_throw_only_on_a_ball_in_front_of_him`: on the old code the left-side ball gives 4.74 s against the straight throw's 3.69 s. It checks the source's behaviour, not a restatement of the code. It has one weakness: the right-side check needs the believed play on the batter, which comes from the setup (runner on second set 5.7 m off).
   - `an_early_bounce_does_not_skip_the_contact_read`: see P3-2.
   - throw_choices turn: see P3-5.
6. **Spec match.** §6.3 "Read at contact" and "A ball in front of him" and §6.4 "Looking again" agree with the code (the infield radius, x ≤ 0 or y ≤ the rubber, not yet thrown; the better margin, with the held-base exception). The spec says "he", that is, every runner, which is P2-1. §6.1 has the old line (P3-1).

## Verification

- `cargo test --workspace` on `a503055` (cloud, 4 CPUs): 633 passed, 0 failed, 4 ignored (exit 0). The isolation tests that are not ignored pass (`isolation_no_private_state_reaches_a_teammate_in_real_games`, `isolation_seed_0_a_private_cutoff_job_moves_nobody` and the others).
- New tests on old code: `cargo test --release -p bb_game --lib` in a scratch copy of `ae6eca9` with the two new tests added: both fail, as above. `an_early_bounce_does_not_skip_the_contact_read` (old version) passes there.
- Deep-fly first look at 0.25 s: the test above with the look at 0.25 s in a scratch copy: passes (P3-1).
- Probe: `examples/caught_probe.rs` (the branch's) on `ae6eca9` and `a503055`, `300 0` and `300 1000`, separate target dirs, release. The branch's note §1 figures for seed set 0 came out the same (for example: after, 203 plays, out ahead 6%, out back 3%; before, 204 plays, 21% and 12%).
- Trials on a scratch copy of `a503055`, seed set 0: (A) first read 0.5 s with 0–1 out (`read_s` as on `ae6eca9`); (B) `in_front_of_runner` only when `self.r[k].start == 2`.
- MLB: Retrosheet 2024 event files (Chadwick mirror, 30 files, 2,429 games), the branch's `analysis/retrosheet/runners_on_bip.py` and `runners_on_bip_report.py`. MLB figures per 600 games are counts × 600 / 2,429.
- Traces: a scratch example that prints the runner trace (`runner_trace::capture`) and the facts of one play, built on both commits: seed 81 play 38 and seed 89 play 193 (both commits), seed 9 play 99, seed 251 play 98, seed 260 play 87, seed 38 play 41 (after).
- Same games twice: `caught_probe 300 0` on `a503055` run twice gives the same table, line for line, and the same stderr lines (sorted; the probe's four threads print in any order).

## Resolution

Author thread, 2026-12-06. Owner chose the 0.25 s first read on his card (14:56 UTC), so it stays.

- **P2-1 fixed.** The wait-for-the-throw rule now applies only to a runner from second going to third (`with_expected_play`: `start == 2 && b == 3`); spec §6.3 says so. Runner on third, not forced, 0–1 out, infield grounder: advances 57.3 / 58.1% on seed sets 0 / 1 (MLB 56.7%), holds 34–36% (MLB 31.3%).
- **P2-2 reported.** Note §1 and the ledger row now give the stay share (20–24% → 49%, MLB 23%) and the 0.5 s trial. The gap stays open (note §5, TASKS).
- **P2-3 reported, deferred.** Note §1 and §5, the ledger row and a TASKS line: runners from second going on the outfielder's throw to the cutoff man after a deep fly out (47 in 600 games, MLB at most 15). An older fault, next work.
- **P3-1 fixed.** Spec §6.1 and the `RUNNER_FLY_LOOK_S` text; the deep-fly test now takes its look at `RUNNER_CONTACT_REACT_S` (passes).
- **P3-2 fixed.** `an_early_bounce_does_not_skip_the_contact_read` now also checks a decision before 0.4 s; it fails with the old 0.5 s read (checked).
- **P3-3 fixed.** The always-true check is gone; the comment says both callers have the ball held or loose.
- **P3-4 noted** in spec §6.3 and note §5. **P3-5 noted** in note §5; deferred.

After the fixes: `cargo test --workspace --no-fail-fast` 633 passed, 0 failed. Standard run 3.73 [3.83], no rules warnings.
