# Pitching delivery: the owner's video references (2026-12-01)

Reference videos supplied by the owner to rebuild `BbMotion::Delivery` (`client/Source/BaseballClient/BbPose.cpp`):

1. **Roy Oswalt** — *Fastball Pitching Mechanics Slow Motion 1000 FPS* (<https://www.youtube.com/watch?v=YZ9BNQvDxaE>), RHP, stretch, front-oblique view.
2. **Kyle Wright** — *Baseball in Slow-Motion | Chronos Cameras 1000 FPS* (<https://www.youtube.com/watch?v=wpFUX1KZjF8>), RHP, stretch, front-3B oblique with biomechanical phase overlays.
3. **Zack Wheeler** — *Slow Motion Pitching Mechanics, 3rd Base Side* (<https://www.youtube.com/watch?v=2GnsVLKkaDE>), RHP, stretch, 3B side view (includes 30 fps real-time pass for exact timing).
4. **Spencer Strider** — *Stretch 97 MPH Slow Motion Pitching Mechanics, 3rd Base Side* (<https://www.youtube.com/watch?v=XILzY-tXZDI>), RHP, stretch, 3B side view (includes 30 fps real-time pass for exact timing).

## Real-Time Timings vs Sim Clock

Frame-counted from the 30 fps real-time passes of Wheeler and Strider relative to ball release (`0.00 s`):

| Phase | Zack Wheeler (`3.mp4`) | Spencer Strider (`4.mp4`) | Game Delivery (`BbPose.cpp`) |
|---|---|---|---|
| First move out of set | −1.18 s | −1.13 s | −1.12 s (held from −1.40 s) |
| Peak leg lift | −0.85 s | −0.77 s | −0.84 s (locked to sim `ShuffleParams::commit_s`) |
| Drift / back-leg hinge | −0.62 s | −0.55 s | from −0.84 s (the hips lead as the foot comes down) |
| Hand break | −0.42 s | −0.43 s | −0.46 s |
| Front foot strike (plant) | −0.18 s | −0.18 s | −0.17 s |
| Maximum layback (MER) | −0.05 s | −0.05 s | −0.045 s |
| Ball release | 0.00 s | 0.00 s | 0.00 s |
| Peak follow-through / back-leg kick | +0.25 s | +0.28 s | +0.20 s |
| Balanced fielding finish | +0.65 s | +0.65 s | back foot down about +0.55 s, square at +0.60 s (`DeliveryEndS`) |

No sim clock change is required: our existing `commit_s = 0.84 s`, `DeliveryStartS = -1.4 s`, and `DeliveryEndS = 0.6 s` already sit squarely inside the real MLB stretch timings.

## What the footage shows, in order

Read frame by frame from the slow-motion passes (Strider and Wheeler from the third-base side, Oswalt and Wright from in front). These are what the delivery in `BbPose.cpp` is built to show; they are a reference for the eye, not figures to match.

1. **The lift.** The weight goes back over the rubber as the knee comes up; the hips and shoulders turn a little away from the plate; the shin hangs under the knee, the foot tucked back toward the standing leg; the hands come up with the knee.
2. **Down, then out.** From the top of the lift the hips start toward the plate at once and the foot comes down beside the back leg. He sits on the back leg. Only when the foot is low does it go out, sweeping just above the dirt with the side of the foot leading. The foot does not go from the top of the lift straight at the plate.
3. **The hands break at the belt**, about 0.5 s before release. The throwing hand goes down past the back hip, back and up; the glove goes out toward the plate.
4. **The hips stay closed down the slope and open just before the front foot lands** (Wright's overlay: "pelvis rides level and closed down the slope", then "pelvis snapped open by the back leg"). At the plant the belt faces half way to the plate and the chest still faces third base. The back knee turns in and down and the back heel comes off the ground; the back toe is then dragged forward.
5. **The chest turns after the hips**, in about a tenth of a second, and the forearm lays back as it does; the glove ends tucked at the side of the chest.
6. **The front leg firms up** as the chest turns: bent as the foot lands, nearly straight by release.
7. **After release** the arm carries on down and across to the outside of the front knee, the trunk folds over the front leg, and the back leg comes up off the ground behind him with the knee bent, never held still, then swings round and lands beside the front foot about 0.8 s after release (0.55 s in the game: the delivery ends at +0.6 s so that he can field).

## History

The first rebuild from these videos (Antigravity, commit 2bb247c, thirteen whole-body key poses) added the four-angle `-BbPitchStrip` capture and the timing table above. Its motion was replaced the same day: the front leg went from the top of the lift straight toward the plate, the hips looked square to third base until release because the back foot stayed flat on the rubber, the arm held a cocked pose for 0.2 s, and the back leg was held out level behind him and then snapped down. The delivery as built is described in [player-visuals §8](../../player-visuals.md).
