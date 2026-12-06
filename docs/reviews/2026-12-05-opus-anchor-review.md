# Review: the speed anchoring moved from the type read to the batter's clock (2026-12-05)

Reviewer: Opus, high effort. Branch `work/anchor` (`428b1ee`), against main `c210409`. Brief: `REVIEW-anchor.md`. I wrote none of this change.

## Summary

The change does what it says. After a fastball, the batter's clock is still early for a changeup or a breaking ball, but his read of the pitch type is now as honest as on a first pitch.

- **The mechanism is right.** I ran the old filter (the anchoring inside the starting belief, as on main) next to the new one, on the same looks, for every pitch of 60 games. For the true type's hypothesis, "estimate + pull" matches the old filter's state to within 0.1 ms on average and 0.9 ms at most. That is under 2% of his own doubt about the arrival time on average, and 11% at most. Across and in height they agree to within 3 cm. The differences in when he commits come only from the type weights, which is the intended change.
- **The fix holds on seeds the author did not run.** Over weights from 0.3 to 0.7, his weight on a fastball type against the share of those pitches that were fastballs:

  | | first pitch | after a fastball | after another pitch |
  |---|---|---|---|
  | main, seed 0 | 0.51 → 0.51 | 0.53 → 0.75 | 0.51 → 0.31 |
  | branch, seed 0 | 0.52 → 0.55 | 0.50 → 0.56 | 0.51 → 0.53 |
  | branch, seed 1000 | 0.53 → 0.57 | 0.52 → 0.57 | 0.52 → 0.55 |

  The seed-1000 row is my run.
- **The refit holds.** On seed set 4000, which nobody fitted on, the heart-pitch swing rate is within 1.0 point of MLB at every count.
- **Determinism holds.** My standard runs are byte-identical to the author's, and the `digest` example run twice gives identical digests.

There are no P1 or P2 findings. Five P3s follow: one test is weak, some spec figures are pooled or noisy, one pre-existing carry-over is not documented, and TASKS.md still needs its handoff updated.

## Findings

### P3-1. `tests/anchoring.rs` passes with a quarter of the anchoring

The test asserts only `a < b`: a changeup he swings at is timed earlier after a fastball than after a changeup. I changed the size of the pull in a copied tree and ran the test (job 727):

| Pull | after a fastball | after a changeup | gap | test |
|---|---|---|---|---|
| as on the branch | −10.6 ms | −3.1 ms | 7.5 ms | pass |
| half | −8.0 | −4.3 | 3.7 | pass |
| quarter | −7.0 | −5.1 | 1.9 | pass |
| none | −5.5 | −5.5 | 0 | **fail** |

The test catches only an anchoring that is removed completely. **Suggested:** assert a minimum gap derived from `ANCHOR`. For example, the gap should be at least half of the changeup's starting pull after a fastball (`t0 · (t_scale − 1)`, about 10 ms here, so a 5 ms floor). That bound catches the half-size fault. The test is seeded, so it will not flake.

### P3-2. Spec §3.1 calls pooled clock shifts "after a fastball", and understates them by about two times

Spec §3.1 says: "After a fastball he expects a changeup or a breaking ball 5–7 ms sooner than it comes; after a slower pitch, a fastball about 5 ms later (`type_read_probe`, section I)." Section I pools every later pitch, including repeats of the same type, which carry almost no pull. My shadow probe (seed 0, 60 games) splits the pull by the pitch before:

| true pitch, pitch before | his clock's shift before the pitch | left at commit | left at the last look |
|---|---|---|---|
| breaking, after a fastball | −12.9 ms (sooner) | −8.2 | −0.7 |
| off-speed, after a fastball | −10.5 | −7.1 | −0.7 |
| fastball, after a breaking ball | +10.0 (later) | +7.6 | +0.9 |
| fastball, after an off-speed pitch | +8.9 | +6.8 | +0.8 |
| fastball, after a fastball | +0.5 | +0.4 | 0.0 |

The ledger's "fastball 5 ms late, breaking ball 7 ms early" and note §39's "His clock, as before" are labelled as later pitches pooled, so they are true as written. Only the spec puts "after a fastball" on pooled figures. **Suggested:** quote the split figures, or say "on later pitches, pooled". Optionally, split section I by the pitch before.

### P3-3. Spec §3.1 and note §39 quote single 0.5–0.6 bins, some from before the refit

