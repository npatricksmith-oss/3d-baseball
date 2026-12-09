# Review: a grounder slides before it rolls (skid to roll)

Reviewer: Opus 5.5, high effort. Independent: I wrote none of this change.
Branch `claude/project-thread-7gi6p8` at `468eac8`, from main `d3af1b0`. Brief: [REVIEW-skid-to-roll.md](REVIEW-skid-to-roll.md).

## Result

No P1. One P2 (the slide is much larger in games than the spec and note say, and its length depends on an unsourced friction value). Eight P3s. The physics is right. All 654 tests pass. The standard run gives the ledger's numbers to the last digit. The relay-tolerance change hides no fault. "Players do not foresee the slide" is a small, self-correcting error. I find it acceptable. But two throw reads still foresee the slide, so the spec sentence about it is not fully true (P3-1).

## Findings

### P2-1. The slide is much larger in games than the spec and note say, and an unsourced μ sets how long it lasts

The note (§12) and the brief say the slip is "up to 12 m/s for hard grounders" (from `skid_probe`, a grid of balls with 1,500 rpm topspin). I logged every world roll switch in 100 games (seeds 0–99; method in Verification):

| Batted balls, 5,811 roll switches | Value |
|---|---|
| Switches that slide (forward slip) | 63% |
| Forward slip of a sliding ball, median / 90th pct / max | 0.1 / 14.4 / 37.3 m/s |
| Slide time, 90th pct / max | 0.87 / 2.13 s |
| Speed lost in the slide (2/7 of slip), 90th pct / max | 4.1 / 10.7 m/s |
| Fair balls that switch within 20 m of home: forward slip median / 90th pct | 4.9 / 19.0 m/s (207 of 519 above 8 m/s) |
| Fair balls that switch 20–40 m out: 90th pct | 14.5 m/s (331 of 1,833 above 8 m/s) |

Balls set loose (`set_free`: throws on the ground, balls off a glove): 377 switches, 70% slide, slip median 1.3 m/s, 90th pct 10.7 m/s, max 31.5 m/s.

The end speed, v − (2/7)·slip, does not depend on μ. But the slide's length (slip / (3.5·μ·g)), and so where and when the ball reaches a fielder during it, does. μ (0.45 grass, 0.55 dirt) is a placeholder ("[E] all", spec §9.1 table). Before this change, μ acted only in the short bounce impulse. Now it controls up to 2 s of motion on many hard grounders. I did one search for a measured sliding friction of a ball on natural grass or infield dirt and found none (only tennis patents that give no values).

Requested: (a) In spec §9.2, give the in-game slip distribution, not "up to 12 m/s". (b) Say that the bounce μ is now also the sliding friction, and that it is unsourced. (c) In the note, add a one-line sensitivity check: the standard run or `kstate_roll` at μ ×0.7 and ×1.3. That shows the owner how much an unsourced value moves the result.

### P3-1. Two throw reads still foresee the slide

`receiver_read` (live.rs:8835) and `project_runner_throw` (live.rs:9085) carry a believed throw on past its landing with `batted_path_dt`, which now slides. The behaviour is defensible: the reader assumes the typical throw backspin (`THROW_SPIN_RPM`), which is the world throw's spin. So his slide is the true slide, and these reads agree with the `cut_table` throw times. But spec §9.2 says "a fielder's or runner's own prediction rolls the ball on at the speed he sees". Change that line to: batted and loose balls, not foreseen; a thrown ball's hop, foreseen with the typical throw spin. No other belief path uses the world's path with slides. `throw.rs:192` builds tables from world throws (intended), and `game.rs:30` is scorer evidence only.

### P3-2. Sideways slip dropped: how often, and what it would do

16% of batted roll switches (959 of 5,811) have more than 1 m/s of sideways slip, and 7% (418) more than 3 m/s (max 9.3 m/s). Under Coulomb friction the slip vector keeps its direction while it decays. So the along-path end speed is the same as the code gives (v − 2/7 of the along-path slip). What is lost: (a) a sideways velocity of 2/7 of the sideways slip (up to about 2.7 m/s), which is a grounder that bends; (b) a longer slide at lower along-path deceleration, about 0.3–0.4 m further along for slip 10 m/s with equal sideways and along parts. This omission was already there before the change, and the new code adds no bias of its own. Record the figures in the spec as a known gap.

### P3-3. No rolling resistance during the slide

The slide slows at μ·g only. μ_r (0.22–0.28) was set at M4 so that a ball with no slide rolls a believable distance (spec §9.1 note). If μ_r stands for the turf's resistance to a ball moving through it, it also acts during the slide. Then the slide decelerates at (μ + μ_r)·g. If μ_r stands for the part of the loss that the old model lacked, the slide now counts part of it twice. Either way, the error points the same way as the open gap (sim grounders reach the outfield too early), so nothing to change now. Add one sentence to the spec.

