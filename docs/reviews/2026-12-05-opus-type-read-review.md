# Review: the batter's pitch-type belief made honest

Reviewer: Opus, high effort, a separate session that wrote none of the change. Date 2026-12-05. I edited no source, test, spec or TASKS file and committed nothing. To test mechanisms I made local edits inside queued jobs and restored them with `git checkout`. Afterwards `git status` showed only the brief and my own throwaway probe, which I have since deleted.

Range: `git diff main...work/type-read`, main `f3181d6` to head `a480f91`. The brief (`REVIEW-type-read.md`) lists what it covers.

## Result

The three fixes are right, and each one is honest. The batter is given nothing he could not know. The arrival-time fix in particular is the correct likelihood. I checked it with my own exact-likelihood test (below), not with the author's probe. Determinism holds. All three new tests pass, and each prior fix that I put back is caught by one of them. The figures in the ledger and in note §38 come out byte for byte the same when I rerun them. The change can merge. Nothing in it needs a new owner ruling.

One P2 changes what the note and the spec say is left:

- **P2-1.** The weights are honest on the first pitch of a plate appearance. They are honest on all pitches only when you put every previous pitch together. About three pitches in four are not first pitches. On those, when you split by the pitch before, a weight of 0.55 on the four-seam is right 78% of the time after a fastball and 19% after another pitch (seed 0). This is the same pattern as the finding this change answers, now split by the previous pitch instead of by the read. The cause is the velocity anchoring alone, not the "repeat expected less" factor. The note and spec §3.1 blame both. The tighter arrival-time prior makes the anchoring about twice as strong as it was. In the type read it works against the changeup-after-fastball effect it is meant to make.

## Findings

### P2-1. After the first pitch the type read is honest only when every previous pitch is put together, and the cause is the speed anchoring

