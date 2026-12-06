# Review: the camera behind home, second pass (higher, half the zoom, quick return on a throw in)

Reviewer: Sonnet (separate session; wrote none of it). Branch `work/camera-higher`, commits `be87f32` and `45a0482`, read as `git diff 3791f4f 45a0482 -- client/ docs/unreal-spike.md`. Client-only change.

## Summary

The camera does not look ahead. The throw-in state is built only from the current frame's ball holder, the actors' positions now, the outs before the pitch and the out calls already made. It does not read the play's result, its summary or `release_in_s`. In a 150 s game (seed 777) it came on after an outfielder's throw whenever someone was on base, and stayed off for a line out with the bases empty. The one thing I could not settle is the "plate stays in the picture" rule while the lens is closing or opening (P2 below). Nothing is waiting on the owner.

## Findings

### P2: the plate leaves the picture while the lens opens back out of the outfield

`client/Source/BaseballClient/BbDirector.cpp:4210-4225` (the plate rule) and `:4247` (the blend toward the outfield look).

What I saw: saved play `seed58186-play9` (fly to the left-field wall, bases empty), shot at about 11 s of the run. The ball is coming back in from about 50 to 60 m, the lens is somewhere near 45 to 65 degrees, and home plate, catcher and umpire are all below the bottom edge. At rest later in the same play (lens 70, ball held at 38 m) they are back, about 5 to 6 degrees above the bottom edge.

How I read it: the 4 degree margin is worked out for the full 70 degree lens (`HomeCamWideFov * 0.5`), not the lens the camera has at that moment. The rule is also applied to the infield target only, and the outfield look is blended in after it (`Target = Lerp(Target, OutLook, Out)`), unclamped. While the view is still partly in the outfield and the lens is narrower than 70, the plate can be out. The look point also takes about 0.4 s to catch up with a target that has moved.

Whether this matters is the owner's call. He asked for the plate to stay in the wide picture while the view follows a ball up the field. That holds at 70 degrees, but not on the way back in from the outfield, and it is brief (about 1 to 2 s). I could not tell exactly why the plate was lower than my estimate in that one shot, because the log does not record the camera's pitch. It is probably this transient, but I did not confirm it. If you want to confirm, log the camera's pitch and `MaxPitch` in `BB_CAM`.

### P2: a drop by an outfielder with runners on counts as a throw

`BbDirector.cpp:4162-4173`.

The throw state asks "has the holder gone from an outfielder to nobody?". It cannot tell a throw from a ball that comes out of the glove after he held it (a drop on the transfer). The first frame with holder -1 and a runner on base latches `bCamThrowIn`, and the view opens wide while the ball is loose in the outfield. That is a rare play and a mild error (the wide view of a loose ball with runners on is not wrong to watch), and nothing in it uses the future. Only the cause of the state is wrong. A real throw has a nonzero `release_in_s`, but that field is on the frame and the author's rule is to avoid reading it, so I would leave this as it is and note it. Checking the other cases:

- **Muff without holding it (holder never set):** no latch. Right.
- **Relay (outfielder, infielder, base):** latches at the first throw and stays on while an infielder holds it. Right.
- **Throw that gets away back into the outfield, another outfielder gathers it:** the state clears when an outfielder holds (`&= !IsOutfielder`), and asks again at his throw. Right.
- **One outfielder catching another's throw:** same, clears.
- **Third out made by the catch:** `AnyOnBases` returns false once `OutsBefore + Called >= 3`, so nothing latches. Right.
- **A runner scored or put out during the throw:** the state stays latched to the end of the play. Fine, the picture stays wide.

### P3: "about a second" is closer to a second and a quarter

From the logged game: seed 777 plays 29, 30, 37, 62, 76 and 77 (throw_in=1 in each): at the first throw_in line the lens was 25 to 35 degrees and a second later 67.7 to 68.8 degrees, with the ball still in the outfield in 29, 30, 37 and 62 (45 to 75 m out). In saved play `seed58186-play100` (a fly caught in center with a runner on first) the lens was 23.3 at the first throw_in line (t=6.17), 52.4 at 6.69 and 67.9 at 7.25. So the author's claim holds, with the first quarter of a second spent leaving the long lens. The doc line "about a second after the release" is fine; a stricter reader would say "a second or a little more".

### P3: stale comment

`BbDirector.cpp` just above `UpdateCamera`'s body ("It uses only where the ball and the fielders are now") no longer lists the runners and the outs already called, which `AnyOnBases` now reads. The doc paragraph in `docs/unreal-spike.md` was updated; this comment was not.

### P3: the log and the owner's rule

`BB_CAM` prints `throw_in` but not the camera's pitch or the margin. That is why P2 could not be pinned down from the log. Adding it would help future camera passes.

## Answers to the five questions

