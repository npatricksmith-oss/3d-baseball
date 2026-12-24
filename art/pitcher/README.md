# BASE 05 • Uniform 12 pitching review

The first five shots keep the Uniform 11 edit times. The wide shots leave room for the cleats. Slow-motion stops are labeled FRAME HOLD. For an uninterrupted view of the head and the motion from the break through recovery, start at 00:22.93. The separate comparison movie pairs the original and revised versions at the same time relative to release.

| Main movie | What to check |
| --- | --- |
| 00:00–00:02.93 | Full-speed windup. The pitcher rises over the rubber, loads the drive leg, braces on the lead leg and lets the rear cleat come through. |
| 00:11.00 | The point of the chin stays attached to the jaw as the neck turns above the collar. The peak angle between the head and chest forward directions dropped from 107° to 80°. |
| 00:13.63–00:16.63 | The hand drops past the hip as the elbow leads. Shoulder rotation brings the forearm up with a bent elbow. The hand trails the chest turn and accelerates through release. |
| 00:15.23 | The thumb and fingers wrap around a 73.4 mm ball. The ball separates as the wrist comes over and the hand opens. |
| 00:22.63 | The arm decelerates in front of the jersey. The glove stays higher near the chest to leave space for the forearm. The hand then clears the lead knee as the trailing leg swings through. |
| 00:22.93–00:28.77 | Close-up of the head, then a continuous three-quarter view. |

## Blender

Open BASE05-Delivery.blend in Blender 4.3. It opens at foot plant in Windup. Select the armature in the Action Editor to switch to Stretch. Both actions use centimetres and 100 frames per second. The uniform texture is packed. The movie uses a separate studio shader and the same joint tracks.

| Event | Frame |
| --- | ---: |
| Windup start | 1 |
| Stretch start | 91 |
| Knee lift | 147 |
| Hand break | 185 |
| Front foot plant | 214 |
| Layback | 227 |
| Release | 231 |
| Follow-through | 251 |
| Recovery | 291 |

## What the code changes

- The shared C++ delivery in `client/Source/BaseballClient/BbPose.cpp` guides the upper arm, rotation about its long axis and elbow flexion. The wrist follows from the skeleton's segment lengths. This prevents the elbow from switching sides when the wrist crosses its old guide. The trunk, head, glove tuck and windup ankle curves also change. The release clock and simulation flight are unchanged.
- `BbBaseRetarget.inl` distributes rotation through the shoulder, elbow and forearm. It also handles the grip and keeps the rear shoe from snapping as the toe turns down.
- `prepare.py` assigns the front of the jaw to the head and derives the support points of the rigid shoes. `sample.h` fits the 188 cm BASE body to a 1-in-12 mound, adds wrist flexion and roll, and places the joined hands around the inspection mitt. `gear.py` carries the ball in that grip through frame 231 and supplies an illustrative fastball thereafter.
- These are authored poses and inverse kinematics. The rig has grouped fingers, fixed eyes and skinned clothing. It does not simulate muscle forces, separate fingertips, dynamic cloth or every possible collision.

## Rebuild and checks

From the root of the extracted source package or the project checkout, run the following commands.

```bash
bash art/pitcher/build.sh
bash art/pitcher/movie.sh
```

The build uses Python 3, NumPy, SciPy, Pillow, g++ with C++17 and Blender 4.3. The movie adds ModernGL, EGL, FFmpeg and DejaVu Sans. Outputs go to `out/pitcher`. To render the side-by-side movie, run `python3 compare.py /path/to/uniform11/out/pitcher` from `art/pitcher` with a saved Uniform 11 build.

