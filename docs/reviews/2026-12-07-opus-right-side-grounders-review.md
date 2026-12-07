# Review: the runner on second counts on the batter running to first (2026-12-07)

Reviewer: Opus 5.5, high effort. I wrote none of this change.
Branch `claude/project-thread-if9xqy`, commits `3d30cf5..4582c43` (code `1c27ea6`; note, spec and ledger `e3b7cde`; TASKS `4582c43`). Brief: `REVIEW-right-side-grounders.md`.

## Result

The change is correct and does what the note says. I found no P1.

- I reproduced every figure in the note's table and in the ledger row, digit for digit (600 games, `caught_probe`, sets 0 and 1000; standard run 3.76 [3.71], no rules warnings).
- The headline mechanism is right, and it is general, not only in the traced plays. At the runner's first look (0.25 s after contact) the batter is always at s < 0. For s < 0, `runner_target` gives base 0, which it rejects. So before the fix the batter never had a visible base at that look, on any play.
- The new test fails without the fix (4.25 s against 4.25 s) and passes with it.
- Other runners: fly balls, line drives, forced runners and two-out plays do not change. The runner on third (first base open, 0–1 out, infield grounder) changes a little, toward MLB. The note does not report this (P3-2).

Two P2 findings:

- **P2-1.** The new outs at third on balls to the first baseman have a sharper cause than the note gives. The runner's belief gives the fielder a 0.75 s catch-to-throw (`TYPICAL_TRANSFER`). The first baseman lets go in 0.38–0.42 s (the rushed throw, `RUSH_MIN_FRAC` 0.6 × 0.65 s). So the runner believes the throw to third arrives about 0.35 s later than it does. Of the 15 holds that the fix frees on balls to the first baseman, 5 now end with the runner out at third (one of them a double play), and 1 more ends with a throw that beat him but went past third.
- **P2-2.** One of the note's two headline plays (seed 154 play 179) is now one of those throws. The note does not say so, and the probe counts it as "runner to third".

The fix is still a net gain toward MLB, and it does not change runs (details under question 4). I recommend that it goes to `main` with P2-1 kept open as the next step.

## Findings

### P2-1. The runner misjudges a rushed throw by about 0.35 s

