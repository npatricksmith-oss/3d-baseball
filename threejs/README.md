# 3D Baseball for Three.js

Seed 1 opens paused on **play 13, Sullivan’s groundout to second**. Press
**Play** to see the setup, pitch, swing, first steps, pickup, throw and catch
at first. **Broadcast** changes angles as the play unfolds.

![Sullivan’s groundout, from the set through the catch at first, at normal speed](./motion.webp)

The clips in this guide come from the WebGL canvas in Chromium. They step
the play clock at fixed intervals, so they show the poses even on a computer
that skips frames in live playback. The first loop shows the full play at
1×, sampled 20 times per second.

## Run the viewer

Use Node 22.12 or newer, stable Rust with Cargo and a WebGL 2 browser.
From this directory run

```sh
npm ci
npm run dev
```

Open the Vite URL. The viewer runs entirely in the browser once the data
has loaded.

- Choose a **play** to pause at the start of its setup. Switching **camera**
  keeps the current time. **Play** and **Pause** also work with the space bar
  when the page or slider has focus.
- Select **¼×**, **½×**, **1×** or **2×**. Drag the slider in either direction
  to pause and scrub. The left and right arrows step by 1/60 second.
  Hold Shift to step by 0.1 second.
- Select a named moment to pause there. **Release** is 0.000 s. **Contact**
  uses the precise recorded collision, even when the displayed clock rounds
  to milliseconds. **Replay** starts again from setup.
- **Center field** keeps the pitcher and plate together. **Home plate** looks
  out toward the mound. **Catcher** shows the target and the rise after the
  swing. **Infield** shows the whole defense. **Follow ball** tracks the ball.
- **Batter** and **Batter close-up** isolate the hitter by hiding defenders.
  **Pitcher** follows the delivery arm. **Fielder** stays with the first
  defender who plays the ball. **Receiver** follows subsequent recipients.
  The two fielding choices are disabled when their subjects are absent.

## Swing and first steps

![Side view of Sullivan’s swing and the transition into running at quarter speed](./sullivan.webp)

Watch the rear heel turn up as the front leg braces. The hips start to
open before the chest. The barrel wraps high, the upper hand comes away
first and the rear leg comes through as the hitter leans toward first.
The Batter camera follows the runner down the line. This ¼× loop
includes the exact contact frame, with 80 samples per replay second.

| Moment on play 13 | Seconds from release | What to look for |
| --- | ---: | --- |
| Setup | −2.400 | The catcher shows a target as the hitter waggles the barrel. |
| Release | 0.000 | The throwing hand meets the first recorded ball position. |
| Contact | 0.44549 | Both batting gloves still hold the recorded handle. |
| Last bat sample | 0.78135 | The bat ends and the arms begin to separate. |
| First step | 0.91135 | The back foot has passed the front foot and lands. |
| Pickup | 2.17882 | The second baseman lowers the glove with the bare hand close by. |
| Throw | 3.07882 | The throwing hand reaches the recorded release point. |
| Receive | 3.67882 | The first baseman stretches toward the throw with a foot on the bag. |

## Three deliveries

![Half-speed comparison of a rocker windup, a high set and a quicker stretch](./pitchers.webp)

From left to right, compare **31** (rocker), **13** (high set) and **9**
(shorter stretch with a runner on). Watch when the hands split, how far
the lead knee rises, and how the rear foot comes up as the chest folds
over the plant leg. The three views share the same release clock and
play at ½×. The release side comes from the first ball position.

## Catches, throws and relays

![The catch and return from right, followed by a grounder to third and a relay through second, at half speed](./defense.webp)

The clip above predates the throwing-arm and final-catch fixes. Use the
live viewer to check both plays at half speed.

On **play 7, Jenkins**, right fielder Hunter Murphy
tracks the fly, takes it at 5.415 s, closes the glove, gathers near the
chest and throws left-handed at 6.265 s. The cutoff man receives it at 7.748 s.

On **play 9, Mendoza**, the third baseman fields low at 1.964 s
and throws at 2.447 s. The second baseman receives at 3.247 s, pivots
and relays at 3.947 s. Select the last **Receive** at 4.714 s and step
forward to see the first baseman close his glove for the double play.
The 2.06 m stretch is within his 2.1 m reach.

For other examples, try **31** for the shortstop’s throw across the diamond,
**33** for the second baseman’s sliding stop and rise, and **38** for a
pickup deep in center and a high return to the infield.

## Hitters

![The six seed 1 hitters in batting order for the reel](./lineup.webp)

The rows show **7, 9, 13** and **31, 33, 38** at −1.24 s. Compare stance
width, knee bend, leg lift and waggle tempo in **Batter**. The closer view
shows different builds, jaw widths, brows, facial hair, sleeves and socks.
The looks and jersey numbers are illustrative. They stay with the roster
slot when a hitter becomes a runner.

The [gameplay study](./MOTION-REFERENCES.md) lists three MLB The Show
recordings, timestamps, observations and the gestures they informed. The
requested YouTube link was inaccessible. All geometry and animation here
are original.

## Replay boundaries

The existing `three_replay` example in `bb_game` writes the park and six
plays to the ignored `public/replay.json`. The simulation owns the outcome,
actor paths, bat, ball and collision. This client has no Unreal dependencies.

- **Animated setup** spans −2.4 s to release. The windup and waggle are
  authored poses before the recorded pitch. The waggle settles onto the
  first bat sample. The ball appears at its first sample.
