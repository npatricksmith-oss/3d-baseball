# Review: the camera stays on a home run ball past the wall (`work/home-run-linger`, `847a395..HEAD`)

Reviewer: Sonnet 5.5, medium effort. I wrote none of this and edited nothing but this file.

**Verdict:** no P1. The sim part cannot change a game: I checked the mechanism and ran a recording-on versus recording-off comparison of my own. There are no P2 bugs. One P2 is about the evidence: the 600-digest check cannot see this change at all. Several P3s cover wrong text, a fragile test and client edges. I did not build or run the client, so the client findings are from reading the code.

## Findings

### P2-1. The "600 identical digests" evidence cannot see this change (ledger wording, missing test)

`bb_game --example digest_sets` calls `simulate_game(seed)`, which is `simulate_game_with(seed, false)`. The new code runs only under `inp.record`, which that example never sets. So the ledger line's number holds whether or not the change leaks into the game. It does not show that recording leaves the game alone.

The claim is true; the mechanism check below and my own run confirm it. But the ledger row ("Event-log digests identical for all 600 games…") reads as proof when it is not. Either:

- say in the row that the digests are recording-off and the argument is the mechanism, or
- add a test that a recorded game and an unrecorded one have the same digest over a few dozen seeds (`simulate_game_with(seed, true)` against `false`; data-formats §5.5 already promises it). No such test targets this change, and it would keep every later change to the recorded path honest.

### P3-1. Foul balls over the fence get the extra flight too; the docs say home run only

`live.rs` sets `out.beyond` whenever a path ends `OverFence` over a `Fence` piece, with no check that the ball is a home run. In 200 recorded games, 359 plays had a `beyond` segment: 334 home runs (BallDead reason 2) and 25 uncaught foul balls over the fence near the poles (reason 4; they start about 1.26 m up and land 1–2 m further out). Each of those 25 got an extra segment and a `duration_s` up to about 0.1 s longer. I saw no ground-rule double, bounce-over or throw over the fence in those 200 seeds. The check is on the piece kind, so those would get the segment too if they ended over a `Fence` piece.

The client stops following at `dead_s` for reason 4 and hides the ball (`bBallDead`), so nothing wrong shows. The text is untrue, though:

- physics-spec §9.5 says "for the picture of a home run only"
- the `PlayViz.beyond` and `LiveOutput.beyond` comments say a ball over the fence
- data-formats says "the one exception is a ball over the outfield fence", which is right, but the ledger and observations lines say home run

Either limit it to home runs (`DeadBall::HomeRun` is known there) or reword the docs to say any ball that ends over the outfield fence. The 0.1 s longer foul-ball duration also feeds anything that waits for `duration_s`; I did not find a use that matters.

### P3-2. The test's "starts where it cleared" check is true by luck of the seeds

`a_home_run_ball_flies_on_…` asserts the extra flight starts within 1 cm of the `BallDead` marker's `p`. Seed 147 play 72 (a home run that touched something first) is a counterexample. The path ends at (74.4, 72.8, 1.26) while the marker's `p`, the boundary crossing, is (71.0, 70.9, 4.46), 5.0 m away. The extra flight correctly starts at the path's end, which is also the last realized knot (no jump on screen), but the marker `p` and the segment start differ.

The test loops seeds 0..80, stops after 8 homers, and never reaches this case. The assertion that `p` equals the start needs the same `touched` guard as the landing check, or it should compare against the previous segment's last knot, which is the real continuity requirement.

The other asserts held in my run of the test: 2 passed.

On question 3 as a whole:

- **Independence:** the landing check against `projected_distance_m` is reasonably independent. It is the swing's park-free flight from contact, in a different code path, and a wrong start state would miss it. It shares the flight integrator, so it checks consistency more than physics truth.
- **The 5 cm bound:** real. 5 cm in about 120 m is about 4e-4, far tighter than a step-size or start-state error would give. Landing is checked only for untouched balls, which is 5 or more of 8.
- **Not covered:** the foul-over-fence case, and any ball that touched on its way out.

### P3-3. A play saved before today can still linger on a frozen ball

