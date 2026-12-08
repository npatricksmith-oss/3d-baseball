# Review: the pitcher takes the force at second only with 0.7 s in hand

Reviewer: Opus 5.5, high effort, in a separate cloud thread. I wrote none of this change. Brief: [REVIEW-pitcher-second-caution.md](REVIEW-pitcher-second-caution.md).
Branch `claude/project-thread-pk3clp`, head `1e54e73`; base main `7919f24`. Date 2026-12-08.

## Result

- **No P1.** The rule does what the brief says. It changes only the pitcher's throws, with fewer than two out. It cannot undo a throw that he has started. It reads only his own estimate and public facts.
- **All tests pass:** 650 passed, 0 failed, 4 ignored (`cargo test --workspace` on `1e54e73`).
- **The fit is sound for a runner on first only.** With 1,800 games (three times the note's sample), his throws to second by exit speed are 43 / 66 / 56 / 60 / 73%. MLB is 38 / 59 / 63 / 72 / 81%. A value of 0.65 s and 0.7 s fit about equally well. A value of 0.6 s or 0.75 s fits clearly worse.
- **The main open point (P2-1):** the rule also acts in other base states, where nobody fitted it. With runners on first and second, his throws to second go **down** from 29% to 19%, but MLB pitchers throw there on 52%. The large old gap there is the throw to third (sim 63–65%, MLB 4%). The rule does not cause that gap.
- **The double-play rate does not change.** All double plays per opportunity stay at about 11.9% (MLB 9.8%). The rule corrects how often the pitcher tries for the lead runner; it does not correct the double-play excess.

## Findings

### P2-1. The rule acts in base states that nobody fitted, and with first and second it moves away from MLB

The fit uses plays with a runner on first only. The code (`careful` in `holder_act`) acts in every base state that has a force at second. I measured the pitcher's first throw on ground balls that he secured first, with 0–1 out (reviewer probe, seeds 0–299, 1000–1299, 2000–2599; 1,800 games before and after). MLB is Statcast 2024 ground balls, pitcher's first throw read from the play text (`des`), bunts out.

| Runners | Plays (sim) | Sim before: 1st / 2nd / 3rd / home | Sim after | MLB 2024 (throws) |
|---|---|---|---|---|
| 1st only | 478 / 472 | 10 / 90 / 0 / 0 | 44 / 56 / 0 / 0 | 44 / 55 / 2 / 0 (296) |
| 1st and 2nd | 164 / 161 | 7 / 29 / 63 / 1 | 16 / 19 / 65 / 1 | 44 / 52 / 4 / 0 (95) |
| 1st and 3rd | 39 / 36 | 3 / 80 / 0 / 18 | 25 / 56 / 0 / 19 | 30 / 40 / 5 / 26 (43) |
| Bases loaded | 64 / 61 | 6 / 5 / 0 / 89 | 5 / 5 / 0 / 90 | 19 / 8 / 0 / 72 (36) |

- With first and third, the rule moves him toward MLB (first 3 → 25%, MLB 30%).
- With first and second, the rule takes 10 points from second. Second was already 23 points under MLB. With the force at second barred, his best play is often the force at third (weight 1.1). The old problem is the throw to third, 63% against MLB's 4%. The likely cause: the third baseman stands at the bag in the sim, or the value rule's weight for third. I did not trace it.
- Bases loaded: no change from the rule. Home 89–90% against MLB 72% (small MLB sample, 36 throws). The two-out review's 48% against 13% was for two out; that is a different case.
- Samples with first and second are small (MLB 95 throws), but the direction is clear.

**Recommendation.** Either (a) limit the rule to the base state it was fitted on (a runner on first, no runner on second), or (b) keep it in all states and say so in the spec and in TASKS. Then open a separate item for the pitcher's throw to third with first and second (65% against 4%). I recommend (a), because the rule is fitted and has no source. Using it only where data supports it keeps it honest. The R1–R3 gain is small (36 plays).

### P2-2. The rule does not reduce the double-play excess; say so plainly

The pitcher's double plays per chance with a runner on first only go from 52.5% to 44.9% (my 1,800 games; MLB 26.4% for all pitcher chances). All double plays per opportunity stay at 11.9% → 11.85% (the note's own numbers), which is within run-to-run noise. The note (§12) and the ledger row state this. The owner's question was "too many double plays". The report to him should lead with "the pitcher now chooses like MLB pitchers, but the double-play rate does not change". The note's §11 estimate of about −1 point did not come true. The remaining pitcher excess (45% against 26%) comes from his clean catches and the larger number of chances (§9, batting).

