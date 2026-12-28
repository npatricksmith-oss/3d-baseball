// The hips and trunk of a fielder through one play: down to the ball, up with
// it, over the back leg and through the throw. The recording says where the ball
// is at the catch and at the release, and the ordinary pose (defense.js) finds
// a body that reaches it at those two moments. In between, and on both sides,
// these curves carry him from one to the other without a stop or a jump.
//
// Timing and angles are read from MLB replays (see MOTION-REFERENCES.md). They
// are estimates by eye. Seconds, metres and shares of stature.
import { Quaternion, Vector3 as V } from 'three'
import { across, angle, clamp, ease, forward, lerp } from './axes.js'
import { curve } from './kinetics.js'
import { freeHand, highArm, sideArm, slotOf } from './throw-arm.js'
import { flyHands } from './fly-hands.js'
import { poseAt } from './tracks.js'
import { flight, highest, jumps, TRUNK as IN_THE_AIR } from './jump-throw.js'
import * as EASY from './easy-throw.js'
import * as FLIP from './flip-throw.js'
import { HEIGHT, onTheRun as throwsRunning, rises, stoops, TRUNK } from './run-throw.js'

// A fielder starts down this long before he has the ball, when he has the time.
const DOWN_S = 1
// How far down he is on the way, as a share of the whole.
const DESCENT = [[-1, 0], [-0.72, 0.16], [-0.45, 0.48], [-0.24, 0.8], [-0.09, 0.96], [0, 1]]
// Running across to a backhand he leans well forward all the way, and folds in the last step.
const ACROSS = [0.3, 0.6, 0.66, 0.76, 0.96, 1]
// Hip height as he turns with the ball at his chest, and as he strides.
const GATHER = 0.79
const STRIDE = 0.83
// At the release: the ball above his shoulders at the end of a good reach, and
// the shoulders of a man who stands up straight on his toes.
const OVERHAND = 0.71
// An infielder throws from lower down: his arm comes round beside him.
const SIDEARM = 0.33
const TALLEST = 1.5
// For a ball that leaves his hand lower than this he bends at the hips, his chest
// down over his front leg, as well as dropping his arm. So many metres of trunk
// and hips for each metre.
const UPRIGHT_ARM = 1.75
const BENDS = 0.62
// And once the ball is gone he bows no lower than this (sine).
const BOWED = 0.72
// How much farther an infielder's chest is ahead of his hips in a hurried throw (sine).
const RUSHED = 0.24
// How far his hips go toward the target in the last 0.24 s of a hard throw.
const DRIVE = 0.42
// The trunk through a hard throw, from upright, counted from the release:
// toward the target, then toward the glove side (sines). He sits back over his
// rear leg, then the chest comes over a firm front leg and on past it.
const THROUGH = [
  [-0.5, 0.05, 0], [-0.3, -0.07, -0.02], [-0.17, -0.09, 0.03], [-0.08, 0.03, 0.13],
  [0, 0.24, 0.3], [0.08, 0.33, 0.31], [0.19, 0.36, 0.2], [0.34, 0.35, 0.13], [0.55, 0.22, 0.05], [0.85, 0.14, 0],
]

// A ball that he lets go from well below his shoulder. He is still bent over his back leg
// as his arm goes back, with his hips going first. Then he stands up as he unwinds, and is
// almost upright when the ball leaves, with that shoulder still a little lower. Read from six MLB infielders.
const BESIDE = [
  [-0.55, 0, -0.55], [-0.4, -0.02, -0.62], [-0.3, -0.06, -0.62], [-0.22, -0.1, -0.56], [-0.17, -0.12, -0.45],
  [-0.12, -0.12, -0.28], [-0.08, -0.1, -0.2], [-0.04, -0.06, -0.15], [0, 0.02, -0.1], [0.05, 0.14, -0.02],
  [0.12, 0.25, 0.04], [0.2, 0.26, 0.04], [0.34, 0.2, 0.02], [0.55, 0.12, 0], [0.85, 0.12, 0],
]
// His hips are as high then, by stature: long legs, not a crouch.
const STANDS = 0.88

// An outfielder leans back farther, with his front shoulder up, and bows deeper after
// the ball. Read from side-on films of three outfielders.
const THROUGH_FAR = [
  [-0.5, 0, 0], [-0.42, -0.08, 0], [-0.34, -0.2, 0], [-0.26, -0.27, 0], [-0.2, -0.2, 0.02], [-0.14, -0.07, 0.08],
  [-0.1, 0.1, 0.15], [-0.05, 0.33, 0.27], [0, 0.54, 0.34], [0.04, 0.67, 0.3], [0.09, 0.76, 0.22], [0.2, 0.75, 0.12],
  [0.34, 0.58, 0.06], [0.55, 0.33, 0.02], [0.85, 0.14, 0],
]