The spec says "now 60–65% and 59–61%". These figures come from `trp_0` and `trp_1000`, which ran before the shares were refitted. Each is one weight bin of about 50–70 pitches (±0.06–0.07). After the refit the same bin reads 0.52 and 0.59 (seed 0, author) and 0.65 and 0.59 (seed 1000, mine). The spec's range does not cover 0.52, and the difference is only noise. **Suggested:** quote the pooled 0.3–0.7 figures from the Summary's table, which are steadier (cells of 225–300 pitches). Name the seed, and say whether the run came before or after the refit.

### P3-4. The speed he carries to the next pitch includes what is left of the pull, so the anchoring reaches back further than one pitch (same as main, not documented)

`Bank::perceived_speed` reads the dominant type's believed arrival time, which includes the pull. On a take, the bank stops looking at commit, when about 70% of the pull is left (my probe: pull at commit over pull at the start, 0.65–0.76). So the speed he carries is biased toward the speed he carried from the pitch before, by about 0.2 × 0.7 ≈ 0.14 of the difference, and that pitch's speed was biased the same way. Main had the same carry-over, because its state held the shift. The change neither creates nor removes it, but the note now lists "the speed he carries to the next pitch" among the things he acts on, as if this was chosen on purpose. The spec says the anchoring uses "the last seen pitch's speed".

A real batter's memory of a pitch's speed may well lean toward what he expected, so this is not clearly a mistake. But it is a second, unsized effect. Also, on a take he stops reading the pitch's speed at commit, although he keeps watching it into the glove. **Suggested:** either carry the evidence estimate (`hyp.s`) at the last look, or keep the current behaviour and state the carry-over in §3.1 as an [E] choice. Either way, add a line to TASKS.md.

### P3-5. TASKS.md "Next (1)" still describes the anchoring rework as the next job

The branch did not touch TASKS.md. This is the Coordinator's update at merge. I list it here only because the brief asks about stale text.

## Answers to the brief's questions

1. **Is the pull's update right?** Yes. In a linear filter, a shifted starting mean moves through each update as `(I − KH)` applied to the shift, and `observe` applies exactly that with the same K and H as the evidence update. Two things differ from the old filter. H and the arrival-time σ are taken at the unshifted estimate, not the shifted one. And the weights differ. I measured both with a shadow of the old filter (a copy of `pa.rs` that also runs a bank whose starting state is `s + pull` with no pull, on the same looks: `sim/target/review/shadow_0.txt`, 17,426 pitches, summary in `shadow_summary.txt`). For the true type's hypothesis on later pitches, at the new filter's commit point:

   - Arrival time, new minus old: mean −0.12 to +0.003 ms by cell, SD at most 0.19 ms, worst pitch 0.92 ms. Relative to his own doubt about the arrival time, the mean is at most 0.02 and the worst pitch 0.11.
   - Plate crossing: SD 0.02–0.5 cm, worst 2.7 cm in height (a breaking ball after a fastball).
   - At the last look, before he loses sight of the ball: worst 1.1 ms and 2.3 cm.

   His timing error on the true type's hypothesis (believed minus true flight time at commit) matches the old filter to 0.2 ms in every cell, for example −8.19 against −8.02 ms for a breaking ball after a fastball. The larger differences come from the type weights, which is the point of the change. His committed arrival time moves by −2.2 to +2.7 ms on average by cell, and his commit by one 10 ms look on a minority of pitches. It matters only as intended.

   Which type he takes as most likely is now right more often after a breaking or off-speed pitch: off-speed pitches 0.72 → 0.79–0.80, breaking 0.83–0.85 → 0.88. After a fastball it is right slightly less often on a changeup (0.80 → 0.78), because the old filter over-called changeups after fastballs.

