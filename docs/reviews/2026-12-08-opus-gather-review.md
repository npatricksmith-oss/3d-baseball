# Review: outfielder gathers a slow ball; runners drawn on a curve round a base

Reviewer: Opus 5.5, high effort, cloud thread "Review outfielder gather in the corner". I wrote none of this change.
Branch `claude/project-thread-g6pnrh`: gather at `38d9fd4`, runner curve at `0b79b09` (`7f8b1d3` + spec/ledger).
Brief: `REVIEW-gather.md` (questions 1-6).

## Result first

- **The gather helps on the plays it was built for, but its "take it only when slow" rule makes some outfielders run past a ball or circle it.** In 600 games, 36 outfield pickups come more than 1 s later than without the gather (up to 2.7 s), and 86 come more than 0.5 s later. MLB video shows 0.3-0.7 s. Three causes, all fixable (P1-1). Fix before merge.
- **The +2 points for the runner from first is real and does not come from these faults.** On 346 doubles with only a runner on first and the same batted ball in both builds, he scores 27.5% → 29.8% (12 plays gained, 4 lost). None of the 12 gains come from the long delays.
- **Runners on the curve build:** the curve is drawn, and it changes no game result in 600 games. But it is not the path a runner can run at his speed (it turns 2-4 times harder than his legs allow), and it is not drawn in the most common rounding: a runner who rounds his goal base and decides there (P2-2, P2-3).
- Tests: 649 pass on `38d9fd4` and 650 on `0b79b09`, 0 fail. Standard run on `38d9fd4`: runs 3.46 [3.54], same as the author's.

## P1

### P1-1. The take-hold makes outfielders overrun or circle a ball (1.0-2.7 s lost)

`try_captures` holds the take while `gather_away == Some(true)` and the fielder's motion against the ball is more than 2 m/s. The latch is set the first tick the ball is within 3 m. Three ways it goes wrong, found by matching plays with the same batted ball and base-out state in both builds (seeds 0-599, 46,544 matched balls in play; probe described under Verification):

1. **A single that dies in front of a charging outfielder.** The ball rolls at him (no gather: within 45° of straight at him). It stops (under 0.5 m/s) when he is 1-3 m from it, running in at 6-8 m/s. "At rest" latches the hold. He cannot brake to 2 m/s in that distance (from 7.8 m/s he needs about 6 m at `BRAKE`), so he runs over the ball, 2-4 m past it, turns and comes back. Seed 122 play 86 (left fielder, 7.8 m/s at 1.3 m, secure 5.2 → 7.9 s); seed 70 play 81 (right fielder, 6.8 m/s at 2.7 m, runs over it at 4.4 m/s, about 1.4 s lost). A real outfielder charging a dying single scoops it on the run. Of the 36 pickups more than 1 s late, 28 begin with the ball at rest.
2. **A ball rolling away beside a man who runs across it.** The hold measures the whole velocity difference, so a fielder crossing the ball's line counts as "too fast" even when he is level with it. Seed 13 play 287: left fielder 0.6 m from a ball rolling toward the corner at 5 m/s, he moves across it at 3.7 m/s; held; he must turn and match the ball's speed and direction; secured 2.2 s later, double becomes triple.
3. **Circling a ball at rest under the speed cap.** On a rounding approach, `fielder_step` steers at a point behind the ball, and `gather_step` holds his speed to the cap (2.8 m/s at 1.6 m). He circles the ball at a constant 1.6 m for about 1 s. Seed 184 play 121 (right fielder after a muff; old 5.58 s, new 7.70 s).

Also, a gathering outfielder now loses some short-outfield singles to an infielder: 7 matched plays (for example seeds 231/197, 381/174, 416/218) where the ball 40-65 m out was secured by the third baseman, shortstop, first baseman or pitcher 0.15-1.0 s later than the outfielder had taken it.

Suggested fix (author's choice):
- Decide "away or at rest" from how the ball was moving before it came near, not at the moment it stops: a ball that came at him and died in front of him is a ball he charged.
- Hold the take only if he can still brake to the gather speed in the distance left (v² − (`GATHER_MPS` + tol)² ≤ 2·`BRAKE`·(d − `REACH`) at the latch). If he cannot, he takes it on the run.
- Measure the hold against his closing speed along the ball's motion, not the full velocity difference.
- Turn the rounding off (or go straight at the ball) while the gather cap binds.
- Add a test of a dying single charged by an outfielder and a frozen play of seed 13 play 287: with the gather, the take is no more than about 0.7 s after the no-gather take (the MLB video bound the corner test already uses).

## P2

### P2-1. The test covers only the plays that work

`an_outfielder_gathers_a_ball_rolling_into_the_corner` checks five left-field-line balls. It is a fair old-versus-new test, but nothing checks the plays above. See the test suggestion in P1-1.

### P2-2. The drawn runner curve turns harder than a runner can

`round_curve` uses the 3.2 m radius of the speed fit as a drawn shape. On it the body turns at about 13-27 m/s² sideways (start of the swing-out at 8 m/s: curvature 0.40/m, about 26 m/s²; arc entry about 17 m/s²; at the bag about 9 m/s²). The runner's own limit is `RUNNER_A_LAT` = 7 m/s². On the arc he also moves about 11% faster than his legs' speed (5.03 m of arc for 4.53 m of path coordinate). `runner_pos` is the world's runner, not only a picture (tags, fielders' views and the track use it), so this goes against "physics is authoritative": the drawing should follow a path his legs can run. The drawn way is about 0.8 m longer per base, not 0.5 m (swing-outs included).

