# Review: a runner on second reads the outfielder's throw to the cutoff man (2026-12-06)

Reviewer: Opus 5.5, high effort. I wrote none of this change.
Branch `claude/project-thread-sbiziv`, head `47a000e`, against main `5e2a4b7`. Brief: `REVIEW-cutoff-throw-read.md` (updated for `47a000e`).

## Result

The change does what it claims, and I found no harm to other plays. I reproduced the main figure on `47a000e`: runners from second put out at third after an outfield catch go from 26 to 11 in 600 games. Second-to-home, first-to-third, first-to-home, triples and outs at home on hits do not get worse (table below).

No P1. Two P2:

- **P2-1.** The 11 plays that are left are not "cut" throws. In all 11, the outfielder threw *to* a relay man who stood 40–56 m from home. The relay man held the ball for his exchange and threw to third. The sim has no cut call (agent-models §5.5 still says so). So the note's reason for leaving them ("the runner cannot hear the catcher's call") is not correct. A public cue exists that the change does not use: where the man in the throw stands.
- **P2-2.** Commit `47a000e` changed the games, but the ledger row, the note and the spec still give the `97f230c` figures and do not describe the new rule. On `47a000e` I get runs 3.71 → **3.79** [3.64 → **3.65**]. The ledger row says 3.73 [3.68].

Four P3s follow. They are small.

## Findings

### P2-1. The read stands in for the outfielder's choice, not for a cut call. The 11 plays left have a public cue.

**What the world does.** The sim's cutoff man never takes a throw that is aimed past him (agent-models §5.5: "The cut call (the catcher's 'Cut!') is not built"). A throw reaches a cutoff or relay man and stops there only when the holder aims at him. That happens in two cases:

- the no-play throw of owner Q76 (`no_play_cutoff`, `throw_to(by, leg = his position, …)`), and
- the relay route on a deep ball (the relay man stands about 45 m out from the thrower).

A low throw *through* a man happens only when the holder has a play at that base when he lets go, and the route through is quicker. Up to `RELAY_DEEP_M` that is a cutoff man at `through_spot`, about 14 m short of the base.

