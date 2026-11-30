# Review: the batter's body on the swing's own clock (`0ebdb84..a5f7dbc`, `work/base-swing-visuals`)

Reviewer: Sonnet (wrote none of the change). Date: 2026-11-30. Client-only change, so it cannot alter a game.

## Summary

The change does what it set out to do: legs and hips now go first on a forward clock, the hands stay on the sim's bat, and the bat track is read to its end on a swing and a miss. The other figures are not affected: with `Reach.Lean == 0` the limb solver runs the same two passes as before, takes the same early exit, and never touches `Dc`. The per-frame log shows the batter's hips, pelvis and lean moving smoothly through the swing. I found no P1. The one real defect is in the chest turn at the moment the "bat comes square" (`After == 0`): on the strip's swing and miss the chest jumps about 9 degrees extra inside one 10 ms frame (73.0 to 86.1 degrees, against a trend of about 4), and on the strip's hit it stalls and then restarts. That is the same kind of snap the change was written to remove, smaller. Second, the "square" moment is taken from the bat's peak turning speed, which on the hit is 31 ms after the sim's contact, so at contact the hips and chest are 8 and 15 degrees short of the 77/75 the text says. The rest is minor: a possible leak between swings and takes on slow pitches (not reachable in the evidence), a few untested paths (checked swing, right-handed batter), and some wording in comments and §9 that the log does not support.

## Findings

### P2-1. Chest turn jumps (swing and miss) or hitches (hit) where the clock chest hands over to the hands-led chest

File: `client/Source/BaseballClient/BbPose.cpp`, `BbMotion::Swing`, the `if (After > 0.0)` block (about lines 674 to 683, the `ChestAdd = FMath::Max(ChestAdd, FMath::Lerp(WithHands, 153.0, ...))` line).

What is wrong: for `After <= 0` the chest follows the clock (`93 * ChestGo`). For `After > 0` it becomes the larger of the clock chest and `min(HandsRound + 22, 135) + 18`. Nothing makes the second term start from the first, so whenever the hands are ahead of the clock at `After == 0` the chest steps to the hands-led value in one frame. When they are behind, the clock value wins at first and the hands overtake it later, which makes a kink.

Cases from `client/Saved/strip_final.log` (chest yaw, degrees; frames are 10 ms apart):

- Swing and miss (kind 1, `begin=0.270 tempo=0.155`, so `After == 0` at 0.425): chest 69.0 (0.41), 73.0 (0.42), **86.1 (0.43)**, 91.8, 96.5. The steps before were +6 and +4, the step across the handover is +13. Hands-round at 0.43 is 64.2, and 64.2 + 22 + 18 - 18 (chest pre-turn) = 86.2, which is exactly the logged value, so this is the `max` taking over. The hips-minus-chest separation goes from +3.8 to -9.0 in one frame. At the same frame the front knee goes 9 to 23 degrees and the lean starts (0 to 4.7), which are knock-on effects of the chest step.
- Hit (kind 0, `begin=0.295 tempo=0.155`, `After == 0` at 0.450): chest 71.3, 74.3 (0.45), **75.4 (+1.1)**, 78.4 (+3.0), 82.9, 86.7. The chest nearly stops for one frame and then speeds up again as the hands-led term overtakes the clock term (at 0.47: 56.7 + 22 + 18 - 18 = 78.7, as logged). The hips are also nearly stopped over the same frames (77.0, 77.2, 77.8).

Why it matters: the goal of the change was a body that turns smoothly; a 9 degree snap in 10 ms on a miss (and a visible hesitation on a hit) is still there, and which of the two you get depends on whether the hands are ahead of or behind the clock, that is, on the pitch.

Suggested fix: weight the hands-led term in from nothing, for example `ChestAdd = FMath::Lerp(ChestAdd, FMath::Max(ChestAdd, Hands-led), Smooth(0.0, 0.04, After))`, or use a smooth maximum. Then check kinds 0 and 1 again; frame-to-frame chest steps should stay under about 9 degrees in the strip and the hit should not stall.

Status: confirmed from the log (values above) and from the code path.

### P2-2. The body's "square" moment is the bat's peak turning speed, not contact, and it is late on a hit

