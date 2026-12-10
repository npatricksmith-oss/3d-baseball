# Review: a runner's read of a throw to the relay man (sends home with none out)

Reviewer: Opus 5.5, high effort, cloud thread "Review send-home from third fix". Brief: `REVIEW-send-home.md`. Branch `claude/project-thread-sek11d` at `56d1d39` (fix `f42a0d0`, note `81b8c53`, merge of main `40e1770`). I wrote none of this change. Probes and scripts: `/mnt/project-files/scripts/send-home-review/` (README there).

**Result.** The cause is right and the fix is right for what it changes. On main, 20 of the 21 runners from first put out on a double at 0–1 out (1,200 games) went from third on a read that named the plate as the throw's target while the outfielder's throw went to the relay man; their read had the ball home 0.4–3.1 s late. On the branch, that misread is nearly gone (295 decisions on main, 19 on the branch), no throw of another kind is read differently, and the trace cannot change a game. No P1. Two P2s: the same misread still happens when the runner's noisy look puts the relay man off the throw's line (2 of the 5 remaining outs), and a separate, older misread on relay throws makes the runner at third about 1 s too careful. That older misread is a likely part of the 0–1-out hold gap.

## P1

None.

## P2

**P2-1. The relay man still drops out when the runner's look puts him off the line (the same late misread, less often).** `cutoff_in_it` draws the throw's line from `p0`, the runner's noisy look at where the ball is now, to the bag. A runner on third sees a throw from right-centre side-on, and his depth error moves `p0` sideways to the throw. The line then misses the relay man by more than `CUT_LINE_M` (5 m), or puts him behind `p0` (`along < 0`). The cutoff man near the plate always passes the test, because every line to the plate meets there. With the relay man filtered out, "nearest where it comes down" has only the cutoff man left, and the read follows the throw on through to the plate on the hop, as on main.

