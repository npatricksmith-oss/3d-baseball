# Independent Client Review: `work/hitter-styles`

**Reviewer:** Gemini 4 Neon
**Reviewed Range:** `e226d9f1..31ff1d52` (diff and numbered source packet)
**Scope:** `bin/swing-viewer.sh`, `client/Source/BaseballClient/BbDirector.{h,cpp}`, `client/Source/BaseballClient/BbPose.{h,cpp}`, `client/check-swing-strip.py`, `client/compare-swings.py`

## Summary

The change is client-only and leaves simulation state, RNG, physics authority, and game outcomes untouched. `BbMotion::BattingStyle` derives per-hitter visual offsets deterministically from `PlayerId` and the static stance bat pose at `t = 0`, and `NoteBat()` gates launch detection behind `LoadEndS = 0.22f` (`PRE_SWING_LOAD_S`), keeping pre-launch motion identical between takes and swings.

No P1 defects were found. Two P2 correctness/visual issues and two P3 robustness issues should be addressed, along with four lower-severity risks.

---

## Findings

### P2-1: Stale lineup captures can pass as fresh in `compare-swings.py` and `bin/swing-viewer.sh`
- **Locations:** `client/compare-swings.py:39-44`, `bin/swing-viewer.sh:25-28`, `client/Source/BaseballClient/BbDirector.cpp:5094-5097`
- **Severity:** P2 (verification integrity)
- **Trigger:** `BbDirector` saves lineup shots to fixed, seed-independent filenames (`Saved/Shots/lineup_<batter>_<angle>_<frame>.png`, where `batter` is always `1..9` or `257..265`). Neither `bin/swing-viewer.sh` nor `BbDirector` clears prior `lineup_*.png` files before a run. `compare-swings.py` only checks `path.is_file()` and `path.stem in log` without validating file modification times against the current run or matching an actual screenshot-saved log entry. If `client/run.sh` fails before Unreal truncates `BaseballClient.log` (or `compare-swings.py` is run standalone, or a screenshot write fails while an older PNG remains on disk), stale captures from an earlier seed or build silently pass and are stitched into `lineup_{side}_{angle}.jpg`.
- **Fix:** Remove `Saved/Shots/lineup_*.png` and `Saved/Shots/lineup_*.jpg` before invoking Unreal in `bin/swing-viewer.sh` and abort immediately if `client/run.sh` exits non-zero. In `compare-swings.py`, verify each PNG's `mtime` against the current log/run and match Unreal's screenshot-saved log line with exact filename boundaries rather than a bare substring check.

### P2-2: Pelvis rock (`BatWaggle`) pops discontinuously when transitioning from box reset into the pitch
- **Locations:** `client/Source/BaseballClient/BbDirector.cpp:5331, 5343-5344`, `client/Source/BaseballClient/BbPose.cpp:740, 758-759`
- **Severity:** P2 (visible animation pop on transition into the box)
- **Trigger:** During `bReset`, `BatWaggle` is held at `0.f` while `BatRest` ramps down to `0.f` during `SetLeadS`, so `Set = (1 - Step) * (1 - Rest)` reaches `1.0` before `bReset` clears. On the first tick `bReset` becomes `false` (at negative `PlayTime`, well before `TLoadStart = -0.30f`, so `Load == 0`), `BatWaggle` jumps from `0.f` to `PlayTime * (2.5f + 0.55f * BatNote.Style.RockCm)`. Previously `IdleBreath` moved only `PelvisZ` by at most `0.5 cm`; `Rock` now scales by `Style.RockCm` (up to `2.0 cm` for `Kick`) and drives both `PelvisY` (`±2.0 cm`) and `PelvisZ` (`±1.0 cm`), producing an instantaneous pelvis snap when the pitch starts.
- **Fix:** Anchor `BatWaggle` phase to `0` at play start (or ramp `Rock` in smoothly over the first ~0.25 s after `bReset` clears) so the stance rock enters continuously with zero step discontinuity.

### P3-1: `check-swing-strip.py` hardcodes `play=169` for the early-check regression check
- **Location:** `client/check-swing-strip.py:12-17`
- **Severity:** P3 (seed-specific regression guard)
- **Trigger:** `if start and "play=169 " in start[0] and kind == "check":` only executes on seed 7. Running `-BbSwingStrip` on any other seed skips the early-open check completely.
- **Fix:** Assert generically on every swing strip (`hit`, `whiff`, `check`) that `begin >= 0.22` (never inside `PRE_SWING_LOAD_S`) and on `take` that `begin == -1.000`, and apply the `t=0.300` `hip <= 15` guard whenever a `check` strip has `begin > 0.300`.