// How much deeper an infielder bows after the ball in his hardest throw. Read from the same
// films: the harder he throws, the farther his chest goes on over the front leg.
const DEEPER = 0.6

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

// He scoops it on the run from the waist, with his hips over legs that go on
// stepping. Set in front of it he sits down to it instead.
const RUN_HIPS = 0.74
const SET_HIPS = 0.82

// With time for it he runs to the ball, gets both feet down wide apart and takes
// it between them while his hips go on slowly. How much of that he does, from the
// height of the ball (`low`) and his recorded pace:
export const setBase = (event, low, pace) =>
  event.bag || event.touches?.length || event.diving || event.riseAt || event.form?.kind !== 'two' || ![3, 4, 5, 6].includes(event.actor.id & 127)
    ? 0 : low * (1 - ease(pace, 3.4, 5))
// How fast his hips still go then, in metres a second, and how far they may be
// from their recorded way for it.
const SET_PACE = 1.2
const AHEAD = 0.5
const LEVEL = 0.9995 // the sine of the farthest his trunk bends from upright: level
// A pitcher who has just let go is still bent over his front leg. For a ball hit back at him he
// stays down there on long legs, and does not stand up first and then sit down to it.
const FINISH_HIPS = 0.81
const FINISH_BOW = 0.74 // how much of his bend at the ball he keeps from there
export const staysBent = (event, contact) => event && (event.actor.id & 127) === 1 && !event.caughtInAir && !event.touches?.length
  ? (1 - ease(event.at - contact, 1, 1.5)) * (1 - ease(event.height, 0.6, 1.1)) : 0
// How far in front of his shoulder the glove is then, by stature.
const UNDER = 0.22
const REACH = 0.705 // from the shoulder to the ball, by stature
const FAR_REACH = 0.718 // for a backhand his arm is almost straight
const HEAD_DOWN = 0.26 // the sine of that, below level
function onTheRun(caught, pace, stature, backhand = 0, stays = 0) {
  const { neck, pelvis, low = 0, heading, pocket, gloveShoulder } = caught
  const up = low * Math.max(0, lerp(lerp(SET_HIPS, RUN_HIPS, ease(pace, 0.8, 2.6)), FINISH_HIPS, stays) * stature - pelvis.z)
  if (!up) return caught
  const spine = neck.clone().sub(pelvis)
  const long = spine.length()
  // For a backhand on the run his chest goes lower than his belt, and his legs stay long.
  const least = lerp(Math.sqrt(1 - LEVEL ** 2), -HEAD_DOWN, backhand)
  const drop = clamp(spine.z - up, least * long, 0.95 * long)
  const flat = spine.setZ(0).addScaledVector(forward(heading), 0.05).setLength(Math.sqrt(long ** 2 - drop ** 2))
  const bent = flat.setZ(drop)
  // Bent over, his shoulders are turned with the trunk. He goes on down with
  // them until the glove is on the ball.
  const turned = new Quaternion().setFromUnitVectors(neck.clone().sub(pelvis).normalize(), bent.clone().normalize())
  const shoulder = gloveShoulder.clone().sub(neck).applyQuaternion(turned).add(neck)
  const lower = neck.clone()
  // He comes in over the ball, so that he need not go down as far.
  const over = forward(heading).multiplyScalar(low * Math.max(0, pocket.clone().sub(shoulder).dot(forward(heading)) - UNDER * stature))
  lower.add(over)
  const more = pocket.clone().sub(shoulder).sub(over)
  const arm = lerp(REACH, FAR_REACH, backhand) * stature
  const beside = Math.min(arm, Math.hypot(more.x, more.y))
  const under = -Math.sqrt(arm ** 2 - beside ** 2)
  // Far to one side he has to lean out to it as well.
  lower.add(more.clone().setZ(0).setLength(Math.max(0, Math.hypot(more.x, more.y) - beside)))
  lower.z += Math.min(0, more.z - under)
  return { ...caught, neck: lower, pelvis: lower.clone().sub(bent) }
}

