# Review: the batter-runner's turn on a ball in the air (first to home on a double) (2026-12-03, Opus, high effort)

Brief: `REVIEW-first-home-double.md`. Range `1d62884..fefac74` on `claude/project-thread-8kyw3z`. Reviewer: a separate cloud thread that wrote none of the change. No source, test, spec or TASKS file was changed; nothing was committed. Probes ran in scratch worktrees that are not pushed.

## Result

The diagnosis is correct and the turn on a ball in the air is right in kind. The tests pass (609 passed, 0 failed, 4 ignored). The Retrosheet counts reproduce exactly. The new return from a stopped turn fixes a play timeout that is also on main, and it costs no measurable second bases.

**One P1:** the change makes the batter-runner pass the runner from first. On 1,200 new games (seeds the author did not run) the branch has **9 passing outs, main has 0**. All 9 are high flies (launch 48–54°) to the shallow outfield with a runner on first and 0–1 out. The batter-runner turns at first while the runner from first holds partway, 5–7 m off the bag, and then runs past him. Two causes, one in each traced play (P1-1). Fix P1-1 before the merge.

Two P2 and three P3 findings follow.

## Findings

### P1-1. The batter-runner passes the runner from first on a fly that is still in the air

Probe (`review_probe`, not committed): every `RunnerPassed` event and every scorer's single or double, games `S·1,000,003 + i`, i < 600, S = 2000 and 3000 (1,200 games; the standard-run seed formula, new seed sets).

| | Main `1d62884` | Branch `fefac74` |
|---|---:|---:|
| Passing outs (`RunnerPassed`) | 0 | **9** (batter-runner passes the runner from first in all 9) |
| Rules warnings | 1 (`play_timeout`, game 3000009067 play 33) | 0 |

The 9 plays (game, play): 2000006101/171, 2000006453/119, 2000006538/99, 2000006247/56, 2000006531/91, 3000009300/33, 3000009376/30, 3000009282/96, 3000009371/125. All are flies at 83–98 mph exit speed, 48–54° launch, first touched about 70–77 m from home. 8 of 9 are caught. In all 9 the batter is put out for passing (`RunnerOut … base 2, Tag`), not for the catch. In 3000009300/33 the ball is not caught, so the batter loses a hit.

I traced two plays with a temporary print in the runner step. Each shows a different cause.

**(a) The turn's depth does not include his braking distance** (3000009371/125, 1 out, runners on first only). The runner from first holds at s = 33.4–33.7 m (6 m off the bag). `turn_depth` gives room = 33.40 − 27.43 − `TURN_CLEAR_M` = 3.97 m, so `turn_s` = 31.40 m. But the batter crosses the bag at 8.1 m/s and brakes at `BRAKE` (4.75 m/s²): he needs about 6.9 m to stop. He stops at s = 34.39 m, 0.8 m past the runner ahead, and the rules engine calls the pass. `TURN_M` = 6.0 m is itself shorter than this braking distance, so every full-speed turn overshoots its stop point; with no runner ahead he then walks back to it, which is harmless. With a runner holding partway, the guarantee in agent-models §6.2 ("never within `TURN_CLEAR_M` of a runner ahead still short of second") does not hold. The same gap means his safety check (`back` from x) is from the wrong point. On main the turn happened only on a ball that was down; then the runner ahead is normally running on, so the gap did not show.

**(b) A yield to the runner from second turns the turn into a turned-back runner, who then goes on to second past the runner from first** (2000006101/171, 1 out, bases loaded). At 5.16 s the runner from second comes back toward second (tagging on the fly). `runner_yields` sees a runner ahead coming back to base 2, his goal, and sets the batter's goal to 1 and `turned_back = Some(2)`; the turn ends. At 5.38 s that runner leaves second again; the `turned_back` branch finds second "no longer held" and sets the goal back to 2. Nothing then checks the runner from first, who holds at s ≈ 38.3 m, between the batter and second, with the ball still in the air. The batter runs on, turns back at 6.21 s, and his momentum carries him to s = 39.3 m: a pass. Note that the turning branch beside it deliberately leaves `turned_back` empty for a turning runner ("that return is final"), but `runner_yields` does not know about the turn. 7 of the 9 plays had a runner on second.

**Would a real player do this?** No. A batter-runner on a fly with the runner ahead holding partway watches that runner and stops well short of him.

