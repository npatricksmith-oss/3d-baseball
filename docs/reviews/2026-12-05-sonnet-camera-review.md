# Review: the camera behind home (client only)

Reviewer: Sonnet (medium), 2026-12-05. Branch `work/camera`, `23abbcd..HEAD`. I wrote none of it and changed no source.

## Summary

No P1. The camera reads only the current frame and flags already gated on play time, the spring is correct and stable, and the other camera modes are untouched. Two real findings: the ball leaves the picture on a high fly (P2), and the "ball behind the plate" slide is never reached by anything I ran (P2, untested). The rest is P3.

## Findings

### P2 — A high fly ball is out of the picture for about two to three seconds
`BbDirector.cpp` ~4180–4210 (`LiftM = min(z, 1.2)` at `Out = 1`, with the lens at 10–30 degrees).
The look point is the ground under the ball, so a ball 20 to 50 m up is far above the top of the picture. In seed 4242 play 44 the ball is 50 m up at 53 m from home. At t = 4.8 s it is at 44 m height and 64 m from home, and the lens is 32 degrees across (about 18 degrees tall). The ball sits about 30 degrees above the camera's line, so it is out of the picture. It drops back in only near the catch (t of about 7 s). In seed 58186 play 100 (shots 04 and 07 in `sim/target/review-probes/`) the picture shows the outfielders running with no ball in it. The notes in `observations.md` admit this ("leaves the top of the close picture"). The viewer then watches two fielders run under an invisible ball. The brief asks me to say plainly when the framing hides something a viewer needs, so this is it. Tuning is the owner's call. A cheap fix is to keep the ball in the picture (raise the look point, or hold the lens wide, while the ball is high) and zoom on the outfielder only as the ball comes down. Nothing outcome-driven is needed for that.

### P2 — The slide back to the far spot (`CamBack`) was never exercised
`BbDirector.cpp` 4150–4161.
It needs a ball that is in play (`bBallInPlay`, which requires y > 1.5 m at contact) and then comes back behind y = -3 m. In 100 s at 10x of seed 4242 (about 3,700 `BB_CAM` lines) and in a mode-1 run, `back` was 0.00 every time. Backward fouls, such as plays 21 and 35 (dead at y = -7 and -11), never become "in play", so they do not use it. They keep the old pitch view in mode 0 (that was already so). So only a throw past the catcher reaches this code, and I could not make one happen. By reading it, a ball passing over the camera at 8 m up lags the 2.5/s slide, but the look point stays in front of the camera (the infield share is only 0.35 of the way), so I see no flip or division. Please cover it with a saved play or check it by hand. `Out` is also computed from the distance to the ball behind the plate. It could pair with `CamBack` only for a ball more than 45 m behind home, which I do not think happens.

### P3 — The zoom in is fairly quick for "slow"
Play 6: the lens goes 65.6, 51.5, 38.4, 29.4, 23.6 degrees at 0.25 s steps, so it falls from 70 to about 30 in under a second after the ball passes 60 m. The `Want` itself jumps (70 to 19.8 within 0.5 s) because the ball's distance ramp (45 to 65 m) is crossed at fly-ball speed, and the spring does the softening. That is taste (the owner's), but "slow" is not quite what is on screen. The zoom out is well timed: in play 44 and play 100 the lens is about 47 to 50 degrees when the throw is 35 to 45 m out, and 70 once it settles.

### P3 — Nothing handles a throw to a base while the ball is still over 65 m out
Only a note. If an outfielder throws late, the lens opens by distance, and in play 100 it was 14 degrees with the ball at 64 m. This is fine for a base 30 to 40 m away.

## Answers to the questions