`type_read_probe 60 0`, section H (my run; byte-identical to the author's `type_read_refit_0.txt`). Weight on a fastball type against the share of pitches that were fastballs, weight bin 0.5–0.6:

| | first pitch | after a fastball | after another pitch |
|---|---|---|---|
| main (`type_read_60_0_base.txt`) | 0.55 → 0.38 | 0.55 → 0.54 | 0.56 → 0.25 |
| this branch, seed 0 | 0.56 → 0.56 | 0.55 → 0.78 | 0.55 → 0.19 |
| this branch, seed 1000 | 0.55 → 0.56 | 0.55 → 0.80 | 0.55 → 0.34 |

Off-speed weight 0.5–0.6, this branch, seed 0: after a fastball right 40%, after another pitch 68%. Each cell holds about 45–100 pitches, so ±0.05–0.07.

When the previous pitches are pooled, this branch is better than main (0.55 → 0.54, was 0.41). Split by the previous pitch, it is worse after a fastball than main was. After a fastball he now takes fastballs for changeups.

**Which of the two biases does it.** I ran the same probe three times with local edits, restored afterwards (`bias_variants.sh`, job 719):

| Weight 0.5–0.6, fastball types | first | after FF | after other |
|---|---|---|---|
| as merged (`ANCHOR` 0.2, `SEQ_REPEAT` 0.85) | 0.56 | 0.78 | 0.19 |
| `SEQ_REPEAT` = 1 (no repeat bias) | 0.64 | 0.77 | 0.34 |
| `ANCHOR` = 0 (no speed anchoring) | 0.44 | 0.59 | 0.62 |
| both off | 0.47 | 0.60 | 0.67 |

With the anchoring off, the split by previous pitch is gone: every cell is within about 0.07–0.12 of 0.55. That is inside the noise of cells this small: the first-pitch cell, which neither bias touches, moved from 0.56 to 0.44 between runs only because the games differ. Removing the repeat factor leaves the split in place. In section I, the true flight time minus what he expected for the true type on later pitches is −5.1 ms for a fastball and +7.2 ms for a breaking ball. With `ANCHOR` = 0 these become −0.2 and +0.1 ms. On main the anchoring moved his expectation by about the same number of milliseconds (−4.0 / +8.4 ms), but that was 0.2–0.4 of his 20 ms prior SD. Now it is 0.6–0.75 of a 7–10 ms SD. This change did not create the bias, but it made the bias roughly twice as strong.

**Why the direction matters.** Spec §3.1 says the anchoring "is the changeup-after-fastball effect": after fastballs, a changeup fools him. In the type read the anchoring does the opposite. After a fastball, his changeup hypothesis expects a quicker pitch, so a real fastball fits "changeup" better, and he takes fastballs for changeups (off-speed weight 0.55 right 40%). After an off-speed pitch, his fastball hypothesis expects a slower pitch, so changeups and breaking balls fit "fastball" better (fastball weight 0.55 right 19%). The timing side (a correct changeup read with an early expected arrival) still has the meant effect. The type-read side is a mistake a real batter would hardly make: after a fastball, reading the next fastball as a changeup.

**What is wrong in the text.** Note §38 ("Two meant biases do this") and spec §3.1 ("He does not know he does it (nor that pitchers repeat a pitch …)") both blame the repeat factor along with the anchoring. Only the anchoring does it. The spec also calls the result a meant bias, and its type-read direction is not the meant one. The tests check first pitches only, so nothing tests the three pitches in four where this happens.

**Suggested.** This should not block the merge, because pooled it is still better than main on every measure. But the headline "his weights are right as often as he believes" should say "on a first pitch, and pooled over the pitch before". The next step on the type read is the anchoring, not the spin cue or the repeat factor. Two engineering options ([E]), both within the spec's intent:

- Anchor his timing expectation (when he expects the pitch, the swing's clock) and not each type's expected speed, so the hypotheses stay as far apart as the pitcher's real types.
- Size the shift by his doubt, as a share of the prior SD, so that tightening the prior does not strengthen the bias.

If the Coordinator finds that either option changes what the "changeup-after-fastball effect" is meant to be, that part is the owner's call.

### P3-1. Take and sit shares on seeds the fit did not use: 2-0 high, 2-1 low

`approach_fit_probe 150 1000` (identical to the author's `afp_refit_1000.txt`) and `150 2000` (new). Heart swing % as played, against MLB:

| count | MLB | seeds 1000+ | seeds 2000+ | share each set implies (fitted) |
|---|---|---|---|---|
| 0-0 | 49.5 | 48.1 | 48.8 | take 0.425 / 0.424 (0.430) |
| 1-0 | 63.9 | 62.4 | 64.4 | take 0.138 / 0.171 (0.167) |
| 0-1 | 81.4 | 80.6 | 82.4 | take 0.089 / 0.096 (0.085) |
| 1-1 | 84.2 | 84.5 | 85.6 | sit 0.401 / 0.208 (0.424) |
| 2-0 | 65.4 | **70.7** | 66.9 | sit 0.238 / 0.287 (0.350) |
| 2-1 | 84.2 | **81.7** | **80.3** | sit 0.665 / 0.707 (0.579) |
| 3-0 | 18.8 | 19.8 | 18.9 | sit 0.210 / 0.209 (0.209) |
| 3-1 | 81.9 | 84.9 | 83.3 | sit 0.816 / 0.841 (0.851) |

Six of eight counts land within about 1.5 points. 2-0 is 5.3 points high on one set, and 2-1 is 2.5–3.9 points low on both. The shares at 1-1, 2-0 and 2-1 rest on gaps of only 8–22 points between the weighing and sitting swing rates, so 150 games (about 700–1,000 heart pitches a count) move them by ±0.1. A fit on all 450 games would steady them: roughly 1-1 0.35, 2-0 0.29, 2-1 0.65. By the owner's "close is enough" rule this can wait. Note §38 prints the held-out numbers but says nothing about 2-0 or 2-1.

### P3-2. The location prior has no first-look error; the speed prior has one

`location_beliefs` gives him the exact target map for each type and count (the same for every pitcher, so league knowledge), plus his exact command scatter (`mu.pitcher.command`). Both are public in kind, like the usage shares, and nothing in them is this pitch's own target or outcome. The function reads only `mu` and `count`, never the `PitchIntent`. `ReleaseNoise::new(..).angle` is the noise scale `command × command_mult × k`, not a sample. Invariants 2 and 3 hold: `bb_agents` depends on nothing new, and no `Executed*` value reaches decision code.

There is one inconsistency. The arrival-time prior includes his first-look error in the pitcher's speed (0.6 m/s), but the location prior assumes he knows the pitcher's command exactly. The command scatter is about 10 cm of the roughly 22 cm spread. The effect is small and favours the batter slightly. Worth a line in spec §3.3.

### P3-3. `PRIOR_SPEED_SIGMA` is a fixed sum of two values kept elsewhere

0.75 m/s comes from `ReleaseNoise::new`'s speed (0.45, a literal in `motor.rs`) and `ModelError::default().speed` (0.6). If either changes, it will not follow. With `model_error: None` (the cage, `scouting_for_pa` borrowing the true scouting), the right value is 0.45 and not 0.75. Building it in `bb_game` from those two values and passing it in, the way `LocPrior` is passed, would keep it honest. It is marked [D] and the comment names both sources, so this is maintenance only.

### P3-4. Figures that disagree or went stale

- Spec §3.1 says "a weight of 0.55 is right 76% and 28% of the time; on a first pitch 53%". Note §38 says 0.80 / 0.34 / 0.56. The final seed-0 run gives 0.78 / 0.19 / 0.56, and seed 1000 gives 0.80 / 0.34 / 0.55. The spec's numbers come from an earlier run (`type_read_60_0_v3.txt`). Each figure is from a different run, the cells hold 45–100 pitches, and neither text names the seed. P2-1 changes this text anyway.
- TASKS.md §4 deleted "Runs are about a quarter of a run low." Runs are now 3.81 [3.60] against the 4.4 target (calibration-targets B3.1), still about 0.6 low. The line should be updated, not dropped.
- No `PRIOR_T_SIGMA` remains anywhere. "Middle of the zone" remains only where it is still true: `Bank::new`'s fallback, the scouting's nominal path, and the aim seeds. The old shares remain only in dated records.

### P3-5. The arrival-time σ carries a (1 + bias) factor that the world's noise does not have (no change needed)

The world reads τ̂ = τ·(1 + b + w·wᵢ·ε) and sends σ = w·wᵢ·max(τ̂, 0.02). The filter recovers w·wᵢ exactly as σ / max(τ̂, 0.02): the floors match, and his own Weber fraction is his to know. It then multiplies by the hypothesis' predicted perceived τ, (t_p − t)(1 + s₉). The world's noise SD is w·wᵢ·(t_p − t), without the (1 + b). With b's SD at 0.032 the difference is about 3% in σ. `expected_doubt` uses the same form, so the two stay consistent. The 0.02 floor never binds: looks stop at the tracking blackout, well before τ reaches 20 ms. Leave as is.

### P3-6. Simplification: `target_boxes` is a second copy of `choose_pitch`'s map

I compared them line by line and they match: the spreads, the −5 cm for breaking aims, the chase boxes and their weights. A 20,000-draw test holds them together to 1.2 cm. If `choose_pitch` drew its target from `target_boxes`, the copy and the statistical test would no longer be needed. The draw order can be kept: zone draw, then x, z, side. Optional.

## Answers to the brief's questions

1. **Honest?** Yes, all three. See P3-2 for the location prior and the check of invariants 2 and 3.
2. **The τ σ.** The algebra is right, apart from the second-order (1 + s₉) factor in P3-5, and it is consistent with `expected_doubt`. I tested the mechanism myself. I made a two-type bank (four-seam, changeup, average pitcher) and gave it only arrival-time readings, with the angles and spin made uninformative. I drew each reading from one type under the bank's own prior, using the world's noise model including the persistent bias. Then I compared the filter's log-weight gap with the exact marginal likelihood, by quadrature over the arrival time and the bias. Over 2,000 sequences, the gap ln p(FF) − ln p(CH) came out:

   | | truth four-seam: filter / exact | truth changeup: filter / exact | RMS difference per sequence |
   |---|---|---|---|
   | new σ (each hypothesis' own τ) | +6.18 / +6.10 | −9.21 / −9.54 | 0.27 / 0.48 |
   | old σ (the perceived τ for all) | +7.43 / +6.10 | −7.10 / −9.54 | 1.71 / 2.84 |

   The old σ favoured the quicker type by 1.3–2.4 in log weight by the time of the commit. The new one is within 0.1–0.3 of exact. Its calibration in posterior bins matches the exact posterior's within noise. The old one's bins from 0.5 to 0.9 were right only 11–56% of the time.
3. **Determinism.** No new RNG draws: `location_beliefs` and `type_post` only read values. All new transcendental math in sim code goes through `m::sqrt`. There is no hash-map iteration. `sim-cli games --n 300 --seed 0` run twice gave the same output apart from the wall-clock line. The `digest` example run twice gave identical digests for seeds 1, 2, 3 and 42. The standard run and both `type_read_probe` runs match the author's files byte for byte, apart from wall time.
4. **Do the tests test something independent?** Yes. They compare the world's pitches with the batter's belief and with the pitcher's own draws. I put each old rule back in turn (job 717):

   | Rule put back | `scouted_target_map` | `he_expects…where_and_when` | `his_weight…as_often_right` |
   |---|---|---|---|
   | old τ σ | pass | pass | **fail** (FF weight 0.516, right 0.312) |
   | flat 20 ms | pass | **fail** (FF arrival spread 0.37) | pass (CH 0.48 vs 0.555) |
   | middle of zone ± 30 cm | pass | **fail** (FF across spread 0.74) | pass |
   | flat 20 ms and middle of zone | pass | **fail** | **fail** (FF 0.511, right 0.380) |

   Each fix is held by at least one test. The calibration test alone does not catch either prior fix on its own, with its ±0.10 band on pooled weights of 0.3–0.7. All three tests use first pitches only (see P2-1).
5. **The refit.** It holds on seeds 1000+ and 2000+, except 2-0 and 2-1 (P3-1).
6. **What is left.** Spin: fairly stated. It was already there on main (off-speed, expectation and spin, weight 0.55: right 47% on main, 45% now). The doubt across the plate: fairly stated (RMS 1.27, main 1.22), not this change. The previous-pitch split: wrongly attributed in part, and made stronger by this change (P2-1).
7. **Stale text.** P3-4.

## Verification

All runs in this worktree's `sim/target`, through the job queue (jobs 714–720), outputs in `sim/target/review/`.

- `cargo test -p bb_game --test type_belief -- --nocapture` on `a480f91` after touching the changed sources: 3 pass (`type_belief.txt`). I did not rerun the full workspace; the author's job 713 (`tests_type_read.txt`) reports 621 passing.
- Old-rule variants (local edits to `batter.rs`, restored, job 717): `tb_oldtau.txt`, `tb_flat.txt`, `tb_mid.txt`, `tb_flatmid.txt`.
- Exact-likelihood test: a throwaway example `bb_game/examples/zz_review_tau_lik.rs` (deleted), outputs `taulik_new.txt` and `taulik_old.txt`.
- `sim-cli games --n 300 --seed 0` twice and `--seed 1000`: `g0a.txt`, `g0b.txt`, `g1000.txt`. Runs 3.81 [3.60], K% 19.7, BB% 12.5, as in the ledger.
- `type_read_probe 60 0`, `60 1000`, `BB_TWO_STRIKES=1 60 0`: `trp_*.txt`. With two strikes, the fastball mean |weight − share| over bins is 0.0096 and off-speed 0.0077: honest.
- `approach_fit_probe 150 1000` and `150 2000`: `afp_1000.txt`, `afp_2000.txt`.
- Bias variants (`ANCHOR` 0, `SEQ_REPEAT` 1, both; local edits restored, job 719): `trp_noanchor.txt`, `trp_noseq.txt`, `trp_neither.txt`.
- `digest` twice: `dig_a.txt` = `dig_b.txt`.

## Resolution

Coordinator, 2026-12-05.

- **P2-1 (after the first pitch the read is honest only pooled; the speed anchoring does it):** accepted. Note §38 and spec §3.1 corrected: the cause is the anchoring alone, its type-read side runs against the meant effect, the figures name their seeds, and the claim is "honest on a first pitch and over all pitches together". The mechanism is not changed here: it is the next job on the read (TASKS.md "Resume here", first), with a test on later pitches. If the rework changes what the changeup-after-fastball effect is meant to be, it goes to the owner as a numbered question.
- **P3-1 (2-0 high, 2-1 low on unseen seeds):** deferred to the refit that follows the anchoring work (note §38 says so and gives the 450-game values).
- **P3-2 (location prior has no first-look error):** a line in spec §3.3. No code change.
- **P3-3 (`PRIOR_SPEED_SIGMA` a fixed sum):** deferred (TASKS.md).
- **P3-4 (figures):** spec §3.1 and note §38 now quote the final runs with their seeds; the TASKS.md runs line is back, updated.
- **P3-5:** no change, as the review says.
- **P3-6 (`choose_pitch` could draw from `target_boxes`):** deferred (TASKS.md); it would change every game's bits, so it wants its own ledger row.

No re-review: the fixes are spec and note text.
