# Review: runners lead, shuffle and react on every pitch (work/runner-every-pitch)

Reviewer: Opus 5.5, high effort. I wrote none of this change. Range: `git log --first-parent main..607e6f2` (spec 7211d82; code 22f7f2b, b733008, 0142e79; ledger and TASKS 3434f7c; diagnostics 46a88d9; bb_ffi test 36f3d9b). Files: `bb_agents/src/running.rs`, `bb_game/src/{game,live,timeline}.rs`, `bb_ffi/src/lib.rs`, `client/.../BbDirector.{h,cpp}`, agent-models §6.1 and §6.3, the ledger row.

**Summary.** The main point holds. On every pitch, a runner's motion up to contact is a function of the time since release and the state before the pitch. It is the same knot for knot whether the ball is hit or missed, and the live play takes him over at contact with no jump in place or speed, on all three bases and at 0, 1 and 2 out. The worker's explanation of the drop in runs is right: putting the old two-out contact state back on the new code restores most of it. I found no P1. There are three P2s:

1. The lead is chosen twice, by two different routines. That is a causality break in waiting: it fires as soon as runners get their own speeds.
2. The client makes a runner jog to a base awarded on a walk or a hit batter while sidestepping and facing the plate.
3. The lead sizes need the owner's ruling. They are 1.5 m bigger than tracking, and on every take the runner ends about 8 m off first.

## Findings

### P2-1. The lead is chosen in two places, from different inputs; once runners have their own speeds the lead depends on whether the ball is hit

`game.rs:347` chooses each runner's lead for the pitch's standing position and for the take track, with every runner at the league's speed (`|_| LEAGUE_TOP_SPEED_MPS`). On contact, `live.rs` `start_runners` (≈ line 9623) chooses it again. It reads each runner's speed from `RunnerIn.speed` and the rules state after `BatContact` has been stepped (`game.rs` calls `simulate_live` after stepping the contact fact). Today both routines give the same answer only because `game.rs:409–412` hard-codes `speed: 8.2` for every `RunnerIn`, and `BatContact` changes none of the fields `lead_sizes` reads. This is the "knows the future" bug from saved plays 78 and 94 in waiting: the per-player speed that the spec names as the seam ("the speed and the hold are the seams for per-player values") switches it on.

- *Evidence.* A probe build of 607e6f2 with base runners' `RunnerIn.speed` set to 7.4 m/s (`RV_SLOW`; slow under `SLOW_RUNNER_MPS`) ran the branch's own causality comparison: the same pitch played as hit and as missed. **10 of the 13** runners' knots before contact differ. On 77 hit pitches the track's first knot is not the runner's standing position, so the client would show a 1 m teleport at his first shuffle step. Without the change: 40 of 40 runners identical, and 0 mismatches.
- *Fix.* Choose once. `game.rs` already holds `leads`: hand them to the live play (e.g. `LiveInput.runner_start.sizes = Some(leads)`, or a `leads` field) and drop the second `lead_sizes` call in `start_runners`. Choose `game.rs`'s speed from the same source the `RunnerIn` will use. Add a test that the leads the live play starts from are the ones the game chose before the pitch.

### P2-2. Client: on a walk or a hit batter, the forced runner jogs to his base sidestepping and facing the plate

`BbDirector.cpp` (Tick, ≈ line 4655) sets `In.bLeading = runner && (!bHitBall || PlayTime < contact_s)`. On a pitch with no contact this is true for the whole clip, including the presentation jog to an awarded base that `timeline.rs` adds after the call at `JOG_MPS` = 6 m/s. In `PoseFigure`, `bLeading` makes `bShuffle` true, sets `WantYaw = YawToPlate`, and picks the gait from the step clips by the move's direction relative to the plate (≈ lines 3150–3165 and 3796–3801). So the runner forced from first covers 27 m to second at jogging speed in a back-step or side-step clip, still facing home. The same applies on a hit batter, and on a foul tip the opposite happens: `contact_s ≥ 0` clears `bLeading` at the tip, and the walk back to his lead turns to face the path.

