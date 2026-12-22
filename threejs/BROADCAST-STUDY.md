# Make the last two steps believable

## Prompt for the next agent

Act as the Three.js gameplay animator and character artist for 3D Baseball. Implement and visually verify a focused improvement to how players carry weight through a play. Start with the last two strides into first, the receiver's footwork and what each player does after the catch. Then address the highest remaining unclaimed problem below. A spectator should be able to tell who is committed to the play, who is slowing down and which foot supports each player, even with the ball and scoreboard hidden.

Read AGENTS.md and check current main, open PRs and relevant issues. At the time of this study [#530](https://github.com/npatricksmith-oss/3d-baseball/pull/530) covered sprints, pickups and throws, including changes in delivery.js and gait.js. [#463](https://github.com/npatricksmith-oss/3d-baseball/pull/463) covered arrivals at second and third. Recheck their status, coordinate shared files and skip any work already solved. Claim a clear scope in your own worktree and draft PR. Keep implementation changes in Three.js. Preserve simulated paths up to retirement, outcomes, calls, base touches, ball timing, handedness and replay seeking. Use original motion and licensed assets. Leave Unreal alone.

**Before editing**, watch the examples linked below, then record the same actions on current main. Compare the feet, belt, sternum, head and glove in that order. Use release, catch and bag contact as synchronization points. The references show different plays, players and lenses. Borrow the sequence of forces and the way each player recovers. Avoid tracing poses, copying assets or forcing every athlete into the same angles.

### 1. First base and the transition back to a walk

- Watch [The Show 26 at 8:35](https://www.youtube.com/watch?v=W91jlBOD2-0&t=515s). The runner is beyond the bag taking short steps as the first baseman turns and flips the ball. Their recoveries overlap but finish at different times. In [MLB's scramble at first at 7:58](https://www.youtube.com/watch?v=sEIZ-RMyj_g&t=478s), the runner carries his speed through the play while the defender is still down. Compare our bottom of the second at +4.25 to +5.01 seconds. The runner rocks back with a high knee while still approaching first.
- Trace the viewer's extension of retired tracks in `runner-finish.js` through `swing.js` and `runningTorso` in `gait.js`. The extension starts slowing the runner from the last recorded sample and simultaneously bends him toward foul ground. The torso also responds to deceleration. Check the combined movement from the side.
- Distinguish close races from obvious early outs. Carry momentum through a close play. Let a clearly retired runner ease off short of first when appropriate. Reduce stride length over successive contacts, let the knee absorb the load and roll through the forefoot. Relax arms and shoulders after the hips slow. Preserve foot phase into a jog, a turn and a genuine heel-first walk with a short interval of double support.
- On the other side of the play, keep the correct shoe on the bag through the force, let the glove give, then move the free foot under the hips. Have the head find the next target before the chest turns. Check that the knees track the toes as the stance narrows. Preserve the first baseman's existing ability to step off the bag.

### 2. Give the runner and the tagger separate space

Compare [The Show 26 at 2:17 and the replay at 2:26](https://www.youtube.com/watch?v=V0KYpJqPmd4&t=137s) with [MLB at 3:01](https://www.youtube.com/watch?v=sEIZ-RMyj_g&t=181s). Watch the runner get low in time and the defender reach across from the side. The glove and runner meet while the torsos remain distinct. In our steals an upright runner can appear to sit on a crouched fielder. Our ninth-inning double play already shows a more readable separation.

Respect the latest exported arrival data. Check `field-slide.js`, `defense.js`, `tags.js` and `footwork.js` together. Plan the receiver's support foot and glove reach against the runner's actual limb path. Start the weight shift before the tag and let the fielder step clear afterward. Preserve standing arrivals, slides, dives and relay releases as distinct cases. Check from above and from the baseline. A camera cut can hide a collision.

### 3. Carry the throw through the body

- [The Show 26 at 0:41](https://www.youtube.com/watch?v=V0KYpJqPmd4&t=41s) shows a pitcher walking into position. The feet settle while the glove continues moving. In [MLB's Yankees–Blue Jays ALDS Game 2 at 4:39](https://www.youtube.com/watch?v=_jc2UrbEm8E&t=279s), follow the front thigh, chest, trailing shoe and recovery step. The catcher stays offset and the batter resets on his own clock. In our two opening half-innings both pitchers fold forward, then the rear shoe drops and they quickly square up in nearly the same rhythm.
- Inspect the shared post-plant keys and return to fielding in `delivery.js`. Preserve the existing hip lead and release. Connect rear-foot push, front-leg brace, pelvis rotation, trunk flexion, shoulder turn, forearm release and recovery. Let momentum bring the rear leg around with a pitcher-specific finish. Maintain the ability to react immediately to a comebacker. Check both hands and the stretch.
- For a fielder, use [The Show's low approach at 12:15](https://www.youtube.com/watch?v=W91jlBOD2-0&t=735s) and our fly to right. Check approach steps, glove presentation, elbow give, transfer, plant, throw and walk-in in one uninterrupted shot. The glove side should tuck as the throwing side accelerates. Vary the recovery with time available for the next throw. Preserve the quick pivot at second.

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

Baseline was main at `7dec50ae`. From an isolated worktree run the following in `threejs/`.

```sh
npm ci
npm run export -- 37726 --whole-game
npx vite --host 127.0.0.1
```

The sampled Broadcast review covered all nine innings, 329 pitches, 61 balls in play and 17 side changes. The canvas capture omitted page overlays and scorecard pauses. It sampled at 4 Hz plus the end of each play, producing 10,832 frames. Review used a visual overview of every pitch and closer sequences, including 16 plays rendered at 30 Hz and five alternate Action views at 15 Hz. The MLB and The Show videos were sampled with closer inspection of the linked passages. The comparisons describe visible movement. No motion data was extracted from the references or real-time performance measured.

On Nathan's machine the clips are in `~/Videos/3D Baseball/broadcast-study-549/`. The table uses **Motion-review.mp4** elapsed time, one-based pitch numbers and seconds relative to release. **Camera-comparison.mp4** shows matched views. **Game-overview-20-samples-per-second.mp4** is an accelerated overview of the entire game. Use the other clips to judge timing.

| Reel | Pitch | Watch |
| --- | --- | --- |
| 0:00 and 0:07.4 | 1 and 19 | Opposite throwing hands, from leg lift to +0.55 s |
| 0:14.5 | 60 | Shortstop picks up at +2.13, throws at +3.05, first receives at +4.25. Follow the runner past the catch |
| 0:25 | 6 | Earlier out at +3.95. Compare the receiver's stance and runner's final strides |
| 0:33.2 to 0:53.9 | 117, 154, 165, 200 | Steals of second. Watch the space between the players at and just after the tag |
| 0:53.9 | 312 | Double play. Receive at second +3.04, release +3.77, receive at first +4.56 |
| 1:04.4 | 104 | Catch in right +5.03, throw +6.93 and receive +9.00. Compare Action for scale |
| 1:11.9 | 27 | Home run and wide-view trot. Compare [MLB at 0:45](https://www.youtube.com/watch?v=sEIZ-RMyj_g&t=45s) |

### Baseline measurements to repeat

These numbers describe one replay and guide inspection. They are neither population estimates nor universal pass thresholds.

- **First base.** After `finishRunners`, select first-base receptions on plays with an added out, the batter off the final bases and an animated batter track extending beyond the catch. Sample `swingPose` at 60 Hz from the catch through play end. Project pelvis-to-neck onto the mirrored home-to-first line and measure from vertical. In 23 of 23 cases the chest tipped back more than 5° at some point while the pelvis was short of first and track speed exceeded 3 m/s. On pitch 60 this started about 2.7 m short. Separate close races from early outs when interpreting results.
- **Second base.** Sample the runner and the holder returned by `fieldingAt` at 60 Hz from 0.15 s before the tag to 0.40 s after, capped at play end. Minimum horizontal pelvis gaps on five steals were 53, 7, 14, 3 and 8 cm in game order. On pitch 200 the minimum 3D torso midpoint gap was 17 cm. These are proximity checks. Verify surface contact separately.
- **Mound.** In the first 0.55 s after release across all 329 pitches, the highest ankle relative to the pelvis peaked 32–33 cm below it. At +0.55 s the pelvis-to-neck line was 16–18° from vertical including lateral lean. The striking feature is the narrow range of finishes. Preserve balanced, compact finishes where appropriate.
- **Visibility.** At 43 of 44 recorded releases by positions 3–9, `shotAt` selected the high Broadcast view. At 16:9 the median projected scale of a vertical 1.8 m reference at the thrower's depth was about 69 pixels per 1080 lines, using vertical field of view and camera depth. The right-field return was about 39 pixels. These estimates describe scale. Actual visible height varies with posture and occlusion.
