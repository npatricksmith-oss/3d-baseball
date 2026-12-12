# Independent Review: `bf8a05af..32ac7716` (`PitchCamFov` Tightening)

Scope reviewed from the provided diff and excerpt of `BbDirector.cpp` and `BbDirector.h` (no tools run, no workspace edits).

## Summary & Invariants

- **Gameplay & `AGENTS.md` invariants:** Unchanged. The diff touches only Unreal camera FOV (`8.5f` → `PitchCamFov = 5.f`) in `BbDirector.h` and `BbDirector.cpp`; Rust simulation, determinism, RNG, event sourcing, crate boundaries, and physics authority are unaffected. Unreal client rules remain satisfied (C++ camera wiring only, no gameplay physics in UE, no binary assets).
- **Startup & return from other modes:**
  - `BeginPlay()` (`BbDirector.cpp#L362-L368`) initializes `Camera` at `ToUE(-9, 136, 16)`, `CamLook = ToUE(0, 6, 1.0)`, `ShownCam = 0`, and `SetFieldOfView(PitchCamFov)`.
  - Every visible alternate camera branch in `UpdateCamera()` (`bFixedCam` → `2`, `CameraMode == 2` → `2`, `CameraMode == 3/4` → `4/5`, `bHomeRunCut` → `3`) sets `ShownCam != 0`, so returning to `!bFollow` triggers `Want != ShownCam` (`0 != ShownCam`) and restores `ToUE(-9, 136, 16)`, `ToUE(0, 6, 1.0)`, and `PitchCamFov`.
  - *Note:* The body of the `bFollow` branch (`bBallInPlay || CameraMode == 1`, `Want = 1`) after `HomeCamAtM` is truncated in the provided excerpt, so `bFollow` setting `ShownCam = 1` is inferred rather than directly observed.

## Independent 16:9 Projection

Camera pose in sim coordinates (m): eye `E = (-9, 136, 16)`, look `L = (0, 6, 1.0)`, forward `f = (9, -130, -15) / sqrt(17206)` (`|d| = 131.172 m`). With UE `Roll = 0` (`world up = +Z`) and `ToUE` swapping XY, screen-right (`-X` toward 3B) is `r = (-130, -9, 0) / sqrt(16981)` and screen-up is `u = (135, -1950, 16981) / (sqrt(16981) * sqrt(17206))`.

`UCameraComponent::SetFieldOfView(5.f)` sets **horizontal** FOV = `5.0°` (`tan(2.5°) = 0.0436609`), so at 16:9 (`bConstrainAspectRatio = false`) vertical half-tan is `0.0436609 * 9/16 = 0.0245593` (full vertical span = `0.0491186 * Z_c`).

| Target `(x, y, z)` m | Depth `Z_c` (m) | `X_c` (m, +right/3B) | `Y_c` (m, +up) | 16:9 Half-Frame `(W/2, H/2)` m | NDC `(u, v)` (`[-1, 1]`) | Vertical Edge Clearance |
|---|---:|---:|---:|---:|---:|---|
| Rubber feet `(0, 18.44, 0.25)` | 118.93 | -0.86 | -2.16 | (5.19, 2.92) | (-0.165, -0.741) | **0.76 m** above bottom (13.0% up) |
| Bat tip `(+1, 0, 2.8)` | 136.98 | -0.58 | +2.48 | (5.98, 3.36) | (-0.098, +0.737) | **0.88 m** below top (86.9% up) |
| Bat tip `(-1, 0, 2.8)` | 136.84 | +1.41 | +2.46 | (5.97, 3.36) | (+0.236, +0.733) | **0.90 m** below top (86.7% up) |
| Catcher `(0, -1, 0)` | 138.22 | +0.48 | -0.19 | (6.04, 3.39) | (+0.080, -0.057) | **3.20 m** above bottom (47.1% up) |

At home `(0, 0, 0)` (`Z_c = 137.23 m`), 16:9 full vertical span is `6.74 m`; at rubber `(0, 18.44, 0.25)` it is `5.84 m`. Both horizontal (`|u| <= 0.24`) and vertical (`|v| <= 0.74`) bounds fit comfortably at 16:9.

## Findings

- **P1:** None identified in the inspected diff.
- **P2 — Ultrawide (`>21.5:9`) vertical clipping risk:** Because `bConstrainAspectRatio = false` and UE maintains horizontal FOV by default, widening the viewport past 16:9 shrinks vertical FOV proportionally. At `21:9` (`H/2` shrinks to `2.23 m` at the rubber and `2.56 m` at `(+1, 0, 2.8)`), clearance drops to **0.06 m** under the pitcher's feet and **0.08 m** over the bat tip; at `21.5:9` (`3440x1440`) rubber-foot margin is ~`0.02 m`, and anything wider than `~21.6:9` (e.g., `32:9`) clips both the pitcher's feet and high bat tips.
- **P3 — Minor header rounding (`5.9 m` vs `5.84 m`):** `BbDirector.h#L675` states `5.9 m vertically at the rubber and 6.7 m at home`; exact projection at `(0, 18.44, 0.25)` is `5.84 m` (`5.8 m` rounded to 0.1 m) and `6.74 m` at `(0, 0, 0)`.
- **P3 — Duplicated pitch-camera pose literals:** `PitchCamFov` is now shared, while `ToUE(-9, 136, 16)` and `ToUE(0, 6, 1.0)` remain duplicated between `BeginPlay()` and `UpdateCamera()`, risking future drift between startup and cut-back framing.
- **P3 — Telephoto magnification check:** Tightening `8.5°` → `5.0°` increases linear magnification by `1.7x` at `119–138 m` depth; mesh/stance/follow-through clearances and shadow/LOD stability at that zoom require visual confirmation.

## Verification

- Static diff/code inspection and independent 3D perspective projection math performed analytically (no tools executed).
- **Not run here:** C++ build/compile, headless `bFollow` transition check beyond the excerpt, and saved replay visual render (left to Coordinator).

## Resolution

Gemini 4 Hydrogen (High) reviewed the supplied diff and camera branches. The Coordinator confirmed that the follow branch sets ShownCam to Want. Commit d551e90c shared the lens and pose in SetPitchCamera and corrected the rounded height. No second review for that small refactor.

The assumed horizontal lock does not apply here. Unreal 5.8.4 BaseEngine.ini sets LocalPlayer to AspectRatio_MaintainYFOV. The final client rendered seed 7855 play 2 with -BbShots=16 -BbShotStart=0.6 -BbShotEvery=0.2 at 1280×720 and 1920×540 (-ForceRes). Both kept the bat, plate and pitcher in frame through the delivery, with the same vertical framing and no visible change of detail in sampled frames. No lens override needed.