Suggested fix: make the curve his real path. Take its shape from the turn law (radius v²/`RUNNER_A_LAT` at his speed through the bag, swing-out where his speed allows it), charge its length to his path coordinate, and refit the one free value to Statcast's home-to-third 7.41 s as before. A published model for the shape: Carozza, Johnson & Morgan, "Baserunner's optimal path", *Mathematical Intelligencer* 32 (2010), a constant-acceleration model whose best path swings far out (reported at about 18.5 ft over the full circuit; I could not open the paper, [Williams College PDF](https://web.williams.edu/Mathematics/fmorgan/Baserunner.pdf) returned 403; seen only in summaries such as [Live Science](https://www.livescience.com/9928-baseball-science-perfect-baserunning-path-revealed.html)). It is a model, not a measure of MLB runners.

### P2-3. The most common rounding is not drawn

The speed cap at a bag applies when the base is his goal and he rounds it to decide there (`rounds` in `move_runners`: `nb == goal && ball_out && …`). The drawn curve needs `goal > k`. So a runner from first on a single to the outfield, who rounds second and decides there, is drawn straight into the bag. If he then goes on, the curve fades in after the bag only. This is the case the owner asked about. Fix: draw the curve whenever the speed cap applies, not only when his goal is past the base.

### P2-4. The gather's remaining gap: the run, or no hustle? (answer to question 3, see below)

Not a code fault. Before more fielder changes, time the pickups on the runner-on-first clips.

## P3

- **P3-1. Runners breaking from a lead drift sideways.** A runner leading off first, second or third is within 6 m past the bag at contact, with his goal ahead, so `wide` ramps up and he is drawn on the after-bag part of the curve: a sideways bump of up to about 0.4 m toward the outfield (at third, toward foul ground, on top of the foul-side lead) in the first half second. Draw the curve only for a runner who came to the bag from before it.
- **P3-2. Sideways drift when his goal changes near a bag.** `WIDE_RATE` 2/s moves the drawn runner up to about 1.9 m/s sideways when he turns back on a curve or decides to go on at the bag. Not a jump, but a slide a runner does not make. Acceptable for now.
- **P3-3. No range limit on the gather's true-ball read.** `gathers()` reads the true ball at any distance. The cap binds only within about 7.5 m at 8 m/s (plus the ball's speed away), comparable to the 5 m of `replan_chasers`, so it does no harm now. A range limit in code would make the intent clear.
- **P3-4. Four of 16 paired runner-from-first changes go the wrong way** (seeds 50/164, 146/87, 152/237, 566/16: the pickup was later but the runner did not score). Not traced.
- **P3-5. MLB clip sample.** Two of the 12 clips (3 and 13) are missed dives, a different play from a gather. Without them the MLB-minus-sim gap is median +0.38 s, mean +0.57 s (n = 10), spread −0.5 to +1.8 s.

## Answers to the brief's questions

**1. True ball, and lost balls.** Reading the true ball at short range for a body limit (how fast a man can glove a ball) is acceptable, as in `replan_chasers`; invariant 2 is about `bb_agents`. But yes, a gathering fielder now loses balls: the overruns, crossings and circling of P1-1 (36 pickups over 1 s late in 600 games), and 7 short-outfield singles that an infielder or pitcher picks up instead, later. In 13 of 956 hold episodes the ball moved toward him while the latch still held him back (the latch is cleared only when the ball comes within 45° of straight at him; these came at him more obliquely); I did not trace these.

**2. Thresholds.** The 0.5 m/s "at rest" test with the latch is the main fault (P1-1, case 1). The 45° charge rule hands such a ball over from "charge" to "gather" at the moment it stops. The 3 m latch with the whole velocity difference causes case 2. The 5 m/s ball limit causes no problem I found: the cap adds the ball's speed away from him, so a ball that slows under 5 m/s near him does not make him brake hard. A ball does not speed up off the wall (it stops dead there, physics-spec §9.5).

**3. Measurement and the remaining gap.** The measurement is sound. Paired (same batted ball, same bases and outs, both builds): 346 doubles with only a runner on first, scoring 27.5% → 29.8%, 12 gained against 4 lost (sign test p about 0.08); about +2.3 points with a standard error of about 1.2. None of the 12 gains is a long-delay play. The paired pickup delay on these doubles is small (median 0.05 s); on corner doubles 0.15 s, as the author found. On the remaining gap: in the three clips where the MLB fielder runs to the ball (c0, c7, c15), he arrives near it at 5.8-6.2 s, against the sim's take at about 5.1 s. So there the run is about 0.7-1.0 s and the gather 0.3-0.7 s of a 1.1-1.8 s gap. But clips 12 and 14 (32 and 28 m runs) show no gap at all. A mix of all-out and easy runs fits the "bases empty, no hustle" reading better than a fielder who is always slow. Next step: time the pickups on the runner-on-first clips (180 found). They lean toward plays where the runner scored, so their pickups are an upper bound; if even they match the sim, the gap is hustle and the sim's all-out run is right for this play.