1. **Outcome leaks: none.** `UpdateCamera` reads `Frame.ball`, `Frame.actors`, and `bBallInPlay`, `bBallDead` and `bHomeRunCut`. `bBallInPlay` is set at `T >= contact_s` and `bBallDead` at `PlayTime >= dead_s`, `bHomeRunCut` likewise. The cut to the follow view is still after contact (`BB_INPLAY t` is greater than `contact` in every line, by 0.04 to 0.17 s). Mode 1 stays wide until `bOnBall`.
2. **Paths.** Mode 0 and mode 1 are correct. The dead cut and the home-run cut (mode 1) go to the wide lens with `CamBack = 0` and `CamZoomVel = 0` through `bCut`. Every `ShownCam = -1` leads to a cut, which resets `CamBack`, `CamZoomVel`, `CamLook` and the lens, so nothing carries over. Modes 2, 3, 4, the fixed camera and the mode-0 home-run view are unchanged (only the comment on the mode list changed). The pitch view (`!bFollow`) is the same as before, with the cut now keyed on `Want != ShownCam`.
3. **Spring.** The closed form is right: `x(t) = (x0 + (v0 + w*x0)t)e^(-wt)` and `v(t) = (v0 - w(v0 + w*x0)t)e^(-wt)` match the code. It is stable for any step. With dt = 0 it returns the same lens. The lens is always inside 9 to 70 after a cut, so `Loge` and the division see only positive numbers. `WantFov` is also in that range. `CamLook` and `CamBack` use `VInterpTo` and `FInterpTo`, which clamp at big steps.
4. **Nearest outfielder.** The id decoding matches `bb_ffi.h` (0x80 fielder, low 7 bits 7 to 9). With no outfielder in the actors (`Best < 0`) the code uses the 22 m lens, no jump. When the nearest man changes, `Want` can jump (see play 44: 18.6 to 70), but the spring absorbs it; the lens samples show no jump. `FindDeltaAngleDegrees` handles the seam. One small thing: the "across" angle is in yaw, not measured from the camera's axis, which is fine only while the look point stays on the ball (it does, to within the 4/s lag).
5. **Call site.** Nothing else in `UpdateCamera` uses `DeltaSeconds` (modes 2, 3, 4, the fixed view and the pitch view are fixed). With a large step (10x or a rush) the follow view moves in play time, as intended. I did not exercise Enter or R replay.
6. **Ball shadow.** `PlaceBallShadow` uses the ratio `ViewM = 2*d*tan(fov/2)` only, so a 9-degree lens at 100 m (about 16 m across) just gives a smaller shadow, with no division by zero. The 15 m distance cannot reach zero. I saw no breakage in the shots.
7. **Stale text.** I found none. The grep for "high behind home" and "34 m" finds only the dated record in `observations.md`.

## Verification

- Built the client (about 8 s, succeeded).
- `client/run.sh 4242 -RenderOffscreen -BbStagingLog -BbSpeed=10 -BbBenchSeconds=150`: 3,691 `BB_CAM` lines over about 80 plays, 9 with the outfield zoom; log in `sim/target/review-probes/game4242.log`. I checked lens, want, back and the cut timing per play.
- Saved play `seed58186-play100` with 12 pictures (copies `shot_00, 03, 05, 07, 09, 10` in `sim/target/review-probes/`). The wide view shows the plate umpire, catcher and batter at the bottom and the bases in the picture. The zoomed pictures show outfielders and the fence without the ball.
- `-BbCamera=1` run, 60 s at 10x (`mode1.log`): no error lines, `back` stayed at 0.
- `client/run.sh 7 -RenderOffscreen -BbSavedPlayCheck`: exit 0.
- Not run: rush, replay, a foul into the seats, a throw behind the plate.

## Resolution

Closed 2026-12-05 by the Coordinator. The fixes were not re-reviewed: they were checked by the Coordinator with pictures and the `BB_CAM` log (below).

- **P2, a high fly out of the picture: fixed.** The close view now looks half-way between the ball itself and the nearest outfielder, and the lens is never tighter than holds them both, so a fly is in the picture all the way down and the lens closes on the outfielder as the ball comes to him. Checked on saved plays `seed58186-play9` (a fly 33 m up to the left-field wall: lens 70, 67, 61, 52, 41, 30, 21 degrees at half-second steps from the ball passing the infield to the catch, 14 a second later) and `seed58186-play100` (the reviewer's own): the ball is in every picture.
- **P2, the slide back for a ball behind the plate: checked by forcing it, otherwise deferred.** No saved play has a throw past the catcher. With the thresholds set for one run so that every ball in play started behind them, the camera started at the far spot and slid in smoothly as the ball went out (`back` 1.00 to 0.00 over about two seconds, no jump in the pictures). A ball actually passing under the close spot has not been seen; the first saved play with a throw to the backstop should be looked at.
- **P3, the zoom in is quick for "slow": fixed with the above.** The distance over which the close view comes on is now 45 to 75 m (it was 45 to 65) and the spring's rate in is 1.8 (it was 2.2). On a fly the lens now closes over about three seconds; on a ground ball through the infield (`seed51001-play71`) it goes 70 to 22 degrees in two seconds.
- **P3, a late throw from deep:** no change; as the reviewer says, the base is in the picture by the time the ball is.

After the fixes: the saved-play check passes (exit 0), and in 150 s at 10x of seed 11 (26 balls in play, 16 past the infield) the lens stayed between 9 and 70 degrees and its largest change in a quarter second of play was a factor of 1.7, at the middle of the zoom out.
