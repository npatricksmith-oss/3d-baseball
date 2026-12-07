# Review: outfielders start their run 0.15 s after contact (Opus, high effort)

Branch `claude/project-thread-kbvf7e` at `df99dad`, against main `9c41cec`. Brief: `REVIEW-outfield-jump.md`. Reviewer wrote none of the change. Nothing in the repository was edited or committed; all trials below ran in a scratch worktree.

## Summary

The fit is real. On a seed set the author did not use (games 3000–3199), the probe gives the same numbers as the note: start 0.35 s → reaction 5.1, burst 28.5, route 2.7, jump 30.9 ft; start 0.15 s → 6.7, 29.5, 2.8, 33.3 ft (MLB 6.5, 29.6, 2.8, 33.5). A second check of the catch grid, with distance measured to where the ball comes down through catch height (1.5 m) instead of where it lands, gives main about 3 ft short at every time and the branch within about 0 ft on average. A pre-pitch creep cannot explain the split. The full test suite passes on `df99dad` (644 passed, 0 failed, 4 ignored), and the standard run gives the ledger's numbers (runs 3.83 [3.85]).

One P1: the change also moves the moment when **every** fielder (infielders and pitcher too) reads the ball and takes his job, from 0.25 s to 0.15 s after contact. Infielders now decide 0.1 s before their own reaction time. This, not the outfielder's pace, is why five of the eight frozen plays fail, including the left fielder's pop-up (seed 207 play 66). The `old_of_start` replay hides it. When the outfielders go at 0.15 s but the full job assignment stays at 0.25 s, those five pass again and the jump fit stays (6.7 / 29.6 / 2.9 / 33.4 ft).

## Findings

### P1-1. The whole team's first job assignment moves to the outfielders' 0.15 s; infielders decide before they can see the ball

`simulate_live_inner` calls `sim.assign()` once, at `t_c + react`, where `react` is the **minimum** reaction over all nine fielders (`live.rs`, the line `let react = inp.fattrs.iter().map(|a| a.reaction).fold(f64::INFINITY, f64::min)`). `assign()` → `assign_among(0..9)` has every fielder read the ball, make his call, decide Go / Stay / Cover second, and then gives out cover, relay and backup jobs. Before the change the minimum was the infielders' 0.25 s. Now it is the outfielders' 0.15 s. So the shortstop, second baseman, corners, pitcher and catcher take their first decision (and the cover/relay/backup tables are drawn) 0.1 s before their own reaction gate. Their read at that moment uses `view = max(0, t − t_c − reaction) = 0`, so it is a read from the ball's true state 0.1 s before they are allowed to have one. The note and the brief do not mention this. (Main had the mirror image: outfielders were assigned at 0.25 s, 0.1 s before their 0.35 s gate.)

It also means the fitted parameter does two things at once. With the assignment held at 0.25 s and the outfielders' reaction at 0.15 s (`BB_ASSIGN_INF` trial), the outfielder has no target until 0.25 s and the split falls back to 5.4 / 28.7 / 2.8 / 31.3 ft: the fit needs him to be given a target at 0.15 s.

**Trial that separates the two** (scratch only, not proposed as the final code): at `t_c` + 0.15 s only the three outfielders read, call and decide (Go applied; no cover, relay or backup tables); at `t_c` + 0.25 s the usual `assign()` runs for all nine.

| Frozen play (`tests/throw_choices.rs`), replayed with the new start | Branch as built | Trial |
|---|---|---|
| seed 207 play 66, left fielder's pop-up | fails (ball drops) | **passes** (caught at 5.57 s) |
| seed 5 play 149, corner man on the cutoff home | fails (assertion) | **passes** |
| relay man keeps the job (63-211, 23-94) | fails (premise) | **passes** |
| second covered, 1B and SS out (13-224, 93-113) | fails (premise) | **passes** |
| pitcher keeps third (107-40, 109-209) | fails (premise) | **passes** |
| runner from first past second (6-6, 3-63) | fails (premise) | fails (premise) |
| relay man added past the outfielders (23-83 …) | fails (assertion) | fails (premise) |
| throw past the double cut (23-94) | fails (assertion) | fails (premise) |

Jump split with the trial (games 3000–3199): 6.73 / 29.58 / 2.93 / 33.37 ft, the same fit. Standard run with the trial: runs 3.88 [3.67] against the branch's 3.83 [3.85]; LD hit .642 [.617], FB hit .085 [.078]; no rules warnings. The mean of the two seed sets (3.78 vs 3.84) is within the run-to-run spread.

