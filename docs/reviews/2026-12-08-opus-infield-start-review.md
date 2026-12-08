# Review: infielders start 0.15 s after contact (Opus, high effort, 2026-12-08)

Reviewer: Opus 5.5, a separate thread that wrote none of this change. Brief: [REVIEW-infield-start.md](REVIEW-infield-start.md). Branch `claude/project-thread-tqb0lu`, head `91cf4ed` (sim commit `788382e`, tests `3d13106`, `7c637bb`; main `6b6ed02` taken in). I changed nothing on the branch.

## Result

- **No P1.** The code does what the note and spec say. The source is real and says what the note says (I read the J-STAGE full text). All 648 tests pass on `91cf4ed`. On new seeds (3000–3299) the fit holds: ground-ball hits .283 → .248 (MLB about .24).
- **The main gap (P2-1):** the quicker start reaches only the infielder who goes for the ball. The other three infielders on the same ball still first move at 0.27 s (2 cm), exactly as on main, because their cover and stay jobs wait for the assignment at 0.25 s. So on most balls three of four infielders keep the novice start.
- **Double plays (P2-2):** per opportunity 11.4% → 13.4% (MLB 9.8%). Conversion by the shortstop, third baseman and second baseman moves toward MLB; the excess is on balls the pitcher (58.6% vs 19.6%) and first baseman (39.9% vs 21.5%) field. That excess is older than this change, but this change makes it larger.
- **Runner read (P2-3):** runners still first read the ball at 0.25 s. The spec gave the infielders' 0.25 s as part of the reason; now fielders read 0.1 s before runners on every force race, with no source for the difference.

## P1

None.

## P2

**P2-1. Only the chaser gets the 0.15 s start; the other infielders still start at 0.25 s.** `first_read_alone` applies only `Decision::Go`. Between 0.15 s and the assignment at 0.25 s, an infielder who does not go is past his gate with `Role::Idle` and `target = home`, so `fielder_step` steers him to his pre-pitch spot (he cancels any jump and otherwise stands). Measured on the branch with the note's own probe (`examples/if_start.rs`, seeds 3000–3059, ground balls, all infielders, n ≈ 7,900): first 2 cm at 0.27 s, 5 cm at 0.315 s, 15 cm at 0.395 s; 0.38 m off his spot at 0.5 s, 2.44 m at 1.0 s. These are the note §3 main values to the digit. For the man who fields it: 0.17 / 0.215 / 0.295 s, 0.68 / 2.97 m (main 0.27 / 0.32 / 0.40 s, 0.38 / 2.44 m). So Kasai's 0.14 s is applied only to the man going for the ball. A real middle infielder who reads that his partner has the ball starts for second at his own reaction too. The note (§6 "Open") and spec say the cover decision waits 0.1 s "for average men", but the note §1/§6 and the ledger row read as if all four infielders now start at 0.15 s. Asks: (a) state in the note, spec and ledger row that the measured start change applies to the chaser only; (b) consider letting `first_read_alone` also apply `CoverSecond` and the first baseman's stay (`Stay` alone does not send him to the bag, so this needs the cover table's bag target for him) at his own reaction, then measure. Expect a small rise in force outs at second, which interacts with P2-2, so measure both. Base coverage is not worse than main: the covering man is within 1 m of second at the same time on main and branch (median 1.96 vs 1.95 s after contact; 96–97% of plays; probe below).

**P2-2. Double plays rise further above MLB.** `examples/dp_probe.rs`, 300 games, seeds 3000–3299, main `6b6ed02` → branch `91cf4ed`:

| | Main | Branch | MLB (pivot note / ledger) |
|---|---|---|---|
| GB double plays per opportunity (R1, <2 out) | 11.4% | 13.4% | 9.8% |
| DP-chance grounders converted | 32.2% | 37.5% | |
| by first fielder: P | 50.5% | 58.6% | 19.6% |
| 1B | 35.3% | 39.9% | 21.5% |
| 2B | 40.1% | 48.3% | 44.7% |
| 3B | 29.6% | 34.3% | 37.8% |
| SS | 47.8% | 51.2% | 54.1% |
| feed glove-to-release, pivot catch-to-release | 0.577, 0.739 s | 0.577, 0.751 s | |
| ball at first on pivots / batter at first (all GB) | 4.12 / 4.38 s | 4.11 / 4.37 s | |

The exchange, pivot and batter times do not change, so the rise comes from balls fielded sooner (median secure 1.58 → 1.50 s on DP-chance balls), not from a fault in the throws. For the three positions that handle most chances, the new start moves conversion toward MLB (SS and 3B from below; 2B now 3.6 points over). The overall excess is the pitcher's and first baseman's balls, which this change does not cause. Ask: record the DP figure in the ledger row (it is not there) and add a backlog line for pitcher- and first-baseman-started double plays (2–3 × MLB). Not a reason to hold the change.

