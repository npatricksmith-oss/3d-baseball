// The hips and trunk of a fielder through one play: down to the ball, up with
// it, over the back leg and through the throw. The recording says where the ball
// is at the catch and at the release, and the ordinary pose (defense.js) finds
// a body that reaches it at those two moments. In between, and on both sides,
// these curves carry him from one to the other without a stop or a jump.
//
// Timing and angles are read from MLB replays (see MOTION-REFERENCES.md). They
// are estimates by eye. Seconds, metres and shares of stature.
import { Vector3 as V } from 'three'
import { across, angle, clamp, ease, forward, lerp } from './axes.js'
import { curve } from './kinetics.js'
import { freeHand } from './throw-arm.js'
import { poseAt } from './tracks.js'

// A fielder starts down this long before he has the ball, when he has the time.
const DOWN_S = 1
// How far down he is on the way, as a share of the whole.
const DESCENT = [[-1, 0], [-0.72, 0.1], [-0.45, 0.36], [-0.24, 0.72], [-0.09, 0.95], [0, 1]]
// Hip height as he turns with the ball at his chest, and as he strides.
const GATHER = 0.85
const STRIDE = 0.775
// At the release: the ball above his shoulders at the end of a good reach, and
// the shoulders of a man who stands up straight on his toes.
const OVERHAND = 0.71
const TALLEST = 1.5
const OWN_PLACE = 1
// How far his hips go toward the target in the last 0.24 s of a hard throw.
const DRIVE = 0.42
// The trunk through a hard throw, from upright, counted from the release:
// toward the target, then toward the glove side (sines). He sits back over his
// rear leg, then the chest comes over a firm front leg and on past it.
const THROUGH = [
  [-0.5, 0.05, 0], [-0.3, -0.07, -0.02], [-0.17, -0.09, 0.03], [-0.08, 0.06, 0.2],
  [0, 0.27, 0.32], [0.08, 0.47, 0.33], [0.19, 0.62, 0.24], [0.34, 0.58, 0.14], [0.55, 0.33, 0.05], [0.85, 0.14, 0],
]

// The plays that are drawn this way. On a bag, in a dive, at a tag and on a
// pickoff he has other places to be.
export function fieldsFreely(event) {
  return Boolean(event?.form && event.point && !event.bag && !event.diving && !event.riseAt && !event.receive &&
    !event.reachOnly && !event.reached && !event.popped && !event.pickoff && !event.standing &&
    !event.touches?.length && !event.tags?.length && event.form.kind !== 'dive' && event.form.kind !== 'shoulder')
}

// He takes a ball on the ground with his arms nearly straight under him, and
// goes no lower than that asks for.
const ARMS = 0.625
function stretchDown(caught, stature) {
  const { pocket, gloveShoulder, low, heading } = caught
  if (!pocket || !low) return caught
  const way = new V(0, 0, 0.85).addScaledVector(forward(heading), -0.53)
  const shoulder = gloveShoulder.clone()
  const [pelvis, neck] = [caught.pelvis.clone(), caught.neck.clone()]
  for (let i = 0; i < 4; i++) {
    const more = low * (ARMS * stature - shoulder.distanceTo(pocket))
    if (more <= 0) break
    shoulder.addScaledVector(way, more)
    neck.addScaledVector(way, more)
    pelvis.addScaledVector(way, 0.45 * more)
  }
  return { ...caught, pelvis, neck }
}

const plans = new WeakMap()

