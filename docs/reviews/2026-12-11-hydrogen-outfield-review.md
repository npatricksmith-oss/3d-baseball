# Outfield camera review by Gemini 4 Hydrogen (High)

## Verification

Ran `python3 /tmp/test-lens-data.py` (exit code `0`):
- **Frames:** `50` PNGs in `client/Saved/Shots` passed `1280x720` dimension checks.
- **Sampled play (`play=42`, `37` samples):**
  - Bounds and monotonicity passed (`9.0 <= fov <= 70.0`), starting at `fov=70.0`, reaching minimum `fov=18.7` (`want=16.2`, `from_home=70.6`, `out=0.94`, `throw_in=0`) at `t=6.15`, and returning to `fov=70.0` (`want=70.0`, `out=0.00`, `throw_in=1`) at `t=10.67`.
  - **Target (`want`) vs. actual smoothed zoom (`fov`):** Halving `HomeCamOutViewM` (`44.f` → `22.f`) and `HomeCamTightFov` (`18.f` → `9.f`) halves the *target* framing width/angle once settled (`2.0` magnification at 100 m, `2.012465125788003` at 150 m in the script's geometric check). In the actual Unreal run, the spring-smoothed `fov` lags behind `want` (`18.7°` vs. `16.2°` at `t=6.15` before `throw_in=1` drives `want` back to `70.0°`), yielding a measured peak horizontal image-scale gain of `2.0027062949354093x` (`36.5°` old min `fov` vs. `18.7°` new min `fov`).
- **Gameplay:** By inspection of the diff in `BbDirector.h`, only private client camera constants changed; no gameplay or sim files were modified (no workspace sim tests were run under the single-command constraint).

## Findings

- **P2 — Full outfield (`out=1.00`, ≥ 75 m) and `HomeCamTightFov` (`9.f`) are not exercised in the captured run:** In `play=42`, the ball peaks at `from_home=71.4` (`out=0.96`) and `want` stops at `15.6°` before `throw_in=1` at `t=6.41`. Neither `out=1.00` nor a settled `want` near `9°` was tested, and `fov` remained `2.5°` wider than `want` at `t=6.15` (`18.7°` vs. `16.2°`), so settled `2x` zoom on deep outfield balls is only verified analytically.
- **P2 — Ball-and-fielder framing is not verified by `/tmp/test-lens-data.py`:** `HomeCamKeepShare` (`1.3f`) and `HomeCamKeepPadDeg` (`2.f`) remain unchanged in `BbDirector.h`, preserving the keep-in-shot intent if `BbDirector.cpp` applies them as a floor on `want`. However, the script only checks PNG headers (`1280x720`) and `fov`/`want` monotonicity/bounds—it does not verify fielder screen-space bounds or inspect the rendered frames to confirm both ball and outfielder stay in shot at `2x` zoom.
- **P3 — `HomeCamZoomInRate` increase (`1.8f` → `2.6f`) tested on only one play:** Matching the zoom-out rate helps shallow flies (`play=42`) close down faster before `throw_in=1` (achieving the `2.003x` peak scale ratio), but single-play coverage does not check whether the faster spring feels abrupt on hard line drives or deep flies.

## Resolution

Hydrogen ran the Python checks on the Coordinator's offscreen Unreal renders. After its first review flagged the lens lag, b940652f raised the zoom-in rate. The baseline and final runs used the same saved play and 1280×720, 30 fps cap, -BbStagingLog -BbShotStart=1.5 -BbShotEvery=0.25 -BbShots=50. Compare the tangent of half each minimum logged field of view. The Coordinator also inspected the approach, catch and throw frames. The right fielder stayed in view across the catch and the camera opened as he threw.

For the deep-ball coverage finding the Coordinator also rendered 32 frames of seed 29344 play 9 and inspected the approach to the wall. At 115 m the full outfield blend was active and the lens settled at 9.8° against a 9.7° target. The 9° hard limit was checked geometrically only. Hard liners and automated screen-space detection remain outside this spot check. Keep the separate play 44 tracking issue open.