**What I traced.** Seed 1000003174 play 30 (one of the note's four), on the branch head, average fielders:

| Event | Time after contact |
|---|---|
| First baseman takes the ball at (14.2, 27.7) | 1.27 s |
| He lets go to third | 1.68 s (0.42 s after the catch) |
| Third baseman takes it at the bag | 2.87 s |
| Tag on the runner | 3.15 s |

The runner goes at his first look (goal 3 from 0.81 s game time) and runs at 7–8 m/s. He is tagged about 0.3 s short.

**Why he goes.** `pickup_time_to` times the throw to third as `tf + TYPICAL_TRANSFER + typical_throw_time(...)`. `TYPICAL_TRANSFER` is 0.75 s. The world's first baseman, with a runner going and a close play, uses the rushed exchange, 0.6 × 0.65 s = 0.39 s plus any turn. In all 5 new outs the ball was secured 1.15–1.27 s after contact (the plays that became clean advances were secured 1.3–3.0 s after contact). So the runner's own race is about 0.35 s too optimistic exactly on the hard balls right at the fielder.

**The note's account.** The note says "hard balls fielded fast, hurried 0.4 s throw". That is correct for the world side. But it does not name the runner side: his belief has no rushed throw. Of the note's candidates, "the first baseman's catch-to-throw on a hurried throw" is the one the traces support. The runner's lead at contact (5.7 m) does not change between before and after, so it cannot explain the rise from 9% to 15%.

**Two fixes are possible. Both need a source, and the choice is the owner's:**

- The runner allows for a rushed throw when the play at his base is close: a real runner knows an infielder can hurry.
- Roberts (*Baserunning*): on a ball behind him the runner "may wait a moment". He goes when the fielder commits to first, not at contact.

The second matches MLB better, because in MLB 2024 the runner from second was put out at third on 1 of 351 balls to the first baseman. "Would a real player do this?": a runner breaking at contact on a hard ball right at the first baseman is a real mistake, but MLB runners almost never make it.

**Is it a fault in this change?** No. The change removes a wrong hold, and in doing so it exposes the transfer mismatch. The mismatch is older: it also applies to the second baseman (1 new out, seed 1000003041 play 220, secured 1.12 s after contact).

### P2-2. The headline play seed 154 play 179 is now a throw to third

The note (§2) gives seed 154 play 179 as a traced hold. On the branch:

- The first baseman takes it 1.27 s after contact at (13.4, 30.7) and throws to third 0.38 s later.
- The ball passes third about 0.3–0.4 s before the runner gets there. It lands 6 m past third base (x −25.6, y 18.4) and rolls to the wall.
- The runner scores and the batter stops at first. The probe counts this as "runner to third".

The 1B column "batter safe, runner to third" goes from 2 to 4, and this play is one of them. Of the 15 holds that the fix frees on balls to the first baseman, 6 end in a throw to third that is ahead of the runner. The note should say this, because a reader of §2 will take 154/179 as a clean fix.

### P3-1. The rules cited do not say the batter must run

agent-models §6.3 and the code comment cite "OBR 5.05(a), 5.09(b)" for "he must run". 5.05(a)(1) makes him a runner when he hits a fair ball. 5.09(b) is "Retiring a Runner" and has no rule that makes a batter run. The rule that applies is 5.09(a)(10): after a fair ball he is out if he or first base is tagged before he touches first. No rule makes him run. He runs because he is out if he does not. I checked the text at [Baseball Rules Academy, 5.05](https://baseballrulesacademy.com/official-rule/mlb/5-05-6-09-batter-becomes-runner/) and [5.09](https://baseballrulesacademy.com/official-rule/mlb/5-09-making-an-out/). Suggested wording: "he is a runner (OBR 5.05(a)(1)) and is out if first base is tagged before he gets there (5.09(a)(10)), so on a fair ball every batter runs."

### P3-2. The runner on third also changes. The note and ledger do not report it.

Runner on third, first base open, 0–1 out, infield grounder (600 games, my probe runs):

| | Advance | Stay | Out ahead | n |
|---|---|---|---|---|
| MLB 2024 (caught-runners note §1) | 56.7 | 31.3 | 11.6 | |
| Before `3d30cf5` | 55.2 | 36.5 | 8.3 | 277 |
| After | 58.2 | 33.2 | 8.6 | 280 |

The move is toward MLB and small, but it is a second effect of the same rule. Balls to the third baseman with 1 out move most (stay 31 → 24%, n 52). Add one line to the note §1 and to the ledger row.

### P3-3. No test for the cases where the batter is not counted

The guards in `expected_target` (batter past first, turned back) and in `with_expected_play` (batter seen out, overrunning, scored) are not tested for the new path. A short test would make a later change to `expected_target` safe. For example: the batter seen put out at first, then the runner on second at his look gets the straight throw.

### P3-4. Small wording in the test comment

The test comment says "in games he is about 0.7 m behind the plate at 0.5 m/s". In the test the batter has not moved (v = 0, because the sim is not stepped). The assert (`v < 0.5`) is correct. The comment could say "at rest at his box, as in games at that look".

## Brief questions

**1. Cases where the batter does not run to first.** I read each case against the code:

| Case | What `expected_target` / `with_expected_play` does | Correct? |
|---|---|---|
| Batter put out and the runner has seen it (force at first, caught ball after the call) | `runner_sees_out` skips him first | Yes |
| Caught ball, call not yet seen | Counted as going to first, as before the change once he moved | Yes (unchanged behaviour) |
| Batter on first (within 5 cm) | `s < BASE_L − on_bag_m` fails, so `visible_target` gives none | Yes |
| Batter past first, rounding | s > BASE_L, so `visible_target` gives the visible heading | Yes |
| Batter overrunning | `overrun != None`, skipped | Yes |
| Batter going back (direction < 0) | `visible_target`, base 1 if he is moving back to it | Yes |
| Ball read foul | Runners do not run on fouls, and the rule only shapes the expected throw | No effect |
| Infield fly | Not built in the sim | Not applicable |

At the first look the batter is in his box: s ≈ −0.7 m, and his time to first is a typical runner from rest (`runner_eta_to` from s < 0, with no rounding cost). That is a fair estimate: he started 0.05 s earlier (`BATTER_START` 0.2 s).

**2. Other runners (600 games, before → after).** I looked at all probe classes with 20 or more plays:

- **Fly balls:** runner on first 98.8% stays, unchanged. On second and third, unchanged within one play.
- **Line drives and others:** unchanged (92.4 → 92.5% advance).
- **Forced runners:** unchanged.
- **Two-out ground balls:** unchanged.
- **Runner on third:** see P3-2.
- **Runner on second, first base open, 0–1 out (all bases, any infielder):** advance 35.5 → 40.8%, stay 54.8 → 48.9%, out ahead 6.6 → 7.2%.

**3. Mechanism.**

- **Seed 85 play 12:** a deep second baseman takes it 1.50 s after contact. Before, the runner is goal 2 from his first look and goes back to the bag. After, he is goal 3 from his first look and reaches third 3.27 s after contact, with the batter out at first.
- **Seed 154 play 179:** before, the runner holds the same way. After, see P2-2.

The cause holds on every play, not only these two (see Result).

**4. Outs at third on balls to the first baseman. Is the fix a net gain?** The note's account is right on the world side, and P2-1 adds the runner side.

Net, by the run expectancy table in `bb_agents::running` (bases and outs after the play), over all plays that changed:

- **First baseman:** +0.44 runs in 600 games without the throw that got past third, +1.6 with it. With 0 out the change gains. With 1 out it loses a little: 6 advances worth +0.05 each, against 3 outs at third (−0.10 each) and a double play that ends the inning (−0.33).
- **Second baseman:** +1.1 runs.

Runs per game do not move (3.77 → 3.76 [3.70 → 3.71]). What runners do is closer to MLB:

| Fielder | Measure | Before | After | MLB |
|---|---|---|---|---|
| First baseman | Summed distance | 33 points | 30 points | |
| First baseman | Stays | 24% | 4% | 1% |
| First baseman | Outs at third | 9% | 15% | 0.3% |
| Second baseman | Summed distance | 30 points | 13 points | |

So yes, the fix is a net gain, with P2-1 as the next fault.

**5. The test.**

- It fails without the fix. I built the branch with only the call in `with_expected_play` set back to `visible_target`, in its own target directory: "right side at (10.7, 39.0): 4.25 s against the straight throw's 4.25 s". With the fix it passes.
- It is not tautological. It checks a consequence (the expected throw to third comes by way of first, more than 0.5 s after a straight throw) against the straight throw, which it builds separately. It does not restate the rule.
- See P3-3 for the cases it does not cover.

## Verification

All runs were on the cloud machine (4 CPUs, Rust 1.99.1), release builds:

- **Probes.** `caught_probe` 300 games × sets 0 and 1000 on `3d30cf5` (worktree, `target/review-base`) and `4582c43` (`target/review-probes`). The R2 lines were parsed by fielder (third base empty) and matched to the note exactly. Play-by-play differences were found by seed and play, and the outs before each play by `cutoff_trace`.
- **Traces.** `cutoff_trace` on seed 85 play 12, seed 154 play 179 and seed 1000003174 play 30, before and after.
- **Test.** I ran `a_runner_on_second_counts_on_the_batter_running_from_his_box` on the head: it passed. With the fix removed (worktree, `target/review-nofix`) it failed. Note: a first try that shared one target directory between the two worktrees did not recompile, and the test seemed to pass without the fix. I did not use that run.
- **Standard run.** I rebuilt `sim-cli` on `4582c43`: runs 3.76 [3.71], K% 19.4 [19.3], BB% 11.7 [11.8], HR/PA 2.18% [2.15%], reached on BIP 32.9% [32.1%], GB hit .276, no rules warnings. This equals the ledger row.
- **Not run.** The full `cargo test --workspace`. The author reports 641 passed, and I changed no code.

## Resolution

Author's fixes (2026-12-07, owner Q114 A: "Finish then merge"):

- **P2-1 reported, kept open as the next step.** Note §3 now gives the runner-side cause (0.75 s believed against the 0.38–0.42 s hurried throw), the 5 outs and 1 throw past third among the 15 freed holds, and the two candidate fixes. Choosing one needs a source; it is the next job (TASKS).
- **P2-2 fixed.** Note §2 says that seed 154 play 179 is now a throw to third that went past the bag.
- **P3-1 fixed.** Code comments and agent-models §6.3 cite OBR 5.05(a)(1) and 5.09(a)(10) with the reviewer's wording.
- **P3-2 fixed.** Note §1 and the ledger row report the runner on third (toward MLB).
- **P3-3 fixed.** New test `a_runner_on_second_does_not_count_on_a_batter_who_is_out_or_on_first`: the batter seen put out, and standing on first, give the straight throw.
- **P3-4 fixed.** Test comment says the batter is at rest at his box.

No re-review: the fixes are a test, comments and docs; games are unchanged.
