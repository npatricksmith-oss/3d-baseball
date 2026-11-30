# Review: fielder animation fixes (`work/fielder-anim` 557ec76, diff `702faed...557ec76`)

Reviewer: Sonnet (wrote none of the change). Client only plus docs; no sim code, so no ledger row is due. Everything below was checked against the code and by rendering through the job queue (jobs 630 and 636).

**Bottom line:** no P1. The change keeps the ball in the hand at the sim's release point and the glove on the sim's catch point, and the three owner plays look right in the frames. Two P2s are untested paths (a short feed from a mound or off a miss-catch, and no frame check of any other play); the rest is note accuracy.

## Findings

### P2-1. The snap throw was shown on one throw only; the fire-wrongly cases were not looked at
`BbDirector.cpp` (NoteCatches, the "Which throws are quick tosses" loop, about line 2152): `Quick` is set from the first catch by *any other agent* within 3 s of the release, measured from the release hand to that catch spot. Nothing says the receiver was the throw's target or that a base was the aim. Cases the loop treats as a feed that I did not see rendered, and the worker's note does not mention:
- A wild or short throw that a backup man or a runner-side fielder takes 12 m or less away: it is drawn as a snap throw although the thrower threw hard at a farther man.
- A pitcher off the mound feeding first on a bunt (about 10–18 m). `Th.Pelvis.Z -= In.ThrowSink * (1 - Quick)` (`BbPose.cpp:1180`) drops the mound sink entirely, and `ThrowSink` is up to 30 cm (`BbDirector.cpp:3562`). The hand is pinned to the sim's release point by the reach weight (`ThrowReach`), independent of `Quick`, so invariant 4 is probably still met, but I did not see it: the only throw rendered with `Quick = 1` is play 89's, with the release at 180 cm, i.e. no sink needed.
- `BB_LETGO` (the hand-to-release distance log, `BbDirector.cpp:3757`) fires only when `ThrowT == 0.f` exactly, and it never fired in my play-89 run, so the worker's claim "hand still ends at the sim's release point" rests on a picture, not a number.

Ask: one `-BbFielderShots` set of a pitcher's short feed (a mound release) and of a throw whose catch is not the target, and `hand_off` read at the release for both (make the log fire on the nearest sampled frame, not equality on a float).

### P2-2. `-BbShots=6` does not exercise this change
`client/run.sh 7 -RenderOffscreen -BbShots=6` passed (rc 0) but its six pictures are all pitches before contact: no fielder catches or throws in them (`BB_TOSS` count 0). The task's own check for side effects on other plays is therefore only play 89 and play 83. The facing rule (`PendingAfterS`, `PendingRunCmps`) was looked at in play 83 only. A fielder taking a ground ball at a run just under 2.5 m/s, whose pending spot is behind or beside his track, will now face the spot instead of his path; I have not seen one. Not a defect I found, a hole in the evidence.

