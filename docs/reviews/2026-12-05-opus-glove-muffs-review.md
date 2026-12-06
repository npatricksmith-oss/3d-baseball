# Review: glove error from how long the fielder has seen the ball, not its speed (glove muffs)

Reviewer: Opus 5.5, high effort, a separate cloud thread that wrote none of this change. Brief: `REVIEW-glove-muffs.md`. Branch `claude/project-thread-ary20x`, commits `f3181d6..142750b`. Nothing in the branch was edited. All probes ran in scratch worktrees (`git worktree add`) that are not pushed.

## Verdict

The capture side of the change is correct and well sourced in shape. The fit reproduces from the probe dump. The standard run gives the note's numbers line for line. All tests pass (619 passed, 0 failed, 4 ignored).

But there is one P1. The outfielder's dive decision uses the age of his last read as the "viewing time", not how long the ball has been on its final path. His read is a path that starts at the moment he made it, so the viewing time he uses is almost always under 0.05 s. He therefore judges every dive as if the ball had just come off a hop, and he almost never dives at a ball in the air any more: 0.10 a game on main, 0.01 a game on the branch (3 dives in 300 games). The note does not report this. With the correct viewing time the dive rate comes back (0.19 a game, about 73% caught) and runs do not move.

Two P2s: the runs drop is only partly explained by dropped throws (I measured about a third to a half of it), and dives at slow balls fell by three quarters with no explanation.

## Findings

### P1-1. The outfielder weighs his dive with the age of his read, not the ball's viewing time

`try_captures`, the outfielder's dive weigh: `view_on(p, self.t)` with `p = fd.belief`. The belief path comes from `Sim::predict` → `fly_estimate` (or `read_prediction_g`), and both start the path at the time of the read (`batted_path_dt(…, self.t, …)`; a rolling read also puts a "bounce" at `self.t`). So `view_on(belief, now)` is "time since his last read", which is 0 to `REPLAN_S` 0.4 s. It is not "time since the ball left the bat or last touched the ground".

Measured (scratch copy, a print at the weigh, seeds 0–299, 361 weighs): the viewing time used had median 0.017 s and was under 0.2 s in every weigh. The ball's real time on its final path at the same moments had median 3.6 s, and was under 0.2 s in only 14%. With the value used, his mean believed chance was 0.49 and the chance reached `OF_DIVE_MIN_P` in 91 weighs. With the real viewing time it was 0.60 and reached the bar in 234.

Effect on dives (dive_probe, 300 games, seed 0):

| Outfield dives at a ball in the air, per game (caught) | LF | CF | RF |
|---|---|---|---|
| main `f3181d6` | 0.03 (78%) | 0.02 (20%) | 0.05 (50%) |
| branch | 0.00 | 0.00 | 0.01 (50%) |
| branch, weigh uses the seen viewing time (scratch) | 0.07 (75%) | 0.03 (70%) | 0.09 (73%) |

The glove probe agrees: outfielders' dives at balls in the air were 3 attempts in 300 games on the branch.

Runs with the seen viewing time (scratch, weigh and `dive_pays` both changed): 2.74 [2.65] against the branch's 2.75 [2.69]. So the fix changes the outfield's diving catches, not the run level.

`dive_pays` has the same fault: `view_on(p, td)` on the belief path counts from the read, not from the last bounce he has seen. In my runs the fix of `dive_pays` changed the dive counts very little (only the weigh fixed: 573 dives; both fixed: 575; per-position rates within 0.01 a game), but it is the same wrong quantity.

This is not a world-state leak; it is the wrong quantity. Fix: the viewing time he expects at the take is the take time minus the latest of (a) the last moment he has seen the ball start a new path: contact, a bounce or a wall touch up to now (public facts, as `ball_events` and `ground_seen` already use), and (b) any bounce or wall touch his own read predicts between now and the take. My scratch version, for reference: `start = now − view_time(now)`, then the latest predicted bounce or wall touch in `p` in (now, td]. A clean version should take (a) from the fielders' public facts, not from the world's path. Add a test where his read is several ticks old and the ball has been in the air for 2 s: he must weigh it as a ball he has watched (the present fixtures make the read at the same tick as the ball is put down, so they cannot see this).

### P2-1. The runs drop is only partly from dropped throws

The note and the ledger row say the run drop "comes mostly from throws no longer dropped at first base". I tested this directly: a scratch build of the branch with the old glove law (1.8 cm, speed term) for throws only, everything else as on the branch.