// A fly at his knees that he runs through: his legs go on under him, his back goes
// flat, and the glove is out ahead of his face.
const BOWS = 0.93 // the sine of his trunk from upright
const LEGS = 0.84
const LAGS = 0.3 // how far his hips may go back for it, in shares of stature
function bowOver(caught, low, stature) {
  if (!low || !caught.pocket) return caught
  const front = forward(caught.heading)
  const spine = caught.neck.clone().sub(caught.pelvis)
  const long = spine.length()
  const bow = lerp(spine.dot(front) / long, BOWS, low)
  const pelvis = caught.pelvis.clone().setZ(lerp(caught.pelvis.z, LEGS * stature, low))
  const neck = pelvis.clone().addScaledVector(front, bow * long)
  neck.z += Math.sqrt(1 - bow ** 2) * long
  const seat = caught.gloveShoulder.clone().sub(caught.neck).setZ(-0.04)
  const reach = caught.pocket.clone().sub(neck).sub(seat)
  const side = reach.dot(across(caught.heading))
  // Down as far as his arm needs, then back until it is nearly straight.
  const drop = Math.max(0, -reach.z - 0.6 * stature)
  pelvis.z -= drop
  neck.z -= drop
  reach.z += drop
  const out = Math.sqrt(Math.max(0, (REACH * stature) ** 2 - reach.z ** 2 - side ** 2))
  const back = clamp(out - reach.dot(front), -0.5 * stature, LAGS * stature) * low
  pelvis.addScaledVector(front, -back)
  neck.addScaledVector(front, -back)
  return { ...caught, pelvis, neck }
}

// The farthest his hips go from his recorded place before a throw, in metres for
// a man of ordinary size.
const FURTHEST = 0.85

// Set in front of a ball he will throw, an infielder takes it just inside his
// throwing-side foot, with his head over it and the other leg out to the side.
// So his weight is already on the leg he pushes off, and his hands come straight
// up that side into the throw. From the ball toward the glove side, by stature:
const HIPS_ASIDE = 0.24
// He lets the ball come in under his face instead of reaching out for it, and
// his feet are close behind it.
const FUNNEL = 0.3
const AHEAD_OF_HIM = 0.19 // from under his shoulders to the ball, by stature
const HEAD_ASIDE = 0.04
export const throwsFromIt = (event) => event.throwAt != null && Boolean(event.target)
function besideBall(caught, side, share, stature) {
  if (!share || !caught.pocket) return caught
  const glove = across(caught.heading).multiplyScalar(-side)
  const [pelvis, neck] = [caught.pelvis.clone(), caught.neck.clone()]
  const [hips, head] = [pelvis, neck].map((v) => v.clone().sub(caught.pocket).dot(glove))
  const long = neck.distanceTo(pelvis)
  pelvis.addScaledVector(glove, share * (HIPS_ASIDE * stature - hips))
  neck.addScaledVector(glove, share * (HEAD_ASIDE * stature - head))
  // As far in front of his shoulders as his arms need, and no more.
  const ahead = caught.pocket.clone().sub(caught.gloveShoulder).dot(forward(caught.heading))
  const closer = forward(caught.heading).multiplyScalar(share * clamp(ahead - AHEAD_OF_HIM * stature, 0, FUNNEL * stature))
  pelvis.add(closer)
  neck.add(closer)
  // Over the ball his arms reach it from higher up. Both hang straight down to it.
  const under = caught.pocket.clone().sub(caught.gloveShoulder).sub(neck).add(caught.neck)
  neck.z += share * clamp(under.z + Math.sqrt(Math.max(0, (REACH * stature) ** 2 - under.x ** 2 - under.y ** 2)), 0, 0.12 * stature)
  // His back keeps its length.
  neck.sub(pelvis).setLength(long).add(pelvis)
  return { ...caught, pelvis, neck }
}
// How much of the way down to a low throw, or up to a high one, comes from his legs.
// The rest comes from his arm.
const SIT = 0.8

// How high his hips are when he has stood up with the ball, by stature.
const UP = 0.9

const plans = new WeakMap()
const softPlans = new WeakMap()