**Fix (suggested):** (a) In `turn_depth`, judge the room and the way back from where he will actually stop: his crossing speed's braking distance. If he cannot stop `TURN_CLEAR_M` short of the runner ahead, take a shorter turn by running through, or start braking before the bag. (b) Do not let `runner_yields` (or the `turned_back` re-go) send the batter-runner on toward second while a runner ahead is still short of second on a ball in the air; for example, clear `turned_back` when the runner was on his turn (as the turning branch does), or check `base_uncleared_ahead(k, 2)` before the re-go. Add a test for each: runner from first holding 6 m off the bag on a fly, and the yield case with a runner on second tagging. Re-run the passing count on these 1,200 games.

### P2-1. The scorer gives a single on a caught fly when the batter is out for passing first

In the passing plays the rules engine holds the pass while the ball is in the air, then puts the batter out for it, so the catch is not his out. Four of the nine (for example 2000006101/171, a 51° fly caught by the left fielder) are scored as singles (`Outcome::Hit(1)` in the probe). The batter did not reach first on a ball that fell in. Fixing P1-1 removes almost all of these cases, so this does not block the merge. But the scorer's rule for "out for passing before the catch of the ball in the air" should be checked against OBR 9.05 and 5.09(b)(9) and recorded (rules-spec), because a rare pass can still happen.

### P2-2. Most target plays are still lost; the turn converts about 40% of them

On main, with a runner on first and 0–1 out, 182 of 603 singles first fielded 95 m or more from home have the batter at first before the ball came down and touching first twice (through and back). With two out it is 1 of 127, with the bases empty 1 of 476. This confirms the note's mechanism (finding for brief question 3, below). On the branch, 112 such plays remain (of 554 deep singles). So the change fixes about 70 of the 182 ball-in-the-air cases. The note says the runner from first starting late is the rest (§4, §5); I did not trace the 112. Worth one line in note §6: "112 of 182 remain; cause not traced".

### P3-1. The new return rule is not in the spec

Commit 2b60787 says "spec", but `docs/agent-models.md` §6.2 has no sentence for the return from a stopped turn ("a turn is not a place to stand"); only note §4 item 2 and the code comment describe it. Invariant 7 asks for the spec in the same change. Add one sentence to §6.2: stopped on his turn, not waiting for the runner ahead, he goes back to the bag at once, whatever the ball is doing.

### P3-2. With nothing to wait for, the turn on a ball in the air ends before the ball comes down

The return rule fires as soon as he is stopped on his turn and not blocked, also while the ball is still in the air. So the turn on a ball in the air helps only when a runner ahead blocks him (`turn_blocked`). With the bases empty the batter on a ball in the air nearly always goes on at first anyway (471 of 474 such deep hits are doubles on both main and branch), so I found no cost. The spec sentence for P3-1 should say this, so that nobody counts on the turn there.

### P3-3. `double_mix` seeds are not the standard run's seeds

`double_mix` plays game seeds `first..first+n`; `sim-cli games --seed 1000` plays `1000·1,000,003 + i`. Note §2 says "seeds 0–299, 1000–1299", which is correct, but the ledger row puts its `double_mix` figures next to the standard run's `[seed 1000]` figures. The 0 set is the same in both; the 1000 set is not. Say so in the note or use the same formula as `find_warnings`.

## Answers to the brief's questions

