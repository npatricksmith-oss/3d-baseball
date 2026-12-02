# Review: the measured ground bounce (Q88), 2026-12-02

Reviewer: Opus, high effort, separate cloud thread. Branch `claude/project-thread-xmboqb`, range `e2e89f0..d4da523`. Brief: `REVIEW-ground-bounce.md`.

## Result

No P1. Two P2, five P3. The bounce fit uses the source numbers correctly, and the change does what the note says. The claimed cause of the lost runs is correct: infielders get to more grounders. All 605 tests pass. The standard run gives the ledger's numbers exactly.

The most important finding is P2-1. The same 2007 paper that gives the angle check also gives a speed check. Grass passes it. Dirt goes the wrong way. On dirt, the model gives slower grounders too much pace.

## Findings

### P2-1. On dirt, pace changes with speed in the opposite direction to the measurement

The 2007 paper (Brosnan, McNitt and Schlossberg, *J. Testing and Evaluation* 35(6), Table 4) gives pace by surface at 31.0 and 40.2 m/s, with 0.44 and 0.61 rad pooled. LSD 0.028. Table 1 shows the surface × speed term is significant (P ≤ 0.001). I ran the model under the same conditions: spinless ball, mean of 0.44 and 0.61 rad.

| Surface | Measured 31.0 → 40.2 m/s | Ratio | Model 31.0 → 40.2 m/s | Ratio |
|---|---|---|---|---|
| Skinned infield | 0.511 → 0.564 | 1.104 | 0.556 → 0.527 | 0.948 |
| Natural turf | 0.403 → 0.355 | 0.881 | 0.480 → 0.431 | 0.898 |

Grass agrees with the measurement. Dirt does not. On skinned infield the measured pace goes up with speed, but the model's goes down. The loss in the model is linear in |c_n|, so it cannot make the trend go up. Table 4 is from one field (Penn State's Beaver Field), with 6 shots in each cell. Thus compare the ratios, not the levels. Even so, the difference (0.053) is about two times the LSD.

Effect: most first bounces on the infield are on dirt, at less than 40 m/s. There, the model gives the ball more pace than the measurement does. A dirt law that agrees with Table 4 would slow those grounders more and take away more runs. It would not give back the runs that this change takes away.

Recommendation: write the disagreement in physics-spec §9.2 next to the angle check, and in note §7 "Open". Add it to R4. Optionally, add a test that records the grass speed check, which passes now (model 0.898 against 0.881). Do not change the dirt law before you have a second source.

### P2-2. The ledger row does not list two other changes that the standard run shows

On the final build: fouls per game went from 21.1 to 19.8 [21.1 → 20.6], and foul balls out of play went from 15.04 to 14.29 [15.16 → 14.85]. Balls out of play after a throw went from 0.160 to 0.090 [0.170 → 0.107]. These are possibly physical: a bounced throw that loses more pace stays in play, and a slow roller can stop fair. But the row says nothing about them, and the ledger rules say that an unexplained shift goes in the row or in §4/§5. A drop of 40% in throws out of play is a change to errors and to extra bases. Recommendation: add both to the row, with the cause or with "not explained".

### P3-1. The second baseman's new rule does not check who the cutoff man is

`cover_after_chasers` (live.rs, the new block at the end) sends the second baseman to first when the shortstop has second, the first baseman has first, the throw goes home and the ball is loose. The comment says this is because "the first baseman is about to go out as the cutoff home". The code does not check that. `home_cutoff_man` makes the third baseman the cutoff man on a ball the left fielder fields. If the block fires then, two men go to first and stay there while the ball is loose, because `Role::Cover(1)` is in the allowed set. I did not find a play where this occurs: on the left side `home_order` gives second to the second baseman, and a shortstop who chases the ball sets `ss_busy`. Thus the block is protected only indirectly. Recommendation: add `self.home_cutoff_man(self.through_point().0) == 2`, or a check of the same kind, to the condition, and add one single to left with a runner on second to the job test. I found no oscillation: when the ball is held the block stops, and the table gives first to the first baseman and second stays with the shortstop.

### P3-2. A runner who leaves the bag on a tie can lose his tag-up

