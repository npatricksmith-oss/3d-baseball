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

The sampler compiles the delivery, windup and two-bone solver from the client sources. `audit.py` checks 291 windup and 201 stretch samples. Checks cover joint lengths, head rotation, rigid jaw weights, elbow bend and rotation, wrist angles, shoe support, lead-foot drift, release direction and clothing seams. Blender checks keyed joint positions and reimports the FBX to verify its bind pose, weights and UVs. On reload, it checks prop attachments and ball clearance through separation. At selected poses it also checks forearm and hand triangles against the torso, legs and mitt, and measures the grip against the surface of the ball.

The evaluated athlete, Uniform 11 garment and Cedar Hollow mitt arrays are included. The optional pattern and mitt extraction scripts require their original authoring scenes. The underlying MakeHuman HM08 base and macro targets carry CC0 declarations. The Larks lettering uses DejaVu Serif Bold. See DejaVu-license.txt.

## Unreal integration

The optional client patch targets 3d-baseball at `e17ef210`. The source archive includes the C++ files needed by the standalone sampler and a separate patch for the client. In a clean checkout apply `client.patch` once, then copy the archive's `art/` directory and the two assets `BASE05.fbx` and `Larks.png` into their matching paths. The patch includes the importer, launcher changes and opt-in follower. It excludes the FBX and texture. The FBX is a bind mesh. Playback comes from the client.

On a Linux Unreal 5.8 worker with the project and mannequin assets installed, set `UE_ROOT` or use `~/UnrealEngine/5.8.4`. Use `client/run.sh 7 -BbBasePitcher` for interactive playback or `client/check-base-pitcher.sh` for the automated pitch strip. The importer updates the generated assets in `/Game/BasePitcher/`. The strip writes fixed screenshot names under `client/Saved/Shots`. Retain older captures separately.

The Unreal driver owns its equipment, release reach, handedness and terrain contact. These can differ from the right-handed local preview. The live client, left-handed playback, GPU cost and contact with the in-game mitt still require in-engine verification. This high-detail review mesh has 801,716 triangles and no optimized levels of detail.