### P3-4. Over-spinning balls: dropped case is negligible

Only 3 of 5,811 batted switches carry more topspin than rolling needs by more than 1 m/s (max 1.35 m/s); none of the loose balls. If the code let them speed up, it would add at most 0.4 m/s once. No bias. Nothing to change.

### P3-5. Wall skip: rare, almost all foul balls

65 of 5,811 batted switches (1.1%) skip the slide because it would leave the field. Nearly all are foul balls heading for the stands (angle beyond ±45°). About 3 per 100 games are fair: one at 87 m, two near the wall at 1.6 m/s. A skipped slide falls back to the old roll, and `roll_from` then stops the ball at the wall. Nothing to change. In 100 games no slide brought a ball to a stop (backspin slip above 3.5·v), so the `t_s.min(sp/decel)` branch is never reached. If it is, it ends in a zero-speed roll, which `roll_from` handles (`normalized` of zero gives zero).

### P3-6. The client shows the slide as rolling

`timeline.rs:88` sends the slide as `BallMode::Rolling`. A client that spins a rolling ball to match its speed shows the ball spinning at the rolling rate for up to 2 s while it actually slides. This is visual only. A `Sliding` mode would need a schema change (laptop only). Add a TASKS line.

### P3-7. Tests: the slide of a loose ball is not exercised; one test reads the slide as the roll

- `loose_ball` now gives grounders the rolling spin. That is right for the fixtures, which stand for rolling grounders. But it means no `live.rs` test has a loose ball that slides, and 70% of loose balls slide in games. Suggest one test: a spinless loose ball in front of a fielder slides, and he still fields it with his track kept.
- `a_wrong_rolling_estimate_is_let_go_of_and_the_ball_kept` (live.rs ~17218) takes the first `Segment::Roll` as the roll's start. That is now the slide's start for hard balls, so its "half a second after the ball begins to roll" can fall inside the slide. It still passes, and the test still checks its gate. Update the comment.
- `a_sliding_ball_rolls_at_five_sevenths_of_its_speed` checks against the textbook result (not tautological). Its "already rolling → none" case also guards the sign of ω × (−r·ẑ): with a wrong sign, a rolling ball would show slip 2v and slide.

### P3-8. Stale lines next to the new paragraph (they were wrong before this change)

Spec §9.2 "Rolling mode" says the switch is at |c_n| < 0.25 m/s; the code's `ROLL_VZ` is 0.6 m/s. The same line says the roll has "slope components (the mound)"; `roll_from` has none, and the slide has none either. Fix the text, or add a TASKS line.

## Answers to the brief's questions

**1. Slide physics.** Right. Contact-point velocity v + ω × (−r·ẑ) is correct: for a ball moving +Y with rolling spin ω = ẑ × v / r = −(v/r)·x̂, the contact velocity is v − v = 0. Friction −μ·m·g·ŝ gives linear deceleration μ·g. Its torque, (−r·ẑ) × F, gives the contact point a further μ·g/k, so slip falls at (1 + 1/k)·μ·g. The end speed is v − slip/(1 + 1/k), 5/7 of v for a spinless ball. Using the bounce μ is consistent: a ball skimming on many tiny hops gets an average normal force of m·g, so the impulse friction of those hops adds up to the same Coulomb μ·g. One μ for both is the simplest model that agrees with itself. The value itself is unsourced (P2-1).

**2. Dropped cases.** Over-spin: 3 in 100 games above 1 m/s, so negligible (P3-4). Sideways: 16% above 1 m/s and 7% above 3 m/s. The along-path end speed is right; dropping it loses a bending grounder and a slightly longer slide. It was already dropped before (P3-2). Neither adds a new bias in the along-path speed.

