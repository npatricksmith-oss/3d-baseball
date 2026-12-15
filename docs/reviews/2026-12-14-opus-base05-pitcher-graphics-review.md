# Review: PR 7, BASE 05 pitcher graphics (opt-in `-BbBasePitcher`)

Reviewer: Claude Opus 5.5, 2026-12-14. Read-only review. I did not push or change code.

## Result

- **Do not make BASE 05 the default yet.** Keep it opt-in. I found 3 P1 items and 6 P2 items.
- **PR 7 is already merged to main** (merge 2f83e96, 2026-12-14 07:09 UTC). The new mesh is opt-in. But the new arm motion in `BbPose.cpp` is **not** opt-in: all pitchers on the old figure use it now (P2-1).
- **The local audit passes again here** (prepare, sample, gear, audit: 291 windup and 201 stretch poses, all PASS). But the audit checks a pose path that the game does not use (P1-1).
- **Left-handed pitchers:** the mirror logic is correct for all joints except the thumbs. A lefty's throwing thumb turns about a wrong axis, about 40° off at full grip (P1-2).
- **Performance at review time:** only the pitcher used the mesh. See [P1-3](#p1-3-the-mesh-cannot-go-on-all-players-as-it-is) for the subsequent LOD, bounds and GPU results.
- **I could not run Unreal** (no engine in this cloud machine). Unreal playback, GPU cost and the in-game mitt and ball contact stay unverified.

## What I checked

- All C++ changes: `BbBasePitcher.cpp`, `BbBaseRetarget.inl`, `BbFigure.cpp/.h`, `BbDirector.cpp`, `BbPose.cpp/.h`, `run.sh`, `check-base-pitcher.sh`, `import_base.py`.
- I ran `prepare.py`, `sample.py`, `gear.py`, `audit.py` (4.6 s). Output is the same as the PR text.
- I made a mirror test (scratch, not committed): for each of the 492 preview poses, I ran `Retarget` on the right-handed pose and on its mirror built the same way as `SyncBasePitcher` (X flipped, sides swapped, quaternion `(x,-y,-z,w)`). Then I compared each joint with its mirror.
- Mesh counts from `out/pitcher/skin.npz`: 418,226 vertices, 801,738 faces, 4 bone weights per vertex, 34 bones, one material.

## P1 findings

### P1-1. The audit checks the preview pose, not the game pose

`sample.h` builds the pose that `audit.py` checks. It adds many changes that the game follower (`SyncBasePitcher`) does not have:

- Forearm roll and wrist flex (`m.Roll`, `m.WristFlex`). The game sets neither, so they are 0.
- Its own grip curves. The game uses `SetGrip` values.
- The pelvis raised by 3.6 cm + 4.0 cm for BASE's longer legs. The game uses the mannequin pelvis.
- Elbow and wrist offsets, the hands-together pocket turn (`orient`), and 3 passes for foot-on-ground contact. The game has none of these.

Thus the 291/201-pose PASS and the grip measurement at release show the preview only. In the game, the hand at release has no wrist flex and no roll. Thus the palm and fingers around the ball will look different from the movie.

The game check is weak too. `check-base-pitcher.sh` fails only if the elbow, wrist, knee or ankle bones are more than 1 mm from the driver. `Retarget` puts these bones at the driver points by design, so this check proves only that the asset loaded.

**Fix:** Make the follower and the audit use one pose function. Either move the roll, wrist flex and grip curves into `BbBase::Retarget` or the follower, or record the game's `Pose` inputs from a pitch strip and run `audit.py` on them. Add one check that the ball is in the fingers at release in the game.

### P1-2. Left-handed thumb turns about a mirrored-wrong axis

`BbBaseRetarget.inl:94`:

```cpp
const FVector ThumbAxis(-Sign*0.36835, 0.04873, -Sign*0.42844);
```

My mirror test: all 34 joint points match to 0.0000 cm, and all joint turns match, except `thumb_l` (21) and `thumb_r` (33). A 10 cm probe on the thumb is up to 7.2 cm off. That is about 40° at full grip. The finger turn (`Across`, `Sign*0.241`, `Sign*0.674`) is correct.

Why: when you mirror a turn about axis (x, y, z), the axis becomes (x, -y, -z) (an axial vector). With `Sign` on both X and Z, the left and right thumbs are not mirrors of each other. The Z part must not change with `Sign` (or Y must change instead).

Which side is correct: the audit measured the grip on the right hand only, so the right thumb is probably correct and the left thumb is wrong. Effect:

- A left-handed pitcher's throwing thumb does not wrap the ball. It can go through the ball or stand out.
- A right-hander's glove thumb is also wrong, but it is mostly in the mitt. It can go through the mitt.

**Fix (to confirm with the preview):** `ThumbAxis(-Sign*0.36835, 0.04873, -0.42844)`, then run the mirror test again and look at a left-handed grip close-up.

### P1-3. The mesh cannot go on all players as it is

**Partly addressed, 2026-12-14.** The opt-in pitcher now uses [four levels of detail](../../art/pitcher/README.md#rebuild-and-check-the-unreal-levels-of-detail) and a 1.2 bounds scale with extra depth along the stride. The hidden mannequin no longer dictates the skin's LOD. At 1600×900 the 5° TV camera selected LOD2 (64,131 triangles), the same camera widened to 14° selected LOD3 (16,026 triangles, about 100 px tall), and the close side view selected LOD0. See the GPU results below. Per-team colors, player names and numbers remain open before expanding beyond the pitcher.

**Bounds check.** Skinning the logged game poses at 10 ms intervals (291 right, 290 left) left at least 11.6 cm of clearance inside the box. A temporary camera test put the torso at each side of the TV and close side views through the seed 7 delivery, from −2.30 to +0.60 s at 50 ms intervals. All 236 captures showed the pitcher at the edge. No disappearance or popping was seen.

**Material follow-up.** Keep `M_Larks` two-sided for now. The FBX has one material slot for the whole figure. The kit alone has 15,806 edges used by only one triangle after grouping positions to 0.01 mm and dropping collapsed faces (`art/pitcher/kit.npz`). A single switch would also cull back faces on open pieces. Separating closed panels from open pieces needs new material assignments in the export and import, plus inspection from both sides at each LOD.

#### Original findings

- 801,716 triangles and 418,226 skinned vertices for each figure. The uniform is 91% of these (kit 730,908 faces; body 111,376 before the hidden-body faces are removed).
- No LODs. A pitcher that is 100 pixels tall on the TV camera draws all 801,716 triangles. Most triangles are then smaller than one pixel, and the GPU does those badly.
- `M_Larks` is two-sided (`import_base.py`), so the GPU cannot drop back faces.
- `SetBoundsScale(2.5f)` makes the bounds bigger, so culling and shadow cascades include the mesh more often.
- The mesh casts shadows (`SetShadows`), so it is drawn again in each shadow pass.

Estimate for all players (9 fielders, batter, up to 3 runners, 4 umpires = 17): about 13.6 million skinned triangles in the main pass only, plus shadow passes. With the GPU skin cache, each figure also keeps its own skinned copy of the vertices. This is an estimate from counts, not a measurement.

Also, one texture (`Larks.png`) holds one club's colors, and the name and number are geometry. Thus every BASE pitcher wears the same Larks uniform and the same number, for both teams. `Dress()` team colors and numbers do not apply.

**Fix before default for all players:**

1. Make LODs. Unreal has a built-in skeletal mesh reduction tool (Skeletal Mesh Reduction plugin, LOD Settings, Number of LODs) and a script call `RegenerateLOD` ([Epic: Skeletal Mesh LODs](https://dev.epicgames.com/documentation/en-us/unreal-engine/skeletal-mesh-lods-in-unreal-engine); [UE 4.26 API: RegenerateLOD](https://docs.unrealengine.com/4.26/en-US/API/Plugins/EditorScriptingUtilities/UEditorSkeletalMeshLibrary/RegenerateLOD/index.html)). A target of about 30–60k triangles for LOD0 in game is common for sports figures (my estimate, not sourced). Do not count on Nanite for skinned meshes: Epic forum posts say it is still experimental in 5.8 ([forum: status of skinned meshes and Nanite](https://forums.unrealengine.com/t/status-of-skinned-meshes-and-metahuman-and-nanite-support/2835575)).
2. Use a one-sided material where the cloth has thickness. Keep two-sided only on open edges.
3. Set bounds scale near 1.2 and test for popping.
4. Make the uniform texture per team and the number per player before more than one pitcher uses it.
5. Measure GPU time in Unreal (`stat gpu`, `stat unit`) with 1 and with 17 BASE figures on the TV camera.

#### P1-3 follow-up measurements (2026-12-14)

The normal TV pitch went from **4.08 to 3.71 ms** of GPU time per frame on a Radeon RX 6700S (Linux, RADV, Unreal 5.8.4, Vulkan SM5). These are whole-scene medians in milliseconds, including the park and the other players. Each column is measured separately.

| BASE figures | Mesh and bounds | GPU time | Base pass | Shadow depths | Render velocities |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | Original, LOD0, 2.5 | 4.081 | 0.459 | 0.580 | 0.285 |
| 1 | Automatic LOD2, 1.2 | 3.714 | 0.240 | 0.207 | 0.038 |
| 17 | Original, LOD0, 2.5 | 16.472 | 3.908 | 6.032 | 3.928 |
| 17 | Automatic LOD2, 1.2 | 4.176 | 0.457 | 0.562 | 0.305 |

For one figure, run this on each revision with its own generated assets. The original was `29372529`. Use the CSV path in Unreal's log. Check the final resolution in the log too, since this offscreen device shrank the window without `-ForceRes`.

```bash
client/run.sh 7 -BbBasePitcher -BbStagingLog -BbUncapped -RenderOffscreen -ForceRes \
  -unattended -NoSound -benchmark -fps=240 -csvCaptureFrames=600 -csvGpuStats \
  -ExitAfterCsvProfiling -BbBenchSeconds=40
```

The captures used 1600×900, the default 5° TV lens and a fixed 1/240 s simulation step so each run followed the same windup. For each run take data rows 121–540 (420 frames) of `GPUTime`, `GPU/Basepass`, `GPU/ShadowDepths` and `GPU/RenderVelocities`. This skips startup and stops before release. Check `BB_BASE05 lod=` for the selected level.

The 17-figure stress test added 16 poseable components in a temporary build. Each skinned the same 34-joint motion separately and cast shadows. All stood at the pitcher's distance, nine across at 95 cm spacing and eight offset above them by 195 cm. A screenshot and frame 300's render flags confirmed all 17 in view. This measures drawing that much detail together. It does not simulate 17 independent players spread across the field. The extra components and camera tests are absent from gameplay.

## P2 findings

- **P2-1. The new arm motion is not opt-in.** `BbPose.cpp` `Delivery()` is the shared delivery for all pitchers. The new `Arm` track and the chest, head and glove tracks change the old figure too, with or without `-BbBasePitcher`. The release time is the same. The wrist path near release is new. Check the default pitch strip (`check-pitch-strip.py`) on the old figure, or put the new tracks behind the flag.
- **P2-2. First-pitch hitch.** `InitBasePitcher` uses `LoadObject` (synchronous) for a 24 MB FBX import on the first pitch. Load it at level start, or load it asynchronously.
- **P2-3. Ball and mitt contact in the game.** The ball is placed from the driver's grip point (`Delivery(0)` in `BbDirector.cpp:4745`), but the BASE hand has its own length and turn. The legacy mitt stays on the driver hand bone while the BASE glove-hand fingers close inside it. Neither is checked in the game (the README says so). This links to P1-1.
- **P2-4. Body and limb lengths differ.** `Retarget` keeps the driver's elbow, wrist, knee and ankle points but BASE bone lengths. The skin stretches between these points. The spine spreads the torso difference, but the arms and legs do not. Check the sleeve and pant seams at full arm length in the game.
- **P2-5. Large binary files in normal Git.** `BASE05.fbx` (24 MB), `kit.npz` (21 MB), `athlete.npz` (3 MB), `mitt.npz` (2 MB) are in normal Git, not Git LFS. Each new version adds the full size to the repository. Think about LFS before LODs or new uniforms are added.
- **P2-6. Bone set cost (small).** `UPoseableMeshComponent::SetBoneTransformByName` in component space builds a full pose for each call; 34 calls per frame for each figure. This is small for one pitcher, but measure it if 17 figures use it.

## Correct as written (checked)

- **Opt-in gate:** `SetBasePitcher` returns at once without `-BbBasePitcher`. If the asset is missing or the bind is wrong (size check 39.6 cm shoulders, 172.76 cm root to head, grip forward), it logs an error and keeps the old figure. Fallback is good.
- **Only the fielding pitcher** gets the mesh (`bFielder && Position == 1`). Figure shots turn it off.
- **Hide and show of old parts:** with BASE on, all old parts are hidden except the mitt. With BASE off, they come back. The `EBbWear::Always` change keeps the old hand rules.
- **Glove side:** I checked all 4 cases (right/left thrower, mirrored or not). The glove grip goes to the correct BASE hand in each.
- **Mirror:** skin scale −1 cancels the actor mirror; points X-flipped, sides swapped, turns `(x,-y,-z,w)`. My test shows all joint points and all turns except the thumbs match the mirror exactly.
- **Release timing:** the follower runs on the driver's bone-finalized event with a tick prerequisite, so it uses the same frame as the driver. The release clock is not changed.
- **Arm solve:** the new wrist target is at full reach from the elbow direction, so the two-bone solve cannot flip the elbow. The audit shows a continuous arm circle.

## Suggested order

1. Fix the thumb axis (P1-2). Small change; check with the mirror test.
2. Join the preview and the game pose path, and add a ball-in-fingers check in the game (P1-1, P2-3).
3. Run `check-base-pitcher.sh` on the Unreal worker, look at a left-handed strip, and measure GPU time for 1 figure.
4. Make LODs, one-sided material, smaller bounds, per-team texture (P1-3). Then measure 17 figures.
5. Only then decide on default.