2. **Every reader.** All are correct.
   - `observe`'s likelihood, the arrival-time σ and the Jacobian use the evidence estimate. They must, or the weights would again be bent.
   - `expected_doubt` linearizes at the evidence estimate, consistent with `observe`. Its covariance does not depend on the means in a linear filter, and its means come from `posterior()`, which uses the believed state.
   - `arrival` (the commit time), `posterior`/`plate` (the swing decision and the check swing), `dominant` (including its close-mode merge), `point_at_depth` (the aim and the adjustment) and `perceived_speed` read the believed state. The fallback in `aim_of` uses `c.mean.z`, which is believed.
   - `prior0` and `TypeBelief::t_plate` are diagnostics only. `TypeBelief::prior`'s doc ("what he expected of this type before the pitch") is still true: the mean is his clock, the SD is his evidence prior's.
   - Nothing double-counts the pull. The cage path (`simulate_pitch`) passes no last speed, so its pull is zero. `perf.rs` uses only `Bank::new`, which has no pull. No other crate (FFI, CLI, schema) reads a `Hypothesis`: `HypothesisSnap` is generated code that nothing fills.
   - The pull also spreads into the release-point and bias states through K, as the old shift did. `believed()` adds it to all 12 states, and `predict` reads only states 0–6, so that is harmless.
3. **Invariants.** No new random draws, and no new transcendental math (only additions). No map iteration. `bb_agents` gains no dependency. Execution noise is untouched. My `sim-cli games --n 300` on seeds 0 and 1000 is byte-identical to the author's `std_refit_*` apart from the wall-time line. `digest` run twice gives identical digests for seeds 1, 2, 3 and 42.
4. **Causality.** Respected. The pull is fixed before release from the speed carried from the pitch before. After that it changes only through the filter's gain on each new look, which is computed from that look's geometry and his own covariance. Nothing in the swing, its outcome or a later look feeds back into an earlier one. Nothing is absorbed to meet a plan: the timing error stays, and the adjustment limits (`dt_lim`) still bound how much of it the bat can recover.
5. **Would a real batter do this?** Yes. Being geared to the last pitch's speed is a timing effect (Gray 2002 measured swing timing, not pitch recognition). Separating it from the read of the pitch type removes a mistake no batter makes: taking a fastball for a changeup because the last pitch was a fastball. After a fastball he is still about 7–8 ms early at commit on a changeup or a breaking ball, and slightly more often takes a changeup for a fastball than before (most likely type right 0.78, was 0.80). Both are the real "changeup after a fastball".

   His doubt not knowing of the pull is also realistic: a fooled batter does not know he is early. It was already so on main, and his arrival-time error over his doubt is 1.18 in both. The swing decision's plate crossing moves with the pull mostly in time, which does not decide a ball or strike. Across and in height the pull is a few millimetres. I found no real effect missing, apart from the unsized carry-over in P3-4.
6. **The new test.** It is independent: it compares his weights with the world's true pitch types. It fails with main's anchoring put back: four-seam weight 0.524, right 0.669 after a fastball, matching the author's report.

   With half of the old shift put back inside the filter (the other half as pull), it also fails, but only on one cell: curveball after a fastball, weight 0.478, right 0.296. The four-seam cell (0.52 against 0.60) stays inside the ±0.10 band. A quarter-size fault would probably pass. With cells of 250–720 pitches the sampling SE is 0.02–0.03, so the band sits about 3–4 SE from zero. It is adequate. A tighter band would buy little: the branch's worst cell is already 0.065 (curveball after a fastball), and under the half-size fault the next-worst cells are 0.078–0.079 (four-seam and slider after a fastball).

   `anchoring.rs` still holds the timing effect (−10.6 against −3.1 ms), but its `a < b` is too weak (P3-1).
7. **The refit.** The pooling is right. I recomputed every share from the three `afp_*` files, pooled by pitches, and got exactly the committed constants. Pitch-weighted pooling is the right choice, since each share corrects a per-pitch swing rate.

   On set 4000, which nobody fitted on (`approach_fit_probe 150 4000`), heart swing % as played against MLB:

   | count | 0-0 | 0-1 | 1-0 | 1-1 | 2-0 | 2-1 | 3-0 | 3-1 |
   |---|---|---|---|---|---|---|---|---|
   | as played | 49.0 | 80.4 | 62.9 | 83.9 | 66.3 | 85.1 | 19.3 | 80.9 |
   | MLB | 49.5 | 81.4 | 63.9 | 84.2 | 65.4 | 84.2 | 18.8 | 81.9 |

   Every count is within 1.0 point.

   The 1-1 share implied by each set is poorly determined: 0.000, 0.049, 0.171, 0.091 and 0.137 across the five sets. At 1-1 the weighing decision alone is within 1 point of MLB, so a 1-point change in that swing rate moves the share by about 0.14. The fall from 0.424 is real, though. Weighing alone at 1-1 rose from 80.0–80.7% on main to 82.7–84.2%, because his read after another pitch is now honest. The old 0.424 is more than five set-to-set SDs above every new set.