- *Evidence.* Code reading only. **I did not render frames**: no client is built in this worktree, and a fresh bb_ffi plus Unreal build was not worth the laptop time against the code path, which is unambiguous. The fix worker should confirm with frames of a walk with a runner on first.
- *Fix.* End `bLeading` when the runner's take track ends (at the call, or at `t_call + AWARD_REACTION_S` for an awarded runner), or pass a per-runner end of lead in the timeline. Treat a foul tip like a take.

### P2-3 (owner question). The leads are bigger than tracking data, and every take leaves the runner about 8 m off first

The normal primary leads (4.8, 5.8 and 3.8 m) were chosen so the shuffle lands on the Q27 contact fit. The spec states that they are about 1.5 m bigger than 2015 tracking: a 3.1 m primary lead, and 3.5–4.1 m at release. The sim's lead at release is 4.8 + 0.59 = 5.4 m off first. The new take reaction makes the gap visible on every pitch. In 8 probe games the runner on every pitch not hit ended **3.1–3.4 m past his primary lead** before walking back: about 8.1 m (27 ft) off first and 7.1 m off third. The shuffle peaks at 3 m/s as the pitch reaches the plate and he runs on for 0.2 s before braking. The coaching sources the spec cites have him land his second step, balanced, as the pitch crosses. Q27 was an owner ruling, and these values exist to keep the advancement fit. Setting a measurable distance away from its measured value to hit a playability rate is the kind of fudge PLAN §13 rules out. So this is the owner's call, not a reviewer's or worker's. Suggested wording for the Coordinator: *"Runners now take a lead and shuffle on every pitch. Their leads are about 5 ft bigger than major-league tracking, and on a pitch that is taken the runner on first drifts about 27 ft off the bag before walking back. Shrinking them to the measured size costs some extra bases that are already short of MLB from second (56% vs 62% second to home on a single). Options: keep them; shrink them to the tracking figures and look for the advancement shortfall in the runner's read and the throws; or shrink only the take overshoot (he stops his shuffle as the pitch arrives). Recommendation: shrink to the tracking figures."*

### P3-1. Walks and takes with runners on run longer in the viewer

`timeline.rs` sets `t_end` to the latest knot of any track, and the walk jog starts at `max(t_end + 0.4, t_call + AWARD_REACTION_S)`. A runner who is not forced walks back to his lead after a walk, and that walk-back now sets `t_end`. So the batter and the forced runners wait for it. Probe, 8 games: on walks with runners on, the batter's first move comes **1.73 s** after the call on average (max 2.68 s). Before, it was `AWARD_REACTION_S` = 0.4 s. A take with runners on now lasts 2.58 s past the pitch's end on average. Fix: compute `t_after` from the play's own end, not from the take tracks.

### P3-2. A runner holding partway creeps out in surges, one per look

Play 100 (seed 58186), the runner on first, knots from the probe: he speeds up to 5.4 m/s, brakes to 1.1, speeds up to 3.9, brakes to 1.3, stops dead from 4.16 to 4.36 s, then goes on again: one pulse per 0.5 s relook, as each look moves the hold farther (`fly_relook` now calls `set_catch_hold` at every look while in doubt). His end point (17.7 m off first) matches the owner's ask and is back in time on the catch. The stop–start may read as stutter steps on screen; worth a look in the client when P2-2 is fixed. A possible remedy: aim each look's hold as a moving target without braking to the old one first.

### P3-3. The ledger's cause leaves out the partway rule's effect with 0–1 out

The row says that with 0–1 out "the contact state is nearly the old one", and it puts the movement on the two-out start. With the old partway rule restored on the new code (`RV_OLD_PARTWAY`, 300 games, seed 0), first to third on a single with 0/1 out is 22%/28%, against 26%/33% on the branch. The new hold adds 4–5 points there, and overall first to third would be 30.0% rather than 32.3%. Runs are unchanged (4.24 [4.24] against 4.23 [4.24]). Add that line to the row's cause.