**4. Rates the standard run hides.** Not paired (all 600 games): singles .2179 → .2171, doubles .0359 → .0360, triples .0013 → .0015 per ball in play (by the farthest base the batter touched); runs 3,876 → 3,873. Paired: 122 of 46,544 balls change result; 25 singles become doubles, 15 doubles become triples, 6 triples become doubles, 6 doubles become singles; runs +17, outs −10. Infield hits: the gather is outfield-only, but 7 short-outfield singles are now taken by an infielder or the pitcher (P1-1). Throw choices were not measured one by one; the team-mate changes above imply some different throws.

**5. Invariants.** Determinism: only `bb_math::m` (cos, hypot, sqrt), no maps, no new draws; the switch is a test-only thread-local. My standard run on `38d9fd4` gives the author's figures exactly (3.46 [3.54]), and the curve build gives the same 600 games, ball for ball, as the gather build. Isolation tests pass. No outcome rolls: the hold is a body limit on the take, not a chance.

**6. The curve.** The blend cannot jump the runner (at most about 1.9 m/s sideways, P3-2), but it does drift runners breaking from a lead (P3-1). Tags: in 600 games every ball in play has the same result, same securing fielder, same times, with and without the curve, so no tag play changed there (tags on a runner rounding a bag are rare). Charge the drawn length in time: yes, and make the drawn curve one his legs can run (P2-2). Also draw it for a runner rounding his goal (P2-3).

**Do runners round the bases (owner's question)?** On `38d9fd4` and main: no. The runner moves on the straight lines between the bags; "rounding" is only a slow-down to 4.7 m/s at the bag (fitted to Statcast's home-to-third time). On `0b79b09`: a runner going on past a base is drawn on a curve that swings out about 0.9 m and crosses the bag, with the same times. Not yet drawn for a runner who rounds his goal base and decides there, and the curve is tighter than a runner can turn (P2-2, P2-3).

## Verification

- Full tests, release, `38d9fd4`: 649 passed, 0 failed, 4 ignored (`cargo test --workspace --release --no-fail-fast`). `0b79b09`: 650 passed, 0 failed, 4 ignored.
- Standard run `38d9fd4` (`sim-cli games --n 300`, seeds 0 and 1000, no Rerun): runs 3.46 [3.54]; GB .251 [.253], LD .628 [.611], FB .079 [.083]; no rules warnings. Same as the ledger row.
- Probe (reviewer's copy of `38d9fd4`, not committed): an env switch `BB_NO_GATHER` for non-test builds, a log line each tick the take-hold blocks a capture, a per-tick trace of outfield chasers, and an example printing each ball in play (batted ball, bases, outs, farthest base, first secure, runs, outs). Seeds 0-599 run with and without the gather; plays matched on seed, play, batted ball, bases and outs (46,544). Traces read for seeds 122/86, 70/81, 13/287, 184/121 (both builds). The curve patch `7f8b1d3` applied on the same copy: all 48,055 ball-in-play lines identical to the gather build.
- The drawn curve's sideways acceleration and length: computed from `round_curve` with the braking speed law (8.2 m/s top, 4.7 m/s at the bag).

## Resolution

Author, 2026-12-08 (branch `claude/project-thread-g6pnrh`; owner chose to merge the fixed gather).

- **P1-1 fixed** (`0c0545a`): the hold is decided when the ball first comes within 3 m and applies only if he was already gathering it (a ball he charged and that died in front of him is taken on the run, and the speed cap is off), the ball is moving away or at rest, and he can still brake to the gather in the way left; it is measured by his speed onto the ball along its line of motion (`gather_closing`), so crossing a ball level with it is not held; while gathering he goes straight at the ball, not round it; the true-ball read has a 10 m range (P3-3). Paired against main (seeds 0-599, same seed, play and batted ball, 30,355 balls in play, `examples/secure_all`): pickups more than 1 s late 36 → 1 (seed 272 play 339, a second baseman's play, not a gather), more than 0.5 s late 8. Effect now small: corner pickups 5.10 → 5.17 s, runner from first 27.5 → 28.6%. The 7 short singles taken by an infielder: 3 left in the pairing (not traced).
- **P2-1 fixed:** the corner test now runs 125 left-field balls (line to gap, short charged singles to deep corner balls): each taken by the same man as without the gather and no more than 0.7 s later, and at least two gathered. The frozen plays of seeds 122/86, 70/81, 13/287, 184/121 were not added: pairing all 600 games is the stronger check.
- **P2-2, P2-3, P3-1, P3-2 (drawn curve):** the curve commits are reverted on this branch (`4e95281`, `33aa035`). It will be rebuilt as the path the runner runs, with its length charged and the times refitted to Statcast, drawn also when he rounds his goal base (note §7).
- **P2-4, P3-5:** next step, time the runner-on-first clips (note §7). P3-4 not traced.