// `sample(at)` is the ordinary pose at that moment: { pelvis, neck, heading }.
function plan(event, { stature, contact, side, throws, sample, effort, ball, track, soft }) {
  const { at, throwAt, target } = event
  const root = (t) => poseAt(track, t).position
  const pace = root(at + 0.05).sub(root(at - 0.05)).length() * 10
  const finish = staysBent(event, contact)
  const reached = onTheRun(stretchDown(sample(at), stature), pace, stature, event.form?.backhand, finish)
  const setting = setBase(event, reached.low ?? 0, pace)
  const swept = throws ? 0 : (flyHands(event)?.low ?? 0)
  const caught = bowOver(besideBall(reached, side, throws ? setting : 0, stature), swept, stature)
  const spine = caught.neck.clone().sub(caught.pelvis)
  const long = spine.length()
  const [ahead, aside] = [forward, across].map((way) => spine.dot(way(caught.heading)) / long)
  const past = Math.max(0, -spine.z / long)
  // With less time than that he does all of it sooner.
  const quick = clamp((at - contact + 0.25) / DOWN_S, 0.45, 1)
  const start = at - DOWN_S * quick
  const reachOff = caught.pelvis.clone().sub(root(at))
  const tall = 0.925 * stature
  const drop = tall - caught.pelvis.z
  const lean = (share) => lerp(0.2, ahead, share)
  // On the run to a backhand he folds late.
  const far = event.form?.backhand ?? 0
  const folded = Math.max(far, 0.7 * finish)
  const late = lerp(lerp(1, 2.4, far), 2.2, finish)
  const down = DESCENT.map(([s, share]) => [at + s * quick, share ** late])
  const offsets = [[start, 0, 0], [at, reachOff.x, reachOff.y]]
  const going = root(at + 0.05).sub(root(at - 0.05)).setLength(Math.min(pace, SET_PACE))
  // Where his hips are, from his recorded place, while his feet are set.
  const steady = (s) => {
    const own = curve(at + s, offsets.slice(0, 2))
    const kept = reachOff.clone().addScaledVector(going, s).add(root(at)).sub(root(at + s)).setZ(0)
    const usual = s < 0 ? new V(own[0], own[1], 0) : reachOff.clone().setZ(0)
    return usual.add(kept.sub(usual).multiplyScalar(setting).clampLength(0, AHEAD))
  }
  if (setting > 0.05) {
    const early = [-0.28, -0.14].filter((s) => s > 0.6 * (start - at)).map((s) => [at + s, ...steady(s).toArray().slice(0, 2)])
    offsets.splice(1, 0, ...early)
  }
  // He runs low to a backhand, on bent legs, and does not come up between the steps.
  const crouch = [0.2, 0.42, 0.5, 0.6, 0.94, 1]
  const heights = down.map(([t, share], i) => [t, tall - drop * lerp(share, Math.max(share, crouch[i]), far)])
  const trunk = down.map(([t, share], i) => {
    const bends = lerp(lerp(share ** lerp(0.7, 0.4, setting), ACROSS[i], far), 1, FINISH_BOW * finish)
    return [t, lean(bends), aside * lerp(share, bends, finish)]
  })
  // Off his feet for a high ball he falls, gives with the landing and goes on
  // from there.
  const high = Math.max(0, -drop)
  const land = Math.sqrt((2 * high) / 9.81)
  const low = high ? tall - Math.min(1.2 * high, 0.065 * stature) : caught.pelvis.z
  const up = high ? [[at + 0.5 * land, caught.pelvis.z - 0.25 * high], [at + land, tall], [at + land + 0.12, low]] : []
  if (!throws) {
    const end = at + 0.9
    // He brings the ball up with him and stands.
    heights.push(...high ? up : [[at + 0.12, low + 0.05 * drop], [at + 0.38, lerp(low, tall, 0.55)]], [at + 0.75, tall])
      // After one at his knees he stays down over the glove as it swings under him.
      const stays = (s, share) => lerp(share, s, swept)
      trunk.push([at + 0.14, lean(stays(1, 0.86)), 0.7 * aside], [at + 0.4, lerp(0.14, ahead, stays(0.72, 0.35)), 0.2 * aside],
        ...(swept > 0.3 ? [[at + 0.62, lerp(0.14, ahead, 0.3), 0]] : []), [at + 0.85, 0.12, 0])
      // His hips are over his feet again as he comes to a stop, before he is quite up.
      offsets.push([at + 0.1, reachOff.x, reachOff.y], [at + 0.75, 0, 0])
    return { start, end, offsets, heights, trunk, long, past, quick }
  }
  const time = throwAt - at
  const aim = angle(target)
  const way = forward(aim)
  const glove = across(aim).multiplyScalar(-side)
  const released = sample(throwAt)
  const infield = (event.actor.id & 127) <= 6
  const runs = throwsRunning(event)
  const leaps = jumps(event)
  const flip = FLIP.flips(event)
  if (flip || soft) {
    // He places himself so that the ball leaves his hand low, just past his front knee, or
    // up beside his cap.
    const own = flip ? FLIP : EASY
    const [f, over] = curve(0, own.TRUNK)
    const spine = way.clone().multiplyScalar(f).addScaledVector(glove, over).setZ(Math.sqrt(1 - f ** 2 - over ** 2)).multiplyScalar(0.515 * stature)
    const shoulder = released.shoulder.clone().sub(released.neck).setZ(-0.03 * stature)
    const reach = flip ? FLIP.atRelease({ aim, side, stature })
      : freeHand({ shoulder: new V(), spine, chest: released.chest, side, length: 0.343 * stature, soft: 1, short: infield ? 1 : 0, slot: infield ? slotOf(ball.z, stature) : 0 })
    const letGo = ball.clone().sub(reach).sub(shoulder).sub(spine)
    const high = letGo.z
    letGo.z = own.height(high, stature)
    // Higher than that his arm is farther round, not bent.
    if (flip) letGo.addScaledVector(way, FLIP.closer(letGo.z - high, stature))
    const [step, on, lasts = 0.24] = own.DRIVE
    const bold = flip ? FLIP.size(event) : 1
    const from = letGo.clone().sub(root(throwAt)).addScaledVector(way, root(throwAt).sub(root(throwAt - lasts)).dot(way) - step * bold * stature)
    from.setZ(0).clampLength(0, FURTHEST * stature)
    const there = letGo.clone().sub(root(throwAt))
    const [after, before] = [(s, share) => at + Math.min(s, share * time), (s, share) => throwAt - Math.min(s, share * time)]
    offsets.push([after(0.08, 0.1), reachOff.x, reachOff.y], [before(lasts, 0.45), from.x, from.y], [throwAt, there.x, there.y],
      [throwAt + 0.25, there.x + on * bold * stature * way.x, there.y + on * bold * stature * way.y], [throwAt + 0.95, 0, 0])
    heights.push([after(0.09, 0.12), low + 0.03 * drop],
      // With time in hand he is up from the ball first.
      ...time > 0.9 ? [[lerp(at, throwAt, 0.45), 0.86 * stature]] : [],
      [before(0.24, 0.5), Math.max(low, own.HEIGHT.step * stature)], [throwAt, letGo.z],
      ...own.HEIGHT.after.map(([s, high]) => [throwAt + s, high * stature]), [throwAt + 0.95, tall])
    trunk.push([after(0.1, 0.12), lean(0.93), 0.7 * aside], [before(0.36, 0.55), flip ? lerp(0.62, 0.4, ease(time, 0.7, 1)) : 0.1, 0])
    return { start, end: throwAt + 0.95, offsets, heights, trunk, long, past, quick, throwAt, aim, size: 1, time, rush: 0, hurries: 0, tilt: 1, line: own.TRUNK, sideArmed: 0, beside: 0, pocket: caught.pocket }
  }
  // For a ball that leaves his hand high he stands as tall as he can.
  const shoulders = released.neck.clone()
  shoulders.z = Math.max(shoulders.z, Math.min(ball.z - (infield && !leaps ? SIDEARM : OVERHAND) * stature, (leaps ? 1.9 : TALLEST) * stature))
  const beside = infield && (event.actor.id & 127) !== 2 ? sideArm(slotOf(ball.z, stature)) * (1 - runs) : 0
  const under = infield && !leaps ? (1 - beside) * clamp(UPRIGHT_ARM * stature - ball.z, 0, 0.8 * stature) : 0
  shoulders.z = lerp(shoulders.z, (STANDS + 0.51) * stature, beside)
  shoulders.z = lerp(shoulders.z, (UPRIGHT_ARM - SIDEARM) * stature - BENDS * under, ease(under / stature, 0, 0.15))
  // An infielder throws from a trunk that is nearly upright. An outfielder puts
  // his back into it.
  const size = runs > 0.5 ? 1 : infield ? lerp(0.5, 0.95, effort) : lerp(0.72, 1, effort)
  // With no time to come up he throws from over his front leg, still bent from the pickup.
  const hurries = infield ? ease(event.hurry ?? 0, 0.45, 0.95) * (1 - runs) : 0
  const hurried = RUSHED * hurries * (1 - beside)
  // Low, he does not lean away from his arm.
  const tilt = runs > 0.5 ? 1 : 1 - ease(under / stature, 0.1, 0.55)
  const line = leaps ? IN_THE_AIR : runs > 0.5 ? TRUNK : infield ? THROUGH : THROUGH_FAR
  // On the run he stands up straight on the leg he throws from.
  const over = lerp(curve(0, line)[1] * size * tilt, curve(0, BESIDE)[1], beside)
  const bow = Math.sqrt(1 - clamp((shoulders.z - lerp(0.9, 0.8, under / 0.7) * stature) / (0.515 * stature), 0.45, 0.98) ** 2)
  const rush = (1 - beside) * Math.max(hurried, (bow - curve(0, line)[0] * size) * ease(under / stature, 0, 0.2) * (1 - runs))
  const toward = lerp(curve(0, line)[0] * size, curve(0, BESIDE)[0], beside) + rush
  // The shoulders stay where the arm reaches the ball. The hips go under them.
  const length = 0.515 * stature
  const upright = Math.sqrt(1 - toward ** 2 - over ** 2)
  // He goes to the place from which his arm brings the ball there by itself.
  const spine0 = way.clone().multiplyScalar(toward).addScaledVector(glove, over).setZ(upright)
  const hand = freeHand({
    shoulder: released.shoulder.clone().sub(released.neck).add(shoulders),
    spine: spine0, chest: released.chest, side, length: 0.343 * stature, short: infield ? 1 : 0,
    slot: infield ? slotOf(ball.z, stature) : 0, high: infield ? highArm(leaps ? ball.z - highest(ball.z, stature) + 0.95 * stature : ball.z, stature) : 0, runs: leaps ? 0 : runs, leaps,
  })
  const off = ball.clone().sub(hand)
  // For a low one he sits into his legs, and for a high one he stands taller, so that
  // his arm is as long as on any throw.
  off.z = Math.min((infield ? 1 : SIT) * off.z, Math.max(0, (leaps ? 1.9 : TALLEST) * stature - shoulders.z))
  shoulders.add(off)
  const hips = shoulders.clone().addScaledVector(way, -toward * length).addScaledVector(glove, -over * length)
  // A small man goes up on his toes for a ball that leaves high.
  const tallest = infield ? 0.99 : lerp(0.9, 0.99, ease(ball.z / stature, 2.05, 2.2))
  // On the run he stays up on that leg, and only his arm goes lower.
  hips.z = clamp(shoulders.z - upright * length, lerp(0.76, 0.93, Math.max(runs, 0.6 * beside)) * stature, tallest * stature)
  if (leaps) hips.z = highest(ball.z, stature)
  const letGo = hips.clone().sub(root(throwAt))
  const back = reachOff.clone().lerp(letGo, 0.6).addScaledVector(way, event.hop ? -0.04 : -0.13 * size)
  // From over his back foot he drives at the target, wherever he came from.
  const carried = root(throwAt).sub(root(throwAt - 0.24)).dot(way)
  const short = DRIVE * size * ease(time, 0.4, 0.8) - (letGo.dot(way) + carried - back.dot(way))
  if (short > 0 && !event.hop) back.addScaledVector(way, -short)
  // Still running at the target he has less left to drive with: nobody's hips go faster than he runs.
  if (!infield && short < -0.5) back.addScaledVector(way, -0.6 * (short + 0.5))
  // But no farther from his place than his legs take him.
  back.setZ(0).clampLength(0, Math.max(FURTHEST * stature, Math.hypot(letGo.x, letGo.y)))
  // How far his hips go on after the ball: even a soft throw takes him over his front foot.
  const on = infield ? 0.22 + 0.08 * size : 0.36 * size
  // Keys on both sides of a short exchange close up together.
  const after = (s, share) => at + Math.min(s, share * time)
  const before = (s, share) => throwAt - Math.min(s, share * time)
  offsets.push(
    ...setting > 0.05 && time > 0.55
      ? [0.08, 0.17].map((s) => [at + s, ...steady(s).toArray().slice(0, 2)])
      : [[after(0.08, 0.1), reachOff.x, reachOff.y]],
    [before(0.24, 0.3), back.x, back.y],
    [throwAt, letGo.x, letGo.y],
    [throwAt + 0.2, letGo.x + on * way.x, letGo.y + on * way.y],
    [throwAt + 0.95, 0, 0],
  )
  if (leaps) {
    // In the air he goes on as he left the ground.
    offsets.splice(-4, 4, [throwAt - 0.17, letGo.x, letGo.y], [throwAt, letGo.x, letGo.y], [throwAt + 0.2, letGo.x, letGo.y], [throwAt + 0.95, 0, 0])
    const flown = flight(hips.z, stature)
    heights.push([after(0.09, 0.12), low + 0.04 * drop], ...flown.heights.filter(([s]) => time + s > 0.16).map(([s, z]) => [throwAt + s, z]), [throwAt + 0.95, tall])
    trunk.push([after(0.1, 0.12), lean(0.93), 0.8 * aside], [after(0.27, 0.36), lerp(0.6, ahead, 0.4), 0.3 * aside], [before(0.36, 0.38), 0.2, 0])
    return { start, end: throwAt + 0.95, offsets, heights, trunk, long, past, quick, throwAt, aim, size, time, rush: 0, hurries: 0, tilt: 1, line, sideArmed: 0, beside: setting, pocket: caught.pocket }
  }
  const gather = Math.max(low, lerp(low, lerp(GATHER, 0.77, setting) * stature, ease(time, 0.35, (event.actor.id & 127) === 2 ? 0.55 : 0.75)))
  // With nobody to throw to yet, or all the time he wants, he does not stay down
  // over his feet. He stands up with the ball and looks where it will go.
  // One who stops himself after a backhand comes up only as he sets that foot to throw.
  const stopping = far * ease(pace, 2, 4) * (1 - ease(time, 1.7, 2.3))
  const waits = infield ? ease(time, 1, 1.45) * (1 - runs) * (1 - 0.85 * stopping) : 0
  const stood = [at + 0.62, throwAt - 0.62].filter((s, i, [from]) => i ? s > from + 0.12 : throwAt - s > 0.44)
  const striding = throwAt - Math.min(infield ? 0.42 : 0.37, 0.44 * time)
  heights.push(
    ...high ? up.filter(([t]) => t < striding - 0.05) : [
      [after(0.09, 0.12), low + lerp(0.04, 0.01, setting) * drop],
      ...runs > 0.5 ? [] : [[after(0.27, 0.36), lerp(low, gather, 0.62)]],
    ],
    ...runs > 0.5 ? HEIGHT.filter(([s]) => time + s > 0.16).map(([s, high]) => [throwAt + s, high * stature]) : [
      ...waits ? stood.map((s) => [s, lerp(gather, UP * stature, waits)]) : [],
      // An outfielder stands tall over his back leg as the front one comes past it.
      [striding, infield ? lerp(gather, 0.86 * stature, waits) : Math.max(gather, 0.9 * stature)],
      [before(0.2, 0.2), Math.min(gather, STRIDE * stature)],
    ],
    [throwAt, hips.z],
    // He comes up over a firm front leg.
    [throwAt + 0.06, Math.max(hips.z, 0.93 * stature)], [throwAt + 0.14, 0.965 * stature], [throwAt + 0.22, 0.965 * stature], [throwAt + 0.5, 0.89 * stature],
    [throwAt + 0.95, tall],
  )
  trunk.push(
    [after(0.1, 0.12), lean(lerp(0.93, 1, setting)), lerp(0.8, 1, setting) * aside],
    // His hands come up first and his back after them.
    ...setting > 0.05 && time > 0.55 ? [[at + 0.17, lerp(lean(0.85), ahead, setting), lerp(0.7, 0.98, setting) * aside]] : [],
    // Over that foot until the ball is out of the glove.
    [after(0.27, 0.36), lerp(lerp(lerp(0.6, 0.84, setting), 0.98, folded), ahead, 0.4), lerp(0.3, 0.9, setting) * aside],
    ...waits ? stood.map((s) => [s, lerp(lerp(0.6, 0.2, waits), 0.8, stopping), 0]) : [],
    [before(0.36, 0.38), infield ? lerp(lerp(lerp(lerp(0.52, 0.76, setting), 0.88, folded), 0.22, waits), 0.72, stopping * ease(time, 0.9, 1.2)) : 0.3, 0],
  )
  return { start, end: throwAt + 0.95, offsets, heights, trunk, long, past, quick, throwAt, aim, size, time, rush, hurries, tilt, line, sideArmed: beside, beside: setting, pocket: caught.pocket, stays: infield ? folded * (1 - runs) * (1 - beside) : 0,
    deeper: infield && !leaps && (event.actor.id & 127) !== 2 ? DEEPER * effort * (1 - runs) * (1 - hurries) : 0 }
}