**What the runner reads.** The new rule follows the low throw on only when a runner is visibly going to that base (or it is the reader's own next base). So it stands in for "the holder had a play there". It is not a cut call. That is why it works on the traced play: there was no play, so the throw went to the man. But the spec text, the code comment and the note say "with no play there the call is 'cut' and he takes it". The sim's fielders do not do that. Agent-models §6.4 ("The cut") and the code comment at `play_at` should say what the world actually does.

**The 11 plays that are left.** I traced every one with `cutoff_trace` on `47a000e`: seed 1000 games 160/13, 242/15, 247/312, 121/249, 279/234, 293/61, 69/297, 147/97; seed 0 games 168/45, 30/170, 215/186. All 11 are the same play:

- a sacrifice fly 75–110 m out;
- a throw to an infielder who took it 40–56 m from home (for example, seed 1000 game 160: the shortstop at (−9.5, 51.5));
- 0.75 s later (the relay exchange) a throw to third, which puts out the runner from second.

None of them is a throw through a 14 m cutoff man that the man cuts. The runner from second follows it on to home because the runner from third is visibly going home. In the world, a man that far out is a relay man, and the ball is thrown to him.

**Answer to brief question 4.** "The runner cannot hear the cut call" is not a fair reason to leave these plays. There is no cut call in the sim. The runner can see where the man stands, as every player can.

**Suggestion (not tested).** Follow the low throw on to the bag only when (a) the man in it stands near the cutoff spot for a throw through, and (b) there is a play at that bag, as now. For (a), use his distance from the base against `CUTOFF_M` or `through_spot`, with a named [E] margin. That is public (positions and shown jobs), and it matches the world's own routing: past `RELAY_DEEP_M` the man goes out as a relay man, and the ball is thrown to him. All 11 men stood 40–56 m from home, far from 14 m. So (a) should remove most of the 11, but it needs a measurement. Before you build it, check how often the world throws low *through* a deep relay man (the route choice by time and miss cost allows it), so that (a) does not misread those throws.

### P2-2. Commit `47a000e` changed the games, and the records do not show it.

`47a000e` adds the reader's own next base to `play_at`. That changes which throws are followed on, so it changes games. My standard runs (cloud, `sim-cli games --n 300`, Rerun off):

| | main `5e2a4b7` | `47a000e` | Ledger row (`97f230c`) |
|---|---|---|---|
| Runs/team-game, seed 0 | 3.71 | 3.79 | 3.73 |
| Runs/team-game, seed 1000 | 3.64 | 3.65 | 3.68 |
| K% | 19.2 [19.4] | 19.3 [19.3] | 19.4 [19.3] |
| BB% | 11.7 [11.9] | 11.6 [11.9] | 11.6 [11.9] |
| Reached on BIP | 32.6 [31.6] | 32.8 [31.8] | 32.8 [32.1] |
| Rules warnings | none | none | none |

The +0.08 on seed 0 is within the 0.2-run noise of 300 games, and seed 1000 hardly moved. I see no cause for concern. But under the ledger rule, the row must give the final commit's figures. In the same commit:

- the spec (§6.4 "The cut") and note §3 should state the own-next-base rule and why it exists (the batter-runner's turn test);
- the note §1 table should be re-measured on `47a000e`. I got the same 26 → 11 for runners from second, and 36 → 16 (not 15) for all runners put out ahead on outfield catches.

### P3-1. `play_at` judges other runners differently from `with_expected_play`.

`play_at` uses the true `o.out`, and it does not skip a batter-runner who is overrunning first. `with_expected_play` uses `runner_sees_out` and skips `overrun != None`. So a batter overrunning first can show a "play at second" to the reader. Today this has almost no effect: a low throw through a cutoff man to second is rare, and the two out tests differ only before a catch is called. Use the same filters as `with_expected_play` so that the two reads agree.

### P3-2. The relay timing uses where the man is now, not his spot.

`at = self.f[c].pos`. A cutoff man who is still on his way out takes the ball sooner and nearer the thrower than this read says. The error is small, and it is on the safe side for a runner deciding to go: he believes the ball arrives a little later than it does. A comment is enough.

### P3-3. The new test checks one geometry: a throw that the world never cuts.

The new test (`a_throw_into_a_cutoff_man_with_no_play_behind_him_is_read_as_cut`) does two things:

- it puts a cutoff man at `through_spot(88)`;
- it flies the world's low throw *through* him (`cut_elev`) and asserts that, with no runner going home, the read is "cut".

In the sim, the world lets that exact throw go through. So the test fixes a read that the world contradicts on that geometry (see P2-1). It does fail on main, which I checked. Its timing check against the world's own flight is independent. Its third-base check (`RELAY_S_50` plus a typical throw) repeats `time_to`'s relay formula. If P2-1(a) is built, change the test to the traced case: a no-play throw aimed at a deep relay man.

### P3-4 (documents). The caught-runners note line gives two different counts.

`2026-12-06-caught-runners.md` §5 says "about 47 outs in 600 games" and then "Fixed: 26 → 11". These are different measures. Say which is which.

## Side effects (brief question 1)

The `rv_probe` example (below) counts each runner's farthest base and outs on plays the scorer calls a hit, 300 games per seed set, average fielders, both sets added (main → `47a000e`):

| On a single | main | branch |
|---|---:|---|
| Runner from first: to third / to home / out at third | 537 / 20 / 34 | 553 / 21 / 33 |
| Runner from second: scores / held at third / out at home | 745 / 463 / 32 | 757 / 471 / 32 |
| Batter-runner out at second | 75 | 66 |
| **On a double** | | |
| Runner from first: scores / out at home | 217 / 10 | 223 / 9 |
| Batter-runner out at third | 113 | 111 |
| **Hits** | | |
| Triples | 135 | 139 |
| Singles | 6450 | 6504 |

`runner_rates` (seed sets 0 and 1000):

| Rate | main | branch |
|---|---|---|
| First to third on a single | 21.3 [22.1]% | 21.7 [22.5]% |
| Second to home on a single | 57.5 [57.6]% | 58.4 [56.7]% |
| First to home on a double | 33.6 [41.4]% | 35.3 [40.5]% |
| Outs on the bases after a catch, per team-game | 0.065 [0.080] | 0.047 [0.065] |
| Tag from third, 1 out, scored | 75.4 [79.4]% | 76.6 [79.4]% |

Every move on hits is within noise. No new outs at home. The runner who stops at third after a throw home is covered by `47a000e`'s own-next-base rule: he reads the throw as going through. The other cases where the world throws through and the reader reads "cut" (the holder had a play, then the runner stopped or scored) make trailing runners more careful, not bolder. The figures show no loss of extra bases from them.

## Other brief questions

- **Q2: is "visibly on his way" the right test?** It is a fair public stand-in for the holder's choice when he lets go. `with_expected_play` would be closer, because it weighs whether the play is worth making, which is what the holder does. But it would not separate the 11 plays left (the run scores easily, so the holder has no play at home and throws to the relay man). The man's position (P2-1) separates them. Including the reader himself: since `47a000e`, a runner standing on a base counts his next base as a play. That is right for the runner on third. I found no case where it hurts.
- **Q3: timing.** The closest pass to the man, along the read's track up to where it comes down, is sound. A read that comes down short of the man is timed at the landing, a little early, which is the cautious error. `dest` (the bag nearest the man) is used nowhere once `relay` is `Some`. `throw_watch` and the quick return both skip relay reads, as they did for the old relay read. Nothing changes there that matters.
- **Q5: invariants.**
  - The read uses only public facts: shown jobs (`known_job`), positions, and runners' motion (`visible_target`, as `with_expected_play` already does). The exceptions are the two filter differences in P3-1.
  - No new randomness. No `HashMap`. The `min_by` has an index tie-break. No unnamed values: the change adds no [E] number.

## Verification

All work was done in the cloud (4 CPUs) in separate worktrees, with no change to the branch.

- New test on main (test hunks applied to `5e2a4b7`): **fails** ("read as a throw to the cutoff man"). On `845e74c`: both tests pass. The game crate's unit tests on `47a000e`: see the last line of this list.
- Standard run: `sim-cli games --n 300 --seed {0,1000}`, `--no-default-features`, on `5e2a4b7` and `47a000e`. Figures as in P2-2. Base figures equal the ledger's (3.71 [3.64]).
- `caught_probe 300 {0,1000}` on both commits. Runner from second out at third after an outfield catch: 11+15 → 3+8. All runners out ahead after an outfield catch: 36 → 16.
- `runner_rates 300 {0, 1000003000}` on both commits (table above).
- `rv_probe` (my example, in my worktrees only, not committed): for each fair ball the scorer calls a hit, it records each runner's start base, his farthest base touched, or the base where he was put out (not counting force outs).
- `cutoff_trace` on all 11 plays left (P2-1).

- `cargo test -p bb_game --lib` on `47a000e`: 355 passed, 0 failed, 4 ignored (321 s). I did not run the full workspace suite; the author's run covers it.

## Resolution

Fixed in `50fdb15` (code) and the following docs commit; author thread, 2026-12-07.

- **P2-1 (fixed, as suggested).** Before building it I checked the world's routing: in 300 games (seed 0) every throw kept low through a man had his spot 12.1–14.0 m from the bag (373 throws), so no throw goes low through a deep relay man. The runner now follows a low throw on only when the man in it stands within `THROUGH_MAN_M` = 20 m [E] of the bag *and* there is a play there; otherwise it is a throw to that man (relay read). The spec, code comment and note now say what the world does (the holder's routing; no cut call yet) and no longer claim a cut call. Result (600 games): runners from second put out at third after an outfield catch 26 (main) → 0; all runners out ahead on outfield catches 36 → 2; runners from second advancing on an outfield catch 177 → 184. The new test now also checks the traced case: a throw aimed chest-high at a relay man 45 m out, with the runner from third going home, read by the runner on second as a throw to that man and timed to him within 0.05 s of the throw's own flight. Side effect found: `the_batter_runner_rounds_first_on_a_fly_still_in_the_air` failed again; its runner ahead (stopped at second on a ball off the wall, the shortstop out as relay man 45 m from third) now holds. On `47a000e` he went on and was tagged at third, so holding is right. The test now plays the fly at two out, so the runner ahead clears second; it passes. Not shown: that the two-out version still fails on the code before the batter's turn (note §4).
- **P2-2 (fixed).** Ledger row, note §1/§3 and spec give the final commit's figures: runs 3.71 → 3.77 [3.64 → 3.70] on `50fdb15` (and the `47a000e` figures for the record), and state the own-next-base rule and why.
- **P3-1 (fixed).** `play_at` judges other runners as `with_expected_play` does: `runner_sees_out` for the reader, and no batter-runner overrunning first.
- **P3-2 (fixed, comment).** The code says the man's present position is used and why that errs on the cautious side.
- **P3-3 (fixed).** The traced relay-throw case is in the test (above). The third-base check that repeats `time_to`'s relay formula is kept as a guard that the relay read is used, not as an independent check.
- **P3-4 (fixed).** The caught-runners note says which count is which.

Verification after the fixes, on `50fdb15`: `cargo test --workspace` 639 passed, 0 failed, 4 ignored; standard run as above, no rules warnings; `runner_rates` (seed sets 0 and 1000): first to third on a single 21.6 [22.1]%, second to home 57.4 [56.6]%, first to home on a double 35.2 [41.1]%, outs on the bases after a catch 0.040 [0.045] per team-game (main 0.065 [0.080]); tags from third, outfield fly, scored 75–81%. No re-review: the fix is the reviewer's own suggestion, small and test-covered.