- **Rust replay** starts at 0.000 s. The viewer uses the existing Hermite
  ball curve, linear knob and player positions, and quaternion interpolation
  for the bat. The first duplicate ball timestamp marks contact. The grips
  follow the handle until the final bat sample. Then the bat disappears.
  There is no recorded bat drop. Arms can stretch slightly to meet a grip.
- The exporter reads each player’s throwing hand from the roster and records
  catches, dives and base touches while holding the ball. A defender plants
  a foot at the catch if he touched the bag then. If he carries the ball to
  a base, **Touch** jumps to that later step. Try seed 13, play 47 to see
  the pickup at 1.547 s and the touch at first at 3.463 s.
- **Receive** goes to whoever made the catch, including a pitcher covering
  first. Broadcast cuts earlier on quick throws and leaves room for high
  catches and dives. **Throw** and **Relay** use the first ball sample at
  or after the recorded release.
- Older reels without those records use the ball and player tracks and the
  scored result. Ordinary catches reach 1 m horizontally and up to 2.4 m
  high. A receiver can reach 1.5 m standing or stretch up to 2.1 m from
  the bag under [section 5.8](../docs/agent-models.md#58-first-base).
  An inferred throwing hand applies throughout the play. Without a roster
  hand or a release to measure, the viewer assumes a right-handed throw.
- The ball sometimes moves to the player’s center in one sample. It can be hidden
  inside the body or briefly separate from the moving glove during a
  transfer. The viewer keeps the recorded positions. When the ball track
  ends at a catch, the glove stays closed around the last recorded point
  as the fielder finishes sliding.
- Poses and camera cuts depend on the selected time. They require no
  previous frame. The viewer batches distant players and reduces resolution
  during slow rendering. Pausing or seeking restores the detailed view.

## Reproduce the checks

- `npm test` exports seed 1 and runs the track, pose, fielding, framing and
  seek tests. It also exports seeds 13, 17, 58, 108, 110 and 159 in temporary
  directories for the fielding and camera checks.
  `npm run build` exports seed 1 and builds the site in `dist/`.
  Run `npx vite preview` to check that build.
- For another game run `npm run export -- 42` followed by `npx vite`.
  Try play 6 for a left-handed delivery and plays 35 and 44 for a foul
  and a home run. The dev, test and build scripts reset the reel to seed 1.
- In the browser, play 13 at 1× in Broadcast. Pause at Release and switch
  to Batter at ¼×. Check Contact, drag past the throw and back into setup,
  then jump to Contact again. Repeat for Pickup and Receive, changing
  cameras while paused. The time and pose at each cue should be repeatable.

### Close-up rendering

The faces use a continuous sculpted surface with individual jaw, nose,
brow and beard profiles. A soft tint under the curved bill keeps the eyes
readable even when the camera switches to a wide shot. Helmet highlights
are sharper than the highlights on cloth. Try **Batter close-up** on plays
9, 13 and 31, then reverse the slider to compare the same players again.

The two uniforms have contoured sleeves, folds gathered above the belt,
piping that follows those folds and outlined numbers on the back. Build,
sleeve length and sock height follow the same player through a play.

### Running the bases

Use **Batter** for the full route. On play 38, watch the initial forward
lean, the bank onto first around 5.1 seconds, then the shorter braking
steps and staggered stop at second. Play 33 runs through first at 4.6,
slows and turns back. The runner follows the recorded route even if it
ends short of a bag. A close crossing can shift the timing of nearby
footfalls so the cleat lands on the bag. It never shifts a track point.

Fielders and runners share a clock-based stride. The stance foot holds
its ground as the hip passes it. In flight the heel folds up, the knee
comes forward and the foot reaches for the next print. Cadence, arm drive
and torso lean respond to speed and acceleration. Reverse seeks use the
same footprint schedule as forward playback.

### Reading the delivery

**Pitcher** now looks almost squarely across the mound from the throwing
side. On play 31, watch the rocker step and pivot before the high gather.
On 13 the hands start up sooner. On 9 the pitcher looks aside, holds
the set lower and uses a shorter stride. The hips open ahead of the
shoulders. The elbow leads the hand before a quick sweep through release.
The front cleat holds through the fold, then the rear shoe drops and the
pitcher gathers his feet. Only the hand is animated into the first recorded
ball position. The ball still appears at release.

### At the glove

The fielder sets up behind a close pickup to keep the web in front of the
body. On 13, look for the free hand just over the pocket at the grounder.
On 7, the fly comes in at chest level in the replay. The outfielder
catches with the right glove, loads on the back leg, steps toward the
target and opens the left fingers on the throw. His glove-side foot
braces the longer follow-through. The exact height still comes from the
reel, so a chest-high fly stays chest-high.

### Before the first bat sample

Look for the glance down, shift onto the back leg, tapping front heel
and changing rear elbow. The barrel rolls around the hands in two axes.
Compare the high, flatter setup on 13 with the lower hands on 31 and
the compact waggle on 7. The setup offsets fade away before the replay
takes over. The recorded grip and collision are unchanged.

### Game view

Select **Game view** for a low angle behind home. The catcher is hidden
while the lens occupies his position. Just after contact, a higher camera
follows the flight, narrows on the catch and opens up for the throw.
A soft white glint makes the distant ball easier to see. The game camera
cuts to foul territory for the final throw to a bag. Try play 9 to see
the runner and receiver together. **Broadcast** remains the default, with
the close views for studying individual movements.

The new seating rows and crossed mowing lines give the moving camera
fixed background landmarks. Spectators are a static, locally drawn
texture on staggered rows. Soft shadows under the cleats fade as each
foot rises. Park and base dimensions still come from the replay.