**P2-3. The runner's contact read (0.25 s) is now 0.1 s slower than the infielders', without a source.** agent-models §6.3 "Read at contact" gave as its basis that 0.25 s "is the infielders' own reaction" (now edited to "was ... until 2026-12-08"). After this change, every force and double-play race has the fielder read the ball 0.1 s before the runner. A runner on first sees the swing from about the first baseman's angle; if Kasai's experts start early because they read the swing, a skilled runner could too. I did not find a source either way. Ask: mark `RUNNER_CONTACT_REACT_S` as unsourced in the spec (its stated basis is gone) and add it to the backlog as a candidate for the DP excess in P2-2. Do not change it in this branch without a source.

## P3

**P3-1. Seed 13 play 140 (frozen, untraced): premise lost, and it shows the test's bound was never a rule.** I replayed it on the branch without `old_if_start`. The first baseman secures at 2.07 s (main 2.10) and releases 0.50 s later (main 0.85 s). The throw choice now weighs a home force with 0.152 s in hand, p 0.897, weight 1.3 (value 1.045) against the force at second with 0.457 s in hand, p 0.9999, weight 1.0 (value 1.000), and takes home. The throw comes in 1.8 m to the first-base side; the catcher secures at 3.70 s, 0.27 s before the runner touches home, but off the plate, and does not get back. Nobody is out and the go-ahead run scores. The choice follows the selector's p² × weight rule; the test's "any lead force with less than 0.2 s is the gamble this test forbids" is not in that rule, so the test only held while the margin happened to be 0.248 s. Not a fault of the start change. Ask: re-freeze with a play that tests what the selector actually guarantees, or turn this play into a test of the off-plate catch. A real first baseman, playing back with one out, might take this throw; the outcome (a wide throw pulls the catcher off the plate) is a real mistake.

**P3-2. Seed 106 play 191 (foul pop to the third baseman).** Traced without `old_if_start`: he reads alone at 0.15 s and goes, moves 0.17 m, then stands from 0.81 to 1.11 s after his read has the ball coming down near him (camped on an early read of a ball still 3 s from coming down), then runs; he is 3.8 m from where it comes down at 4.06 s (main: 1.5 m, and he dives and catches it). He keeps `Go` at every decision. A third baseman who misjudges a high foul pop's drift for a moment is a real mistake; the stand-still comes from the read model and the set-up behaviour, not from the start change. Re-freeze as planned.

**P3-3. No isolation hook on `first_read_alone`.** It now runs for every infielder on most balls. It uses the same `decide` as `assign` (which has `iso_check(&sim, "assign")`), so a leak there would show at the assignment, but the step itself is not checked. Add `iso_check(&sim, "first_read_alone")` (or one hook before the early-read loop).

**P3-4. Text that is now untrue.**
- `simulate_live_inner` comment: "so nobody decides a job before he can see the ball". True for average men; with ratings an outfielder slower than the slowest of the six still decides at the assignment before his own gate (as on main). Say "nobody among the infielders and the battery".
- Lab tests `plans_before_the_gate_count_the_rest_of_the_jump` and `the_projected_jump_is_timed_by_the_tick_that_produced_it`: comments say "the call is first made at the infielders' 0.25 s"; their `react` (minimum over all nine) is now 0.15 s and no longer the live loop's assignment time. The tests still check what they claim (planning before a gate); fix the comments.
- agent-models §6.3 line edited in this change still cites "Breen 1967 ... pitcher's first move"; the outfield-jump review (2026-12-07, P2) found that Breen 1967 is a study of hitters. Remove or correct it while the line is open.

**P3-5. Liner hits.** On seeds 3000–3299 liner hits fell .623 → .600; the author's four sets moved −.026, +.001, +.001, −.012. Infielders catching more liners is expected with a quicker start, but liners are already under MLB (.68). Record in the ledger row as a watch item.

**P3-6. The jump and Kasai's reading.** Kasai et al. explain the experts' 0.14 s as reading the swing before contact. The sim models that cue separately (the jump from contact, agent-models §5.10) and then gives the 0.15 s read the ball's own flight (with view-time-zero error). That is generous but within the source. Kasai's experts also started later on balls straight at them (noted Open). Worth one sentence in the spec.

## Answers to the brief's questions

