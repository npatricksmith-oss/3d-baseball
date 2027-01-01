# Play inspector

The [play inspector](../analysis/play-inspector/index.html) shows the motion Rust recorded. You can stop at the instant a shoe lands, rotate the field, inspect the ball and glove, and make your own call. It reads drills, the separate exhibition comparison and measured first-base races from a regular Three.js game recording.

## Open it

Run this once from the repository root.

```sh
python3 bin/play_inspector.py
```

Open the printed HTML path in a browser. The [builder](../bin/play_inspector.py) runs the Rust example and embeds its recording in a copy of the inspector. The result works offline. Rebuild after changing the simulation. Generated pages and traces can be large, so keep them outside source control.

To inspect an existing recording, open [the empty inspector](../analysis/play-inspector/index.html) in a browser and choose **Open recording** or drop a JSON file onto the page. To make a portable copy with that recording, use the second command below. Both commands run from the repository root.

```sh
(cd sim && cargo run --locked -p bb_game --example first_base -- --recording) > /tmp/attempts.json
python3 bin/play_inspector.py --input /tmp/attempts.json --output /tmp/attempts.html
```

## Inspect an actual game

From the repository root, with the [Three.js dependencies](../threejs/README.md#run-the-viewer) installed, export a complete exhibition and serve the regular viewer.

```sh
cd threejs
npm run export -- 14 --physical-first-base --whole-game
npx vite
```

Use the printed URL. Run Vite directly after exporting because `npm run dev` regenerates the default reel. Change the seed to inspect another game. Replace `--whole-game` with `--inning 1` for a shorter file. Put the physical option after the seed and before the game selection. It selects the Step 2 rules from the first pitch. No option changes the launcher or a saved league.

1. Open **Playback → Inspect first base…**. Choose an inning and pitch. The viewer pauses at the first impact, pass or release. The call starts hidden. In **Side**, green is the receiver and red is the batter-runner. Both **Side** and **Infield** follow the receiver when he comes off the bag. **Infield** looks from the mound toward first when the receiver’s back blocks the view. In the earlier build at `5e8ae93b`, try exhibition 14, bottom of the first, pitch 16. In **Cleats**, jump to **1B shoe on · 3.291092 s**. The right shoe touches for less than 2 ms. Check where the ball is. Jump to **Control**, then **Held touch** to see why the later touch counts. **Game camera** keeps the ordinary camera controls.
2. Jump between the recorded events, including **Ball bounces** on a short hop, pocket entry, control, held touch, runner touch and tag when present. The **shoe on** and **shoe off** times bound a closed contact interval. The latter is its last touching instant. Use **−1 ms**, **+1 ms** and **Jump** to compare each side. In **Cleats** inspect the first-base edges. In **Glove** look down the recorded face normal. Try **Wireframe** to see through a player.
3. At a paused sample the gap table identifies the player, surfaces and distances in millimetres. **Rust** comes from the recording. **Mesh** uses the transformed cleat and bag vertices, fits round surfaces to their mesh radii and measures the ball centre against the moving glove plane and centre. Plane depth is signed. A difference over 0.0001 mm is highlighted. Between samples the table clears. **Show call** reveals the recorded race result separately. Close the panel to follow the rest of the pitch.
4. Open the same `threejs/public/replay.json` in the offline inspector for an independent view. To make a portable copy from the repository root run `python3 bin/play_inspector.py --input threejs/public/replay.json --output /tmp/game.html`. The builder retains the eligible pitches. Both readers use the same exact event samples and pitch clock. Try the [three examples](first-base.md#three-plays-to-watch).

**[Low throws and close passes](first-base.md#low-throws-and-close-passes-at-first) at `cdcfdcf6`.** Export game `7` and open **Pitch 181**. Check pocket entry, control and the later held touch. In game `10`, **Pitch 42**, step back from control to see how he beats the bounce. In game `18`, **Pitch 86**, watch the deflection and step through the runner’s first touch. In game `66`, **Pitch 67**, move 183 ms past the out to inspect the close pass.

**[Seven comparisons](first-base.md#seven-throws-before-and-after) at `6338e1e7`.** Export seed `1`, **Top 7 · Pitch 157**. Compare **Control** with **Held touch** 235 ms later. In **Side**, follow the runner through first. Export seed `6`, **Bottom 9 · Pitch 239**. Jump to **Ball bounces**, then **Control**, then **Held touch** at 4.751841 s. Look for the arm crossing a leg before the bounce and after the catch. For a failed attempt try seed `0`, **Top 2 · Pitch 28**. Inspect the right shoe at 4.526005 s.

**[Earlier comparisons](first-base.md#four-throws-before-and-after) at `09c49e40`.** Export seed `6` and choose **Bottom 9 · Pitch 239**. Jump to **Ball bounces**, **Control** and **Held touch**. The foot that gets back first has already lifted by the time the batter arrives. Step through the later **Runner shoe on**. For a measured run through first with room to spare, use seed `66`, **Bottom 4 · Pitch 131**. The receiver is touching first at control. Use **Side** to follow the red player past him.

**A close play at `5e8ae93b`.** Repeat the export with seed `66`. Choose **Bottom 4 · Pitch 131 → Cleats → Held touch**. Step back one millisecond. Compare the first baseman’s left shoe and the runner’s closest shoe. Step forward to contact. Both ordinary frames around the touch show a gap. Use **Show call** after you decide. [See the timings](first-base.md#turning-back-to-first).

**Watch the runner after the out.** In a new export, find a race with **Held touch** or **Tag** ahead of the runner. In **Side**, follow the red player through the bag. On an early throw he may be slowing to a jog by the time he passes first. A later **Runner shoe on** marks where his cleat touches. **Runner touches first** records a runner reaching the base while the race is still live. They can occur at different times or one can be absent. Older recordings can stop abruptly at the out.

## Compare a game throw

Build the [Phase 5 baseline recording](first-base.md#phase-5--throws-from-exhibition-games) to inspect throws from exhibition games. The selector names the seed, inning, pitch and thrower. Find the same entry using `inspectorPlay` in the per-throw report. The moving skeletons and all jump buttons show the separate physical attempt. The **Game** column gives the official timing and ruling. There is no measured live-game skeleton to overlay.

1. Stop at **Ball passes glove** or **Glove plane**. Check the ball's offset from the centre of the moving pocket. On a catch, step ahead to check control and the nearest shoe.
2. Press **Show call**. The table compares the game's evidence with the physical attempt, both timed from release. A dash means the event was absent. A live out can end the race before the runner gets a touch. A loose ball means no out on this attempt. A later pickup lies outside the comparison.
3. Check how far the initial observation was off, how the game's estimate changed and whether correcting the first observation alone changes the physical result. The exact-look result is a second calculation. Revealing it leaves the motion on screen unchanged. Changing throws hides the call again.

The optional `comparison` object on each play contains the row from the [throw report](first-base.md#what-the-comparison-measures) before its file-specific index is assigned. It adds no joint samples, and game times can fall beyond the recorded motion. Unsupported attempts are listed in the report only.

## Follow one play

Choose **Right-handed · straight throw** (play 10). The side view shows the forward stride. At **Glove plane**, compare the glove with the lead toe and check that the pivot still touches first. Compare **Right-handed · glove side** from overhead. If you set the camera yourself, the inspector keeps your angle across plays.

Use the overhead view and jump to **Pivot taps first**, **Lead foot lifts** and **Lead foot plants**. Compare the tap location and the direction of the step. Jump to **Glove plane** to see how much of the reach was complete when the ball arrived.

Compare **Straddle · 1.4 m wide** and **Same throw · start on first**. Jump to **Ball halfway**, then **Lead foot lifts**. The ball slows down in flight, so it passes the halfway point before half the flight time has elapsed. Only the straddling fielder needs a tap.

To see how the same throw can lead to different calls, try the following sequence.

1. Compare **Step across** with **Same throw · quicker feet**. Both receivers make the same read. The second player has a higher lateral acceleration limit. Choose **Play through** to watch the attempts in order.
2. Leave the call hidden. Jump to the glove plane and check the offset. When the ball enters the pocket, step forward to control. A glancing blow can change the flight without giving the player possession.
3. Turn on **Centers of mass**. Watch the feet from overhead, then drag to a low angle to see a shoe lift. The load display shows the model's estimate of which leg is supporting the body. A planted shoe can carry zero weight and still touch the bag.
4. Follow the return or the swipe. Check the first instant when the fielder has both control and contact with first. For a swipe, look for the held glove touching the runner. Compare the first valid touch with the runner's arrival, then choose **Show call**. The timeline and arrow buttons let you move back through the same samples.

## Check glove, ball and player contact

The summary shows why the receiver held first or came off the bag. Plays 18–25 and 28 use the old route with the safety read disabled so you can examine impacts.

- **Plays 11, 12 and 28** show why he leaves. Compare **Break down the line** in 11 with the original stretch in 28. Play 12 changes only the read. Check whether the ball enters the pocket.
- **Plays 26 and 27** show two swipes. Choose **Swipe starts** and step forward. The gold marker at **Glove touches runner** shows exactly where the held glove makes contact. In 27 the runner starts 30 cm closer.
- **Plays 15–17** keep the flight and the read the same. Jump to **Glove plane** and compare the square glove with the 60° and 70° turns. The arrow points out of the opening. The close-up looks straight at the face. Watch the ball enter the pocket, clip the rim or pass outside. **Ball passes glove** marks a miss that never crosses the face nearby.
- **Plays 18–20** use a tall first baseman and fast runner. Choose **Both** to see the play develop. Use **Fielder** or **Runner** to follow one player. At **Players touch**, inspect the marker from above and from the side. The arrows show the two directions of the estimated impulse. Watch the hips and supporting legs as each player recovers.
- **Plays 13, 22 and 23** compare approach width, then runner mass. Watch how shoulder contact moves the glove even when neither shoe reaches the other player.
- **Plays 21 and 24** open at **Ball hits runner**. The white ring marks the ball centre. **Ball deflects again** identifies a follow-up bounce on the runner when one occurs. Step ahead to **Players touch** to see the separate collision. **Play 25** gives the same scheduled arrival with a faster approach from farther away. Compare control, player contact, the foot back on first and the runner's actual touch. The call compares timing alone. The drill has no obstruction or interference ruling.

The [first-base guide](first-base.md) explains the body model, equipment and timing assumptions.

## What a recording contains

The [shared trace exporter](../sim/crates/bb_game/examples/first_base/trace.rs) writes a versioned JSON object with `format` set to `3d-baseball/play-inspector`, `version` set to `1`, a `title` and an ordered `plays` array. The original `--json` array also opens. Older traces without balance information keep their original poses and omit the load display.

- Each `first-base` play carries its own settings, event times and frames. Coordinates are metres relative to the middle of first, with +Z up. The clock starts at release. The fields `closest`, `catch` and `force` refer to the glove plane crossing, secure control and the first overlap of possession and bag contact. A missing event has a null time. If the throw strikes the runner, `ballContact` and `closest` give the impact time, `ballPart` names the part struck and `minGap` measures the pocket distance then. On a clean miss without a nearby face crossing, `closest` is the pass at glove depth. The separate `out` field is used only to reveal the call.
- `read` records the judgment before the play unfolds. `SafeReach`, `RunnerInWay`, `BeyondReach` and `LatePlant` describe the predicted stretch. `Drill` marks a comparison with the safety read disabled. `intercept` and `breakTime` identify a charge down the line. `swipe` starts the attempt. `tag` and `tagPoint` record actual contact in time and space. Older recordings can omit these fields.
- `gloveAngle` is the requested error in degrees. The unit vector `gloveNormal` in each frame records the actual opening direction. `runnerContact` and `runnerContactPoint` give the time and 3D position of the first player contact when present. `contactKind` identifies the receiver segment or shoe contact, `contactNormal` points from fielder to runner and `impulse` is in newton-seconds. `nominalRunner` is the unobstructed arrival and `runner` is the actual bag touch. These fields are optional in older recordings.
- Each frame contains the ball, pocket, the fielder's soles and 14 joints, and the runner's lead shoe. The joint order is throwing ankle, knee, hip, receiving ankle, knee, hip, throwing shoulder, elbow, wrist, receiving shoulder, elbow, wrist, neck and head. `phase`, `rearPlanted`, `leadPlanted`, `leadLoad` and `com` record movement, support and estimated mass centre.
- Two-player recordings add `runnerJoints` in the same order with right side first, `runnerOther` for the right shoe, `runnerCom`, `runnerPhase`, `runnerLeftPlanted` and `runnerRightPlanted`. The original `runner` frame field holds the left sole. `runnerLean` and `fielderLean` are extra deflections in degrees. `runnerRecovery` and `fielderRecovery` are play times. The inspector keeps the single shoe in older recordings.
- Rust exports 120 samples per second plus exact event samples. Times increase within each play. Jump controls seek to a recorded sample. Reading a file, rewinding and showing the call never run the simulation again.

## Checking physical contact in Phase 5

**Available in [Step 1](first-base.md#1-start-before-the-throw).** The Rust motion export and [Three.js mesh test](../threejs/physical-geometry.test.js) share geometry v1. In the first three exported exhibition races the test checked 3,352 shoe positions against the visible bag, including 295 touches and 3,057 clearances. All distances agreed within 0.0001 mm. The test measures geometry at recorded ticks. It cannot time a touch between ticks. Use the live geometry check for those diagnostic JSON lines.

**Available in [Step 2](first-base.md#2-let-the-attempt-change-the-game).** The live diagnostic export separates pocket entry, control, held touch, runner touch and tag. Follow the later actions to see who recovered a miss and where the runner finished. Use the event times for contacts between 60 Hz frames. The drill inspector still accepts its own comparison format. An ordinary saved game cannot supply the missing joints.

**[Step 3](first-base.md#3-verify-the-live-play-and-its-recording) checks.** Use the regular game export above. Inspect the same players at the same time with the ruling hidden.

1. Compare the solid and wireframe views of the measured players. Check their units, axes, attachments and geometry version. A correct ankle position alone cannot tell us whether the cleat fits.
2. For a close play, measure the nearest points on shoe and bag, ball and glove, or glove and runner. Show the two distances and the time. Flag both false touches and missing touches. For example, if Rust has 5 mm of clearance and the visible sole intersects the bag, report the discrepancy and preserve the recorded pose.
3. Check the instant before, at and after contact, including a break in ball velocity. Interpolate only within continuous motion. Seek backward, change speed and camera distance, and hide the ruling. A different frame rate or level of visual detail must preserve the same contact and separation.
4. Repeat these checks automatically when changing a model or its attachments. Include the toe, heel and the bag edges defined by that recording’s version. For older recordings, distinguish a reconstructed pose from measured evidence and retain the original call.

## Path to a whole game

The regular viewer loads all pitches and indexes measured races by inning and pitch. The inspector lists only the measured pitches. Other plays, ordinary league saves, unsupported versions and incomplete tracks use reconstructed poses in Three.js. **Playback → Picture & sound** labels missing evidence. Neither reader can establish a missing contact from the call. Physical coverage still stops at the initial direct race. Later throws use ordinary playback.

**Check the handoff on a second throw.** A controlled ball follows the pocket until the next release. At release, the ordinary throw record takes over. In game 18, pitch 86 of the `cdcfdcf6` recordings the switch comes at 7.233524 s. Without the extra one-millisecond samples, blending the two hand positions used to move the ball 631 mm away from the pocket a millisecond early. The [test](../threejs/physical-play.test.js) strips those samples, compares the result with Rust and checks that a second release ends this view. The transfer to the throwing hand itself is still approximate.

## Measure body clearance

Export whole games with physical first base enabled. With one file per seed in a folder, run the following from `threejs/` in Bash. Use separate folders for each build.

```sh
node first-base-gaps.js /path/to/games/{0..23}.json
node --test first-base-gaps.test.js
```

The [report](../threejs/first-base-gaps.js) measures the viewer’s joint positions with the radii in each Rust recording. It compares the receiver’s glove forearm with both legs from release to control, impact or a miss. It also checks every pair of body parts between the two players, including a separate count for the two torsos. The deciding sample belongs to the race. The report separates later motion after a safe touch from later motion after an out. Both stop at the next release or the end of the track. The runner’s own arms against his legs are checked across all three phases. Cleats and mitts have their own geometry and are excluded here.

`overlapTicks` counts each recorded game tick once per category, even if several body parts overlap. `overlapPlays` also includes exact event frames and checks at most 0.2 ms apart inside intervals where the bodies could meet. A shorter crossing can still escape detection. `worst` lists the game, one-based pitch, players, body parts, seconds on the pitch clock and depth in millimetres. These are distances between rounded surfaces. The [triangle check](first-base.md#runner-and-fielder-clearance-at-09c49e40) can differ slightly. These measurements have no effect on the game.

`forearmOnHop` repeats the forearm check just for balls that actually bounced before the attempt. `peakBeforeHop` counts plays where the deepest overlap occurred before the bounce. Negative `msFromHop` locates those moments on replay. Compare `catchesWithOverlap` and `catches` to find problems a successful catch can hide. The [Statcast comparison](calibration/2027-01-01-first-base-receiving.md#measuring-a-throw) classifies throws farther from first, so a ball classed as low can still bounce by the glove.

## Check the tool

```sh
python3 bin/test_play_inspector.py
node --test analysis/play-inspector/trace.test.mjs
(cd threejs && node --test physical-geometry.test.js physical-play.test.js)
```

The live test exports two games by default. To repeat the wider check, save `three_replay --stdout SEED --physical-first-base --whole-game` for each seed from 0 through 23 as `0.json` through `23.json` in one folder. Set `BB_PHYSICAL_GAMES` to that folder when running the Node test. It checks jumps in both readers, free flight, backward seeks, impacts and mesh gaps near each event. For a visual check, build the current example, try both a fresh recording and an older array, and step through a catch off the bag in slow motion.