**3. Fielders.** I measured the error directly (test probe; grounders at 33–43 m/s, −6° to +2°, spray −30° to +30°, 1,500 rpm topspin, 6 plays of draws each; all nine fielders' tracks, every frame; error of where he predicts the ball 0.5 s ahead, along its path; world with and without slide):

| Ball's state at the read | With slide: mean / RMS | No slide: mean / RMS |
|---|---|---|
| Before the roll switch | +0.07 / 0.39 m | +0.02 / 0.40 m |
| During the slide | **+0.25 / 0.44 m** (speed read +0.18 m/s fast) | — |
| First 1 s of the roll | −0.08 / 0.38 m | +0.03 / 0.35 m |
| Later | −0.05 / 0.39 m | +0.03 / 0.41 m |

No track was dropped. So during the slide a fielder believes the ball is a little faster than it is (0.25 m in 0.5 s, smaller than his read's own scatter). His looks partly learn the extra slowing, which the filter allows (`ROLL_SLOW_PRIOR` 0.6 m/s², against an extra 1.7 m/s² on grass and 3.2 m/s² on dirt). After the slide he keeps a little of that, so he is 0.05–0.08 m behind the ball for about a second. The error is on the safe side for a charging fielder (the ball is later than he thinks), so he does not overrun it. He arrives a moment early and waits. A real infielder or outfielder makes this kind of error: "the ball died on him" or "it skidded". A long-experienced fielder would carry an average slide in his prior, so the better belief later is a learned slide by his believed spin, once his belief about a loose ball's spin is right. The first build's problem shows that this belief is wrong today. The ledger's foresee / not-foresee difference (runs 3.23 → 3.28 [3.38 → 3.41]) is inside 300-game noise.
Others: `public_path` (who takes a loose ball) and `dive_pays`' knocked-down ball now also do not foresee the slide, which errs the same safe way. The runners' throw read foresees it (P3-1). I did not trace each runner decision on a batted ball separately.
Code that treats the first `Segment::Roll` as "the roll": in game code, none. `rolling_after` reports the slide as "seen rolling" (correct: the ball is on the ground), `t_end` and `end` use the last segment, and `ground_seen` uses the first Flight. In tests, one (P3-7).

**4. Wall and edges.** A wall skip is rare and safe (P3-5). A slide that crosses dirt to grass keeps the μ of where it started. The end speed does not depend on μ, so only the slide's timing changes, by at most 0.55/0.45 − 1 ≈ 22% of the slide time. The roll after the slide reads the surface where it starts. The mound slope is not modelled in either the slide or the roll (P3-8).

**5. Game numbers.** On the cloud machine I reproduced the ledger's "after" row exactly: runs 3.28 [3.41], K% 19.6 [19.4], BB% 11.8 [12.0], GB hit .251 [.252], LD hit .623 [.607]. All movements are within 300-game noise. The LD hit dip (.628 → .623) fits liners that land with backspin and slide, so outfielders reach them sooner. That agrees with the slip found at 20–60 m (P2-1). Nothing is left unexplained.

**6. Fixture and tolerance.** The tolerance hides no fault. I swept the relay table against the world's throw at 270–330 ft in 5 ft steps, 34–40 m/s (83 cases). Main: worst 0.088 s (325 ft, 37 m/s), mean 0.0199 s. Branch: worst 0.074 s (same case), mean 0.0195 s. At 300 ft/37 m/s: 0.034 → 0.054 s, because the step pattern moved; the world throw itself is 0.056 s slower there (4.340 → 4.396 s), and the table follows it. The `loose_ball` fixture is right for what it stands for (see P3-7 for the missing slide test).

**7. Invariants.** `skid` uses only arithmetic, `norm` (sqrt), `dot`, `cross` and `ceil`, with no direct transcendental call. It adds no RNG draw and no outcome roll. The new believed path uses only the agent's own estimate (no world state). The standard run reproduced the ledger to the digit.

## Verification

- `cargo test --workspace` on `468eac8` (cloud, Rust 1.99.1): 654 passed, 0 failed, 4 ignored.
- Standard run (`sim-cli games --n 300`, seeds 0 and 1000, built `--no-default-features`): equal to the ledger row.
- Game probe (local, not committed): a thread-local flag in `ground.rs` logs speed, along-path slip, sideways slip, slide time and wall skip at each world roll switch with slides on. The flag is set around the two world `batted_path` calls in `live.rs` (`new_sim`, `set_free`). An example ran 100 games (seeds 0–99).
- Belief probe (local test, not committed): a thread-local flag turns the world slide off for a side-by-side run (table under question 3).
- Relay sweep (local test, on `d3af1b0` and `468eac8`): question 6.
- One web search for a measured sliding μ of a ball on natural turf: nothing usable.

## Resolution

Author's thread, 2026-12-09.
- P2-1 fixed (docs): physics-spec §9.2 gives the in-game slip figures from this review, says the bounce μ is now also the sliding friction and is unsourced; first-to-third note §14 runs μ ×0.7 and ×1.3: every game measure within noise, a straight-in grounder ±0.04–0.06 s.
- P3-1 fixed: the spec says batted and loose balls' slides are not foreseen, a thrown ball's hop is (typical throw spin).
- P3-2, P3-3 fixed (docs): both written in the spec as known gaps.
- P3-4, P3-5: nothing to change, as the review says.
- P3-6 deferred (TASKS, review findings): needs a schema change on the laptop.
- P3-7: the stale comment fixed; the sliding-loose-ball test deferred (TASKS).
- P3-8 fixed: the "Rolling mode" line now matches the code (ROLL_VZ 0.6 m/s, no slope).
The code changed only in one test comment, so no re-run and no re-review.