1. **Knowledge check.** Clean. `Frame.holder`, `Frame.actors`, `Before.outs`, `Current.Info.calls` (only those with `t_s <= PlayTime`, through `BbBaseMap::CalledBy`) are all that the new code reads. `Info.bases`, `Info.summary` and `release_in_s` are not read.
2. **Odd cases.** See the list under the P2 on drops. In addition: instant replay, rush and a saved play starting mid-state are safe, because any entry to the wide view goes through either `!bOnBall` or `bCut` (a `ShownCam` change), and both reset `CamLastHolder`, `bCamThrowIn` and `CamOpen` before the state is read. The home-run cut and the non-broadcast camera modes return before the reset, but both change `ShownCam`, so the next time the broadcast follow view runs it is a cut and resets. `CamLastHolder = -1` after the one check is not a problem: runners cannot appear after a release (only leave), and the batter-runner is already outside `HomeHideM`.
3. **`BbBaseMap::Read` refactor.** By reading, `OnBases` and `CalledBy` are the old conditions moved out unchanged. `-BbSavedPlayCheck` passes (`PASS commit=45a0482 cases=39`). `-BbBaseMapCheck` **fails**: 2 failures in 249 plays (play 156 "Nunez: Fly out to left": base 1 went dark at t=3.43 while its runner was there; play 183: agent 6's dot jumped at t=6.63). I did not run the check on the commit before (`3791f4f`), so I cannot say whether the two failures pre-date this change. The refactor does not change any of the logic involved, so I expect they do, but this needs a baseline run by the author. See Verification.
4. **Picture quality.**
   - *Jump:* none visible in the `BB_CAM` log. In `seed58186-play100` the lens goes 23.3 to 52.4 to 67.9 over three samples with no step, and the look point eases.
   - *Plate in the wide picture at rest:* yes (the shot at 13 s of `seed58186-play9` shows plate, catcher and umpire about 5 to 6 degrees above the bottom edge, all four bases visible).
   - *Plate during the follow, and the far camera spot:* see the first P2. At `CamBack` near 1 the numbers work out (eye 34 m back and 19 m up: plate 29 degrees down, margin gives a maximum pitch of about -11.5), so the rule has a sensible answer there; I did not take a picture of it.
   - *`Lerp(InfieldTarget, OutLook, Out)` against the old blend:* better when `Out` is 0 (no ball in the outfield) and the same when `Out` is 1. In between it is the same shape as before. The throw-in case brings `Out` to 0 over 0.4 s and so brings the look back to the infield target. I found no case where it is worse apart from the P2.
5. **Stale text.** One comment, above.

## Verification

Ran:

- Build: `Build.sh BaseballClientEditor Linux Development`: succeeded (19 s).
- `-BbSavedPlayCheck`: PASS, 39 cases.
- `-BbBaseMapCheck`: FAILED, 2 of 249 plays (above). Not compared with the commit before.
- A logged game, seed 777, speed 10, 150 s (103 plays, 3005 `BB_CAM` lines, 411 with `throw_in=1`, 6 plays with a throw in). Read per play: when the state came on, the lens at that point and a second later, the ball's distance from home. Line out to center with the bases empty (play 0, caught, tossed in): `throw_in` stayed 0.
- Saved plays with pictures: `seed58186-play100` (8 shots, a fly to center with a runner on first, throw in at 6.17 s: lens back to 52 degrees 0.5 s later and 68 degrees at 1.1 s), `seed58186-play9` (fly to the left-field wall, bases empty: `throw_in` stayed 0 for the whole play; 8 and 3 shots).

Did not run:

- `-BbBaseMapCheck` on the commit before.
- `seed51001-play71` (the triple).
- Replay (R/F), rush and a saved play starting mid-throw, in the real client: read from the code only.
- Pictures with the far camera spot, a pop-up over the infield, and the ball at second base.
- Anything on the sim side (not touched).

## Resolution

Closed 2026-12-05 by the Coordinator. The fixes are small and were not re-reviewed; they were checked with the saved-play check and a logged game (below).

- **P2, the plate out of the picture while the lens opens back out of the outfield: as designed, now measurable.** The rule is for the wide picture. While the view is still partly on the outfield the plate is out, as it is when zoomed in, and it comes back as the lens opens; with runners on, the quick return brings it back about a second after the throw. The camera's pitch is now in the `BB_CAM` line: in 100 s at 10x of seed 4242, with the view fully wide, it stayed between -26.9 and -21.1 degrees, which keeps the plate 4 degrees or more above the bottom edge.
- **P2, a drop counted as a throw: cannot happen with today's timelines.** A frame's holder gives the ball up only at a throw's release marker (`bb_timeline_sample`); a ball that is muffed never has a holder. A comment says so where the state is set. If the sim ever records a ball dropped after it was held, this needs another look.
- **P3, "about a second":** the doc line stays.
- **P3, stale comment: fixed.** **P3, pitch in the log: added.**
- **`-BbBaseMapCheck` fails on 2 of 249 plays: older than this change.** The same two failures, with the same counts, come from main's client without it (`client/run.sh 7 -RenderOffscreen -BbBaseMapCheck` in the main checkout at `517bc6f`). Now a line in TASKS.md.

After the fixes: the saved-play check passes (39 cases), and in the seed 4242 run the lens stayed between 21.6 and 70 degrees with its largest change in a quarter second a factor of 1.48.