### P3-2: Function-local `static` deduplication in `PoseFigure` ignores batter/play identity
- **Location:** `client/Source/BaseballClient/BbDirector.cpp:4108-4112`
- **Severity:** P3 (fragile logging state)
- **Trigger:** `static int32 LoggedKind = -1, LoggedFrame = -1;` deduplicates `BB_LINEUP_POSE` and `BB_SWINGPOSE` solely by `(SwingStripKind, SwingStripFrame)`. In `-BbSwingLineup`, if a batter's play ends after frame `0` and the next qualifying batter has the same `SwingStripKind`, frame `0` of the second batter is suppressed (failing `compare-swings.py`). The `static` variables also persist across multiple `ABbDirector` lifetimes in the same process.
- **Fix:** Track `LoggedPlay` (or `LoggedBatter`) and `LoggedFrame` as member fields on `ABbDirector`, reset in `NotePitch()` whenever `SwingStripKind >= 0`.

---

## Risks & Watch Items

- **Float accumulation at the `T > LoadEndS` (`0.22f`) boundary (`BbDirector.cpp:1840, 1849, 1862, 1867`):** Repeated `T += 0.005f` in single-precision float can drift slightly above `0.22f` at step 44, potentially admitting the final load step `(0.215, 0.220]` into `MaxAngRate`/`FirstFastT`. Driving the loop from an integer index (`i * 0.005f`) or comparing `T > LoadEndS + 0.001f` removes rounding sensitivity.
- **Collision risk in `compare-swings.py` pose-uniqueness check (`client/compare-swings.py:23-33`):** Eighteen hitters map onto eight style families (`Compact` and `Wide` each appear three times), and the continuous stance offsets (`Reach`, `Upright`) are clamped to `[-1, 1]`. On another seed, two hitters in the same family whose static stances clamp or round to the same `0.1 cm` `(width, open, lift)` tuple will trip `Repeated stance and lift` even on a valid capture.
- **Null-roster fallback in `NoteBat()` (`BbDirector.cpp:1830-1832`):** Falling back to `Play.Info.batter` when `Sim->Player()` returns null prevents a null dereference on metadata-less replays, but `Play.Info.batter` encodes `(side << 8) | batting_order` rather than `player_id` (`side * 9 + position`), so a saved play without roster data would assign a different style family than the live game.
- **Inherited limitation — take vs. check heuristic (`BbDirector.cpp:1880`):** `NoteBat()` still treats `MaxAngRate > 6.5f` after `0.22f` as a swing regardless of `pitch_call` (inherited behavior to catch check-swing balls/called strikes). The supplied seed-17 probe shows max post-load take return speed is `2.8628 rad/s`, leaving comfortable headroom, but any future increase in take-return speed would need re-verification against `6.5 rad/s`.

---

## Checklist Assessment

1. **Pre-launch invariance, steep load on take, early check, sim isolation:**
   - **Sim isolation:** Confirmed by inspection—no `sim/` files are modified; hands remain locked to the sim bat (`OutReach.Weight = 1.f` in `BbPose.cpp:856-863`).
   - **No telegraphing / stability:** `BattingStyle()` depends only on `PlayerId` and `F0` at `t = 0`. `BatLoad`, `BatStride`, `BatLift`, `BatPlant`, `BatEarlyOpen` (up to `BeginT`), and `BatWaggle` do not depend on `BatNote.bSwing` before `BeginT >= 0.22f`. `StepBackS` (`WrapDeg`), `ChestGo`, `Finish`, and `WideWrap` only activate post-decision.
   - **Early check sync:** On the supplied seed-7 play-169 log (`begin=0.355`, `launch=0.395`, `end=0.395`, `t=0.300 hip=-3.6`), gating `NoteBat()` after `0.22f` keeps the body loaded until `0.355s` instead of opening early.