1. **Passing and rules on a ball in the air.** Yes, a pass happens: P1-1 (9 in 1,200 new games; main 0). No rules warnings on the branch in those games. The runner from first coming back to first on a catch is handled (`runner_ahead_returning_to_first`), and in every traced case the ball was in the air when the pass happened.
2. **The return from a turn.** No measurable cost. Doubles per single with the bases empty, main → branch: 0.418 / 0.403 / 0.431 → 0.418 / 0.400 / 0.432 by outs (1,200 games). Hits on which the batter was back on first before the first secure: main 2, branch 4, none with the secure more than 1 s later. It removes a play timeout that main also has (3000009067/33). Interaction: when a blocked turn unblocks in a tick where `awaiting_call` is true, the relook is skipped and the return rule sends him back instead of letting him decide. I did not see it happen; P3 at most, not listed.
3. **The headline claim** holds, on seeds the author did not run (1,200 games, S = 2000, 3000):

   | | Main | Branch | Author, main → branch | MLB 2024 |
   |---|---:|---:|---:|---:|
   | Doubles per single, runner on first, 0 / 1 / 2 out | 0.179 / 0.181 / 0.346 | 0.205 / 0.199 / 0.347 | 0.20 / 0.16 / 0.37 (main) | 0.264 / 0.284 / 0.295 |
   | Same, bases empty | 0.418 / 0.403 / 0.431 | 0.418 / 0.400 / 0.432 | 0.40 / 0.40 / 0.42 (main) | 0.286 / 0.276 / 0.299 |
   | First to home on a double, 0 / 1 / 2 out | 21.2 / 24.0 / 63.7% | 19.4 / 22.1 / 63.2% | 22.0 / 24.8 / 65.0 → 19.3 / 22.7 / 64.1% | 28.6 / 32.0 / 52.3% |
   | First to home on a double, all | 45.2% (1,109) | 43.2% (1,161) | 47.7 → 44.6% | 39.1% |
   | Two-out share of singles with a runner on first | 38.4% | 39.0% | | 37.8% |

   The last row is new evidence for the note: the sim's base-out states give the same out mix of chances as MLB, so the excess of two-out chances comes only from the double rate, as the note says. The mechanism count on main (182 of 603 deep singles vs 1 of 476 with the bases empty) is in P2-2.

   **Retrosheet.** I downloaded the 30 event files of 2024 again (2,429 games) and ran `first_to_home_double.py`: every figure in note §1 reproduces. To test the parser's out tracking I counted the outs at the end of each half-inning (the last half of each game is not counted): 40,813 of 40,824 end at 3, 5 at 2, 6 at 4 or more. The parser ignores the 604 `radj` lines (the extra-inning runner placed on second); this affects only the "second base occupied" split, by a small amount.
4. **The dropped part.** The reason is sound. A runner on first on a liner freezes until he knows it is through; being doubled off on 4–5 of 20 catches the left fielder makes is far above what MLB runners do. A single look's catch read that swings 0.43 → 0.01 is not a basis for a go. The proposed next step (a combined, filtered catch read) is the right one.
5. **Determinism and the crate graph.** Only `bb_game` (`live.rs`) changes; `bb_agents` is untouched. No new draw, no new `Purpose`, no draw-order change. The turn reads the world ball's position for the legs, as the 2026-12-01 turn and the rounding already do (spec §6.2 says why). `cargo test --workspace` includes the crate-graph test; it passes.

## Verification

- `cargo test --workspace` on `fefac74` (fresh cloud build): 609 passed, 0 failed, 4 ignored, the same as the note.
- `review_probe` (scratch example, not committed): 600 games each at S = 2000 and 3000 on `1d62884` and `fefac74`; CSVs in the review thread's `sim/target/codex-probes/rv-{main,branch}-{2000,3000}.csv` (not kept).
- `review_play` with a temporary print in the runner step (scratch worktree only) for 2000006101/171 and 3000009371/125: the two causes of P1-1.
- Retrosheet 2024 from the Chadwick mirror; `first_to_home_double.py` unchanged, plus a copy with a half-inning out check.
- Not done: the standard run (the author's figures were not re-run; the probe's 1,200 games cover the same measures), and a trace of the 112 remaining plays in P2-2.

## Resolution

Fixed in `ddd49f0` (author thread, 2026-12-03):
- **P1-1 (a)** `turn_depth` judges the turn from where he stops (the larger of the turn and v²/(2·BRAKE)); it must be `TURN_CLEAR_M` short of a runner ahead, the way back judged from it. Test `a_batter_runners_turn_leaves_room_for_his_braking` (fails without the fix). **(b)** `runner_yields` leaves `turned_back` empty for a batter on his turn. Test `a_batter_runner_yielding_on_his_turn_does_not_go_on_again` (fails without the fix). Re-count on 2,400 games (sets 0, 1000, 2000, 3000): 1 pass, game 255 play 149, a ball down before the batter reached first, also on main; no rules warnings.
- **P3-1, P3-2** spec sentence in agent-models §6.2. **P3-3** seed sets named in the note and the ledger.

Deferred: **P2-1** (scorer's ruling after a pass before a catch) to TASKS; **P2-2** recorded in note §7 (112 of 182 remain, not traced). The fixes are small and test-covered; no re-review (CLAUDE.md "Pace").
