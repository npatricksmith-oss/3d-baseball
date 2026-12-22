# Make the last two steps believable

## Status on 2026-12-22

The comparison was made on main at `7dec50ae`. Two later pull requests changed what it describes.

- **First base and steals of second are done.** [#550](https://github.com/npatricksmith-oss/3d-baseball/pull/550) lets the batter run through first on a close play and ease off on a clear out. Runners slide feet first on steals, and the fielder moves clear of them. Sections 1 and 2 give what changed and what to watch for.
- **Pickups, throws, sprints and the pitcher's finish changed.** [#530](https://github.com/npatricksmith-oss/3d-baseball/pull/530) keeps the fielder over the ball and swings the pitcher's back leg up above the hip. Section 3 gives what is left.
- **Section 4, the athlete under the jersey, was not checked again.** [#545](https://github.com/npatricksmith-oss/3d-baseball/pull/545) changed the uniform fit and the cleats after the comparison.

## Prompt for the next agent

Act as the Three.js gameplay animator and character artist for 3D Baseball. Implement and visually verify a focused improvement to how players carry weight through a play. The last two strides into first, the receiver's footwork and steals of second are done (#550). Start with the variety of pitchers' finishes in section 3, then address the highest remaining unclaimed problem below. A spectator should be able to tell who is committed to the play, who is slowing down and which foot supports each player, even with the ball and scoreboard hidden.

Read AGENTS.md and check current main, open PRs and relevant issues. [#530](https://github.com/npatricksmith-oss/3d-baseball/pull/530) (sprints, pickups and throws) and [#550](https://github.com/npatricksmith-oss/3d-baseball/pull/550) (first base and steals) are merged. [#463](https://github.com/npatricksmith-oss/3d-baseball/pull/463) covers arrivals at second and third on batted balls and was still a draft on 2026-12-22. Recheck its status, coordinate shared files and skip any work already solved. Claim a clear scope in your own worktree and draft PR. Keep implementation changes in Three.js. Preserve simulated paths up to retirement, outcomes, calls, base touches, ball timing, handedness and replay seeking. Use original motion and licensed assets. Leave Unreal alone.

**Before editing**, watch the examples linked below, then record the same actions on current main. Compare the feet, belt, sternum, head and glove in that order. Use release, catch and bag contact as synchronization points. The references show different plays, players and lenses. Borrow the sequence of forces and the way each player recovers. Avoid tracing poses, copying assets or forcing every athlete into the same angles.

### 1. First base and the transition back to a walk (done in #550)

The study found that every retired batter rocked back with a high knee while he was still short of first. Main no longer does this. Keep these results when you change nearby code.

- **Close plays:** the batter keeps his chest forward and runs through the bag.
- **Clear outs:** he eases off sooner, sometimes short of the bag, and turns away from the lane.
- **The first baseman:** he holds the bag through the force, gives with the glove, looks back toward the mound and steps off.
- **Where it is:** `finishFirst` in `runner-finish.js` coasts the retired route, and `receivingStance` in `footwork.js` sets the fielder's feet. `last-steps.test.js` checks both on every matching play in three whole games.

For reference, watch [The Show 26 at 8:35](https://www.youtube.com/watch?v=W91jlBOD2-0&t=515s) and [MLB's scramble at first at 7:58](https://www.youtube.com/watch?v=sEIZ-RMyj_g&t=478s). In both, the runner carries his speed past the bag while the fielder finishes his own play.

### 2. Give the runner and the tagger separate space (done in #550 for steals)

The study found that on steals an upright runner could appear to sit on a crouched fielder. Now the runner slides feet first past the side of the fielder, and the glove comes down onto his shin.

- **Where it is:** `field-slide.js`, `defense.js`, `tags.js` and `footwork.js` work together. `last-steps.test.js` checks that the hips stay more than 50 cm apart.
- **Still open:** #550 covers steals with one tag and no throw after it. [#463](https://github.com/npatricksmith-oss/3d-baseball/pull/463) covers slides into second and third on batted balls. It changes the same files, so test steals again after it merges.
- **Keep apart:** standing arrivals, slides, dives and relay releases need their own movement. Check from above and from the baseline. A camera cut can hide a collision.

For reference, compare [The Show 26 at 2:17 and the replay at 2:26](https://www.youtube.com/watch?v=V0KYpJqPmd4&t=137s) with [MLB at 3:01](https://www.youtube.com/watch?v=sEIZ-RMyj_g&t=181s). The runner gets low in time and the defender reaches across from the side.

### 3. Carry the throw through the body

- [The Show 26 at 0:41](https://www.youtube.com/watch?v=V0KYpJqPmd4&t=41s) shows a pitcher walking into position. The feet settle while the glove continues moving. In [MLB's Yankees–Blue Jays ALDS Game 2 at 4:39](https://www.youtube.com/watch?v=_jc2UrbEm8E&t=279s), follow the front thigh, chest, trailing shoe and recovery step. The catcher stays offset and the batter resets on his own clock. In the study both of our opening pitchers folded forward, then the rear shoe dropped and they squared up in nearly the same rhythm. Since #530 the rear shoe swings up above the hip, but every pitcher still finishes in nearly the same way.
- Inspect the shared post-plant keys and return to fielding in `delivery.js`. Preserve the existing hip lead and release. Keep the higher rear leg from #530. Give each pitcher his own finish, so that the height of the rear leg, the lean and the recovery step differ between pitchers. Maintain the ability to react immediately to a comebacker. Check both hands and the stretch.
- For a fielder, use [The Show's low approach at 12:15](https://www.youtube.com/watch?v=W91jlBOD2-0&t=735s) and our fly to right. #530 already keeps him over the ball on grounders and leans him into the throw. Check approach steps, glove presentation, elbow give, transfer, plant, throw and walk-in in one uninterrupted shot. The glove side should tuck as the throwing side accelerates. Vary the recovery with time available for the next throw. Preserve the quick pivot at second.

### 4. Model the athlete under the jersey

[The Show's group jog at 0:30](https://www.youtube.com/watch?v=W91jlBOD2-0&t=30s) reads as several different athletes through shoulder slope, elbow spacing and glove carry. [MLB's close shot at 8:23](https://www.youtube.com/watch?v=_jc2UrbEm8E&t=503s) shows the number following the shoulder blades, an undersleeve distinct from the jersey and uneven folds above the belt. In our close views the team colors and equipment are clear, but the upper back, sleeve caps and pants read as smooth, relatively stiff masses when the arm rises. The back number stays unusually regular across the twist.

- Keep the [skinned athlete](./ASSETS.md) and inspect `profiles.js`, `athlete.js`, `rig.js`, `uniform.js` and `surfaces.js` before changing it. Five shape profiles already blend independently of face selection. Players can have explicit proportions. Compare lean, broad-shouldered and lower-body-heavy players in the same pose. Keep the same player's identity through batting, running and fielding. Preserve slimmer unpadded base umpires and the protected plate umpire.
- Improve shoulder-to-neck slope and armpit clearance under rotation. Let the sleeve compress on the glove side and stretch on the throwing side. Make seams and numbers follow that surface. Check the hip crease, kneecap and trouser cuff during a deep plant. Look for actual shadow and fabric response under the cap and sleeves before adding texture detail. Keep cleat soles grounded during heel rise.
- Review the simplified Field mesh at game distance. Preserve the cap brim, space between arm and trunk, glove shape, pant break, sock and cleat contrast. Compare Broadcast and Action at the same instant. If the movement reads only in Action, isolate shot size and detail switching in `camera.js`, `scene.js` and `distance.js` before adjusting animation again. Keep live ball and runner context. Avoid promoting every distant player to full detail.

### What counts as finished

1. Capture matched before and after clips at full and half speed. Use Broadcast, Action and a side or overhead inspection angle. Include a close and early out, a safe overrun, a steal or tag, a double play, a walk, a jog, a return throw and both pitching hands when available. For each changed action show the approach, contact and recovery.
2. Measure support-foot drift during the planted portion, excluding intentional pivots and toe rolls. Track torso angle against travel, contact timing, glove-to-ball distance and body clearance. Check sudden changes of velocity or posture on both sides of transitions. Test at 30, 60 and 120 Hz, including seeks to the same timestamps. Report actual browser performance separately.
3. Use behavior-based tests that discover all matching examples and fail on an empty set. The game and pitch numbers below are manual viewing aids only. Preserve recorded calls and replay data. Run the relevant tests and the Three.js suite and build. Re-export the study game after scripts that replace replay.json.
4. Review another full game for repetition, especially the uneventful walks and resets. Report which problems improved, before and after measurements, clip locations, performance cost, remaining defects and anything skipped. Do not merge without Nathan's instruction.

## Evidence for the agent

Baseline was main at `7dec50ae`. Check out that commit in an isolated worktree and run the following in `threejs/`. The simulation has changed since then. On main of 2026-12-22 (`6a41cca9`) seed 37726 gives a different game of 310 pitches, so the pitch numbers below fit only the baseline recording. To see new movement on the same plays, open the baseline `public/replay.json` with the current viewer.

```sh
npm ci
npm run export -- 37726 --whole-game
npx vite --host 127.0.0.1
```

The sampled Broadcast review covered all nine innings, 329 pitches, 61 balls in play and 17 side changes. The canvas capture omitted page overlays and scorecard pauses. It sampled at 4 Hz plus the end of each play, producing 10,832 frames. Review used a visual overview of every pitch and closer sequences, including 16 plays rendered at 30 Hz and five alternate Action views at 15 Hz. The MLB and The Show videos were sampled with closer inspection of the linked passages. The comparisons describe visible movement. No motion data was extracted from the references or real-time performance measured.

On Nathan's machine the clips are in `~/Videos/3D Baseball/broadcast-study-549/`. These clips show the game before #530 and #550. The clips that show #550 are in `~/Videos/3D Baseball/last-steps-550/`. The table uses **Motion-review.mp4** elapsed time, one-based pitch numbers and seconds relative to release. **Camera-comparison.mp4** shows matched views. **Game-overview-20-samples-per-second.mp4** is an accelerated overview of the entire game. Use the other clips to judge timing.

| Reel | Pitch | Watch |
| --- | --- | --- |
| 0:00 and 0:07.4 | 1 and 19 | Opposite throwing hands, from leg lift to +0.55 s |
| 0:14.5 | 60 | Shortstop picks up at +2.13, throws at +3.05, first receives at +4.25. Follow the runner past the catch |
| 0:25 | 6 | Earlier out at +3.95. Compare the receiver's stance and runner's final strides |
| 0:33.2 to 0:53.9 | 117, 154, 165, 200 | Steals of second before #550. The players crowd together at the tag |
| 0:53.9 | 312 | Double play. Receive at second +3.04, release +3.77, receive at first +4.56 |
| 1:04.4 | 104 | Catch in right +5.03, throw +6.93 and receive +9.00. Compare Action for scale |
| 1:11.9 | 27 | Home run and wide-view trot. Compare [MLB at 0:45](https://www.youtube.com/watch?v=sEIZ-RMyj_g&t=45s) |

### Baseline measurements, repeated on 2026-12-22

The second measurement used the baseline recording with the viewer from main at `6a41cca9`, which includes #530 and #550. The same script gave the baseline results on the old viewer. These numbers describe one replay and guide inspection. They are neither population estimates nor universal pass thresholds.

- **First base.** After `finishRunners`, select first-base receptions on plays with an added out, the batter off the final bases and an animated batter track extending beyond the catch. Sample `swingPose` at 60 Hz from the catch through play end. Project pelvis-to-neck onto the mirrored home-to-first line and measure from vertical. At the baseline, in 23 of 23 cases the chest tipped back more than 5° at some point while the pelvis was short of first and track speed exceeded 3 m/s. On pitch 60 this started about 2.7 m short. **Now 0 of 23 do.** The farthest-back lean on pitch 60 went from 14° back to 17° forward. Separate close races from early outs when interpreting results.
- **Second base.** Sample the runner and the holder returned by `fieldingAt` at 60 Hz from 0.15 s before the tag to 0.40 s after, capped at play end. Minimum horizontal pelvis gaps on five steals were 53, 7, 14, 3 and 8 cm in game order at the baseline. **Now they are 96, 96, 101, 84 and 101 cm.** On pitch 200 the minimum 3D torso midpoint gap went from 17 to 103 cm. In the different game that seed 37726 gives on main now, the closest of three steals (pitch 167) had a 59 cm hip gap and a 34 cm torso gap. Look at that one first if you work on steals. These are proximity checks. Verify surface contact separately.
- **Mound.** In the first 0.55 s after release across all 329 pitches, the highest ankle relative to the pelvis peaked 32–33 cm below it at the baseline. **Now it peaks 22–23 cm above it.** At +0.55 s the pelvis-to-neck line was 16–18° from vertical including lateral lean, and is now 25–27°. The narrow range of finishes is still there. Preserve balanced, compact finishes where appropriate.
- **Visibility (baseline only, not repeated).** The Broadcast cameras changed after the study, for example in [#579](https://github.com/npatricksmith-oss/3d-baseball/pull/579). At 43 of 44 recorded releases by positions 3–9, `shotAt` selected the high Broadcast view. At 16:9 the median projected scale of a vertical 1.8 m reference at the thrower's depth was about 69 pixels per 1080 lines, using vertical field of view and camera depth. The right-field return was about 39 pixels. These estimates describe scale. Actual visible height varies with posture and occlusion.