In `read_contact`, when `tag_up_worth_leaving` is true (now also on a tie), `runner_decide_with_contact` runs. If he then decides to hold (goal = start), `tag_up` stays false and no relook is set. `fly_relook` puts `tag_up` back to true in the same case, but `read_contact` does not. If the ball is then caught, he goes only after the call plus his reaction time, as a runner planted without a tag-up. He does not get the anticipated start. On an exact tie both sides have the same value, so the cost is small. But the two paths are not the same. Also, no test checks the tie. The commit says that main passed only "through one noisy look". Recommendation: in `read_contact`, set `tag_up = true` when the runner holds after a tie, as `fly_relook` does. Add a unit test in which both sides saturate (`phi` returns exactly 1.0 above z ≈ 8.3, so ties do occur) and in which he leaves.

I checked the cases in the brief. `on()` always does at least one loop (next ≤ 4), so neither side can be −∞, and −∞ ≥ −∞ cannot occur. Runner on third, sacrifice fly: a tie needs both sides equal. If he can score either way, he goes, which is correct. If he can score only after the tag, `v_tag` > `v_back` and he stays, which is also correct.

### P3-3. Which fields the fit uses, and how the apparatus measures speed

- The fit uses the means of all fields in the survey (15 skinned, 9 turf). The MLB fields in the same tables are slower: skinned MLB #1–#4 have a mean of 0.539 (not 0.562), and turf MLB #3–#4 have a mean of 0.430 (not 0.479). The sim plays MLB games. Using the mean of all fields is a reasonable choice, but the spec must say it, and it must say that MLB fields would give more loss (fewer runs again).
- Pennbounce measures speed between two parallel light screens, 30.5 cm apart, in a box set at the test angle (2007 paper, Fig. 6). Such a meter reads the component of velocity along the box axis. The model ball leaves at about 15°, not 25°. Along a 25° axis the model reads 0.553, not 0.562 (dirt, 0.44 rad). This is inside the test's 0.01 band, but it slightly biases p upward. The paper does not say clearly how the outbound box is set. Write it as an uncertainty, not as a correction.

### P3-4. Unused code in the test file

`throw_choices.rs:27–28`: `let mut v` with a "ZZSCAN (temporary)" comment. Nothing changes `v`. The compiler gives an `unused_mut` warning in the test build. Remove both.

### P3-5. A large extrapolation for steep choppers

The re-pinned fixtures had choppers struck 40–64° down. They now die on the infield. The fit has data only at 25° and 35°, and the loss is linear with no limit. A 45 m/s ball struck 70° down keeps 0.24 of its tangential speed on grass (|c_n| = 42 m/s). The `clamp(0, 1)` operates only at |c_n| > 57.8 m/s on grass and 108.7 m/s on dirt, which no ball in play gets to. Thus a ball never stops dead. The behavior for steep impacts is the model's guess. Physics-spec §9.2 says "below 0.44 rad" is extrapolated. Also write that above 0.61 rad is extrapolated, because the re-pins show that steep choppers are where the game changed most per play.

## Other items checked, no finding

- **Source numbers.** Table 1 overall mean 56.24% (skinned) and Table 9 overall mean 47.87% (turf), at 25° and 90 mph (40.2 m/s). Brosnan's "COR" is the outbound velocity divided by the inbound velocity (the total speed ratio), not normal restitution. The ball comes from an air cannon, so "spinless" is a fair input. The code's 0.562 / 0.479 and the fitted p values agree: I measured 0.562 and 0.479 again in a probe.
- **35° check.** 2007 Table 3 is 0.539 / 0.443, pooled over four surfaces (two of them synthetic, which the sim does not have) and both speeds. The surface × angle term is not significant. The spec says this fairly. The check has power: the rigid model without ploughing gives a pooled ratio of 0.913 and fails the 0.04 band. The ploughing model gives 0.84 and passes. So the test is not tautological.
- **Rolling.** I put the ball through the model at 15°/25°/35° and with topspin at several speeds. The slip at the contact point after the bounce is 0.000 in every case where the rigid impulse left the ball rolling. It is `keep` × the rigid slip in all other cases. Velocity and spin keep the same fraction, so the claim is true. Spin about the normal is scaled too, which is harmless.
- **Walls, throws, beliefs.** Wall contacts use `wall_contact` / `over_the_wall`, not `bounce`, so caroms do not change. A bounced throw goes through the same ground path and loses pace (see P2-2). The fielder's bounce belief (live.rs ~1391) calls the same `bounce` with the same surface. His prediction law and the world agree, as before. It brings no new knowledge of the world, because he already used the surface parameters.
- **Determinism.** No new transcendental calls, no new random draws, `Purpose` registry unchanged.
- **[E] parameters.** `PLOUGH_DIRT`/`PLOUGH_GRASS` are named constants in the `Surface` struct, and the spec gives their values.
- **Timeline.** The knot guards (`t_jog > last`, `t_on > t_jog`) remove only duplicate times. The shuffle test now stops at the umpire's call only for a runner who was given a base on a pitch not hit. That is the correct exemption.
- **Re-pinned tests.** Each re-pin keeps the test's point: the job tables, the double-play choice, the pitcher's dive and the relay-man jobs are still checked, on a ball of the same kind. Seed 23 play 109 no longer asserts the catcher's throw to first after the force at home. The reason in the comment (the batter is on first 1.08 s after the force) is plausible for a chopper that now gets to the third baseman 2.03 s after contact. The main point (feed home at full effort, out at home) is still asserted. The three `shortstop`/`roller`/`first baseman` set-ups in live.rs change the speed or angle by a small amount and keep their premises.