**Asked:** give each fielder his first read and decision at his own reaction time (outfielders at 0.15 s, infielders at 0.25 s), with the cover/relay/backup tables drawn when the infielders decide, or say in the spec (§5.7) why one team-wide moment is right. Then take `old_of_start` off the five plays above. On the other three it is an honest premise replay (the outfielder's pace removes the situation), but re-freezing plays from the new games would be better than replaying an outfielder that no longer exists (P3-4).

On seed 207 play 66 itself: the fly comes down about 113 ft in front of the left fielder, about 6.0 s after the release. MLB catches about 70% of balls in that cell (catch grid, 5.9–6.1 s, 110–115 ft: .78/.64). Missing one such ball is a mistake a real player makes, so the play is not a planner fault by itself. But the `old_of_start` reason in the test file ("what they check is the infielders' jobs, not the outfielder") does not apply to it: it checks the left fielder.

### P2-1. Which explanation fits depends on where the 1.5 s boundary is

MLB's own announcement ([mlb.com, "New metric measures best outfielder jumps"](https://www.mlb.com/news/new-outfield-jump-burst-route-metrics-at-baseball-savant)) defines reaction as "feet covered (in any direction) in the first 1.5 seconds" and burst as "in the second 1.5 seconds", but its section headings give the windows as 0–1.5 s and **1.6–3.0 s**; [FanGraphs](https://blogs.fangraphs.com/learning-from-statcasts-outfield-jump-metrics) also writes "from 1.6 to 3.0 seconds". The probe splits contiguously at 1.5 s. Same seeds, other readings:

| Reading | Start 0.35 s | Start 0.15 s | MLB |
|---|---|---|---|
| Split at 1.5 s (probe) | 5.1 / 28.5 | 6.7 / 29.5 | 6.5 / 29.6 |
| Split at 1.6 s | 6.4 / 27.2 | 8.1 / 28.1 | 6.5 / 29.6 |
| 0–1.5 s and 1.6–3.0 s (1.5–1.6 s in neither) | 5.1 / 27.2 | 6.7 / 28.1 | 6.5 / 29.6 |

(reaction / burst, ft.) Under the 1.6 s reading main's reaction already matches and the gap is all in the burst, which points to a quicker push, not an earlier start; under the third reading 0.15 s leaves the burst 1.5 ft short. The jump (displacement at 3 s) does not depend on the boundary and needs about +2.4 ft over main whichever reading holds, so "he gets going too slowly" is supported; "the start, not the push" is supported only under the contiguous 1.5 s reading. Route cannot decide it: FanGraphs says route is reaction plus burst less jump by definition.

**Asked:** state the reading in the note §2–3 and that the τ alternative is not excluded under the others.

### P2-2. The in-play sources do not support 0.26 s as stated; the fitted start is quicker than the one outfielder measurement

- **Breen 1967** is J. L. Breen, "What makes a good hitter?", *JOHPER* 38(4):36–39, a study of hitters. I could not find a pitcher's or fielder's 0.18 s first move in it. The in-play pitcher study that news reports of Russell's work cite is by **Kevin Breen (2003)**, college pitchers' response to balls hit at them. Neither was read. The citation needs checking or removing.
- **Lyu, Smith & Smith 2025** (*Sports Eng.* 28:42): reaction 0.202 s of slow-pitch **pitchers to balls hit back at them**; the abstract says reaction falls as the threat rises. It is a lower bound for a threatened fielder 15 m away, not a typical value for an outfielder 90 m away.
- **Oudejans, Michaels & Bakker 1997**: experienced outfielders' first foot movement 313–368 ms. With the sim's own 0.11 s from push to 5 cm of movement, that is a push start of about 0.20–0.26 s. The note sets it aside because a launcher gives no pitch, swing or sound.

So 0.15 s is 0.05–0.1 s quicker than the only outfielder measurement. The likely reason is the one the note gives for setting Oudejans aside: in a game the fielder anticipates from the pitch, the swing and the sound. The sim models that anticipation separately (the jump from reads, agent-models §5.10), weakly by its own derivation. The fitted 0.15 s therefore carries the anticipation too. That is acceptable for an average outfielder, but the code comment, the spec row and the note should call it a fitted value that includes anticipation, and not "as the in-play sources".

### P2-3. Main has moved; the numbers must be measured again after taking it in

Main is now `3968f15`: the reach-and-dive change (lunge 0.3 → 0.5 s and the reach, stretch and dive sources) merged after `9c41cec`. `git merge-tree` shows one conflict, `examples/catch_grid.rs` (added on both sides). The lunge change moves catches near the edge, so the standard run, the catch grid and the jump split in the note and the ledger row must be taken again on the merged commit (cloud.md rule 6).

### P3-1. Catch grid: a better distance confirms the conclusion; the quick-ball claim needs it

The note calls the quick balls (3.0–3.8 s) a match "within 1–2 ft", but the reach-and-dive note (§3, its P2-3) says that on liners the landing point and the catch point differ by 5–13 ft, so those rows cannot be read that way. I added to a scratch copy of `catch_grid` the distance from the nearest outfielder's spot to where the ball comes down through 1.5 m and 1.0 m, and ran 200 games each (seeds 3000–3199, outfielders' catches only, MLB grid unchanged). Sim minus MLB, ft:

| Time s | 3.2 | 3.4 | 3.6 | 3.8 | 4.0 | 4.2 | 4.4 | 4.6 | 4.8 | 5.0 | 5.2 | 5.4 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| main start, 1.5 m | −3.5 | −3.6 | −2.8 | −4.2 | −1.0 | −4.8 | −1.3 | −1.6 | −2.0 | −1.4 | −4.2 | −3.0 |
| 0.15 s, 1.5 m | −0.1 | +3.8 | −0.1 | −3.6 | −2.0 | +1.9 | +0.7 | −0.9 | +1.4 | +0.5 | +0.8 | −1.1 |
| 0.15 s, landing | −4.3 | +1.9 | +0.4 | −0.8 | +0.4 | +5.7 | +2.7 | +2.3 | +3.0 | +2.9 | +1.7 | +0.4 |

At catch height main is short by about 3 ft on average and the branch is within about 0 ft (row means −2.8 and +0.1), with no allowance needed. Rows move 1–3 ft between neighbours. This supports §4's conclusion better than the 3 ft allowance does; consider using it. Infielders' catches of air balls past 45 m: 8.8% (main start) and 8.7% (0.15 s), so leaving them out does not bias the comparison between builds.

### P3-2. Stale outfielder read error in the paragraph the change edits

`docs/agent-models.md`, "Interim outfielder values": "initial read error 2.5 m at 30 m". The code (`play.rs`, `read_sigma0: if outfield { 3.5 }`) and the note §7 say 3.5 m. Not new, but the change edits that paragraph.

### P3-3. Other uses of `reaction` that changed and were not checked

`reaction` also sets when a chaser sees that a teammate has caught the ball (`chasers_see_the_ball_secured`, now 0.2 s sooner for outfielders), a receiver's first read of a throw (`next_read`), and the earliest lunge (`can_go`, dive reach). Tag-ups, relays, backups and outfield assists were not measured. Low risk; say so in the note.

### P3-4. Re-freeze the plays whose premise the new pace removes

For the three plays that fail on their premise even with P1-1's trial (6-6 and 3-63; 23-83, 97-119 and 36-158; 23-94), find new plays in the new games where the situation still happens (the note says it does). A test that replays an outfielder who no longer exists checks code paths that games may not reach.

### P3-5. Infielders now start later than outfielders

An average outfielder (push 0.15 s) now starts sooner than the grade-80 infielder in the table (0.18 s). The infield 0.25 s uses Lyu's 0.25 s (EMG plus visible movement) as the push start, while the outfield uses it as the visible movement. Note §7 lists the infield as not checked; add it to TASKS.md.

## Answers to the brief's questions

1. **Measured like Statcast?** Mostly. On new seeds: path or displacement for the reaction changes it by 0.2 ft; leaving out balls MLB never catches gives 6.4 / 29.1 / 2.2 / 33.3 ft; taking the responsible outfielder as the one who caught it (or else the one nearest where it came down) gives 6.8 / 29.9 / 2.5 / 34.2 ft (main 5.1 / 28.9 / 2.4 / 31.6). None changes the answer. The window boundary does (P2-1). The window starts at the first sample of the pitch flight, with contact 0.43 s later, as MLB's release-to-contact.
2. **Start earlier or a stand-in?** A creep alone cannot fit: the balls in the set lie, on average, level with him (depth over distance −0.03; 20% mostly behind him), so a forward creep adds to the reaction and the route by the same amount and nothing to the jump, which stays 2.6 ft short. An earlier effective start fits. As a human push it is quick: P2-2. The 0.26 s first move follows from the speed law (0.11 s to 5 cm); measured median 0.27 s after contact.
3. **First look at 0.15 s.** Route by direction, main → branch: balls behind him 2.3 → 2.7 ft (SE about 0.4), in front 1.7 → 1.8, lateral 3.5 → 3.4. No sign of more wrong first steps. Glove muffs do not depend on `reaction` (the glove's viewing time runs from contact on the ball's final path). Dive catches 30 → 32 in 200 games. Calls: see P1-1. The infielders' share of catches on air balls past 45 m is unchanged.
4. **Catch grid.** Removing infielders' catches is defensible and does not move the comparison between builds. The 3 ft allowance is not needed with a catch-height distance, which supports the conclusion (P3-1). It does not show a second cause in the outfielders' running.
5. **What else moved, tests.** The five `old_of_start` plays in P1-1 hide the infielders' early decision. The other three are premise losses (P3-4). Seed 207 play 66 is a 70% MLB play; it is caught again with the trial. The set-up bound at the crow hop's 3 m/s is the defining speed of a set-up, and the gap-fly and pole home-run re-pins are fixture moves; all reasonable.
6. **Invariants.** Deterministic (a constant; the test's thread-local flag is set and cleared in the test's own thread). No agent reads world state beyond P1-1's timing. Fitting the mean of the `Reaction` ability to Statcast's direct measurement of outfielders' first 3 s is an ability value fitted to a direct measurement, not a fudge factor; P2-2 asks that it be labelled as including anticipation.