// Where his hips and neck are at `t`, and how much of the ordinary pose this
// replaces. `root` is his recorded place and `bob` the bounce of his stride.
export function fieldingBody(event, t, given) {
  const { soft = 0 } = given
  const full = soft < 1 ? bodyOf(event, t, { ...given, soft: 0 }) : null
  const easy = soft > 0 ? bodyOf(event, t, { ...given, soft: 1 }) : null
  if (!full || !easy) return full ?? easy
  // Between a soft throw and a full one he is between those two.
  const long = lerp(full.neck.distanceTo(full.pelvis), easy.neck.distanceTo(easy.pelvis), soft)
  const pelvis = full.pelvis.lerp(easy.pelvis, soft)
  const neck = full.neck.lerp(easy.neck, soft).sub(pelvis).setLength(long).add(pelvis)
  return { ...full, pelvis, neck, weight: lerp(full.weight, easy.weight, soft), beside: lerp(full.beside, easy.beside, soft) }
}
function bodyOf(event, t, { root, heading, bob, stature, key, until, ...given }) {
  const known = given.soft ? softPlans : plans
  let made = known.get(event)
  if (!made || made.key !== key || made.track !== given.track) {
    made = { key, track: given.track, ...plan(event, { stature, ...given }) }
    known.set(event, made)
  }
  const { start, offsets, heights, trunk, long, throwAt, aim, size, time, rush, tilt, line, sideArmed } = made
  // Sooner when his next play comes at once.
  const end = Math.min(made.end, until)
  const weight = ease(t, start, start + 0.3 * made.quick) * (1 - ease(t, end - 0.4, end))
  if (!weight) return null
  const [x, y] = curve(t, offsets)
  const [z] = curve(t, heights)
  const pelvis = new V(root.x + x, root.y + y, z + bob * (1 - ease(t, start, event.at - 0.1)))
  const [f, s] = curve(t, trunk)
  const lean = forward(heading).multiplyScalar(f).addScaledVector(across(heading), s)
  if (throwAt != null) {
    const [toward, over] = curve(t - throwAt, line)
    const on = 1 + (made.deeper ?? 0) * ease(t - throwAt, 0, 0.13)
    const low = line === TRUNK ? stoops(t - throwAt, event) : 1
    // In a hurry he is bent already as his arm goes back, and does not sit up before he throws.
    const stoop = curve(0, line)[0] * size + rush
    const bends = (most, more) => clamp(most - toward * size, 0, more * rush)
    const bent = lerp(bends(Math.max(BOWED, stoop), 1), bends(stoop, 1.8), t < throwAt ? made.hurries : 0) *
      (1 - ease(t, throwAt + 0.12, throwAt + 0.5))
    const through = forward(aim).multiplyScalar(toward * size * on + bent).addScaledVector(across(aim), -given.side * over * low * size * tilt)
    if (sideArmed) {
      const [bow, aside] = curve(t - throwAt, BESIDE)
      through.lerp(forward(aim).multiplyScalar(bow * on).addScaledVector(across(aim), -given.side * aside), sideArmed)
    }
    // An infielder is up out of the pickup before he takes the ball back. After a
    // backhand he is still bent as he stops himself on his back foot.
    const { stays = 0 } = made
    lean.lerp(through, line === EASY.TRUNK ? ease(t, throwAt - Math.min(0.6, 0.7 * time), throwAt - Math.min(0.36, 0.4 * time)) : line === FLIP.TRUNK ? ease(t, throwAt - Math.min(0.42, 0.7 * time), throwAt - Math.min(0.2, 0.3 * time))
      : line === TRUNK || line === IN_THE_AIR ? ease(t - throwAt, ...rises(event)) : line === THROUGH_FAR ? ease(t, throwAt - Math.min(0.55, 0.6 * time), throwAt - Math.min(0.32, 0.36 * time))
      : ease(t, throwAt - Math.min(lerp(0.62, 0.46, stays), 0.72 * time), throwAt - Math.min(lerp(0.34, 0.2, stays), 0.38 * time)))
  }
  lean.clampLength(0, LEVEL)
  // His back is as long at the catch as it is in the ordinary pose there: a high
  // ball stretches it a little.
  const reached = ease(t, event.at - 0.45 * made.quick, event.at) * (1 - ease(t, event.at, event.at + 0.3))
  const length = lerp(0.515 * stature, long, reached)
  lean.setZ(Math.sqrt(1 - lean.lengthSq()))
  if (made.past) {
    // Past level at the ball: his chest is lower than his belt.
    lean.z = lerp(lean.z, -made.past, reached)
    lean.normalize()
  }
  const neck = pelvis.clone().addScaledVector(lean, length)
  return { pelvis, neck, weight, beside: made.beside ?? 0, pocket: made.pocket }
}