Files: `BbDirector.cpp`, `NoteBat` (`Out.TempoS = FMath::Clamp(MaxAngRateT - Out.BeginT, 0.12f, 0.22f)`); `BbPose.h` (`FSwingIn::Clock` comment: "until the bat comes square"); `BbDirector.h` (`TempoS`: "until the bat is turning fastest").

What is wrong: `U == 1` (hips 77, chest 75, front leg braced) is placed at `BeginT + TempoS`, where `TempoS` comes from the time of the bat's highest angular rate over the whole 1.5 s track. On the strip's hit that moment is 0.450 s, but the sim's contact is at 0.419 s (log line `BB_SWINGSTRIP start kind=0 ... begin=0.295 tempo=0.155 ... contact=0.419`). At contact (0.42) the log has hip 69.2 and chest 59.8, not 77 and 75; the hips are 8 degrees and the chest 15 degrees short, and the front knee is still 19 degrees bent (it braces to 4 only after 0.53). The text in §9 says the chest "is level with them at contact" and the code comments say "77 deg at contact" / "level at contact". The bat's own peak rate has no reason to be at contact: the track after contact is the sim's follow-through, and the maximum can come later.

Why it matters: the body reaches its contact posture about 30 ms after the ball is hit (three frames at 100 Hz), on exactly the pitch where a viewer will look at the moment of contact. The whiff has no contact to compare with, so it is fine there.

Suggested fix: when `contact_s >= 0`, take the tempo from contact (`contact_s - BeginT`, clamped), and keep the peak-rate time for misses; or leave it and change the comments and §9 to say what happens (square about 30 ms after contact). Either is fine; the text and the behaviour must agree.

Status: confirmed from the log for one hit (kind 0). I could not check other hits, so the size of the lag across pitches is not known.

### P3-1. Swing and take differ before `BeginT` when `BeginT` is after 0.42 s (D22), on slow pitches

File: `BbDirector.cpp`, `BatEarlyOpen` in `Tick` (about line 4543); `BbPose.cpp`, `HipPre` (`+ 18.0 * EarlyOpen`, no longer multiplied by `1 - W`).

What is wrong: on a take `BatEarlyOpen` falls away between 0.42 s and 0.62 s; on a swing it now stays at 1 until `RecoverT`. The two are the same function of play time only while play time is below 0.42 s. Before the change the swing's early turn was multiplied by `(1 - W)`, so both branches were identical until the swing began, whenever that was. Now, if `BeginT` is later than 0.42 s (a slow curve with contact near 0.7 s), the swing's hips are held up to 18 degrees open while the take's hips are already coming back: a difference of about 1 degree at 0.45 and about 4 degrees at 0.5, in the stretch before the swing starts. Whether the sim has decided by then is a question for PLAN D22; the decision time is `arrival - t_swing - latency`, which for a slow pitch can be after 0.42.

Why only P3: in the strip `BeginT` is 0.270 and 0.295 and the log shows hips and chest identical to the take up to `BeginT` (kind 0: hip -5.3, -3.6 at 0.29, 0.30, the take has the same values; they separate at 0.31). I could not produce a swing with `BeginT` over 0.42 s, so the leak is unconfirmed in practice.

Suggested fix: keep the take's falling `EarlyOpen` as the function of play time for everyone, and add the swing's extra hold as a separate term scaled by `W`.

### P3-2. `W` now ramps in 15 ms, which also switches on the `Far` and `Low` reach adaptations that quickly

File: `BbDirector.cpp` (`Up = SmoothStep(BeginT, BeginT + 0.015f, ...)`); `BbPose.cpp` (`Far`, `Low`, `PelvisX`, `PelvisZ`, `PlateBend`).

`Far` and `Low` are multiplied by `W` but computed from the hands' own position. Before, `W` came up over `StartT..LaunchT` (10 ms up to about 50 ms); now over 15 ms. In the strip the stance hands are 124 cm up and 28 cm out, so both terms are 0 at `BeginT` and nothing steps (confirmed: pelvis X and Z are smooth there). For a stance with hands under 118 cm, `Low` is not zero at `BeginT`, and pelvis height (-3 cm times `Low`) and side bend (+0.14 times `Low`) would come in over 15 ms. Unconfirmed: I did not find a stance that low; check `StanceStyle` knob heights. If one exists, give `Far`/`Low` a slower ramp of their own.

