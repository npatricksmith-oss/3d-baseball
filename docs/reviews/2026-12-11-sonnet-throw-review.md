# Review: full throw carried through the hips (d9151f55..HEAD)

Reviewer: Sonnet 5.5, medium. Scope: `BbPose.cpp/.h`, `BbDirector.cpp`, docs/player-visuals.md §10, AGENTS.md. Client-only change; no engine build or sim run by me. I read `sim/target/codex-probes/{before,after}.log` (saved play 67906/31, two full throws, `quick=0.00`, 114 `BB_FIELDTHROW` lines each).

## Findings

**P2. The saved-play check cannot fail on an upright throw.** `BB_FIELDTHROW` only prints. Nothing compares `lead_cm` to a floor, and `check.sh` and `pose.py` live under the gitignored `sim/target/codex-probes/`, so the repo has no command that runs it. Doc §10 names the log line but gives no run line and no pass figure. The fix is to put a figure in the doc, e.g. "lead at release ≥ 8 cm and peak ≥ 15 cm, front-ankle shortfall ≤ 3 cm", and a short script that greps the log for it. Two throws by two men on one play is also thin: both have `quick=0`, and the second thrower is only partly on the running clip's hips (`lower=0.40` in `BB_LETGO`, the first) and was not checked separately.

**P3. The lean builds mostly after the ball is gone.** Shoulder lead at release is 9.5 cm (0x185) and 11.7 cm (0x184), against 2.4 and 1.9 before. The peak is 22.2 and 18.3 cm at 0.15–0.18 s after release. The owner's complaint was about the throw through release, and the shoulders are only about 10 cm ahead of the hips at the moment the hand lets go. This is better than before, so I would judge it by eye, not call it a defect.

**P3. A small jump in the lead right at release.** In the last two samples before release the lead goes 2.5 → 7.2 → 9.5 cm (0x185) and 5.8 → 9.2 → 11.7 cm (0x184), about 3–5 cm per frame against about 1.5 cm in the frames around it. It is the step between the −0.04 and 0.00 key poses, whose chest tilt is now 0.18 further apart (0.26 → 0.44). Before the change the same step was 1 → 2.4 cm. It will probably read as the whip of the throw, but it is the place to look in the frame strip.

**P3. The front-leg flicker on 0x185 is old, not made worse.** The front knee reads 3.9° (locked straight) for 0.13–0.066 s before release, with up to 2.2 cm of ankle shortfall. It goes 17.8 → 24.3 → 3.9 → 10.9° over the last 0.05 s. The "before" figures are the same, and `front_short_cm` is within 0.1 cm of before in every sample (max 2.2). So the extra tip did not pull the planted foot off the ground or break the leg. The knee flicker is a separate thing to fix if it shows on screen. 0x184 has a smooth knee throughout (87° at release).

**P3. Comment and name.** `FSolveNote::ShoulderLead` says "along the throw direction", but the code takes local `Y` (`ShoulderMid.Y - PelvisAt.Y`). That is the throw direction only because the throw keys face +Y, and the value means nothing for other motions. It also leaves out the sideways part of the lean (`ChestUp.X` is 0.2). Say "local +Y" in the header, as the doc does.

## Checked, no finding

- **Release.** The hand is still on the sim's release point: `BB_LETGO` `hand_off` is 0.2 and 0.3 cm after, 0.3 and 0.4 cm before (invariant 4 holds; the solver moves the wrist to the point).
- **Footing.** `front_short_cm` and the foot-down timing are unchanged within 0.1 cm.
- **Transition out.** After the follow-through key (0.18 s) the lead eases back from 22 and 18 cm to −4.8 and −6.3 cm at 0.484 s with no step greater than about 3 cm per frame. The end of the pose matches the unedited finish key. The front knee reaches 5° (0x185) and 49° (0x184) at the end, as before.
- **Frame consistency.** Each edited chest forward/up pair is orthogonal to within 0.03 (for example (0.6, 0.8, −0.82)·(0.15, 0.82, 0.9) ≈ 0.01). `Facing` orthogonalises the keys with no `PelvisUp`, so the pelvis tip comes through the forward vector.
- **Side effects.** `ThrowKeys` is used only at `BbPose.cpp:1258`, blended with `QuickKeys` by `In.Quick`, so snap throws and the pitcher's feed are untouched at `Quick=1` and blend in smoothly in between. The log line sits behind `bStagingLog`, `St.Motion == 4`, `In.bThrow` and `!bReset`, so it costs nothing in play. `Note.ShoulderLead` is reset with `Note = FSolveNote()` each solve.
- **Moving throw.** The running clip's hips take a share (`Lower`), so a man throwing on the run gets part of the tip. The change is as documented.

## Verification

Read-only comparison of the two logs: lead, front knee, front shortfall at every sample from −0.2 to +0.48 s for both throws; `BB_LETGO` for the hand. No engine build, sim run or commit by me. The "after" log is from a build that finished at 20:52 and shows the new lead values, so it is the changed code.

## Resolution

The regression check landed during review in 2ebfdc5e. Hydrogen High ran it on both logs. The old replay failed the 7 cm minimum and both new throws passed, including the moving third baseman (lower weight 0.40). Both gained more lead through follow-through. The second baseman used the full planted pose (1.00). Quick feeds were outside this fixture.

Keep the acceleration into release and the deeper bend afterward pending a visual check. Track the existing knee flicker separately. The spec defines lead along local +Y. Defer the matching header clarification to the next pose edit.
