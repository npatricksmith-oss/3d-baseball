# Review: the pitcher's delivery rebuilt (client only), 2026-12-01

Reviewer: Sonnet 5.5, medium effort. Branch `work/delivery-fluid`, range `d88ac68..HEAD` (2bb247c, e2195b1, 8781fea), end state, most attention on e2195b1 and 8781fea. Job: `REVIEW-delivery.md`. I edited no source, test, spec or TASKS file and did not commit. Scratch files (montages, logs) are in `sim/target/review-probes/`.

## Summary

**No P1 or P2 finding.** The rebuilt delivery looks like a pitcher from all four angles, and the mirror, the set pose, the hand-back at +0.6 s and the release point all check out. There are no sim changes. The findings are all P3: one set of figures in the docs is right for the right-hander only, some stale comments and doc lines, and a log line that prints nonsense once the chest turns past 180°.

Nothing here is waiting on the owner.

## Findings

### P3-1. "Measured" line in player-visuals §8 is true for the right-hander only

`docs/player-visuals.md:72` says, for "seed 7 right-handed and seed 6 left-handed", that "no leg falls short of its foot at any 10 ms step" and "the body is moved at most 2.6 cm to make the reach (at −0.02 s)". Run at `-BbPitchStripStep=10`:

| | right-hander (seed 7) | left-hander (seed 6) |
|---|---|---|
| worst body shift to make the reach | 2.7 cm at −0.020 s | **3.8 cm** at −0.020 s |
| worst leg short of its foot | 0.0 | **0.3 cm** at −0.020 s |
| hand off the release point at t=0 | 0.1 cm | 0.1 cm |

Neither is visible (0.3 cm, 3.8 cm for 20 ms), but the line as written is wrong for the left-hander and says 2.6 where the run says 2.7. Fix the figures (2.7 / 3.8, 0.3) or say "right-hander". The other figures check out: hips 42.0° and chest −0.7° at −0.17 s (the doc's "1° closed" is fair), front knee 55° (−0.12 s) to 30° at release (29° left-handed), stride 1.40 m (plant ankle y 140, back ankle y 0), 16 cm toward third (pelvis x −16), finish 1.34 m / 29 cm (track end (−29, 134) = `DeliveryTravel`).

Confirmed by: `-BbPitchStrip -BbPitchStripStep=10`, seeds 7 and 6, `BB_PITCHPOSE` lines (`pose10_7.txt`, `pose10_6.txt`).

### P3-2. `BB_PITCHPOSE` prints a wrong `chest`/`sep` once the chest turns past 180°

`BbDirector.cpp:3944-3946` (the `YawDeg` lambda and the `HipDeg - ChestDeg` argument). From +0.16 s the chest track (`Chest` turn 148° at +0.20) takes the chest facing round past first base, and `atan2` wraps: the line shows `chest=-171.5 sep=285.7` at +0.16, `chest=174.5 sep=-63.3` at +0.30. The motion is fine (side and top frames are continuous); only the number is wrong. Wrap the difference to ±180. The format string and arguments are otherwise right: 25 conversions in the format and 25 arguments (t, left, hip, chest, sep, pelvis×3, shift×3, four joint angles, leg_short×2, reach_w, hand_off, shown, rel×3, ankle_z×2), types match (`%d` for the ternary int, `%.nf` for floats and doubles).

Two smaller points on the same line: the first row is logged at t=−1.367, before the strip starts (the pre-roll), and there is no row for +0.60 because the pose is no longer drawn then (see P3-3). A strip of 20 ms steps therefore gives 86 rows for 86 frames, but shifted by one at each end. Harmless, worth knowing when reading the log.

### P3-3. The strip's last frame (+0.60 s) is the hand-back, not the delivery

`BbDirector.cpp:3405` draws the delivery while `PlayTime < DeliveryEndS` (0.6). The strip's last frame is at exactly +0.600, so it shows the standing clip with the pose laid over it fading out. Not a defect (the strip's frame-to-frame image difference 0.58→0.60 is *smaller* than 0.56→0.58 in all four views: RMSE 855 vs 1651 side, 984 vs 1760 front, 731 vs 1319 back, 1682 vs 2788 top — so there is no jump at the hand-back). Worth one line in player-visuals §8 or the director comment so nobody reads the +0.60 row as the pose.

### P3-4. Stale text about the delivery