## Verification

- `cargo test --workspace` on `df99dad` (`CARGO_TARGET_DIR=target/review-probes`, cloud, Rust 1.99.1): 644 passed, 0 failed, 4 ignored.
- Standard run on `df99dad`, seeds 0 and 1000: runs 3.83 [3.85], LD hit .633 [.619], FB hit .085 [.091], no rules warnings: equal to the ledger row.
- Jump split, seeds 3000–3199 (200 games per build; about 1,150 balls each), scratch probe `of_jump_rv` (the branch's `of_jump` per outfielder, plus the 1.6 s split, the responsible-fielder flags and a direction split) with `BB_OF_REACT` 0.35 / 0.15 and the P1-1 trial.
- Catch grid, seeds 3000–3199, scratch `catch_grid_rv` (adds the distance to the 1.5 m and 1.0 m crossing), analysed with the branch's `analysis/statcast/catch_grid.py`.
- The eight `old_of_start` tests replayed with the new start, with the team assignment at 0.25 s (`BB_ASSIGN_INF`) and with the P1-1 trial (`BB_ASSIGN_SPLIT`).
- Sources read: MLB's announcement and FanGraphs' article on the jump metrics; Savant's leaderboard text (90% filter); the Lyu 2025 abstract; Breen 1967's citation. Breen 2003 and Russell's page were not found.

## Resolution

Closed 2026-12-07 by the author thread. Main `3968f15` (reach and dive) taken in first (`2b843f8`).

- **P1-1 fixed** (`be99db4`): the staff's first assignment comes at the first reaction among the infielders and the battery (0.25 s); an outfielder who reacts sooner reads the ball, makes his call and, if he decides to go, goes at his own reaction (`Sim::first_read_alone`; any other decision waits for the assignment). Spec agent-models §5.7 ("When each man first reads the ball"). The five plays the reviewer's trial passed now pass on the new start, `old_of_start` taken off them; seed 207 play 66 is caught. One more frozen play, the corner man on the cutoff home (seed 13 play 227), now has the third baseman out, not the first baseman, on a ball 9 m left of centre; the test takes either corner man (note §6). Jump split on the final build 6.9 / 29.7 / 2.8 / 33.8 ft; standard run 3.89 [3.69] (the reviewer's trial 3.88 [3.67]).
- **P2-1 fixed** (`3862927`, note §1, §3): the window reading stated; under the 1.6–3.0 s readings a quicker push is not excluded; code comment and spec say so.
- **P2-2 fixed** (`3862927`, note §2): Breen withdrawn; Lyu stated as a lower bound for a threatened pitcher; the 0.15 s called a fitted value that carries anticipation, 0.05–0.1 s quicker than Oudejans's launcher measurement, in the code, the spec row and the note.
- **P2-3 done**: main taken in; standard run, jump split, tests measured again on the merged build (ledger row, note §5).
- **P3-1 taken**: the reviewer's catch-height table added to note §4 as the better reading. Not re-measured on the final build.
- **P3-2 fixed**: the stale read error marked in the spec paragraph.
- **P3-3**: stated in note §6 as not measured.
- **P3-4 deferred**: three plays still replay with the old start; re-freezing them is in note §7 (TASKS.md is at its size cap).
- **P3-5 deferred**: infield start against the outfield fit, note §7.

Not re-reviewed: the P1-1 fix is the reviewer's own trial design, covered by the five frozen plays it was shown to pass.
