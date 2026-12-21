# Handoff: Rework Batter Swing Using Restored Research Notes (2026-11-28)

> **Merged 2026-11-30.** The owner picked this version over Claude Fable's (`work/fable-swing`, deleted). Dated record; current state is in GitHub Issues and player-visuals §9.

**Branch:** `work/base-swing-visuals` (HEAD `938c1ae`; `main` clean at `f9da8a3`).  
**Archive (read-only, DO NOT build on):** `archive/swing-and-body-experiments` (holds the old 35-DOF force-driven muscle swing).

## 1. Rules & Architecture

- **Architecture:** Causal Forward Kinematic Chain in Rust + procedural full-body UE5 swing. Do **not** build on the archived force-driven muscle sim.
- **Q41 (Sources & Licence):** Every number in the base swing rests on **Fortenbaugh (2011)** ([4-miami-study.md](research/swing/4-miami-study.md)) and **Welch et al. (1995)** ([3-welch-1995.md](research/swing/3-welch-1995.md)). **OpenBiomechanics** ([6-openbiomechanics.md](research/swing/6-openbiomechanics.md)) is **CC BY-NC-SA 4.0 (non-commercial)** — cross-check only; never ship its numbers or commit its data to git.
- **Q42 (No Telegraphing):** Load, inward coil, stride, and early hip turn happen on **every pitch** (swing or take) and are held up cleanly on a take.
- **Invariant D4:** During the sim's swing (`StartT`..`EndT`), the bat is the sim's exact `(bat_knob, bat_tip)` and both hands stay locked to the handle (`0.0 cm` error in `-BbStagingLog` `BB_SWING`).

## 2. What Is Already Built on `work/base-swing-visuals`

- `5e241a1` — 8-phase UE5 base swing (`client/Source/BaseballClient/BbPose.h`, `client/Source/BaseballClient/BbPose.cpp`, `client/Source/BaseballClient/BbDirector.h`, `client/Source/BaseballClient/BbDirector.cpp`), client-driven high-wrap follow-through past `EndT`, and `-BbSwingStrip` headless 10 ms 3-angle capture (`side`, `pitcher`, `top`) for first `hit`, `whiff`, and `take`.
- `f52aa40` — In-game `C`-key camera modes: `batter side` (`-BbCamera=3`, across plate, auto-flips LHB/RHB) and `batter overhead` (`-BbCamera=4`).
- `93c6cb8` — Fixed chest-local `S.Elbow` pole frame (`FBbSkeleton::Solve` rotates `S.Elbow` by chest rotation `Dc`: `+Y` = in front of chest, `+X` = left/lead, `-X` = right/trail), eliminating lead-arm-through-chest clipping, and balanced launch posture.
- `938c1ae` — Restored docs/research/ (index: [swing-references.md](swing-references.md)) (14 swing notes + 16 body notes).

**Owner live feedback (on `f52aa40`):**
1. Lead arm clipping through chest — fixed in `93c6cb8` (re-verify across full 10 ms strip after rework).
2. Batter leaning back at launch — fixed in `93c6cb8`.
3. **Bat goes flat pointing back at the catcher on high pitches (seed 7 play 5)** — caused by **Swing v2's 2D planar circle** in `sim/crates/bb_agents/src/swing.rs` integrating backward in a flat plane. Fix in Phase 2.

## 3. Biomechanics Deltas vs Restored Research (`docs/research/swing/swing-synthesis.md`)

Current `BbMotion::Swing` was authored before `docs/research/` was restored. Rework it against [swing-synthesis.md](research/swing/swing-synthesis.md):

| Area | Current `BbPose.cpp` (`93c6cb8`) | Fortenbaugh [4] & Welch [3] Target |
| :--- | :--- | :--- |
| **Hip–shoulder separation** | Peaks ~45–48° | **Small: 18–22°** peaking at **−103 ms**, closing to **~2°** at contact (pelvis **77°**, torso **75°**). |
| **Coil & early hip turn (Q42)** | Pelvis −18°, chest −32°; hips wait for `TurnDeg > 0` | Pelvis **−21°** (−250 ms) and trunk **−22°** (−186 ms) together (**~2° sep at plant**); hips open from **−170 ms** on every pitch, held up on a take. |
| **Stride direction & width** | 44→59 cm, lands 42° open | Lands **closed (~11 cm / 12° closed)**, toe-to-toe **42% of height (~77–85 cm)**, soft toe touch earlier (**−340 ms** scaled to pitch flight); foot opens *after* contact (49→36° by +60 ms). |
| **Pelvis translation** | −3 cm back, +12 cm forward | Drifts **back ~6 cm** in stance/load, then **forward 23 cm total** by contact (7+11+5 cm), rising ~5 cm into contact. |
| **Knee flexion** | Approximate `PelvisZ` drop/rise | Lead knee **36–48°** stance → **~48°** at plant → extends to **15–18°** at contact (peak **11°** at +73 ms); rear knee **45–54°** at contact. |
| **Trunk bend swap** | Fixed plate hinge + small rearward tilt | **~25° forward bend** at plant → swaps to **~20° side-bend toward rear leg + 9° extension** at contact; torso continues **75→135°** by +200 ms (**60° past pelvis** at 95°). |
| **Elbows & extension** | Generic pole interpolation | Both elbows **still bent at contact** (rear **81°**, lead **56°**), extending straight **+50–100 ms** after contact (rear min 37° at +83 ms, lead 42° at +43 ms), then lead elbow re-flexes into wrap. |

## 4. Reading Order for Next Session

1. [docs/research/swing/swing-synthesis.md](research/swing/swing-synthesis.md) — full timeline, kinematic sequence, and 10 gaps.
2. [docs/research/swing/4-miami-study.md](research/swing/4-miami-study.md) (Fortenbaugh 2011) and [docs/research/swing/3-welch-1995.md](research/swing/3-welch-1995.md) (Welch 1995).
3. [docs/research/swing/launch-position.md](research/swing/launch-position.md) and [docs/research/swing/12-real-swing-on-the-figure.md](research/swing/12-real-swing-on-the-figure.md).
4. For Phase 2 (Causal Forward Kinematic Chain in Rust): [docs/research/swing/9-step0-data.md](research/swing/9-step0-data.md), [docs/research/swing/10-swing-length-by-bat-speed.md](research/swing/10-swing-length-by-bat-speed.md), [docs/research/swing/11-stance-depth.md](research/swing/11-stance-depth.md), and [docs/research/body/0-owner-walkthrough.md](research/body/0-owner-walkthrough.md).

## 5. Build, Capture & Verification Commands

- **Build UE5 client (~6–15 s incremental):**
  ```bash
  ~/UnrealEngine/5.8.4/Engine/Build/BatchFiles/Linux/Build.sh BaseballClientEditor Linux Development -project="/home/natex/Projects/3D Baseball/client/BaseballClient.uproject"
  ```
- **Headless 10 ms 4-angle swing capture + hand-to-handle check:**
  ```bash
  rm -f "client/Saved/Shots/swingstrip_"*.png
  taskset -c 0-7 nice client/run.sh 7 -RenderOffscreen -BbSwingStrip -BbStagingLog
  python3 client/check-swing-strip.py
  ```
  Verify `BB_SWING` shows `low_off=0.0 high_off=0.0 cm` on every contact, and visually inspect contact sheets across all 4 angles (`side`, `pitcher`, `catcher`, `top`).
- **Live check in Unreal:** `client/run.sh 7 -BbCamera=3` (press `C` for `batter overhead`, `-` for `0.25x` slow-mo, `R` to replay).
- **Docs check:** `python3 bin/check-docs.py`