- `client/Source/BaseballClient/BbPose.h:126-128`: "set, leg lift, stride, plant, the arm laid back, release, follow-through, finish" describes the old eight key poses. The delivery is now per-part tracks (`FDeliveryTracks`). Reword to point at the comment above `FDeliveryTracks` in `BbPose.cpp:447`.
- `docs/player-visuals.md:23` ("A motion is a short table of key poses … the delivery ends with the hand at the sim's release point … Left-handers are the same tables mirrored"): still true of the swing, throw and slide, no longer of the delivery (§8 says so a few lines down). Add "(the delivery is per-part tracks, §8)".
- `docs/player-visuals.md:69` and the research note say the back leg "lands beside the front foot (+0.5)". The track has the back ankle 10 cm up at +0.46, 3 cm at +0.54 and on the ground only at +0.60 (`BbPose.cpp:541-543`). It lands at about +0.55 to +0.6, not +0.5. The synthesis table's own row says "back foot down +0.5 s".
- `docs/player-visuals.md:73`: "`-BbMotionShots` … (20 pictures)". The run produced 53 (`motion_*` for the pitcher, catcher, batter, fielders). Not from this change; left over.
- `docs/player-visuals.md` "Cost: 187 fps (seed 7, `-BbShots=6 -BbUncapped`)": carried over from the old delivery and not re-measured by this change. I did not re-measure it either.
- `BbDirector.h:125` ("Seconds shown before each pitch's release: the pitcher's wind-up") and `BbDirector.cpp:798, 863, 4691`: the pitcher is delivering from the stretch and the first 0.28 s of the 1.4 s are the held set. Accurate enough; no change needed. (Windup vs stretch is TASKS A7 and `observations.md` item A, both still open and correctly described.)

