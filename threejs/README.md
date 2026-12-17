# 3D Baseball for Three.js

A standalone WebGL replay client. The Rust simulation in ../sim generates the plays.
The client has no Unreal build, runtime or asset dependencies.

## Pitch, swing and fielding review

![Three browser views of Sullivan's groundout](./motion.webp)

The loop shows seed 1, play 13 at half speed. It uses 30 samples per replay
second displayed at 15 fps. Each camera starts at its own review point.
The speed menu in the frames shows the live player's default.

- **Pitcher · Release** starts with the throwing hand at the first ball
  sample. The front shoe holds through 0.32 s while the torso folds forward
  and the rear leg comes up. The replay starts at release, so there is no windup.
- **Side-on · Batter** shows the lower, forward first strides. The head turns
  toward first after the torso starts to turn. The runner rises out of the lean.
- **Fielder · First play** tracks the first defender near the batted ball.
  On play 13 watch the glove go down around 2.13 s and the arm load near
  2.97 s. Try play 7 for a high reach around 5.36 s.
- **Home plate** shows the catcher crouching and coming up after contact.

Defenders and runners share the batter's articulated rig. Poses are computed
from time and tracks on every seek. The first defender within 1.05 m horizontally
of a ball below 2.35 m after the first 180 ms past contact cues the reach.
Separation beyond 1.2 m cues the throw. These are visual estimates. A ball
passing close by can trigger a reach. Later relay catches, exact hand transfers
and planted feet during defensive running are not modeled. The ball can pass
inside the body on held samples. The replay always controls its position.

### Motion references

I reviewed decoded video frames at the following clip-relative times. The
[requested YouTube video](https://www.youtube.com/watch?v=W91jlBOD2-0)
was blocked by the network proxy. I could not evaluate its gameplay.

- [Pitch example 1](https://github.com/Imw55/YOLO-Pitch-Tracker/blob/main/examples/ex1_detections.mp4),
  0:00.12–0:00.38. The pitcher bends over the front leg as the back shoe
  climbs. The catcher stays down and the hitter keeps the bat up.
- [Pitch example 3](https://github.com/Imw55/YOLO-Pitch-Tracker/blob/main/examples/ex3_detections.mp4),
  0:00.12–0:00.62. The pitcher's rear knee bends and the foot kicks up
  behind him while the front leg supports his weight.
- [Carroll single](https://github.com/sllecks/BaseballVision/blob/main/object%20recognition/runs/predictions/Corbin_Carrolls_RBI_single_747175.mp4),
  0:00.3–0:00.9. The pitcher folds forward, kicks the trailing leg across
  and begins to stand as the hitter turns through the pitch. At 0:01.0–0:01.55
  the hitter tips forward and pushes into a long step while the catcher
  starts to rise. The broadcast cuts wide around 0:01.6.
- [Project fielding review](../docs/media/motion-review-4.mp4),
  0:00.5–0:04.5. The fielder runs in, drops the glove close to the grass,
  gathers upright and separates the hands before throwing.

The clips informed poses only. No footage, models or motion data were imported.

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
animation before release, full relay choreography, crowds, audio or league UI.

The field uses a 1024 × 1024 canvas for grass, dirt and the warning track.
The foul lines, batter’s boxes and home plate share one mesh so they stay
sharp up close. Each line ends at the corresponding fence endpoint from Rust.