### P3-4. Tests and figures

- `live.rs` `runner_leads_off_and_goes_halfway_on_a_fly`: the name and lead comment still say "halfway", but it now allows up to 4.5 m short of second (0.84 of the way).
- `live.rs` ≈ line 16976 asserts `4.8 + 0.5·3.0·1.04 + 0.5·3.0`, which restates the constants. It is a fixture check, not evidence; fine to keep, but not as a test of the lead.
- `tag_is_hopeless` changes the path from second (a runner sure of a catch whose tag-up to third he judges hopeless now goes partway). The tag-advance rate from second, which the 2026-11-19 cut-offs were fitted to (MLB 30%, 37% with none out), was not re-measured. It should be little moved, since a hopeless tag rarely gained the base, but it is a fitted figure.

### P3-5. The commit time comes from the client's drawn delivery

`PITCHER_COMMIT_S` = 0.84 s is the leg-lift key in `BbPose.cpp` (−0.84 s). D4 has animation follow the sim, not the reverse. Today the two agree. When A7 (windup and stretch) changes the delivery, the sim's value must lead. Note the dependency at both places (a comment at the `BbPose` key naming `ShuffleParams::commit_s`).

## Answers to the brief's questions

1. **Causality.** The inputs to the lead choice are the outs, bases, inning and score before the pitch, the first baseman's alignment for this batter and base-out state (`home_positions_for`, what the runner can see), and his speed. Nothing known only later goes in. The shuffle is `ShuffleParams::at(t)`, time since release alone. The take reaction starts at `t_plate` (or the tip) plus 0.2 s, after the fact it reacts to. Neither the swing decision, nor `contact_s`, nor the outcome feeds anything before contact. The exception is the latent case in P2-1. The test does vary the outcome (swing-miss ×1000 from that pitch on, so the ball is missed) while holding everything before contact fixed, and compares knots exactly. On the old code it would fail only through its `checked >= 3` guard, since the old runner tracks began at 0.0 and the filter selects none. But the comparison itself does catch a lead that depends on the live play: my slow-runner probe broke it (P2-1).
2. **Agents and world.** `choose_lead` is a rule over a plain `LeadSituation`, with no draw. `tag_is_hopeless` uses the runner's own catch reads (`paths`, from his noisy look), his own legs, a *typical* transfer and throw, and `cut_seen`. It is his estimate, not the fielders' true arms. No new randomness, so no new `Purpose` is needed. `m::hypot`, `phi` and `m::erf` are used; no `HashMap`; no outcome rolls. Invariants 1–3 and 5 hold.
3. **The handover.** It is continuous. In 8 probe games, by base and outs (n from 6 to 66 a cell), the largest speed change across contact was 0.029 m/s, the position gap 0, and the top speed within 0.2 s of contact 3.00 m/s. That includes two out, where the break starts 0.25 s after contact. Every pitch not hit carries the shuffle, the stop and the return (789 runner tracks, all back at their lead unless awarded, top speed 3.00 m/s). The runner from third stays exactly 0.6 m foul up to contact (42 tracks) and never exceeds 3.0 m/s. Play 78 (two out, runner on third): 0 to 3.3 m/s by release + 0.4 s, foul side. Client frames were not rendered (see P2-2).
4. **The numbers.** The ledger reproduces exactly: 4.23 [4.24]. With the old two-out contact state (+1.5 m, 5 m/s) restored on the new code: **4.29 [4.33]**. Two-out first to third goes back from 36% to 49% (the old figure was 50%), second to home from 76% to 80% (old 79%), first to home on a double from 88% to 94%. So the worker's cause is right for most of the drop (0.06 [0.09] of 0.11 [0.10]). The rest is within the ~0.05 run-to-run noise; the partway rule moves runs by 0.01 [0.00]. Double plays, 12.6% → 13.0%: about 18 plays on n ≈ 4,465, with a binomial σ of about 22. Within noise, as claimed. The direction is if anything unexpected, since unheld runners on first now lead 0.6 m more. Lead sizes: see P2-3. It should be an owner question.
5. **The partway rule.** The hold comes from the runner's own reads: for each of his eight plausible catch paths, its time and point, his own legs from his current signed speed, a typical appeal throw, and his caution. It is worked out again at each 0.5 s look, capped at `HOLD_SHORT_M` short of the next base. The existing unit test covers both cases: a deep read (−50, 110) holds beyond the old cap and within the cap, and a shallow one (−15, 45) holds between 1 m off the bag and the lab lead. In play 100 the runner reaches 17.7 m off first and is back in time on the catch. Doubled-off and thrown-out-after-catch outs: 0.150 against 0.145 a team-game with the old rule (noise). The surging gait: P3-2.
6. **Spec, parameters, tests, ledger.** Spec §6.1 and §6.3 match the code for every value I checked (`PRIMARY_LEAD_M`, `BIG_LEAD_EXTRA_M`, `CLOSE_LEAD_SHORT_M`, `HELD_WITHIN_M`, `LATE_INNING`, `SLOW_RUNNER_MPS`, `STRONG_HOLD`, `ShuffleParams` defaults, 1.56 m by 0.40 s, the 6.51/7.51/5.51 m contact positions against the Q27 fit, `HOLD_SHORT_M`, `TAG_HOPELESS_P`, third base excluded from the hopeless rule). All are named [E] parameters, with sources or marked unsourced. The tests are mostly independent: the causality comparison, the shuffle's physical bounds, and the two-out timing (2.752 s, from the closed form of the run). Exceptions are in P3-4. The ledger figures are right; the cause is incomplete (P3-3).