I found no other stale delivery text. `sim/crates/bb_agents/src/running.rs:312` says the `commit_s` key sits at −0.84 s in the delivery; it does (pelvis, hips, chest, front ankle and the lead knee's 118° peak all key at −0.84).

### P3-5. Look (see "How it looks"): the throwing arm points straight out for about 60 ms after release

In the side and back views at +0.02 to +0.08 s the throwing arm swings down and across fully straight, held out horizontally in front of the shoulder, like a stick, before it drops to the outside of the front knee. A real arm decelerates through that region with the elbow bending toward the body. Not wrong enough to look like an error at speed; it is the one frame run I would put in front of the owner first. The hand covers 62 cm in the 20 ms after release (31 m/s) and 77 cm in the 20 ms before it (38 m/s), which is fast but within what a pitcher's hand does near release.

## Answers to the questions

**1. Nothing outside the delivery broke.**
- Readers of `BbMotion::Delivery`, `DeliveryReach`, `DeliveryTravel`, `DeliveryStartS`, `DeliveryEndS`: `BbDirector.cpp:3405, 3413` (which pose to draw), `3629` (travel), `3678-3681` (pose and reach), `4580` (strip end), `BbDirector.h:126` (`PreRoll`). No other callers (grepped `client/Source`).
- Between pitches (`bSetUp`) the director asks for `Delivery(DeliveryStartS)`. Every track has equal keys at `T0` and at `Go = -1.12`, so `FTrack::At` returns the first key for every `T <= T0`: the set. In the run the first row shows `hip=0.0 chest=0.0` and the figure is identical to the −1.10 frame.
- Travel ends at (−29, 134), the same numbers as the finish pelvis key (`BbPose.cpp:498`), and the pose's own pelvis in the figure's frame reads (0.2, 0.1) at +0.58 s. At the hand-back to the standing clip there is no jump (P3-3).
- Left-hander: the `hip`, `chest`, knee and elbow columns of seed 7 and seed 6 are identical to the printed digit for all 85 frames; only `shift`, `leg_short` and `hand_off` differ (the release point is not symmetric, as it should not be). The side and top frames of seed 6 are mirror images. A clean mirror.
- `-BbMotionShots`: the pitch marks now read set −1.10, lift −0.84, stride −0.42, plant −0.17, laid_back −0.045, release 0, follow +0.24, finish +0.6, in `BbDirector.cpp:4523-4524`. The eight pictures (`motion_2_1_set` … `motion_2_8_finish`) show each named moment. The "finish" picture at +0.6 is the standing clip with the pose fading (P3-3), looks right.

**2. `FTrack` is right.**
- Before the first key and after the last, `At` holds the end key (`BbPose.cpp:411-417`). Correct for every track here.
- Tracks that do not have every key (for example `Ankle[R]`, no key at −1.12 or −0.84): the Hermite spans the gap with the neighbours' slopes. `Ankle[R]` rests from `T0` to −0.30 and moves off with zero slope at −0.30; no drift in the log. All track times are strictly increasing in all 17 tracks (checked by reading, no equal times, so no divide by zero).
- The "at rest next to an equal key" rule: used at the set (T0/Go), the planted front ankle (−0.17/T1), the planted back ankle (T0/−0.30), the front toe (−0.17/0.20) and the back knee (T0/−0.84). It does what the comment says. Side effect worth knowing: the front foot arrives at −0.17 with zero speed and a gentle stop, where a real foot lands with speed. Not visible.
- Overshoot: the hips' turn reaches −19.0° at −0.78 on a −18 key (a 1° overshoot from the non-zero slope at a turning point); pelvis y has a 7 cm/s slope at its minimum key and stays at 8.0. No overshoot big enough to see. Worst `leg_short` across the strip: 0.0 cm right-handed, 0.3 cm left-handed (P3-1). Lowest ankle height, in the figure's frame: 0.9 cm at −0.17 for the planted front foot: no foot under the ground, none sliding in the side view after −0.17 (it stays at the same screen position in all frames from −0.16).

**3. The log line.** Matches (P3-2).

**4. The docs.** Checked in P3-1 and P3-4. The research note's timing table agrees with the code and the run on: set held to −1.12 (knee_lead 16° at −1.37, 19° at −1.10, moving), peak lift −0.84 (knee 118°), hand break −0.46 (throwing elbow starts closing at −0.48, 73° at −0.46), plant −0.17, lay-back −0.045, release 0 (hand 0.1 cm from the release point), follow-through kick +0.20 (back ankle 62 cm up). Only the "+0.5 landed" figure is off (P3-4).

**5. No sim change.** `git diff --stat d88ac68..HEAD -- sim` is empty (0 lines).

## How it looks

I read the 20 ms strip, right-hander (86 frames × 4 views, tiled five by four) and a left-hander sample (side, 8 moments). I looked at every frame of the side view and every frame from −0.70 to +0.60 of the front, back and top views.

What looks right:
- **−1.10 to −0.84, the lift.** Weight goes back over the rubber, the front knee comes up above the belt with the shin hanging, hands together at the chest and rising a little. Both feet stay planted where they should. Reads as a pitcher.
- **−0.84 to −0.50, down then out.** The front foot comes back down beside the back leg while the hips drift toward the plate and he sits on the back leg (pelvis falls from 93 cm to 81 cm), then the foot goes out low. The foot does not go from the lift straight at the plate. This is the main thing the earlier version got wrong and it is right now.
- **−0.46 to −0.30, the break.** The hands separate at the belt, the throwing hand goes down past the back hip and back and up with the elbow leading, the glove goes out toward the plate. Clean.
- **−0.30 to −0.17, hips open before the chest.** Back heel comes up, back toe drags, belt turns toward the plate while the chest stays facing third base; the top view shows the hips ahead of the shoulders by 40°+ at the plant. This looks like the footage (Wright's "pelvis snapped open by the back leg").
- **−0.12 to 0, the chest comes round, the arm comes through.** Layback, over the top, release. The ball is at the sim's release point to 0.1 cm.
- **+0.02 to +0.30, follow-through.** Arm carries down across the front knee, trunk folds over the front leg, back leg comes up off the ground behind him and swings round. Reads as a follow-through.
- **+0.30 to +0.60.** The back foot comes down beside the front foot, he stands square. No pop at the hand-back.

Things that do not look like a pitcher, or that are close to it:
1. **P3-5**, +0.02 to +0.08, side and back views: the throwing arm held out stiff and straight for about 60 ms.
2. **Back leg at +0.14 to +0.24, front view and back view:** the lower leg swings up behind with the foot flat and the toe pointing back; the knee is bent about 100°. It looks like the footage's back leg kick, but the foot is held level while it swings and then drops; a real foot trails the shin. Slightly stiff, not wrong.
3. **Glove arm at −0.12 to −0.04, back view:** the glove goes tight to the chest and then across the belt; at −0.08 the elbow is at about 20 cm from the ribs and then tucks. It reads fine at speed.
4. **Top view, −0.30 to −0.14:** the throwing arm and glove arm lie almost in one straight line through the shoulders, hand back toward the rubber, glove toward the plate, which is the arm-scarecrow position in the footage. Fine.
5. **Nothing pops, floats or slides** that I could see at 20 ms: no frame-to-frame jump of a limb, no foot gliding while planted (front foot after −0.17, back foot until −0.30), no limb stretched beyond its bones (`leg_short` ≤ 0.3 cm). The front and side views at −0.70 to −0.62, where the front foot is lowest and the knee is still bent, are the closest to a "float": the foot is a few cm over the dirt for about 80 ms, which is what the footage shows (foot sweeping just above the ground).

The left-hander's seed-6 frames are the mirror of seed 7 in every frame I compared.

## Verification

All run from the worktree root, one Unreal at a time, `CARGO_BUILD_JOBS=2` not changed (the `client/run.sh` Rust build was a no-op; the client build was incremental).

| Command | Result |
|---|---|
| `git diff --stat d88ac68..HEAD -- sim \| wc -l` | 0 |
| `git diff --stat d88ac68..HEAD` | 6 files: TASKS.md, BbDirector.cpp/.h, BbPose.cpp, player-visuals.md, the research note |
| `grep -rn "Delivery" client/Source` (callers) | only `BbDirector.cpp` 3405, 3413, 3629, 3678, 3681, 4580; `BbDirector.h` 126; `BbPose.h` declarations |
| `client/run.sh 7 -RenderOffscreen -BbPitchStrip -BbPitchStripStep=20 -BbStagingLog` | 53 s; 344 PNGs (86 frames × 4); 86 `BB_PITCHPOSE` rows; worst `leg_short` 0.0, worst shift 2.70 cm at −0.02, hand off 0.1 cm at release |
| `client/run.sh 6 -RenderOffscreen -BbPitchStrip -BbPitchStripStep=20 -BbStagingLog` | 344 PNGs; worst `leg_short` 0.3, worst shift 3.84 cm at −0.02 |
| the same at `-BbPitchStripStep=10`, seeds 7 and 6 | 171 rows each; worst `leg_short` 0.0 (seed 7) and 0.3 at −0.020 (seed 6); worst shift 2.70 and 3.84 cm, both at −0.020; `BB_RELEASE hand_off=0.1 cm shown=1.00` |
| `magick compare -metric RMSE` frames 083/084 and 084/085, four views | hand-back step smaller than the step before it in all four views (P3-3) |
| `client/run.sh 7 -RenderOffscreen -BbMotionShots -BbStagingLog` | exit 0; 53 `motion_*.png`; the eight pitcher pictures at the named moments look right |
| `client/run.sh 7 -RenderOffscreen -BbSavedPlayCheck; echo $?` | 0 |
| `python3 bin/check-docs.py; echo $?` | 1, with exactly one line: `REVIEW-delivery.md:3: backticked path docs/reviews/2026-12-01-sonnet-delivery-review.md does not exist`, which is this file, before I wrote it. Rerun after writing this file: exit 0. |
| `montage` of the 20 ms frames (side, front, back, top; left-hander sample) | read as described under "How it looks" |

Not run: the client build was not run on its own and the workspace tests were not run (client-only change, no `sim/` difference). I removed the old `client/Saved/Shots/pitchstrip_*` before each strip run as the job says, and also the old `client/Saved/Shots/motion_*` before the motion run (all gitignored). I did not re-measure the 187 fps cost line.

## Resolution

Resolved 2026-12-01 by the Coordinator, who built this change at the owner's word ("I want you to build it") and made the fixes itself. All findings were P3. No second review of the fixes: they are small, were re-rendered at 10 ms and read, and the strip's figures did not move.

- **P3-1 fixed.** The "Measured" line now gives 2.7 cm right-handed and 3.8 cm left-handed for the reach, and 0.3 cm for the left-hander's leg.
- **P3-2 fixed.** `sep` is wrapped to half a turn (`FindDeltaAngleDegrees`); the docs say that `chest` means little once he is bent over after release.
- **P3-3 fixed.** player-visuals §8 says the +0.6 s picture is the standing figure taking over.
- **P3-4 fixed, one line deferred.** `BbPose.h`'s comment, the "Poses in code" line, the landing time (about +0.55 s in both documents) and the stale picture count are corrected. Deferred: the "Cost: 187 fps" line was not re-measured (TASKS, Resume here).
- **P3-5 fixed.** After release the elbow bends as the arm slows (57° at +0.02 s, 75° at +0.06 s, where it was 42° to 53° and read as a straight stick from the side).
- **Look, item 2, fixed.** The back foot trails the shin as the leg comes up behind him instead of being held level.
- Look, items 3 to 5: no change needed.