### P3-1. The note contradicts itself on the release height
`docs/calibration/2026-11-30-fielder-anim.md` §1 says the shortstop releases "ball height 1.25 m", then says "the sim's release point is 1.80 m up". `BB_TOSS` in my run reads `from_z_cm=180`, so 1.8 m is right and 1.25 m is wrong (probably the ball's height as he picks it up).

### P3-2. The "35 m/s from 1.8 m" speed in the note and in TASKS does not follow from its own times
The note gives release 2.83–2.85 s and catch 3.20 s, 10.3 m apart (my `BB_TOSS` says 10.4 m). That is 0.35–0.37 s, an average of 28–30 m/s (about 63–66 mph), and a thrown ball only slows. 35 m/s (78 mph) cannot be the figure unless the 3.20 s is the time of the sampled step after the catch, not the arrival. TASKS ("a 10 m feed goes 35 m/s from 1.8 m") repeats it. The conclusion (a hard throw for a flip, release at the overhand height) holds at 28 m/s too, but the number should be read from the timeline's ball velocity and corrected before it goes to a sim worker.

### P3-3. The sim-cause lines in TASKS are fair, but only partly re-checked
- "early under a fly he catches at the 2.4 m ceiling": `CATCH_MAX_Z = 2.4` is at `sim/crates/bb_game/src/play.rs:197`, not `live.rs` as the note says (the check `b.z <= CATCH_MAX_Z` is at `play.rs:438`, and `live::CATCH_MAX_Z` is re-exported for `game.rs:36`). The path in the note is wrong; the claim is plausible and consistent with the 2.1–2.4 m glove in the frames.
- "first steps loop 1.5 s": the table in the note runs 0.8 to 2.4 s, so 1.6 s. Fine. I did not re-sample the timeline; the frames at 1.6 s and 2.4 s from behind show a man walking square to the ball spot with no spin, which fits the client fix, and cannot show whether the track loops.
- Whether the client fix hid a sim fault is the owner's to know: TASKS lists it as a sim cause, which is accurate.

### P3-4. Toe-rise is continuous but not stated in the doc as an invariant-4 point
`BbPose.cpp:1161` raises the pelvis by the whole shortfall `Up` but lifts the ankles only by `max(Up - 10, 0)`. The glove target (`OutReach.At[L]`) is unchanged, so the glove stays on the sim's catch point; only the legs differ. Frames at 6.8 and 6.9 s of play 83 show the glove up, the feet down, no hop. No change needed; player-visuals §10 describes it correctly.

## Verification

- **Build and warnings:** `client/run.sh` (job 630) built; the only compiler warning is `BbPark.cpp:567` (`bUsedWithInstancedStaticMeshes` deprecated), a file this change does not touch. No new warnings.
- **`client/run.sh 7 -RenderOffscreen -BbSavedPlayCheck`:** passes (`CHECKRC=0`).
- **`-BbShots=6`:** rc 0, six pitch pictures, nothing fielded (P2-2).
- **Play 89 (`-BbFielderShots=86:2.3:3.4:0.1:1`):** `BB_TOSS play=89 agent=0x086 release=2.83 from_z_cm=180 next_taker=0x084 feed_cm=1039 quick=1.00`. At 2.8 s the ball is in the right hand overhead, square to second, no side-on turn, no stride, no arm laid back; at 2.9 s the ball is out, the hand follows through. The ball starts from the hand. The hand being overhead is as the worker says (not the owner's underhand flip; needs a lower sim release).
- **Play 83, catch (`87:6.7:7.0:0.1:1`):** at 6.8 and 6.9 s the glove is above the head with the ball, both feet on the ground and on the toes; no hop. The jump still starts at 2.12 m (`JumpForCm`), unchanged.
- **Play 83, spin (`87:0.8:4.0:0.4:3`, from behind):** at 1.6 and 2.4 s he is walking, facing his catch spot, no turn on the spot.
- **Facing and Invariant 4:** the glove point is passed in his own frame from the world catch point (`BbDirector.cpp:3545`), so a different yaw cannot move the point where the ball is taken; the throw hand point likewise (`3557`). I read the code for this; no numeric check (P2-1).
- Not done: the worker's note says nothing about the left-hander's mirror for `QuickKeys`; I did not render a left-handed feed.

## Resolution

Fixed by worker-5 on `work/fielder-anim` (client and docs only; no sim code).

- **P2-1 fixed.** The timeline carries no throw target (a frame has only the holder and `release_in_s`), so the receiver is judged by where he takes the ball: a throw is a snap throw only if its taker catches it within 2.5 m of a base (`QuickBaseCm`), as well as being 12 m or less (fading out by 19 m). A ball taken anywhere else, by a backup or a runner-side man, is drawn as a full throw. `BB_LETGO` now fires once per throw on the first sampled frame at or after the release (it prints `after_release_s`). Read at the release: play 89 hand_off 0.2 cm, play 168 (a 5.6 m feed from the second baseman to the shortstop at the bag, `quick=1.00`) 0.3 cm, play 100 (a long outfield throw, `quick=0`) 0.2 cm. Frames of 89 and 168 show the ball leaving the hand overhead, square to the target. Not found in the 27 saved plays that carry a timeline: a pitcher's short feed from the mound (the pitcher's throws there are 21 m or more), and a short feed caught away from a base; the gate for both is by construction, not seen.
- **P2-2 partly.** Plays 83, 100 and 128 were looked at: a man taking a ball at 1.9 m/s (play 128) and a man taking a throw (play 100) both face the catch spot, no turn on the spot. No ground ball taken at 2.0–2.5 m/s and no true backing-up man exists among the saved plays (ground balls there are fielded at 3.6 m/s or faster, so they keep their own heading, which is the rule); not seen.
- **P3-1, P3-2, P3-3 fixed** in the note and TASKS: release height 1.80 m; the feed's speed read from the timeline's ball positions after the release is 37 m/s (`BB_TOSSSPEED`), not derived from the catch time, so the reviewer's 28–30 m/s inference was low too; `CATCH_MAX_Z` at `sim/crates/bb_game/src/play.rs:197`.
- **P3-4**: no change needed.
- Logging added for `-BbStagingLog`: `BB_TOSSSPEED`, `BB_CATCHRUN` (run speed at each catch).