- Branch, 1,200 games: 19 decisions on home during a true throw to the relay man are still read as "through to the plate" (main: 295). Median read of the ball home +2.2 s late where the catcher caught it.
- 2 of the 5 runners from first put out at 0–1 out on the branch are this case: seed 263 play 281 (relay man 6.6 m off the read's line, read of the ball home +3.1 s late) and seed 298 play 184 (5.5 m off, +1.6 s).
- Debug print at each of the 19 decisions: at least 8 had the relay man more than 5 m off the line from `p0` or behind it (seeds 0, 9, 263, 297, 298, 373, 642, 1150). 2 came down nearer the cutoff man than the relay man (seed 335: 12.6 m against 13.3 m; seed 659). The rest I could not tell from the print.

Suggested fix: test the men against the line from where the runner saw the throw leave the hand (the release, `path.knots[0]`). The code already says he sees that well: his position error is capped at the distance the ball has gone. The world's own test (`men_in_throw`) uses the thrower's position. Another option is the shortest distance from each man to the read's own track. Either keeps the relay man in the test.

**P2-2. Older, not in the changed lines, but it answers question 3: a throw to the relay man is read as a throw to the bag in front of him, about 1 s too early at the plate.** When the read comes down more than 4 m from the relay man, `on_line` names the bag on the line nearest where it comes down. On a throw from centre that bag is second base, because the relay man stands on the line a few metres behind it. From the corners it can be first or third. `cutoff_in_it(b)` then looks only for a man with the cutoff job for *that* bag (`Relay(2)`), so the relay man for the plate (`Relay(4)`) is ignored. The read times the ball at the bag, then gives it `RELAY_READ_S` (0.6 s) and a throw from the bag to the plate.

- Branch, 1,200 games, decisions on home during a true throw to the relay man for the plate, with the relay man's catch time from the facts:

  | His read | Decisions | Read arrival minus relay man's catch (median) | Ball home after read arrival (median) |
  |---|---:|---:|---:|
  | To the relay man (2nd side) | 666 | −0.11 s | 2.69 s |
  | To the relay man (1st/3rd side) | 185 | −0.03 s | 2.34 s |
  | Plain throw to 2nd base | 582 | −0.09 s | 1.79 s |
  | Plain throw to 1st or 3rd | 643 | +0.03 / +0.06 s | 1.41 s |

  The arrival is read well every way. When the read names the bag and not the relay man, the time it then gives the ball to the plate is 0.9–1.0 s shorter than when it names him.
- Runner from first on a double, on third, 0–1 out, deciding on home while that throw is in the air: 170 such decisions read the throw as a plain throw to a bag. On them the read of the ball home was about 1.05 s too early (median, against a stand-in for the truth: the relay man's catch plus 2.69 s from centre or 2.35 s from the corners). 80 runners held on such a read when the stand-in gave them more than 0.3 s in hand, and all 80 stayed at third. There are 586 such runners in all. The stand-in is rough (one play, seed 8 play 74, took a catch by another fielder for the relay man's), so read 80 as "tens", not an exact count.
- The same read is on main (624 decisions read as a plain throw to second, 0.87 s early where the catcher caught it). This change did not cause it and does not make it worse.

This is a better lead for the 0–1-out hold gap (taken 12–20% against MLB 29–32%) than the first look's catch read alone. Suggested fix: when a man with the cutoff job for a bag *beyond* the one named stands on the line and the read comes down near him (or between him and the named bag), read it as a throw to him. Or name the bag from the throw's line from the release (P2-1) before choosing the man.

## P3

**P3-1. The new test's last check restates the code.** `assert!((home - expect).abs() < 1e-9)` with `expect = RELAY_S_50 + typical_throw_time(45.0, Cut::No)` is the formula in `ThrownRead::time_to`, so it cannot fail unless the formula is edited. The earlier checks are independent: the read's landing and the arrival against the throw's own flight. Compare the home time with the world's sequence instead: the shortstop's own `relay_s` and a world throw from the relay spot through the cutoff man. Or drop that check. The 0.25 s tolerance on the arrival is wide for a read 6% quick over about 1.2 s (about 0.07 s), but it is far tighter than the 2–3 s error it guards against, so it is acceptable.

**P3-2. The spec does not say which of two men it is.** agent-models §6.4, "a runner's read of a throw in the air" (the bullet under §5.5's belief tables) still describes one "man with the cutoff job for that base". Add the rule: the one nearest where the read comes down, fielder number for a tie. Also add its known limit (P2-1). Invariant 7 asks for the spec in the same change.

**P3-3. The ledger row and the note were measured before main came in.** The figures (runs 3.37 → 3.36 [3.48 → 3.49]; out per send 9 / 1.5 / 3.5%) are on `f42a0d0`, before the merge of `40e1770`, which changes the runner's catch read. On the merged head `56d1d39` I measured runs 3.38 [3.49] against main `40e1770` 3.42 [3.46] (the ledger's numbers, reproduced). Runners from first on a double with a decision on home, out per send by outs: 6.8 / 2.6 / 3.9% (3 / 2 / 8 put out). I count differently from `send_home_by_outs`, so compare the rates only roughly. Update the row from the merged head before the merge.

**P3-4. Not this change: the runner from second on a single, first look.** At 1 out, 13 runners on the branch (13 on main too, besides the one relay misread there) went at their first look 2.7–3.4 s after contact. Their read had the ball home 3–8 s later than it came. All 13 were stopped at third on a later look, and none was put out. This is a lead only, for the loose-ball first look (the ball's pickup read), and does not affect this change.

## Answers to the questions

**1. Is the mechanism right?** Yes. `rv_home_decisions` (every decision on home, with the true throw and his read) on main with the branch's trace and the old choice, 1,200 games, seeds 0–1199: of 21 runners from first put out on a double at 0–1 out, 20 went from third (on the bag, 7.4–9.7 s after contact) on a read naming the plate with no relay man, while the true throw went to the relay man (second baseman or shortstop). Their read of the ball home was +0.4 to +3.1 s late (median about +2.8 s). Seed 89 play 89 is among them, as the note says. The test fails on the main code: "read as going 4 at 3.72 s".

On the branch, matched decisions (same play, same moment) on a true relay throw: 237 that main read as "through to the plate" and 101 that main read as "a throw to the cutoff man near the plate" now name the relay man. The remaining late reads at home are P2-1 (2 of the 5 outs at 0–1 out). Two more of the 5 named the relay man but read the ball home 0.3–0.4 s late, which is ordinary look noise. The last one was decided on a loose ball. The "few R2-on-single cases with large belief errors at 1 out" are P3-4: first looks at a loose ball, not this read, and none ends in an out.

**2. Does "nearest where it comes down" break a real throw through the cutoff man?** Not in 1,200 games. On decisions matched between main and branch, no true direct throw to the plate (low through the cutoff man or not) is read differently. 4,813 thrown-ball decisions are unchanged. Of the 349 that changed, all but one were true relay throws. The one other was a throw to second that main had read as going through to the plate and the branch reads as a throw to the relay man. In the world, the holder sends a throw with a relay man lined up to the man nearest *him* (`throw_race`, "his throw goes to the relay man"). So "the first man the throw reaches" is the world's own rule, and it is what a runner sees: the relay man out in front with his arms up. The weak spot of "nearest where it comes down" is a read that comes down between the two men: 2 of the 19 remaining late reads. The bigger weak spot is the line test from `p0` (P2-1), and that holds for any choice among the men who pass it. A choice by the release line, then the first man along it, fits both the world and what the runner sees. One exception must still be handled: a holder who throws direct with a relay man in line (the world allows it when the timing favours it). I found no such case among the decisions, and both rules would read it the same way only if the read comes down near the cutoff man.

**3. Is the runner now too careful?** Not because of this change. Of the runners from first on a double who scored on main and stopped at third on the branch, nearly all had a main read of "through to the plate" (false boldness). On the branch their read named the relay man. That read times the ball at the relay man to −0.11 s (median) and then gives 0.75 s and a typical throw. A throw from 35–56 m low through the cutoff man takes the same time as a plain throw (`typical_throw_time` with `Cut::Through` against `Cut::No`: −0.004 to +0.021 s), and an average relay man's `relay_s` is 0.75 s. So the relay read matches the world. Seed 1152 play 6 is one example: his read had the ball home within about 0.05 s of what the relay man's catch and a throw home would have given, a margin of about +0.27 s, and he held on his own caution with none out. The 1.5% out per send at 1 out is 1 put out in about 66 sends, too few to judge. The runner is still too careful, but from P2-2, an older read on the same throws.

**4. The trace hook.** It cannot change a game. `trace_decision` takes `&self` and is called only when `runner_trace::enabled()`. `thrown_read` makes keyed draws only (`rng(seed, play, id, RunnerPerception, sub)`, a fresh Philox stream, no state). It uses `2·decisions + 1` after the decision's own increment, the same sub as the decision's own read, so the trace shows the read he decided on. The read touches no fielder `Cell`. Checked: 30 games (seeds 0–29) with the capture on and off give byte-identical event logs (3,952 decisions traced). `capture_with_looks` clears the decision buffer when the capture ends.

**5. Is the new test honest?** Mostly. The quick read (6%) comes down past the relay man by more than a receiver's reach and more than `LOW_THROW_READ_M + CUTOFF_M` from the plate. Both are checked from the read's own flight. The arrival is checked against the true throw's flight to the relay man. It fails on main and passes on the branch (I ran both). The last check restates the code (P3-1). It does not cover P2-1 (the relay man off a noisy line).

**6. Invariants and stale text.** Determinism: `min_by` with `total_cmp`, then the fielder index for a tie; `m::hypot`; no hash maps. No outcome roll, no new parameter. The read uses fielders' true positions as "where he visibly stands", as before. The code comment is accurate. The spec does not have the rule (P3-2). `python3 bin/check-docs.py` passes.

## Verification

- Full tests on the merged head `56d1d39`: `cargo test --workspace --no-fail-fast`, 658 passed, 0 failed, 4 ignored.
- The new test on main's code (`40e1770` with the branch's trace and test, old `cutoff_in_it`): fails, "read as going 4 at 3.72 s". It passes on the branch.
- Standard run (300 games at `--seed 0` and `--seed 1000`, `sim-cli` without Rerun): main `40e1770` runs 3.42 [3.46], K% 19.6 [19.5], BB% 11.9 [11.9], HR/PA 2.22 [2.38]% (equal to the ledger). Branch `56d1d39` runs 3.38 [3.49], K% 19.8 [19.6], BB% 11.9 [12.0], HR/PA 2.17 [2.32]%, GB hit .252 [.250], LD .624 [.618], FB .080 [.090], no rules warnings. Within noise.
- `rv_home_decisions`, 1,200 games, seeds 0–1199, main (with trace) and branch: the counts above.
- `rv_trace_det`, 30 games: logs identical with the capture on and off.
- Scratch test: `typical_throw_time` with `Cut::Through` against `Cut::No` at 35/40/45/50/56 m: −0.001/−0.003/−0.004/+0.005/+0.021 s. `relay_s` for an average shortstop and second baseman: 0.750 s.
- A debug print of the men in the throw (`RV_DBG`, in the patch) at the 19 remaining late reads and at 4 of the P2-2 holds.

## Resolution

Fixed in `1b4dcdb` (author thread, 2026-12-10); no re-review (small, test-covered).

- **P2-1 fixed.** `cutoff_in_it` tests the men against the line from the release (`path.knots[0]`), not the runner's look now.
- **P2-2 fixed.** Before the bag-named reads, a man with the relay job for any base, lined up in the throw from the release (`lined_in_throw`) and more than `THROUGH_MAN_M` from his bag, the first along it, is the man the throw goes to when the read comes down at or past him (no more than `LOW_THROW_READ_M` short) and not within `LOW_THROW_READ_M` of the bag he relays to. 1,200 games: runner from first on a double taken 20.1 / 24.3 / 48.4% (was 16.1 / 22.1 / 43.0 on the reviewed head), put out per send 7.1 / 5.7 / 4.9% (MLB 5.0 / 6.9 / 6.3).
- **P3-1 fixed.** The restating check is dropped; the test now also covers P2-2 (a relay man 4 m out from second, a read coming down nearer second): it fails without the fix ("read as going 2").
- **P3-2 fixed.** agent-models §6.4 (a throw to the relay man) states both rules.
- **P3-3 fixed.** Ledger row and note §5.1, §6 give the figures on the merged head.
- **P3-4 deferred** (not this change; no outs): in the ledger row's Open column (TASKS.md is at its size cap).