### P3-3. `BackTilt` changes sign after contact

File: `BbPose.cpp`, `BackTilt = 0.04 * Load + 0.21 * Brace * (1.0 - 1.4 * Ext) * (1.0 - 0.65 * PostWrap)`.

The comment says the trunk "comes up off its backward tilt". With `1.4 * Ext`, the factor goes below zero once `Ext > 0.71`, so the spine tips about 5 degrees toward the pitcher (before `PostWrap` takes it away) instead of stopping at upright. Probably meant to be `1.0 * Ext`; if it is intended, say so in the comment. Unconfirmed by log (the log has no spine tilt).

### P3-4. Wording that the log does not support

- `docs/player-visuals.md` §9, first bullet: "level with them at contact" (see P2-2; level at 0.46 to 0.47 on the hit, 31 ms later) and the "Turn, slot" bullet: "closing to ~2° when the bat comes square, 77°/75°" is right for the hit at 0.45 (77.0/74.3) but not at contact.
- Same bullet: "the hips stay down through contact (80 cm)": log pelvis height at contact is 79.1 (code says 80 in the comment). Trivial.
- `BbPose.h` (`Tempo` is "until the bat comes square") and `BbDirector.h` (`TempoS` is "until the bat is turning fastest") say different things about the same value.
- The comment in `Swing` says "peak ~750 deg/s at a 0.16 s tempo"; the doc says "about 770". The log has 770 (7.7 degrees per 10 ms). Pick one.
- Everything else in §9 that I could check against the log matches: tempo 0.155, lean up to 16 degrees (log 16.0), stance 86 cm (take log 86.0), final hips 95 and chest 135.

### P3-5. Checked swing and right-handed batter are untested; the 0.8 factor is a bare literal

File: `BbDirector.cpp`, `PoseFigure`, `Sw.Clock = ... : 0.8f * (FMath::Min(PlayTime, Bn.EndT) - Bn.BeginT)`.