// `sample(at)` is the ordinary pose at that moment: { pelvis, neck, heading }.
function plan(event, { stature, contact, side, throws, sample, effort, ball, track }) {
  const { at, throwAt, target } = event
  const root = (t) => poseAt(track, t).position
  const caught = stretchDown(sample(at), stature)
  const spine = caught.neck.clone().sub(caught.pelvis)
  const long = spine.length()
  const [ahead, aside] = [forward, across].map((way) => spine.dot(way(caught.heading)) / long)
  // With less time than that he does all of it sooner.
  const quick = clamp((at - contact + 0.25) / DOWN_S, 0.45, 1)
  const start = at - DOWN_S * quick
  const reachOff = caught.pelvis.clone().sub(root(at))
  const tall = 0.925 * stature
  const drop = tall - caught.pelvis.z
  const lean = (share) => lerp(0.2, ahead, share)
  const down = DESCENT.map(([s, share]) => [at + s * quick, share])
  const offsets = [[start, 0, 0], [at, reachOff.x, reachOff.y]]
  const heights = down.map(([t, share]) => [t, tall - drop * share])
  const trunk = down.map(([t, share]) => [t, lean(share ** 0.7), aside * share])
  if (!throws) {
    const end = at + 0.9
    // He brings the ball up with him and stands.
    heights.push([at + 0.12, caught.pelvis.z + 0.05 * drop], [at + 0.38, lerp(caught.pelvis.z, tall, 0.55)], [at + 0.75, tall])
    trunk.push([at + 0.14, lean(0.86), 0.7 * aside], [at + 0.4, lerp(0.14, ahead, 0.35), 0.2 * aside], [at + 0.8, 0.12, 0])
    offsets.push([at + 0.1, reachOff.x, reachOff.y], [end, 0, 0])
    return { start, end, offsets, heights, trunk, quick }
  }
  const time = throwAt - at
  const aim = angle(target)
  const way = forward(aim)
  const glove = across(aim).multiplyScalar(-side)
  const released = sample(throwAt)
  // For a ball that leaves his hand high he stands as tall as he can.
  const shoulders = released.neck.clone()
  shoulders.z = Math.max(shoulders.z, Math.min(ball.z - OVERHAND * stature, TALLEST * stature))
  const size = lerp(0.72, 1, effort)
  const [toward, over] = [curve(0, THROUGH)[0] * size, curve(0, THROUGH)[1] * size]
  // The shoulders stay where the arm reaches the ball. The hips go under them.
  const length = 0.515 * stature
  const upright = Math.sqrt(1 - toward ** 2 - over ** 2)
  // He goes to the place from which his arm brings the ball there by itself.
  const spine0 = way.clone().multiplyScalar(toward).addScaledVector(glove, over).setZ(upright)
  const hand = freeHand({
    shoulder: released.shoulder.clone().sub(released.neck).add(shoulders),
    spine: spine0, chest: released.chest, side, length: 0.343 * stature,
  })
  shoulders.addScaledVector(ball.clone().sub(hand).setZ(0), OWN_PLACE)
  const hips = shoulders.clone().addScaledVector(way, -toward * length).addScaledVector(glove, -over * length)
  hips.z = clamp(shoulders.z - upright * length, 0.76 * stature, 0.99 * stature)
  const letGo = hips.clone().sub(root(throwAt))
  const back = reachOff.clone().lerp(letGo, 0.6).addScaledVector(way, -0.13 * size)
  // From over his back foot he drives at the target, wherever he came from.
  const carried = root(throwAt).sub(root(throwAt - 0.24)).dot(way)
  const short = DRIVE * size * ease(time, 0.4, 0.8) - (letGo.dot(way) + carried - back.dot(way))
  if (short > 0 && !event.hop) back.addScaledVector(way, -short)
  // Keys on both sides of a short exchange close up together.
  const after = (s, share) => at + Math.min(s, share * time)
  const before = (s, share) => throwAt - Math.min(s, share * time)
  offsets.push(
    [after(0.08, 0.1), reachOff.x, reachOff.y],
    [before(0.24, 0.3), back.x, back.y],
    [throwAt, letGo.x, letGo.y],
    [throwAt + 0.2, letGo.x + 0.22 * size * way.x, letGo.y + 0.22 * size * way.y],
    [throwAt + 0.95, 0, 0],
  )
  const gather = Math.max(caught.pelvis.z, lerp(caught.pelvis.z, GATHER * stature, ease(time, 0.35, 0.75)))
  heights.push(
    [after(0.09, 0.12), caught.pelvis.z + 0.04 * drop],
    [after(0.27, 0.36), lerp(caught.pelvis.z, gather, 0.62)],
    [before(0.42, 0.44), gather],
    [before(0.2, 0.2), Math.min(gather, STRIDE * stature)],
    [throwAt, hips.z],
    [throwAt + 0.16, hips.z - 0.05 * stature],
    [throwAt + 0.45, 0.86 * stature],
    [throwAt + 0.95, tall],
  )
  trunk.push(
    [after(0.1, 0.12), lean(0.93), 0.8 * aside],
    [after(0.27, 0.36), lerp(0.16, ahead, 0.5), 0.3 * aside],
    [before(0.42, 0.44), 0.16, 0],
  )
  return { start, end: throwAt + 0.95, offsets, heights, trunk, quick, throwAt, aim, size, time }
}

// Where his hips and neck are at `t`, and how much of the ordinary pose this
// replaces. `root` is his recorded place and `bob` the bounce of his stride.
export function fieldingBody(event, t, { root, heading, bob, stature, key, ...given }) {
  let made = plans.get(event)
  if (!made || made.key !== key || made.track !== given.track) {
    made = { key, track: given.track, ...plan(event, { stature, ...given }) }
    plans.set(event, made)
  }
  const { start, end, offsets, heights, trunk, throwAt, aim, size, time } = made
  const weight = ease(t, start, start + 0.3 * made.quick) * (1 - ease(t, end - 0.4, end))
  if (!weight) return null
  const [x, y] = curve(t, offsets)
  const [z] = curve(t, heights)
  const pelvis = new V(root.x + x, root.y + y, z + bob * (1 - ease(t, start, event.at - 0.1)))
  const [f, s] = curve(t, trunk)
  const lean = forward(heading).multiplyScalar(f).addScaledVector(across(heading), s)
  if (throwAt != null) {
    const [toward, over] = curve(t - throwAt, THROUGH)
    const through = forward(aim).multiplyScalar(toward * size).addScaledVector(across(aim), -given.side * over * size)
    lean.lerp(through, ease(t, throwAt - Math.min(0.42, 0.5 * time), throwAt - Math.min(0.14, 0.2 * time)))
  }
  lean.clampLength(0, 0.95)
  const neck = pelvis.clone().addScaledVector(lean.setZ(Math.sqrt(1 - lean.lengthSq())), 0.515 * stature)
  return { pelvis, neck, weight }
}