## Verification

All runs on a probe copy of 607e6f2 (`git archive`) in `sim/target/review-probes/src`, built into `sim/target/review-probes/target` through the job queue (jobs 659–663). Environment toggles were added only in the probe copy (`live.rs` `rv_flag`):
- `RV_OLD_TWO_OUT`: two-out runners start the live play at the old `lead_s + 1.5` m and 5 m/s.
- `RV_OLD_PARTWAY`: the old far cap `lead_s + 5` m (≤ 0.6 of the way), no hopeless-tag rule, no re-hold at each look.
- `RV_SLOW`: base runners' `RunnerIn.speed` = 7.4 m/s.

Outputs are in `sim/target/review-probes/out/`.

| Run | Seed 0 | Seed 1000 |
|---|---|---|
| Branch (`sim-cli games --n 300`) | 4.23 runs, K 21.9, BB 8.1, reached on BIP 33.5% | 4.24, 22.0, 8.1, 34.0% |
| Old two-out contact state | 4.29, 21.9, 8.2, 33.7% | 4.33, 21.9, 8.2, 34.0% |
| Old partway rule | 4.24, 22.0, 8.1, 33.6% | 4.24, 21.9, 8.1, 34.1% |

`runner_rates 300 0`, by outs 0/1/2:

| | First to third on a single | Second to home on a single |
|---|---|---|
| Branch | 26/33/36% | 44/44/76% |
| Old two-out start | 26/34/49% | 44/45/80% |
| Old partway | 22/28/38% | 41/41/76% |

Outs after a catch: 0.150 / 0.157 / 0.145 a team-game.

`rv_probe 8 0` (an example written for this review):
- Handover table as in answer 3.
- Third-base runner foul 0.600 m, top speed 3.00 m/s.
- 789 non-contact runner tracks: 3.11–3.44 m past the lead, all back.
- Takes with runners on: clip +2.58 s past the pitch's end.
- Walks: batter's first move 1.73 s after the call.
- Matched hit/miss: 40 runners, 0 differing.