The strip has one hit, one swing and miss and one take, all left-handed (`left=1` on all three `BB_SWINGSTRIP start` lines); there is no checked swing and no right-handed batter in the evidence. By reading: `Clock` cannot go backwards (play time is only ever compared with a fixed `EndT`, and `Swing` takes `max(0, Clock)`); `TempoS` cannot be degenerate (clamped to 0.12 to 0.22; with no samples it becomes 0.12); the clock freezes at `0.8 * (EndT - BeginT)`, which for a check with `EndT - BeginT` near 0.2 s is 0.16 s, about a full tempo, so the body may still turn nearly all the way (hips about 97% of the full turn) on a check swing. Whether that looks right I could not see. A left-handed batter is the mirror by construction (`BatterFrame` flips X and the pose is built in the batter's frame), so I expect the right-handed case to be fine, but it was not captured. The 0.8 should be a named parameter if it stays.

### P3-6. `FBbSkeleton::Note` is mutable state written from a const method on a shared skeleton, and costs work for everyone

File: `BbPose.h` (`mutable FSolveNote Note`), `BbPose.cpp` (`Solve`).

Every figure's solve now computes up to four `acos` calls and a few vector normalisations that only the batter's debug line uses, and writes to a `mutable` member. Today `Solve` is called on one thread (I found no `ParallelFor` and no other threads in the client sources), so it is safe, and the cost is small. If figures are ever solved in parallel this is a data race. A cheap guard (a `bool bNote` flag, off except in the strip) would remove both.

### P3-7. Fallback bat placement ignores the late sample

File: `BbDirector.cpp`, `Tick`: `if (!Skel.Ok()) { PlaceBat(... Frame.bat ...) }` runs before the new late-sample block, so with no skeleton the bat on a swing and a miss still stops at the play's end. Only the no-skeleton fallback, so P3.

## Questions with no finding

1. Other figures: no difference. With `Lean == 0`, `Passes == 2`; `Pass < Passes - 1` is `Pass < 1`, the old `Pass == 0`; the `Shift.IsNearlyZero(0.01)` early `break` is untouched and still after the whole pass; `Dc` is only reassigned inside `if (Pass == 0 && Lean > 0.0)`; `FBbReach` is declared fresh for each figure in `PoseFigure` (`FBbReach Reach;`, line 3462) and `BbCrew.cpp` passes `FBbReach()`. `ShoulderMid`, `Note` and `BendDeg` write nothing that is read by the pose. With `Lean > 0` (batter only): pass 0 tips the chest by at most 16 degrees (continuous in the shift), pass 1 finds what is left, pass 2 is the pose and breaks on a zero shift; a break at pass 0 or 1 leaves a correct pose. The head still goes to `Dh`, so the eyes do not follow the lean. The client builds (`Build.sh ... BaseballClientEditor`, Succeeded, 7.5 s).
2. Continuity (apart from P2-1): across the strip, the largest frame-to-frame steps (10 ms) are hips 7.7 degrees (the fast phase), pelvis 1.1 cm (X, Y), pelvis height 0.7 cm, body shift 0.8 cm (X, Z) and 2.9 cm (Y, on the hit as the lean hands over to the body move), lean 5.6 degrees. No step in the take above 3 degrees (the hips opening at 0.25 s). The front knee changes 15 degrees in one frame at 0.12 to 0.13 s on every kind; that is the knee reaching its straight limit (the bend angle goes with the square root of the slack) and it is in the take too, so it is not from the swing code. At `BeginT` nothing steps (every term is `W`-scaled and `W` starts at 0). The `HandsRound` unwrapping at -60 degrees would flip the chest by about 170 degrees, but it can only matter for `0 < After < 0.22` with the hands behind the pelvis axis; in both swings the hands are at 15 to 65 degrees round the pelvis there, and from 0.22 s after `After == 0` the chest ignores the hands. The hands never come nearer than 9.5 cm (hit) or 15.7 cm (miss) horizontally to the pelvis axis, in the finish, so `atan2` is well conditioned. The return to the stance and the hold were not in the strip (it ends at `EndT + 0.13`), so I checked those by code only: every swing term is `W`-scaled, and `Clock` keeps growing while `W` falls, which only saturates the smooth ramps.
3. Takes and D22: pelvis, hips and chest are functions of play time only on a take; the 86 cm stance height and the new `-3.0 * Step` apply in the same `Swing` function for swings and takes. Before `BeginT` the log shows swing and take identical (hips and chest at 0.25 to 0.30 s equal to the take's to 0.1 degree). The one exception is P3-1.
4. Checked swings: see P3-5; no way for `Clock` to go backwards or `TempoS` to be degenerate.
5. `NoteBat`: the backward scan has no off-by-one that matters (a sample is kept if it or the one before it moves, so `BeginT` is the first sample of the fast run; the 0.13 s and 0.20 s floors both just stop the scan; with `StartT` under 0.20 `BeginT` is `StartT`). `Until = 1.5` picks up no phantom bat: the sampler (`bb_ffi` `bb_timeline_sample`) returns a bat only to 0.25 s after the track's last sample, those held samples have angular rate 0, and then `has_bat == 0` stops the loop. `EndT` is right for a swing and miss (0.750 on the strip, past the play's end); for takes the bat track ends at about 0.62 s and `bSwing` is false. One assumption to note: `BeginT` is inferred from the bat track, not from the sim's decision time, so for a decision before 0.22 s `BeginT` is clamped to 0.20 s or later. That can only be later than the decision, so it cannot reveal a swing early.
6. Late bat sample: it applies only when `PlayTime > T` (clamped to the play's duration), so only on a play shorter than its own swing; on a hit the duration is far past `EndT` and the branch never runs, so the dropped bat after a ball in play is unaffected. The bat is read from one place for the swing (the `Frame` fields are overwritten, not added to).
7. Hiding the catcher: the test needs `bSwingViewer` or a strip capture (`SwingStripKind >= 0`), so normal play is not affected. In those modes it hides any fielder (`agent & 0x80`) within 4 m of the batter's spot, which could hide a charging corner infielder on a bunt; it is a viewer. `Crew` is not created in those modes; every use I found is guarded by `if (Crew)` or by a state that is only set when `Crew` exists (`CrewShot`), including `BbCrewShots` at lines 597 and 5544 to 5554. `bSwingStrip` and `bSwingViewer` are set in `BeginPlay` at lines 480 and 486, before the crew test at line 591.
8. Stale text: see P3-4. The old description of the body being turned by the hands (`TurnDeg`) is gone from the four source files and from §9 apart from the dated "until 2026-11-30" history sentence, which is correct.

## Verification

Read in full: the two source diffs (`git diff 0ebdb84..a5f7dbc` for `BbPose.{h,cpp}` and `BbDirector.{h,cpp}`), `FBbSkeleton::Solve`, `BbMotion::Swing`, `NoteBat`, the batter block of `PoseFigure`, the bat and body-input block of `Tick`, `bb_timeline_sample` and the bat track builder (`bb_game/src/timeline.rs`), and `docs/player-visuals.md` §9, the TASKS and observations diffs.

Ran:

- A script over `client/Saved/strip_final.log` (all 336 `BB_SWINGPOSE` lines: 110 hit, 120 miss, 106 take) listing the largest frame-to-frame change of hip, chest, pelvis X/Y/Z, shift, lean, knees and elbows per kind, and printing the hit and miss rows from 0.25 s and the take rows 0 to 0.7 s. Hands-round numbers in P2-1 were recomputed from the logged hands and pelvis: `atan2(hands.y - pelvis.y, -(hands.x - pelvis.x))`.
- `python3 bin/check-docs.py`: no output (no problems).
- `Build.sh BaseballClientEditor Linux Development -project=...`: Succeeded, 7.5 s. Git working tree unchanged.

Not checked:

- I did not run Unreal and looked at no pictures, so everything about how the pose looks rests on the numbers.
- No checked swing, no right-handed batter and no slow pitch with a late `BeginT` was in the evidence (P3-1, P3-2, P3-5 unconfirmed).
- The return to the stance after the hold is past the end of the logged strip; read in code only.
- I did not check the figures in §9 that come from the sim probe (1,042 swings, arm length 8 cm, hips going 20 cm without the lean) or the frame-rate line.

## Resolution

Resolved 2026-11-30 by the Coordinator, who wrote the change on the owner's order ("You handle it personally") and made these fixes himself. Checked on a fresh `-BbSwingStrip` of seed 7 and of seed 3 (`BB_SWINGPOSE`); no second review, the fixes being small and read in the log.

- **P2-1 fixed.** The hands' lead on the chest now comes in over 50 ms about the tempo's end, and the chest's own carry-on turn starts 30 ms before it. Seed 7's swing and miss: the chest's steps through that moment are 6.6, 6.3, 6.4, 6.9 and 6.5° per 10 ms (was one step of 13.1°). Seed 7's hit: 59.8, 72.9, 80.6, 86.1, 91.8° at 20 ms steps (the one-frame stall is gone). Largest step anywhere on the two strips: 9.5° (mid-swing, the chest at its fastest).
- **P2-2 text changed, behaviour kept.** The tempo is deliberately not taken from contact: the body must look the same whether or not, and whenever, the ball is met, and a hitter who is late should be caught with his body not through. The comments and player-visuals §9 now say the tempo ends when the bat is turning fastest (within 10 ms of where he planned to meet the ball) and give the strip's late hit as the example (69° and 60° at contact).
- **P3-1 fixed.** Until he begins to swing, a swing's early hip turn is the take's to the moment; it is held from there.
- **P3-2 fixed.** The bend for a low or far ball comes in over the first third of the swing.
- **P3-3, P3-4 fixed** (comments and §9 wording; the hips' height at contact is given as 79 cm).
- **P3-5 partly.** The checked swing's two numbers are named (`CheckClockShare`, `CheckClockMost`), and its clock now never passes 0.6 of a swing. Right-handed batters were looked at on seed 3 (its take and its swing and miss). **Deferred:** no checked swing has been looked at (TASKS.md "Resume here").
- **P3-6 no change.** Four `acos` per figure per solve, on one thread.
- **P3-7 fixed.** The late bat sample is read before the no-skeleton placement.