| Runs per team-game, seed 0 [1000] | Runs | GB hit |
|---|---|---|
| main | 3.08 [2.87] | .232 [.234] |
| branch, old law for throws only | 2.87 [2.79] | .226 [.234] |
| branch | 2.75 [2.69] | .210 [.224] |

So dropped throws account for 0.12 [0.10] of the 0.33 [0.18] drop, and for nearly all of the ground-ball-hit change. The other 0.21 [0.08] comes from the other glove changes (outfield muffs, infield pop-ups, dives) and noise. The sets differ after the first changed play, so the noise on a difference is about 0.1; the [1000] set is within noise, seed 0 is about two noise widths. Please state the split in the note and the ledger's Cause column, and put the unexplained part in "Open". (A rough count also supports a part from outfield muffs: about 0.2 fewer muffs a game.)

The receivers' bound (note §3.3, ≤ 0.24%) is a fair upper bound. I checked the Savant 2024 error file (1,112 rows, same as the note): all 79 fielding errors charged to a first baseman on ground balls have `hit_location` 3, and the descriptions cannot tell a drop of a throw from a misplayed grounder, so 79 is the most there can be.

### P2-2. Dives at slow balls fell by three quarters, unexplained

dive_probe, seed 0, 300 games: dives at a ball under 10 m/s at the dive went from 0.19 a game (main) to 0.04 (branch). Most of them were by infielders and pitchers on ground balls (pitcher 0.13 → 0.10, first baseman 0.38 → 0.31 on the ground). This is not from P1-1: the count stays at 0.04 with the seen viewing time in both the weigh and `dive_pays`. All dives: 2.1 → 1.8 a game, caught 45% → 49%. The note does not mention it. Please find the cause (a slow roller with a short time since its last small hop, or fewer plays that need a dive after fewer drops) and report it.

### P3-1. The infield ground-ball target includes dropped throws

`K_VIEW` is fitted so that infielders' misses on ground balls they field (1.5%) match MLB's 1.45%. But MLB's 569 infield fielding errors on ground balls include receivers' drops: in the Savant file every infield error has `hit_location` equal to the fielder charged, so a dropped throw at first (up to 79) or a dropped feed at second is in the 569. The sim counts throws apart (0.25%). With the drops taken out, the target for the fielder of the ground ball is nearer 1.2%, and `K_VIEW` would be about 0.6 (the dump gives 0.95% at 0.5 and 1.56% at 0.7). This is inside what the note already calls "the looser fit", so P3. Please say it in the note.

Also: pitchers and catchers on ground balls on their feet miss 2.7% (44 of 1,624, all from the glove probe), twice the infielders' 1.34%. MLB 2024 charged pitchers 28 fielding errors on ground balls; the base (pitcher ground-ball outs) is in the author's ground-ball CSVs. Worth one line in the note.

### P3-2. Source reading: right for a ball with no early cue; an extension for bounces

I read López-Moliner, Brenner, Louw & Smeets (2010) (PDF from the VU Amsterdam page). The numbers are right: μ_c = −186 ms, σ_c = 111 ms, pooled over four catchers; individual 165–212 and 94–153 ms; 3,449 throws, 86 drops; Q_max 0.95. Their model (Eq. 1) is Q = (1 − (1 − G_p)(1 − G_c))·Q_max: a catch fails only when the early prediction (from the thrower's hand and the first part of the flight) is also missing. So the "last 186 ms" rule applies to a path the catcher could not predict before. For a ball off the bat that fits (nothing before contact predicts it). For a bounce it is our step: a fielder's own bounce model predicts most of the new path, and only the bounce noise is new. Treating every ground touch (including the last small hops before a roll) as a fully unseen path is a choice, not the source. The note says "carrying it into σ_g is our step" for the size; please say it for the bounces too. No change asked.

The MLB table (note §3.1) is computed as the brief says: OF outs on flies and liners with `hit_location` 7–9, plus OF fielding errors on flies and liners by description. My recount of the error side: 1,112 error rows, 569 infield ground-ball fielding errors, 79 by first basemen — the same as the note.

### P3-3. Stale spec text

agent-models §5.3, the `OF_DIVE_MIN_P` item: "the §5.4 σ, with the ball's speed and distance as his own read has them". Speed no longer enters. It should say viewing time and distance (and, after P1-1, what viewing time he uses).

### P3-4. The new and rewritten tests

- `a_hard_liner_he_has_watched_is_no_harder_to_glove_than_a_routine_fly`: the name's claim cannot fail, because `glove_sigma_mult` has no speed input. The first bound (< 0.7%, from MLB's 100+ mph liners) is a fair independent check. The third assert (`half == 0.5·K_VIEW`) restates Φ(0) = 0.5 and the formula: it is tautological (AGENTS.md); drop it.
- `an_outfielder_weighs_a_dive_by_his_own_read_of_the_ball`: still tests review #1 (his read, not the world's ball), through position instead of speed. Good. Its fixtures make the read at the same tick as the ball starts, which is why P1-1 did not show.
- `an_outfielder_who_has_decided_to_dive_goes`: it now sets `will_dive` by hand and runs one tick. It no longer tests review #2's rule that a decision made at the first offer holds over the following ticks while the chance falls; a bug that cleared `will_dive` each tick would pass. Suggest a multi-tick case in which a re-read moves the ball away from him after he has decided.
- `an_outfielder_with_poor_hands_stays_up…`: the bound moved from 0.45 to `OF_DIVE_MIN_P` 0.5 (rim chance at 1.5 m is now 0.47). The comment already says "under an even chance", so this matches the rule. Fine.
- The double-cut premise widened to seeds 0–9: fine.