`RV_SLOW=1 rv_probe 3 0`: 13 matched runners, 10 differing; 77 hit-pitch tracks whose first knot is not the standing position.

`runner_lead_probe 58186 78 94 100` and `rv_trace 58186 100` give the play 78 and play 100 traces quoted above.

Not done:
- No client frames (P2-2).
- No `dp_probe` rerun: it is single-threaded at about 25 min, and the binomial argument suffices.
- No full `cargo test --workspace` (the worker's job 648 ran it after the last merge, and I changed no source).

The probe copy and its target are left in the gitignored `sim/target/review-probes/` for the fix worker.

## Resolution

Fixed on `work/runner-every-pitch` (after merging main 1b09f1a; conflicts in `BbDirector.cpp` and `TASKS.md` kept both sides):

- **P2-1 fixed.** `game.rs` chooses each lead once, before the pitch, and hands it to the live play (`RunnerStartParams::sizes`); the second `lead_sizes` call in `start_runners` is no longer reached from a game. One function (`runner_speed_mps`, replaceable with `Game::with_runner_speed`) feeds both the lead choice and `RunnerIn.speed`. Tests: the hit-versus-missed comparison now also runs with every runner at 7.4 m/s (your `RV_SLOW` case) and checks the first knot is where he stood; `the_live_play_starts_runners_from_the_leads_it_is_handed` in `live.rs`. With equal speeds the games are unchanged.
- **P2-2 fixed.** The client ends a runner's lead when his take ends: an awarded runner (one who ends the clip more than 10 m from where he stood) at the moment his shuffle has stopped, every other runner never (he walks back facing the plate). A foul tip is a take. Frames looked at: a walk with a runner on first (seed 4 play 146: shuffle, stop, he turns and jogs to second facing his path) and a take with runners on first and second (seed 1 play 108: shuffle, stop, walk back facing the plate). Added `-BbCamAt=x/y/z -BbCamLook=x/y/z` (a fixed camera) for the look. No foul-tip play was rendered; it takes the same path as a take.
- **P2-3 left for the owner (Q80).** The lead sizes are unchanged.
- **P3-1 fixed.** The jog of the batter and forced runners starts from the pitch's own end; test `a_walk_with_runners_on_is_not_held_up_by_the_unforced_runners_walk_back` (fails on the old code at 3.2 s against 0.65 s). An awarded runner's jog also never starts before his own take has stopped.
- **P3-2 fixed.** A runner holding partway moves his target from the old hold to the new over one look interval and creeps out at no more than `HOLD_CREEP_MPS` = 3.0 m/s [E] (the shuffle's speed). Play 100's runner now goes out at a steady 3 m/s and eases to a stop; frames show a steady trot. Test `a_runner_holding_partway_on_a_fly_moves_without_stop_and_go` fails with the cap raised. This is a small behaviour change (he reaches a far hold later); ledger row updated, runs 4.24 [4.24].
- **P3-3 fixed:** the ledger row's cause now includes the partway rule's 0–1-out effect.
- **P3-4 fixed:** test renamed `runner_leads_off_and_holds_partway_on_a_fly` with its comment; the lead fixture check says what it is. Tag advance from second re-measured with a new probe (`tag_from_second`, seeds 0–299 and 1000–1299): 22.4% none out, 16.2% one out, 18.5% both, against the 2026-11-19 fit 16.7 / 10.5 / 12.8 (MLB 37.3 / 25.9 / 30.2): moved toward MLB, not attributed to one change (the probe is new). Not a regression.
- **P3-5 fixed:** comments at `ShuffleParams::commit_s` and at the `BbPose.cpp` leg-lift key name the dependency (the sim leads). Spec text now says `bb_game::timeline` for the causality tests.

Verification: `cargo test --workspace` passes; the client builds and `-BbSavedPlayCheckFile` opens a recorded walk; the standard run is in the ledger row. `dp_probe` was not rerun (nothing here touches double plays).