Without Blender, `bash art/pitcher/check.sh` runs every check that does not need it: `prepare.py`, `sample.py`, `gear.py`, `audit.py`, `mirror_test.py` and `grip.py`. On a machine without g++ or NumPy (the owner's laptop), use Unreal's bundled clang and uv:

```bash
T=~/UnrealEngine/5.8.4/Engine/Extras/ThirdPartyNotUE/SDKs/HostLinux/Linux_x64/v26_clang-20.1.8-rockylinux8/x86_64-unknown-linux-gnu
CXX="$T/bin/clang++ --sysroot=$T" uv run --no-project --with numpy --with scipy --with pillow bash art/pitcher/check.sh
```

### Mirror test (left-handed pitchers)

A left-handed pitcher is drawn from the right-handed motion seen in a mirror (`BbBase::Mirror` in `BbBaseRetarget.inl`, the same function the client's follower uses). `mirror_test.py` builds `mirror_test.cpp` with the shim and, for each of the 492 sampled poses, retargets the pose and its mirror. Every joint, both thumbs included, must be the mirror of its partner: the point to 0.00001 mm and a 10 cm probe on each axis of its turn to the same. It prints one line per joint and fails if any joint is off. Run it after `sample.py` (which writes `out/pitcher/wind.pose` and `set.pose`):

```bash
cd art/pitcher && python3 sample.py && python3 mirror_test.py
```

The test cannot say which side is right. `grip.py` does that: it skins the mesh in Python and measures the ball against the bare throwing hand (verify_reload.py's grip test, -0.1 to +0.5 mm) and against the thumb's own skin (within 1 mm). It checks the right hand at the held preview poses and, from `mirror_test`'s output, the right hand and the left-handed mirror at release.

The sampler compiles the delivery, windup and two-bone solver from the client sources. `audit.py` checks 291 windup and 201 stretch samples. Checks cover joint lengths, head rotation, rigid jaw weights, elbow bend and rotation, wrist angles, shoe support, lead-foot drift, release direction and clothing seams. Blender checks keyed joint positions and reimports the FBX to verify its bind pose, weights and UVs. On reload, it checks prop attachments and ball clearance through separation. At selected poses it also checks forearm and hand triangles against the torso, legs and mitt, and measures the grip against the surface of the ball.

The evaluated athlete, Uniform 11 garment and Cedar Hollow mitt arrays are included. The optional pattern and mitt extraction scripts require their original authoring scenes. The underlying MakeHuman HM08 base and macro targets carry CC0 declarations. The Larks lettering uses DejaVu Serif Bold. See DejaVu-license.txt.

## Unreal integration

The optional client patch targets 3d-baseball at `e17ef210`. The source archive includes the C++ files needed by the standalone sampler and a separate patch for the client. In a clean checkout apply `client.patch` once, then copy the archive's `art/` directory and the two assets `BASE05.fbx` and `Larks.png` into their matching paths. The patch includes the importer, launcher changes and opt-in follower. It excludes the FBX and texture. The FBX is a bind mesh. Playback comes from the client.

On a Linux Unreal 5.8 worker with the project and mannequin assets installed, set `UE_ROOT` or use `~/UnrealEngine/5.8.4`. Use `client/run.sh 7 -BbBasePitcher` for interactive playback or `client/check-base-pitcher.sh` for the automated pitch strip. The importer updates the generated assets in `/Game/BasePitcher/`. The strip writes fixed screenshot names under `client/Saved/Shots`. Retain older captures separately.

### What the game draws

The game and the preview pose BASE 05 with the same code in `BbBaseRetarget.inl`: `DeliveryHands` (the grips, wrist flex and forearm roll through the delivery), `Mirror` (a left-hander), `Retarget` and `GripOffset` (where the ball sits in the fingers). The game takes the body's joints from the Unreal driver; the preview makes its own with BASE's bone lengths and adds staging the game does not need (the pelvis raised for BASE's longer legs, the hands nested in the inspection mitt, the cleats on its 1-in-12 mound). While the BASE pitcher holds the ball the game draws it at `GripOffset` in his fingers, not on the old figure's grip 3 cm short of it; it leaves from the sim's release point as before.

With `-BbPitchStrip` the game logs the BASE bind once and, for each delivery sample, its 34 joints and the ball where it drew it (`BB_BASE05 pose`). `python3 audit.py --game LOG` checks those: the bind is the preview's, so the mesh skinned here is what the game drew; the ball must be in the throwing hand's fingers from the hands' break to release (the preview's tolerance) and the thumb on it at release. `client/check-base-pitcher.sh` runs it on a right-handed (seed 7) and a left-handed (seed 6) pitcher.

The Unreal driver owns its equipment, release reach, handedness and terrain contact. These can differ from the right-handed local preview. See [the look check](../../docs/reviews/2026-12-14-pr7-look-check.md) for the in-game mitt, the left-handed pitcher and the known rear thigh clearance failure on both BASE strips.

### Rebuild and check the Unreal levels of detail

The first launch with `-BbBasePitcher` runs `client/Build/BasePitcher/import_base.py` when the assets are missing or the importer, FBX or texture has changed. Allow several minutes for Unreal's skeletal mesh reduction. The generated files stay under `client/Content/BasePitcher/` and out of Git. These commands force another build and log the normal TV view from the repository root.

```bash
touch client/Build/BasePitcher/import_base.py
client/run.sh 7 -BbBasePitcher -BbStagingLog -RenderOffscreen -ForceRes -unattended -BbBenchSeconds=4
```

`build_lods` sets the reduction percentages and screen sizes, then calls Unreal's `regenerate_lod`. Each reduced level comes from LOD0 and keeps all 34 joints. The counts below are Unreal 5.8.4 render triangles. Blender's FBX check reports 801,716 for the source.

| Level | Original triangles retained | Render triangles | Switch below | Example |
| --- | ---: | ---: | ---: | --- |
| LOD0 | 100% | 801,738 | Full detail | Close face, hands and ball grip |
| LOD1 | 25% | 200,426 | 0.95 | Medium view |
| LOD2 | 8% | 64,131 | 0.70 | Default 5° TV pitch |
| LOD3 | 2% | 16,026 | 0.26 | Wider TV view, pitcher about 100 px tall at 1600×900 |

Unreal compares the projected bounds diameter with the screen size. A 0.025 margin on the return to finer detail prevents rapid switching. BASE chooses independently of the hidden mannequin. The component scales its bounds by 1.2. The importer extends just the stride axis (local Y) by 60 cm behind and 90 cm ahead because the bind pose is only 38 cm deep.

Look for `BB_BASE05 lod=` and `screen=` in `client/Saved/Logs/BaseballClient.log` after the first few frames. `client/check-base-pitcher.sh` checks the triangle counts and forces LOD0 for both grip strips, then tests automatic LOD2 selection in a separate TV run. See [P1-3](../../docs/reviews/2026-12-14-opus-base05-pitcher-graphics-review.md#p1-3-the-mesh-cannot-go-on-all-players-as-it-is) for the GPU measurements and the reason the shared material stays two-sided.

## In the browser, for comparison

`browser/` puts BASE 05 on the mound of the Three.js viewer beside the game's own pitcher. The game does not use it. [The comparison of 2026-12-24](../../docs/reviews/2026-12-24-base05-browser-comparison.md) keeps the game's model. From the repository root:

```bash
pip install numpy scipy pillow meshoptimizer
bash art/pitcher/check.sh                      # the skin and the sampled delivery
python3 art/pitcher/browser/gltf.py            # four .glb files in out/pitcher/browser
(cd threejs && npm ci && npm run export)
node art/pitcher/browser/check.mjs             # the browser's pose code against the client's
node art/pitcher/browser/serve.mjs             # the viewer, with BASE 05 pitching
node art/pitcher/browser/compare.mjs pictures  # side-by-side pictures (needs Playwright)
node art/pitcher/browser/compare.mjs measure   # grip, stretch and drawing times
```

In the browser's console, `base05.on = false` shows the game's own pitcher and `base05.level = 8` picks a level of detail. The change shows at the next picture.

`serve.mjs` swaps two of the viewer's files for the stand-ins `rig.js` and `camera.js` while it runs. `base-rig.js` holds the pose code. A change to `BbBaseRetarget.inl` needs the same change there, and `check.mjs` fails until they agree.