For a timeline with no flight beyond the fence, the client decides "nothing to stay on" by whether the ball at `dead_s + 0.15 s` is more than 5 cm from `dead_at`. I rebuilt old-format timelines by dropping `beyond` and encoding again. In 200 seeds, 333 of 334 home runs have the held last knot within 5 cm of `dead_at`, so they cut at once as documented. Seed 147 play 72 has a 5.0 m gap (the case above), so an old save of such a play would hold on a motionless ball for 2.5 s before the cut. This is rare (about 0.3% of home runs) and only affects saves from before today. Say so in the HrCutAt comment, or compare against the last knot's time instead of a position.

### P3-4. Ball shadow below the walk and past the stands

`BeyondFence` returns `LandZ` (−0.3 m) for the 2.5 m walk and for anything beyond the bank or benches. The director takes `max(0, …)` for the ball's resting height but `PlaceBallShadow` passes the raw value, so a shadow can be placed 0.3 m under the surface there. I could not check from code whether the walk is drawn at 0 or lower; look at it on seed 63's second pitch. If the walk is drawn at the field's level, the shadow is under the ground and invisible.

### P3-5. Freeze position when a frame is skipped

`bHrDown` fires on the first frame where the ball is at or below `BeyondFenceZ + 0.01`, and then holds that frame's x, y. At normal speed that is one 60 Hz frame. At 6× or 10× a tick covers 0.1–0.17 s of play time and the ball can move metres in a tick; the frame then lands inside the bank or bench rows (below the drawn surface) and the ball sits invisible. The ball's flight beyond the fence lasts 0.1–1.4 s, so the chance is real at 10×. Cheap fix: when the ball is found at or below the top, find the crossing by sampling back (as the sim's own `Crossing::ZBelow` does), or bisect between the last two frames.

### P3-6. What the viewer misses of the trot (design note, nothing to fix unless the owner minds)

The trot's runner tracks start at `t_end + 0.4`, where `t_end` is the end of the live ball, not including the extra flight (I checked `t_after` is computed before `duration` grows). The cut to the trot view is now 2.5 s after the wall, so the camera joins the trot about 2.1 s in, with the batter already several metres up the line. That is what the owner asked for; I mention it only so the next watch of seed 63 is not read as a bug.

## Questions, by number

**1. Can the sim part change a game? No.** The mechanism:

- `out.beyond` is written once, in `ball_facts`, behind `self.inp.record`.
- It is read in one place: `game.rs:498` copies it to `viz.beyond`.
- `timeline.rs` reads `viz.beyond`. In `timeline::encode` it gets one more `BallSegment`, and `duration` is the max with `tr.last().t`. `t_after`/the jog and trot start (computed from `t_end` at line 164, before the duration line) and the actors' tracks are not changed by it.
- It is not a fact, an event or an RNG draw. `Sim::fork` resets it to `None`.
- `bb_ffi` samples the new segment only when `t` is past its first knot, which is the fence crossing. So nothing before `dead_s` is sampled from it.

My own run, with recording on and then off (a copy of the tree with a throwaway example; nothing is left in this checkout): for seeds 0..79, `Game::new(seed, true)` stepped to the end gives the same digest as `simulate_game_with(seed, false)`. 80 of 80 identical, with 144 recorded plays having a `beyond` segment among them.

**2. Hand-over at the fence.** Over 200 seeds the 334 home runs and 25 fouls over the fence are the only plays that got the segment (see P3-1). For the home runs:

- The extra flight starts at the path's end, at the time of the last realized knot. The most the last realized knot is from the BallDead `t` is 0.017 s (one tick), so no jump, and the sampler's "last segment begun by t" takes over exactly at the fence.
- Every landing point has a `Fence` piece as its nearest wall (0 of 334 land nearest a foul-territory wall), so none runs into the foul-territory seating.
- A throw over the fence, a ground-rule double and a bounce over the fence would also get the segment (see P3-1), but none occurred in 200 seeds, so that is from the code, not from a run.

**3. The test.** See P3-2.

**4. Client.** Read only; not built or run.

- **`BeyondFence` against `BuildOutfield`/the stands code.** The constants and the profile agree on my read:
  - the left (third base) side is the grass bank, run `BermRun`, then the path `BermPath`
  - the right side is `BenchRows` rows with `BenchRun`, `BenchRise` and `BenchFoot`, then the walk and the rail
  - both start `OutWalk` out
  - the eye is solid from `EyeBack − 0.2`
  - the pen is 0 inside to `PenDeep`, then its wall
  The pen's side walls (one panel at each end) are not modelled; small.
- **Pieces near the poles.** Distance to the nearest `Fence` piece measures from segment ends, so near a pole it is Euclidean, not along the normal; negligible against the heights involved.
- **Resets.** `bHrDown` and `HrCutAt` are reset in `BeginPlayback`, `ShowReplay` and `RestartSavedPlay`, the three places `bHomeRunCut` is reset. I did not find a path where play time runs backward without one of them.
- **No outcome before the viewer sees it.** `bHomeRun` was already known at the start of the play (it set `HoldAfter`). The card and the cut now come at `HrCutAt`, not before.
- **Not verified:** the camera follow while `bBallInPlay` stays true during the linger, and how it looks (`BB_HR_DOWN`, `BB_HR`). Look at seed 63's second pitch.

**5. Stale text.**
- physics-spec §9.5 and the ledger and observations lines say home run only (P3-1).
- Otherwise the data-formats paragraph is consistent with the change.

## Verification

- Read `git diff 847a395..HEAD` (sim, client, docs) and the code around it: `live.rs` `ball_facts`, `timeline.rs` `encode`, `bb_ffi` `bb_timeline_sample`, `BbDirector.cpp` `Tick` and the camera, `BbPark.cpp` `BuildOutfield` and the stands.
- Copied `sim/` to the scratchpad, added a throwaway example there, and built with `CARGO_TARGET_DIR=sim/target/review-probes`. Nothing was added to this checkout.
  - Digest of `Game::new(seed, true)` against `simulate_game_with(seed, false)`, seeds 0..79: all equal.
  - Classified every recorded play with a `beyond` segment over 200 seeds: 334 home runs, 25 fouls; none else. Checked the landing wall kind, the hand-over time and the old-format held ball against `dead_at`.
- `cargo test --release -p bb_game --test home_run_trot`: 2 passed.
- Not run: the full test suite, the client build, any headless picture. I did not use the job queue; the runs were short.

## Resolution

Closed 2026-12-06 by the Coordinator. Fixes in the commit "Home run camera, review fixes"; no second review (small, test-covered).

- **P2-1 fixed.** `recording_does_not_change_the_game` (`bb_game/tests/determinism.rs`) now compares recorded and unrecorded digests on four seeds, three of them with a home run in the first three pitches, and requires that the recorded games flew balls on past the fence. The ledger row says the 600 digests are unrecorded and that the argument is the mechanism plus that test and the reviewer's run.
- **Found while fixing P3-1 and P3-2:** seed 147's play 72 and the 25 "fouls over the fence" are not balls off a glove or over the fence. They leave over the low wall on the foul side of a pole (the home run with part of the ball over fair ground), where the path already takes them down into the seats; the code judged the wall at the path's end, where the fence is the nearest piece, and flew them on again from the seats' level. `live.rs` now judges it where the ball left the field, as `over_the_wall` does, so these have no extra flight; the test requires that for seed 147 and a third ball segment only over the fence. The camera cuts at once on such a home run (it has followed the ball down already).
- **P3-1 fixed.** The timeline writes the extra segment, and lengthens the play for it, on a home run only (`BallDead` reason `HomeRun`); a foul or a bounding ball over the fence keeps its old track. `PlayViz.beyond` still holds the flight for any ball over the fence; its comment and physics-spec §9.5 say so, data-formats says home run.
- **P3-2 fixed.** The test checks the hand-over against the last knot of the ball's own track; the marker's place is checked only for a ball that touched nothing. Seed 147 is always run (see above).
- **P3-3 fixed.** An old save is told by the ball not moving in the 0.15 s after `dead_s` (two samples of the track), not by its distance from `dead_at`.
- **P3-4 fixed in part.** The ball rests on the land's own level (0.3 m under the field's) when it comes down on the walk or past the stands, where the shadow already was. The land there is drawn at that level, so the shadow was right.
- **P3-5 fixed.** The landing spot is found by halving between the last frame and this one. At ten times speed seed 63's ball comes down at (72.9, 83.4, 3.3), against (73.0, 83.5, 3.3) at normal speed.
- **P3-6 for the owner.** Reported to him: the camera joins the trot about 2 s in.
- Not done: the pens' end walls are not in `BeyondFence` (a ball that would hit one passes through it for a frame or two; small).