### P3-1. A doc comment is now attached to the wrong test

In `live.rs` the new helper `careful_throw` and its doc comment were inserted between the doc comment of `a_feed_held_for_a_cover_coming_across_is_taken_by_him` and that test. Rust joins the two comments on `careful_throw`. The feed test now has no doc comment. The new test's own doc comment is correct. Move the helper and its test above the old doc comment.

### P3-2. The only frozen pitcher feed to second is gone

Seed 12 play 105 was the one frozen whole-game play in which the pitcher fed second to a cover man who came across. The unit test `a_feed_held_…` still checks the release timing (see Q4). Nothing now checks it in a whole game from a real comebacker. Option: re-pin the fixture with a little more time at second (for example a slower runner from first, or the runner's start held back), so that the margin is above 0.7 s and the old assertions can come back. Or find a new seed where the pitcher feeds second with 0.7 s or more and the cover comes from the first-base side.

### P3-3. "Another play" can be a poor play

`other_play` is any option over the gate (p > 0.3) that is not the careful force. In principle a tag at home with p = 0.35 would then beat a force at second with 0.6 s in hand (p ≈ 1). In 1,800 games this did not happen: the rule added no throw whose chosen out chance was under 0.9 (the same 5 / 4 / 0 / 1 such throws before and after, by base state; one fewer after, bases loaded). A tighter form would require the other play to be about sure (for example p ≥ 0.9), or to be the batter at first. Low priority.

### P3-4. Unit test gaps

`the_pitcher_takes_the_force_at_second_only_with_time_in_hand` checks margins under 0.5 s and over 1.0 s, against a second baseman in the same play. It does not check (a) that with no other play (batter sure to be safe at first) he still goes to second with 0.3–0.7 s, or (b) that with two out the rule is off. Both are short additions with the same helper.

## Answers to the brief's questions

**1. Timing: can the filter flip a choice he has started?** No. I traced the pitcher's best base each tick while he held the ball (instrumented scratch copy, 300 games, 81 throws with a runner on first only). His choice is made again each tick, but only the tick on which he lets go counts. Nothing is started before that:
- The hurried force-continuation feed reads `best` on the same tick as the filter. If the force at second is barred, there is no continuation feed, and he waits to get set for first.
- A carry is never barred (`!o.carry`).
- `dp_feed_seen` / `feed_seen` comes from his visible set-up and does not depend on his private choice. The second baseman or shortstop still goes to cover second, as in any play with a force there. That is normal. First is covered by the first baseman as before.
- Flips seen that the rule causes: 2nd → 1st before release on 4 of 81 plays (5%), each as his margin crossed 0.7 s (for example 0.727 s, then 0.695 s 0.6 s later, as his set-up used time). The other 2 changes of choice (2nd → no play → 1st) were not from the rule (no force at second in his table). All changes are before release. The margin goes down slowly while he gets set, because his faster set throw makes up most of the lost time.
- One effect worth knowing: on a call ("two!") made while he waits for the cover man, his margin stays fixed (the ball's arrival is set by the cover man's arrival). So a call is not followed by a switch to first while he waits.

**2. `other_play`.** See P2-1 and P3-3. In 1,800 games it never picked a doubtful play over the force. With first and second it gives the force at third more weight, which moves away from MLB. That is an old gap (63% to third before the change), but the rule adds to it a little (+2 points to third, +8 to first, −10 to second). Bases loaded: no change (home 89 → 90%, MLB 72%).

**3. Is the fit sound?**
- Same moment: yes. I applied the threshold to the margins read at the old rule's commit moment (same plays, before), and got 44 / 66 / 55 / 61 / 73%. The rule in the game gave 43 / 66 / 56 / 60 / 73%. So the margin at his new commit moment is the same, to within a point.
- Band noise: with 1,800 games the sim bands have 48–140 plays (±2–6 points). The MLB bands have about 60–160 throws (±4–7 points). Sum of squared band errors against MLB, from the before margins: 0.6 s 691, 0.65 s 429, **0.7 s 334**, 0.75 s 1,838, 0.8 s much larger. 0.7 and 0.65 cannot be told apart; 0.6 and 0.75 can.
- Shape: the rule is too bold on slow balls and too careful on hard ones. At 95+ mph it gives 73% (MLB 81%), at 85–95 mph 60% (MLB 72%). The note's 81% at 95+ came from a smaller sample. The note says the shape is not fitted; this is correct, but the 95+ figure in the note and the ledger should be updated to the larger sample, or given with its ± spread.

**4. Seed 12 play 105.** The feed timing is still tested, with one limit. `a_feed_held_for_a_cover_coming_across_is_taken_by_him` has the pitcher (fielder 0) feed second to a man coming from the first-base side (direction (1, 0.2)), from 4, 7 and 10 m at 0, 4 and 7 m/s, with world ticks. It checks that the cover man takes the ball at the bag and that the holder's belief of his arrival is right to within 0.05 s. In that test the batter is 1 m from first, so first is no play and the new rule never acts. The margin at second is large. So the release rule is still tested, but not in a whole game (P3-2). The rewritten frozen test checks the new choice: margin 0.25–0.7 s (it is 0.66 s), throw to first, batter out at first.

**5. Invariants.**
- No outcome rolls: the rule is a fixed threshold on his estimate. No random draw.
- His own estimate: `o.runner_at - o.ball_at` comes from `holder_options`, from his view of the runners and the throw race. It is the same estimate the value rule already used. The runner's place and speed are read as the holder sees them (an old design choice, not new here). `self.st.outs` is public. `o.force` is a rules fact.
- Isolation of private state: all `isolation_*` tests pass. The filter changes only which option the holder takes. It moves nobody else.
- Determinism: no new transcendental math, no map iteration, no RNG. All tests pass, including the replay digests.
- No fudge factor in the Tier B sense: it is a named [E, fitted] parameter, in the spec (agent-models §5.6), with a note and a ledger row. Its form (a fixed time in hand) has no source. That is said plainly in the code, the spec and the note.

## Verification

- `cargo test --workspace` on `1e54e73` (cloud, 4 CPUs): **650 passed, 0 failed, 4 ignored.**
- Pitcher's first-throw probe (reviewer's own example, not committed; same plays as `p_choice_probe` but every base state, and it reports the chosen option's out chance): main `7919f24` and `1e54e73`, seeds 0–299, 1000–1299, 2000–2599.
- Tick trace (scratch copy of `1e54e73` with one `eprintln` in `holder_act`, not committed): seeds 0–299.
- MLB: Statcast search CSV, 2024 regular season, ground balls, 0–1 out, pitcher fielded (`hit_location` 1), runner on first, bunts out; first throw from `des` ("pitcher X to <position>").
- Standard run on `1e54e73` (`sim-cli games --n 300`, seeds 0 and 1000, no Rerun build): runs/team-game **3.44 [3.50]**, the same as the ledger row.

## Resolution

Coordinator, 2026-12-08 (branch `claude/project-thread-pk3clp`, fixes `9880bbd` and after):

- **P2-1 fixed** as recommended (a): the rule acts only with no runner who started on second (`r2_on` in `holder_act`; spec §5.6 and the constant's comment say so). With first and second the value rule decides as before. Test `the_pitchers_caution_at_second_acts_only_with_a_play_at_first_and_first_only_on` checks it. The old throw-to-third gap with first and second (63–65% vs MLB 4%) is now in TASKS "Open" (P3-2, P3-3 in note §13).
- **P2-2 accepted:** note §13, the ledger row and the report to the owner lead with "the pitcher now chooses like MLB pitchers; the double-play rate does not change". The reviewer's larger-sample shares (43/66/56/60/73%) replace §12's small-sample 95+ figure in §13.
- **P3-1 fixed:** the helper and its tests moved above the feed test's doc comment.
- **P3-2 deferred** (note §13): no whole-game frozen pitcher feed to second; the release timing stays covered by `a_feed_held_for_a_cover_coming_across_is_taken_by_him`.
- **P3-3 deferred** (note §13): not seen in 1,800 games.
- **P3-4 fixed in part:** the no-other-play case is tested. The two-out case is not asserted: there the value rule's tie already sends him to first, so a test could not tell the rule from the old behaviour; the condition `outs < 2` is in the code.
- After the fixes (300 games): runs 3.44 [3.50]; DP per opportunity 11.7% [12.0%]; pitcher's DP per chance 44.8% [46.2%]. Small re-review skipped (test-covered, narrows the rule's scope).