1. **Kasai force onset as the push start; Statcast first steps.** Yes, a fair stand-in. The sim's speed law starts accelerating at the reaction time with its largest acceleration then, which is what a force-plate onset marks. Full text read (J-STAGE PDF): subject at shortstop on strain-gauge plates set in the ground; a softball pitched by the regulation method at 16–19 m/s; experts 0.102–0.169 s, novices 0.221–0.319 s, more than 0.1 s apart (p < 0.01); 16 mm film. Limits are as the note says (slow pitch, college players, seven experts). Branch first movement of the man who fields the ball: 2 cm at 0.17 s, 5 cm at 0.215 s median, inside Statcast's 2015 highlight range of 0.05–0.245 s (median about 0.17 s). Statcast published no infield average (search 2026-12-08: [MLB.com Teixeira play](https://www.mlb.com/yankees/news/statcast-tracks-mark-teixeiras-range-stellar-grab/c-123572626), [Statcast glossary](https://www.mlb.com/news/major-league-baseballs-statcast-glossary-of-terms-of-state-of-the-art-tracking-technology/c-118508858)). See P2-1: only the chaser gets it.
2. **Anyone deciding before his own reaction; bases left open.** With average men, no: P and C (0.25 s) decide only at the assignment, which now waits for them; infielders and outfielders read alone at their own 0.15 s. With ratings, an outfielder slower than the slowest of the six still decides early (P3-4, as on main). Bases: the man covering second gets there at the same time as on main (probe `rev_dp_cover`, 300 games, R1 and 0–1 out ground balls: median 1.96 → 1.95 s, 95–99% of plays by fielder group); no base is open longer. It is also not covered sooner (P2-1). The coverage trace (`BB_COVER_TRACE`) logs only after the assignment, so it cannot see the 0.15–0.25 s window; I used the probe instead.
3. **Untraced frozen plays.** Traced two: seed 13 play 140 (P3-1) and seed 106 play 191 (P3-2). Both lost their premise; neither hides a fault of the start change. Play 140 shows the test's 0.2 s bound was not a rule of the throw choice. I did not trace seed 5 play 149, seed 23 play 94, seed 109 play 209 or the ground-single job set.
4. **Runs fall: any fault?** No fault found in throws, forces or infield hits: feed, pivot and batter-to-first times are unchanged (P2-2 table). On new seeds runs 3.80 → 3.58 (−0.22), reached on ball in play 31.3% → 29.4%, GB hits .283 → .248, liners .623 → .600, flies .082 → .080. Most of the drop is ground balls turned to outs; there are 0.16 more double plays a game (2.09 → 2.25). The double-play excess is on the pitcher's and first baseman's balls and older than this change (P2-2); the runner read is an open question (P2-3).
5. **Invariants.** Determinism: no new random draws, purposes or iteration order; `first_read_alone` reads with each man's fixed per-play errors. No outcome rolls. Isolation: all `isolation_*` tests pass (the long `isolation_many_seeds` is ignored as before); `first_read_alone` has no hook (P3-3). No `bb_agents` change.

## Verification

- `cargo test --workspace --no-fail-fast` on `91cf4ed`, cloud, 24 min: 648 passed, 0 failed, 4 ignored.
- `sim-cli games --n 300 --seed 3000` (`--no-default-features`), main `6b6ed02` vs branch `91cf4ed`: runs 3.80 → 3.58; K% 19.7 → 19.5; BB% 12.0 → 11.9; HR/PA 2.39 → 2.41%; reached on BIP 31.3 → 29.4%; GB/LD/FB/PU hit .283/.623/.082/.004 → .248/.600/.080/.006; rules warnings none in both.
- `examples/dp_probe 300 3000` on both (table in P2-2).
- `examples/if_start 3000 60` on the branch (P2-1).
- Review probe `rev_dp_cover` (not committed; R1, 0–1 out, ground balls first secured by P or an infielder; cover man within 1 m of second): main n 1,573, branch n 1,476; times in answer 2.
- Seeds 13-140 and 106-191 replayed from `tests/throw_choices.rs` in a scratch worktree with `old_if_start` switched off and prints added (scratch only).
- Kasai et al. 1970 full text: <https://www.jstage.jst.go.jp/article/jjpehss/14/4/14_KJ00003396682/_pdf/-char/ja> (read 2026-12-08).

## Resolution

Closed 2026-12-08 by the author thread (fixes in `71a9b29` and the docs commit after it).

- **P2-1 fixed** (`71a9b29`): `first_read_alone` now also applies a middle infielder's cover of second, and sends a first baseman whom the ground-ball rule leaves at first to his bag, at his own reaction. Relay, cutoff and backup jobs still wait for the assignment (stated in spec §5.7, note §6). Standard run 3.47 [3.50], GB hit .251 [.254]. The first-movement figures for the non-chasers were not re-measured with `if_start`.
- **P2-2 recorded**: DP figures in the ledger row; new ledger §5 lead for pitcher- and first-baseman-started double plays. With the P2-1 fix, seeds 0-299: 11.5% (main) → 11.6% per opportunity; the review's seeds 3000-3299 were not re-run.
- **P2-3 recorded**: spec §6.3 marks `RUNNER_CONTACT_REACT_S` unsourced and names it as a candidate for the DP excess; not changed.
- **P3-1, P3-2 deferred**: seed 13 play 140 and seed 106 play 191 stay on `old_if_start` until re-frozen; the review's traces are summarised in the test file comment and note §6.
- **P3-3 fixed**: isolation hook before each early read (`FIRST_READ_ALONE_STEPS`, run by `run_step`).
- **P3-4 fixed**: the loop comment, the two lab-test comments, and spec §6.3's Breen line.
- **P3-5 recorded**: liner hits as a watch item in the ledger row.
- **P3-6 done**: one sentence in spec §5.7.

Not re-reviewed: the P2-1 fix is small, follows the reviewer's ask (b), and is covered by the full test run and the standard run.