## Verification

- `cargo test --workspace` on `d4da523` (cloud, Rust 1.99.1): **605 passed, 0 failed, 4 ignored**. Warnings: `unused_mut` at throw_choices.rs:27 (P3-4) and live.rs:18758.
- Standard run (`sim-cli games --n 300`, `--no-default-features`), `e2e89f0` → `d4da523`: runs 3.90 → 3.43 [3.87 → 3.46]; GB hit .301 → .263 [.304 → .261]; reached on BIP 32.9% → 31.6% [33.0% → 31.3%]. Equal to the ledger row.
- **Headline cause, tested** (`gb_through` example, 300 games, same seeds before and after):

  | | Before | After |
  |---|---|---|
  | Grounders through to the outfield | 1458 | 1276 (−12%) |
  | Infield hits | 747 | 624 (−16%) |
  | Outs | 5276 | 5448 |
  | Infield hits with the nearest infielder < 1 m from the ball | 46% | 57% |
  | Through balls an average infielder could not reach | 654 | 573 |
  | Routine grounders made into outs | 80.7% | 84.2% |

  By exit speed, the largest drops are at 80–95 mph: through 0.134 → 0.115 and 0.191 → 0.155, infield hits 0.121 → 0.084 and 0.113 → 0.086. Below 80 mph, infield hits do not change (0.098 → 0.100). Thus the slower ball lets infielders reach more grounders and get to them sooner. It does not give the batter-runner more time. About 300 fewer ground-ball hits in 300 games is about 0.5 per team-game. At about 0.7 runs for each single that becomes an out, that is about 0.35 of the 0.45 runs lost. The claim is correct. The rest is extra bases and the variation from game to game (HR/PA on seed 0, 2.74% → 2.52%, is not caused by the bounce).
- Bounce probe: a temporary integration test on a separate worktree (not committed). It gave pace, exit angle, the reading along the box axis and the contact slip for both surfaces at 31/40.2 m/s, 15/25/35°, and with topspin.

## Resolution

Fixed by the author thread, 2026-12-02. Small, test-covered fixes; no re-review (CLAUDE.md, Pace).

- **P2-1.** Written in physics-spec §9.2 (second check, speed) and note §7 "Open"; dirt law kept until a second source (R4). New test `grass_pace_falls_with_speed_as_measured` records the turf speed check (model 0.898, measured 0.881).
- **P2-2.** Fouls, foul balls out of play and throws out of play added to the ledger row, cause not measured, written as not explained.
- **P3-1.** The second baseman's rule now also checks `home_cutoff_man(through_point) == 2`. No new test: the job test already includes play 102 mirrored (singles to left).
- **P3-2.** `read_contact`: a runner whose decision after leaving keeps him at his base stays tagging and looks again, as `fly_relook` does. The tie unit test is deferred (TASKS); the tagging-runner test covers the tie that leaves.
- **P3-3, P3-5.** Written in physics-spec §9.2 (uncertainties and range).
- **P3-4.** Removed.
