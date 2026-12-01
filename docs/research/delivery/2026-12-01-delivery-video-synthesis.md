# Pitching Delivery Video Synthesis (2026-12-01)

Reference videos supplied by the owner to rebuild `BbMotion::Delivery` (`client/Source/BaseballClient/BbPose.cpp`):

1. **Roy Oswalt** — *Fastball Pitching Mechanics Slow Motion 1000 FPS* (`YZ9BNQvDxaE`), RHP, stretch, front-oblique view.
2. **Kyle Wright** — *Baseball in Slow-Motion | Chronos Cameras 1000 FPS* (`wpFUX1KZjF8`), RHP, stretch, front-3B oblique with biomechanical phase overlays.
3. **Zack Wheeler** — *Slow Motion Pitching Mechanics, 3rd Base Side* (`2GnsVLKkaDE`), RHP, stretch, 3B side view (includes 30 fps real-time pass for exact timing).
4. **Spencer Strider** — *Stretch 97 MPH Slow Motion Pitching Mechanics, 3rd Base Side* (`XILzY-tXZDI`), RHP, stretch, 3B side view (includes 30 fps real-time pass for exact timing).

## Real-Time Timings vs Sim Clock

Frame-counted from the 30 fps real-time passes of Wheeler and Strider relative to ball release (`0.00 s`):

| Phase | Zack Wheeler (`3.mp4`) | Spencer Strider (`4.mp4`) | Game Delivery (`BbPose.cpp`) |
|---|---|---|---|
| First move out of set | −1.18 s | −1.13 s | −1.10 s (held from −1.40 s) |
| Peak leg lift | −0.85 s | −0.77 s | −0.84 s (locked to sim `ShuffleParams::commit_s`) |
| Drift / back-leg hinge | −0.62 s | −0.55 s | −0.60 s |
| Hand break | −0.42 s | −0.43 s | −0.42 s |
| Front foot strike (plant) | −0.18 s | −0.18 s | −0.17 s |
| Maximum layback (MER) | −0.05 s | −0.05 s | −0.045 s |
| Ball release | 0.00 s | 0.00 s | 0.00 s |
| Peak follow-through / back-leg kick | +0.25 s | +0.28 s | +0.24 s |
| Balanced fielding finish | +0.65 s | +0.65 s | +0.60 s (`DeliveryEndS`) |

No sim clock change is required: our existing `commit_s = 0.84 s`, `DeliveryStartS = -1.4 s`, and `DeliveryEndS = 0.6 s` already sit squarely inside the real MLB stretch timings.

## Key Fixes Applied vs Baseline

1. **Uncorrupted maximum layback (MER).** Previously `DeliveryReach(T)` ramped from `−0.13 s` to `−0.01 s`, applying ~80% IK toward the release point at `−0.045 s` and pulling the arm forward out of layback. `DeliveryReach` now stays `0.0` through MER (`−0.042..−0.004 s` ramp, `1.0` at `0.00 s`, immediate taper `+0.001..+0.018 s`), producing true horizontal shoulder-height layback (`114°` elbow bend) and an unobstructed post-release whip.
2. **Zero rear-foot float during stride and plant.** Pelvis progress through mid-stride and foot plant (`Y = 50 → 68 → 88 → 110 → 125 → 136 cm`) keeps the back foot anchored on the rubber and dragging smoothly across the dirt (`leg_short = 0.0 cm` at plant, release, and follow-through) over a 148 cm stride.
3. **Drift & back-leg hinge phase (`−0.60 s`).** Added explicit forward center-of-mass drift while sitting into the rear hip with a closed, stacked pelvis and torso before downward hand break (`−0.42 s`), matching Kyle Wright's Drift/Posture/Closed Pelvis sequence.
4. **Vertical hanging shin on leg lift (`−0.84 s`).** Corrected the front ankle from swinging out toward 3B to hanging beneath the lifted knee (~96° bend) with subtle inward coil and compact hands at the sternum.
5. **Lead-leg block, hip-shoulder separation, and glove stabilization.** At foot plant (`−0.17 s`), hips open ~45° while the chest stays closed (`36°` separation); lead knee absorbs (`~50°` at `−0.10 s`) then blocks/extends (`~35°` at release, `~23°` in follow-through); glove pulls firmly in front of the left chest instead of dropping low or flying behind.
6. **Pelvis + trunk hip-hinge fold & high back-leg counterbalance (`+0.075 s` → `+0.24 s`).** Added forward pelvis pitch alongside thoracic flexion so the torso folds near horizontal over the firm front post leg while the throwing arm extends long forward-across and the back leg kicks high behind the hip before swinging cleanly around into an athletic fielding-ready finish (`+0.60 s`, front foot planted with zero dirt slide).

## Verification

- **Seed 7 (RHP)** `-BbPitchStrip -BbPitchStripStep=10 -BbStagingLog`: `hand_off = 0.1–0.2 cm`, `shift = (0.0, 0.0, 0.0)`, `leg_short = (0.0, 0.0)` at plant/release/follow-through; verified across 171 frames × 4 angles (`side`, `front`, `back`, `top`) and exported to a quad-view 1.0x / 0.25x movie (`pitch_v1_4angles.mov`).
- **Seed 6 (LHP)** `-BbPitchStrip -BbStagingLog`: `hand_off = 0.1 cm`, clean left-handed mirroring.
- **Sim untouched:** client-only presentation change; no sim files modified and no metrics-ledger row required.
