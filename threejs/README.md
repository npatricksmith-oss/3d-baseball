# 3D Baseball for Three.js

Seed 1 opens paused on **play 9, Mendoza’s groundout to third**. Press
**Play** to see the setup, pitch, swing, first steps, pickup, throw and catch
at first. **Broadcast** changes angles as the play unfolds.

![Sullivan’s groundout, from the set through the catch at first, at normal speed](./motion.webp)

The clips in this guide show an earlier simulation, before the new leads,
steals and pickoffs changed some plays and their numbers. They step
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
- Select a named moment to pause there. A pitch starts its clock at **Release**.
  A pickoff starts at **Step** and the ball leaves the hand at **Throw**. **Contact**
  uses the precise recorded collision, even when the displayed clock rounds
  to milliseconds. **Replay** starts again from setup.
- **Center field** keeps the pitcher and plate together. **Home plate** looks
  out toward the mound. **Catcher** shows the target and the rise after the
  swing. **Infield** shows the whole defense. **Follow ball** tracks the ball.
- **Batter** and **Batter close-up** isolate the hitter by hiding defenders.
  **Pitcher** follows the delivery arm. **Fielder** stays with the first
  defender who plays the ball. **Receiver** follows subsequent recipients.
  The two fielding choices are disabled when their subjects are absent.

## Watch an inning

From `threejs/`, export a game and start Vite without regenerating the reel.

```sh
npm run export -- 1 --inning 1
npx vite
```

The first number is the game seed, the second is the inning. Add `top` or
`bottom` for one half, as in `npm run export -- 42 --inning 3 bottom`.
The default is `both`. If the home team never bats in the last inning,
only the top plays. Asking for a half that never happened gives an error.

Press **Play** once. Inning mode follows every pitch and pickoff attempt, pauses briefly for
each result and waits longer between batters. The scoreboard shows ▲ for
the top and ▼ for the bottom, balls–strikes, outs, occupied bases, score
and the matchup. **Replay** restarts the whole selection.

Use the **Play** and **Batter** arrows to jump while playing or paused.
The slider and moment buttons pause within the current play. Pick any
play from the menu to start paused there. Run `npm run dev` to return
to the six-play reel.

Pickoff attempts have their own menu entries and leave pitch numbers alone.
Try `npm run export -- 75 --inning 1 top` to watch the runner beat the tag
and the same batter face the next pitch. In `npm run export -- 98 --inning 6 bottom`,
the pickoff is the third out. The next pitch belongs to the seventh.

On a steal, **Broadcast** cuts from the catcher’s throw to the play at
the base. The ball stays in the catcher’s glove until his throwing hand
takes it, then follows that hand until release. Select **Tag** to pause
when the glove touches the runner.
The game records who made the tag, who was tagged and when. The viewer
animates the glove and ball together between the catch and the tag,
including on a rundown. Try seed 219, inning 1, pitch 17 (index 16).

An uncaught foul ends the play. A caught foul fly stays live for runners
to tag up. **First step** follows the final fair or foul ruling, even when
the ball rolls across the line.

The game supplies the bat and ball tracks. The viewer adds a catch cue
only when an ordinary pitch reaches glove depth. A pitch that hits the
batter disappears at his depth or the last incoming sample. The replay
skips any recorded steal on that dead ball. The scoreboard keeps the
game’s count, outs and bases so they match the next pitch. It flags the
conflict on older recordings. The current rules cancel the steal even
when the pitch counts as a swinging strike.
Pitches that stop in the dirt short of the catcher stay there.
To check the export against the game log, run
`cargo test -p bb_game --example three_replay` from `sim/`.

## Swing and first steps

![Side view of Sullivan’s swing and the transition into running at quarter speed](./sullivan.webp)

Watch the rear heel turn up as the front leg braces. The hips start to
open before the chest. The barrel wraps high, the upper hand comes away
first and the rear leg comes through as the hitter leans toward first.
The Batter camera follows the runner down the line. This ¼× loop
includes the exact contact frame, with 80 samples per replay second.

| Moment in the Sullivan clip | Seconds from release | What to look for |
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

In the current reel on **play 9, Mendoza**, the third baseman fields low at
1.964 s and throws directly to first at 3.097 s. The first baseman receives
at 4.397 s. For a double play through second, try seed 97, play 27.
Seed 1 still shows the second baseman’s sliding stop and rise on **33**.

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

- **Animated setup** starts at the recorded stop or windup. Older reels
  default to −2.4 s. The windup and waggle are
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
  a base, **Touch** jumps to that later step. Try seed 1, play 31 to see
  the pickup at 1.683 s and the touch at first at 3.783 s.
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
- During a carry the game can record the ball at the fielder’s center.
  The viewer keeps it in his glove from the catch or pickup through a tag
  or a step on the bag. If he throws, his bare hand takes the ball and
  follows through to the recorded release point. The ball then follows
  the recorded flight again. Try seed 1, inning 2, play index 55 to see
  the shortstop tag a runner and throw to first.
- Poses and camera cuts depend on the selected time. They require no
  previous frame. The viewer batches distant players and reduces resolution
  during slow rendering. Pausing or seeking restores the detailed view.

## Reproduce the checks

- `npm test` exports seed 1 and runs the track, pose, fielding, framing and
  seek tests. Other fixtures use the launcher's standard output export
  so the default reel stays in place. The tests follow the
  ball every 5 milliseconds through each possession in seven innings
  (seeds 1 and 9 inning 2, seeds 7, 103 and 219 inning 1, and seed 201
  innings 3 and 4).
  `npm run build` exports seed 1 and builds the site in `dist/`.
  Run `npx vite preview` to check that build.
- For another game run `npm run export -- 42` followed by `npx vite`.
  Try play 6 for a left-handed delivery and plays 35 and 44 for a foul
  and a home run. The dev, test and build scripts reset the reel to seed 1.
- In the browser, play 9 at 1× in Broadcast. Pause at Release and switch
  to Batter at ¼×. Check Contact, drag past the throw and back into setup,
  then jump to Contact again. Repeat for Pickup and Receive, changing
  cameras while paused. The time and pose at each cue should be repeatable.