### P3-5. Stretches and dives (brief question 5)

Not sourced, as the note says. What moved, from my runs: infield dives at ground balls caught 47% → 50%; outfield stretches at balls in the air miss the pocket on 23% (75 attempts, branch; no main figure, the probe is new). The large moves are P1-1 and P2-2 above, not these.

## Verification

- Tests: `cargo test --workspace` on `142750b` (cloud, `CARGO_TARGET_DIR=sim/target/review-probes`): 619 passed, 0 failed, 4 ignored. The six tests named in the brief pass, and `isolation_seed_0_a_private_cutoff_job_moves_nobody` passes.
- Standard run, base `f3181d6` and head `142750b`, 300 games each, seeds 0 and 1000: runs 3.08 → 2.75 [2.87 → 2.69], GB hits .232 → .210 [.234 → .224], out of play after a throw 0.073 → 0.037 [0.097 → 0.070]. Identical to the note and the ledger.
- Fit: from the probe's `BB_DUMP` (seeds 0–299), with the code's σ law: hands 1.65 cm, `K_VIEW` 0.7 → OF flies and liners on their feet 0.20%, IF ground balls 1.56%, throws 0.29% (expected rates). Sensitivity: hands 1.60 / 1.70 cm → OF 0.14% / 0.29%. Infield ground-ball viewing times: 20% under 0.2 s, 46% over 0.5 s.
- Glove probe on the branch: OF in the air on their feet 2,885 attempts, 0.35% missed; IF ground on their feet 1.34%; throws 0.25%; as the note.
- Determinism: the suite's determinism tests pass; the new code uses `m::erf` and folds over `Vec`s only.
- Savant 2024 `field_error` file downloaded again (1,112 rows) and recounted (P2-1, P3-1).
- Scratch experiments (not pushed): a print at the outfield dive weigh; the weigh and `dive_pays` with the seen viewing time; throws with the old glove law.

## Resolution

Author thread, 2026-12-05, commit `47cc6ec` (details in the [note](../calibration/2026-12-05-glove-muffs.md) §7).

- **P1-1 fixed.** The dive weigh uses `Sim::view_time` (the seen time since the ball's last path change); `dive_pays` uses `Sim::expected_view` (that start, or a later touch his read predicts before the take). New test `an_outfielder_weighs_a_dive_at_a_liner_he_has_watched_as_watched`, checked to fail on the first build. Outfield dives in the air 0.19 a game, 73% caught (the reviewer's scratch figures); runs 2.74 [2.65].
- **P2-1 fixed (text).** The split from the reviewer's throws-only build is in the note §5 and the ledger row; seed 0's remainder is listed as open.
- **P2-2 explained.** Slow dives are mostly second dives at a ball off a glove: seeds 0–299, 48 → 8 after an earlier glove attempt on the play, 11 → 7 first-touch (glove probe's new count). Fewer muffs, fewer such balls.
- **P3-1** stated in the note; `K_VIEW` left at 0.7. Pitchers' ground-ball misses (2.7% vs MLB 0.85%) in the note's Open.
- **P3-2** stated in agent-models §5.4. **P3-3** fixed in §5.3. **P3-4** fixed (assert dropped, test renamed; the decided-dive test now runs several ticks with a worse re-read, and a control). **P3-5** noted.
- Not re-reviewed: the fixes are small and test-covered (CLAUDE.md "Pace").