2. **Both batting sides, finishes, transitions, braced lead foot, grip/elbow clearance:**
   - **Mirroring:** `BatterFrame()` mirrors `X` for `bLeftBox` (`BbDirector.cpp:1797-1802`), so `BattingStyle()` and `Swing()` operate consistently for LHB and RHB.
   - **Narrow/wide finishes & braced lead foot:** `Feet = 1 - Step` drops all stance-width/open/rise offsets to `0` at plant so every style meets the same braced landing; `WideWrap` (`BbPose.cpp:788-789`) straightens `PlateBend` toward `+X` when hands wrap past the front shoulder, preventing arm IK from lifting the lead foot.
   - **Grip & elbow clearance:** `ElbowRStance` (`BbPose.cpp:871`) is defined in chest-local space and stays below shoulder height across the full `Style.Elbow` range (`[-0.22, +0.20]`), rotating cleanly with trunk lean.
   - **Recovery:** `ReturnLift` (`BbPose.cpp:821`) is `0` throughout the outward stride (`Lift > 0`) and lifts smoothly (`4 * Step * (1 - Step)`) on the step back.
   - **Transition into the box:** Flagged in **P2-2** (`BatWaggle` step jump on `bReset` exit).
3. **Comparison images, stale-capture prevention, saved plays, normal replay:**
   - **Moment/angle sync:** `SwingStripCamAngle` is latched before `++SwingStripAngle` (`BbDirector.cpp:5086-5100`), `broadcast` sets `SetPitchCamera()` on angle `4` (`BbDirector.cpp:5854-5858`), and `Landmarks` align with stance (`-0.30`), peak lift (`0.055`), plant (`0.21`), contact zone (`ContactLookT`), and finish (`EndT`).
   - **Stale captures:** Flagged in **P2-1**.
   - **Normal replay / saved plays:** `Finish()` skips the 4-kind strip assertion under `-BbSwingLineup` (`BbDirector.cpp:6659`), and `SwingViewer` HUD appends `BatNote.Style.Name` (`BbDirector.cpp:6068-6075`).

---

## Verification and Limitations

- **Verification performed:** Static code and diff review of the supplied packet (`e226d9f1..31ff1d52`), cross-checked against the supplied `BbDirector.cpp` / `BbPose.cpp` numbered listings, Rust timeline / FFI excerpts, and coordinator-provided seed-7 and seed-17 log observations.
- **Limitations:** Text-only review with no tool or file access. No builds, Rust probes, Python checks, or Unreal offscreen renders were executed, and no rendered PNG/JPG frames were visually inspected (including independent visual verification of elbow/grip clearance, broadcast framing, or saved-play playback on a second seed).

### Coordinator verification, 2026-12-12

These checks describe the original implementation before the follow-up fixes.

- **P2-1 reproduced.** In an isolated copy of the seed 7 comparison inputs, I replaced the first hitter's side-view stance with the second hitter's PNG dated 2001. The checker exited successfully. The launcher already uses `set -euo pipefail` at line 16, so a nonzero exit from the game stops the launcher. The remaining risk is an old image surviving a failed individual write or a standalone comparison using old inputs.
- **P2-2 confirmed in the pose calculation.** At the ordinary start time of −1.4 s, the high-kick profile adds about 1.89 cm forward and 0.95 cm upward after a zero-rock reset. The first displayed frame depends on tick timing and blending. Visibility has not been measured.
- **P3-1** is a test coverage limitation. The script explicitly targets seed 7. The condition uses the play number alone and could also match another seed's play 169.
- **P3-2** is a defensive improvement. A complete lineup capture ends on frame 4 before the next hitter starts on frame 0. No suppression occurred in the 18-hitter run.
- **Float boundary** did not reproduce. After 44 single-precision additions the clock was 0.2199999243 s, below the threshold.
- **Second seed.** I ran a C++ probe against the release FFI on seed 17. Across 233 pitches and 18 hitters no starting knob or tip changed for the same batter. The 134 balls or called strikes returning within 1 mm of their starting pose peaked at 2.8628 rad/s after the load. This subset check does not independently classify every check swing.

## Resolution

- **P2-1 and P2-2 fixed in `b9c9d97f`.** The launcher checks the run time. The comparison script checks every image's exact trace and file timestamp before assembling any sheets. The batter's rock eases in from rest over 250 ms on the pitch clock.
- **P3-1 and P3-2 fixed in `87b1722d`.** The strip checker uses launch time across seeds. Each captured pitch starts its own pose log with a fresh frame counter.
- **Regression tests in `42a32779`.** Three isolated failures cover an old image, an inexact trace and an earlier log.
- **Follow-up review.** Gemini 4 Neon reviewed the source changes through `87b1722d` and found all four issues resolved with no new findings. This was a static review. The coordinator ran the client and tests. Running the comparison script directly checks files against the last completed lineup log. Use the launcher to require a new capture.