8. **Figures and stale text.**
   - My runs reproduce the ledger row and note §39's standard-run figures exactly: runs 3.71 [3.69], K% 19.4 [19.6], BB% 12.7 [12.6], HR/PA 2.13% [2.16%], pitches/game 288 [284], no rules warnings.
   - Section I of `type_read_probe` gives −5.2 / +7.2 / +5.5 ms on seed 1000 after the refit, against the note's −5.1 / +7.4 / +5.0 on seed 0.
   - Untrue or misleading text: spec §3.1's "after a fastball … 5–7 ms" (P3-2), and its "60–65% / 59–61%" (P3-3).
   - Still true: the label of section I ("what he expected for the true type before the pitch" now reads his clock, which is what he expected). Note §38's "Left" items: the first now points to §39, and "in time the anchoring's unknown bias" is still right (arrival-time error over doubt 1.18). §3.3's changed phrase. §3.8, which says nothing about the anchoring.
   - TASKS.md is stale (P3-5).

## Verification

All outputs are in `sim/target/review/`.

- **Job 726** (this checkout, `428b1ee`, after `touch` of `batter.rs` and `pa.rs`):
  - `sim-cli games --n 300 --seed 0` and `--seed 1000` (`std_0.txt`, `std_1000.txt`), compared with the author's `std_refit_*`: identical apart from wall time.
  - `digest` twice (`digest_a.txt`, `digest_b.txt`): identical.
  - `type_read_probe 60 1000` after the refit (`trp_1000.txt`; the author ran seed 0 only).
  - `approach_fit_probe 150 4000` (`afp_4000.txt`, a set nobody fitted on).
  - `cargo test --release -p bb_game --test type_belief --test anchoring -- --nocapture` (`tests_targeted.txt`): 5 passed.
- **Job 727** (copy of the branch in `sim/target/review-probes/tree`, built with `CARGO_TARGET_DIR=sim/target/review-probes/target`; the checkout was not edited):
  - A shadow of the old filter in `simulate_pitch_ctx`, run with `type_read_probe 60 0` (`shadow_0.txt`). Aggregated with `shadow_stats.py` (`shadow_summary.txt`).
  - An environment switch in `Bank::new_anchored` for the branch, main's rule (old), half inside the filter (half), no anchoring (none), half pull (halfpull) and quarter pull (quarter). Under each, the `type_belief` and `anchoring` tests ran (`mut_tests.txt`).
- **By hand:**
  - Recomputed the pooled take and sit shares from `sim/target/anchor/afp_{0,1000,2000}.txt`: they match `APPROACH_SHARE`.
  - Pooled the 0.3–0.7 weight band of section H for main's seed 0 and the branch's seed 0 and seed 1000.
  - Read every reader of `Hypothesis::s` and `pull` in `batter.rs` and `pa.rs`, and searched the other crates for any use of `Bank` or `Hypothesis`.
  - I did not rerun the full workspace tests. The author's `sim/target/anchor/tests.txt` shows 622 passed, 0 failed.

## Resolution

Coordinator, 2026-12-05.

- **P3-1 (`anchoring.rs` passes with a quarter of the anchoring):** fixed. The test now asks that a changeup he swings at find him earlier after a fastball than after a changeup by at least half the changeup's starting pull (about 5 ms; 7.5 ms measured, 3.7 ms with half the anchoring).
- **P3-2 (pooled clock shifts called "after a fastball"):** fixed in spec §3.1, which now quotes the review's split figures (10–13 ms at the start, 7–8 ms at commit, under 1 ms at the last look) and labels section I's as pooled. Note §39 labels its figures as pooled.
- **P3-3 (single noisy bins, some from before the refit):** fixed. Spec §3.1 and note §39 quote the 0.3–0.7 band with seeds, after the refit.
- **P3-4 (the carried speed holds what is left of the pull):** behaviour kept, as on main; spec §3.1 now states it as an [E] choice with its size. Deferred in TASKS.md "Resume here": whether he should carry the speed from his evidence at his last look, and keep reading a pitch he takes.
- **P3-5 (TASKS.md):** updated with the merge.

No re-review: one test bound and text. `cargo test -p bb_game --test anchoring` passes on the fix; sim code is unchanged since the full run (622 pass) and the standard run the review reproduced.
