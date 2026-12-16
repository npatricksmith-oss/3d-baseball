# 3D Baseball for Three.js

A standalone WebGL replay client. The Rust simulation in ../sim generates the plays.
The client has no Unreal build, runtime or asset dependencies.

## Side-on swing review

Seed 1 opens paused on Sullivan’s groundout to second (play 13). Press Play
or choose ¼× to see the stride and first steps. Contact pauses at the recorded
collision (0.44549 s). Drag the slider in either direction to inspect the pose.
The side camera follows the hitter and hides defenders to keep the catcher
out of the foreground. Switch to Follow ball to see the fielding play.

![Sullivan’s swing and first steps at quarter speed](./sullivan.webp)

The body pose is computed from replay time. The first pair of equal ball
timestamps marks contact. The first rapid downward knob movement in the
preceding 220 ms cues the body turn. For this pitch the lead foot lands at
0.283 s, the hips start opening at 0.260 s and the chest follows at 0.320 s.
The rear heel rotates around a fixed point on the sole. The chest keeps
turning as the barrel wraps behind the shoulders. The rear foot comes
through first while the lead shoe holds its ground until 0.876 s. The
first two running steps land at 0.911 and 1.086 s. Their positions come
from the runner's recorded path at the middle of each stance.
Both glove centers follow the recorded handle until the last bat sample
(0.781 s). The bat then disappears and the arms blend into running. Limb
lengths can stretch to reach the prescribed grip. There is no simulated bat drop.

## Run

Use Node 22.12+ and stable Rust with Cargo. From this directory run

```sh
npm ci
npm run dev
```

Open the Vite URL in a WebGL 2 browser. Select a play or camera, drag the time
slider to pause and scrub, or use the speed menu for slow motion.

- `npm test` exports a reel and tests track sampling.
- `npm run build` exports a reel and produces a static site in dist/.
- For another game, run `npm run export -- 10701` followed by `npx vite`.
  The dev, build and test scripts regenerate seed 1.

## Data flow and scope

The three_replay example in bb_game steps a recorded Game and reads the engine's
encoded BBTL timelines. It writes the first six in-play pitches and the park to
public/replay.json. This generated file is ignored by Git. Once exported, playback
runs entirely in the browser. Rust still owns physics, player decisions and rules.

Times are seconds relative to release. All geometry uses the simulation's metres,
with X toward the first-base side, Y toward center and Z up. A single rotation
maps the field into Three.js. The client samples ball position and velocity with
cubic Hermite interpolation, linearly interpolates player roots and bat knobs,
and interpolates bat orientation with quaternion slerp.

This first pass uses simplified park geometry, procedural player poses and an
enlarged ball with a short trail. It does not include live game control, delivery
animation before release, detailed fielding poses, crowds, audio or league UI.

The field uses a 1024 × 1024 canvas for grass, dirt and the warning track.
The foul lines, batter’s boxes and home plate share one mesh so they stay
sharp up close. Each line ends at the corresponding fence endpoint from Rust.
