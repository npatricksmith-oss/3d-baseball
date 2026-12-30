import { Matrix4, Vector3 as V } from 'three'
import { across, angle, ease, forward, joint, lerp, point, turn } from './motion.js'
import { legTarget, overFeet, solveLeg, withinReach } from './legs.js'
import { pitchesFrom } from './delivery.js'
import { COME_SET_S, setTime } from './swing.js'
import { ballAt, poseAt } from './tracks.js'
import { wristFor } from './wrist.js'

// The first baseman who holds the runner on first (#242, #437). He stands at
// the bag with his right foot against it and faces the pitcher. As the pitcher
// comes set he bends his knees and holds his mitt out as a target. When the
// pitch goes home he shuffles off to his fielding spot with his face to the
// hitter. For a throw over he stays where he is, takes the ball and tags.
//
// Coaches teach the foot, the target and the way off the bag, also for left-handers
// (see MOTION-REFERENCES.md). The sizes and times here are estimates by
// eye. Distances are metres, or shares of his height where `stature` comes in.
const AT_BAG_M = 1
const SHOE = { home: 0.32, second: 0.1 } // his right ankle from the middle of the bag, along its sides
const WIDTH = 0.68 // from one ankle to the other
const OPEN = 0.24 // how far he turns from the pitcher toward the plate, radians
const READY = { hips: 0.76, back: 0.17, lean: 0.52 }
const TALL = { hips: 0.885, back: 0.05, lean: 0.14 }
// How far the open mitt tips down and its fingers turn from straight up, radians.
// Upright and at arm's length, the wrist would bend farther than a wrist goes.
const MITT = { down: 0.35, turn: 0.5 }
// Until the runner has gone off the bag he leaves him room there: his weight is
// over his other foot, this much to the side and forward. The runner leaves
// just after the pitcher is set.
const ROOM = { side: 0.17, ahead: 0.12 }
const RUNNER_GOES_S = [0.25, 0.75]
// Two hops to his right. Both feet are off the ground for part of each hop.
// Every step is when it starts and lands, as shares of the time that the
// recording gives him, and how much of the way the foot has then done.
const LEAD = [[0.03, 0.31, 0.5], [0.52, 0.8, 1]]
const TRAIL = [[0.13, 0.45, 0.5], [0.62, 0.97, 1]]
const HOP_M = 0.1
// He goes no faster than this from the bag, m/s. When a quick pitcher leaves him too little time
// before he charges a bunt, he runs in from where he has got to.
const HOPS_MPS = 2.6
const LOW_M = 0.07
// He gives up the target for the ball over this time before he catches it. In
// less time the mitt has to rush down to a low throw on the far side of the bag.
const CATCH = [-0.6, 0]
// A throw he does not take at the bag has him off it after this long.
const OFF_S = 0.45
// To a ball this far to the side of the bag the mitt goes straight and starts at once. The body
// alone would bring it there in the last instant.
const WIDE_M = [0.35, 0.6]
const WIDE_S = [-0.12, 0]
const REACH_S = [-0.62, -0.03]
// A ball farther out than this he cannot reach from where he stands: his legs would be drawn
// longer than they are. He steps to it, straight into the pose in which he takes it.
const FAR_M = 1.1
// His hips stay at least this much of a leg above a shoe that he does not move.
const CROUCH = 1.35
// How far his weight goes past his shoes with the ball in his mitt.
const LEAN_M = 0.2
const SHORTEST_BACK = 0.44

const plans = new WeakMap()
// How this man holds the runner on this play, or null.
export function holdsRunner(play, actor, base) {
  if (!actor.fielding || (actor.id & 127) !== 3 || !base || play.pitch?.before?.bases?.[0] == null) return null
  if (plans.get(actor)?.play !== play) {
    const plan = layOut(play, actor, base)
    // For the rest of the play he is drawn from a copy of his recording.
    if (plan) plan.stand = { ...actor, track: plan.track, hold: plan }
    plans.set(actor, { play, plan })
  }
  return plans.get(actor).plan
}

function layOut(play, actor, base) {
  const { track } = actor
  const d = base / Math.SQRT2
  const bag = new V(d, d)
  const spot = new V(...track[0][1]).setZ(0)
  const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
  if (!pitcher || spot.distanceTo(bag) > AT_BAG_M) return null
  const mound = pitchesFrom(pitcher).setZ(0)
  const home = bag.clone().negate().normalize()
  const second = new V(-1, 1).normalize()
  const face = angle(mound.clone().sub(bag)) - OPEN
  const right = bag.clone().addScaledVector(home, SHOE.home).addScaledVector(second, SHOE.second)
  const set = setTime(play)
  const plan = { actor, bag, spot, mound, face, right, set, crouch: [set - COME_SET_S, set] }
  if (play.pitch.call === 'Pickoff') {
    // The recording takes him to the middle of the bag, where the runner is
    // on his way to. The ball and the tag are within his reach from here.
    const mine = play.catches?.find((c) => c.id === actor.id && !c.diving && c.throwAt == null)
    const stays = mine && poseAt(track, mine.at).position.setZ(0).distanceTo(bag) < 0.3
    if (stays) {
      const spot = ballAt(play.ball, mine.at)
      const out = spot.clone().setZ(0).distanceTo(bag)
      return { ...plan, ball: { at: mine.at, spot, wide: ease(out, ...WIDE_M), far: out > FAR_M }, track: [track[0]] }
    }
    // The way he faces once he is off. He turns to it by one side all the way.
    return { ...plan, go: 0, track, faces: poseAt(track, OFF_S).yaw }
  }
  // The recording has him on his fielding spot when the pitch is let go.
  const there = track.findIndex(([, p]) => new V(...p).setZ(0).distanceTo(spot) > 0.3)
  if (there < 1 || track[there][0] > 0.1) return null
  // The rest of the play is that of a man who has stood there all along,
  // square to the hitter like the other infielders.
  const [arrive, at, yaw] = track[there]
  const go = play.deliveryCommit ?? track[there - 1][0]
  const hops = go + new V(...at).setZ(0).distanceTo(plan.right) / HOPS_MPS
  return { ...plan, go, arrive: Math.max(arrive, hops), track: [[track[0][0], at, yaw], ...track.slice(there)] }
}

// What he does with the ball on this play, for the man in `plan.stand`.
const cast = new WeakMap()
export function inHold(plan, events) {
  const own = (e) => {
    if (e?.actor !== plan.actor) return e
    if (cast.get(e)?.actor !== plan.stand) cast.set(e, { ...e, actor: plan.stand })
    return cast.get(e)
  }
  return Array.isArray(events) ? events.map(own) : own(events)
}

const spine = (hips, face, lean, length) =>
  point(hips, face, 0, length * Math.sin(lean), length * Math.cos(lean))

function legsFrom(pose, prints, toes, hips, style, lifts = [0, 0]) {
  return prints.map((print, i) => {
    const side = i ? 1 : -1
    const length = pose.legs[i].length
    const hip = point(pose.pelvis, hips, side * style.build * 0.109, 0, 0)
    const ankle = print.clone().setZ(0.092 + lifts[i])
    withinReach(hip, ankle, length, lifts[i] > 0 ? 1 : 0)
    return legTarget(hip, ankle, toes[i], 0.5 * lifts[i], hips, length, side * 0.09)
  })
}

// Standing at the bag. `like` is the same man's pose in the field, for the
// parts of a pose that do not change here.
function atTheBag(like, plan, t, style) {
  const { face, right, mound } = plan
  const { stature: s, build } = style
  const ready = ease(t, ...plan.crouch)
  const size = (key) => lerp(TALL[key], READY[key], ready)
  const left = right.clone().addScaledVector(across(face), -WIDTH * s)
  const room = 1 - ease(t, plan.set + RUNNER_GOES_S[0], plan.set + RUNNER_GOES_S[1])
  const pelvis = right.clone().lerp(left, 0.5)
    .addScaledVector(across(face), -ROOM.side * room)
    .addScaledVector(forward(face), 0.06 - size('back') * s + ROOM.ahead * room)
    .setZ(size('hips') * s)
  const neck = spine(pelvis, face, size('lean'), 0.515 * s)
  const toMound = angle(mound.clone().sub(neck))
  const pose = {
    ...like, pelvis, neck, hips: face, chest: face, head: turn(face, toMound, 1), look: -0.04 - 0.05 * ready,
    stride: 0, hipPitch: 0, glove: { ...like.glove, weight: 0 },
  }
  pose.legs = legsFrom({ ...pose, legs: like.legs }, [left, right], [face - 0.2, face + 0.16], face, style)
  pose.arms = like.arms.map((arm, i) => {
    const side = i ? 1 : -1
    const glove = i === like.gloveArm
    const shoulder = point(neck, face, side * build * 0.203, 0, 0)
    const hand = glove
      ? point(neck, face, side * 0.25, 0.27 * s, -0.4).lerp(point(neck, face, side * 0.2, 0.55 * s, -0.03), ready)
      : point(neck, face, side * 0.24, 0.24 * s, -0.42).lerp(point(neck, face, side * 0.17, 0.33 * s, -0.36), ready)
    const pole = point(new V(), face, side, -0.4, -0.8)
    return { ...arm, shoulder, hand, elbow: joint(shoulder, hand, pole, 0.343 * s), guide: undefined }
  })
  // The open pocket to the pitcher, with the fingers up and a little to the side.
  const side = like.gloveArm ? 1 : -1
  const back = forward(toMound).setZ(-Math.tan(MITT.down)).normalize().negate()
  const fingers = new V(0, 0, 1).addScaledVector(back, -back.z).normalize()
    .applyAxisAngle(back, side * MITT.turn)
  const frame = new Matrix4().makeBasis(back, fingers.clone().cross(back), fingers)
  const loose = { roll: 0.35, hinge: 0.2, deviation: 0 }
  Object.assign(pose.glove, wristFor(pose, pose.arms[like.gloveArm], side, s, frame, loose, 0, ready), { turn: 0, close: 0.25 * (1 - ready) })
  return pose
}

// How far a foot has got, and how high it is in its step.
function stepAt(steps, u) {
  let done = 0, lift = 0, last = 0
  for (const [from, to, share] of steps) {
    const swing = ease(u, from, to)
    done += (share - last) * swing
    lift += Math.sin(Math.PI * swing)
    last = share
  }
  return { done, lift }
}

// How far he has to come up so as not to sit on one of his shoes, as far as the other leg reaches.
const rise = ({ hip, print, length }, legs) => {
  const over = (legs * length) ** 2 - (hip.x - print.x) ** 2 - (hip.y - print.y) ** 2
  return over > 0 ? Math.sqrt(over) - (hip.z - print.z) : 0
}
const offHeels = (legs) => Math.max(0, Math.min(
  Math.max(...legs.map((leg) => rise(leg, CROUCH))), ...legs.map((leg) => rise(leg, 2))))

// Speed up over the first quarter of the way, go on evenly, and slow down over
// the last one. `ease` alone has him rush through the middle when the pitcher
// is quick to the plate. Returns the share of the time at which `ease` has
// him just as far.
const RAMP = 0.25
function evenly(u) {
  const x = Math.min(u, 1 - u)
  const near = (x < RAMP ? (x * x) / (2 * RAMP) : x - RAMP / 2) / (1 - RAMP)
  return 0.5 - Math.sin(Math.asin(1 - 2 * (u < 0.5 ? near : 1 - near)) / 3)
}

const lower = (pose, by) => {
  for (const v of [pose.pelvis, pose.neck, ...pose.arms.flatMap((arm) => [arm.shoulder, arm.elbow, arm.hand])]) v.add(by)
}

// Draw him holding the runner over `pose`, the one he has on the rest of the
// play. `blend` hands the body from one pose to the next (defense.js), and
// `atCatch` gives his pose as he takes a throw over.
export function holdRunner(pose, plan, t, style, blend, atCatch) {
  const { go, arrive, ball } = plan
  if (go != null && t >= (arrive ?? 0.45)) return pose
  const hold = atTheBag(pose, plan, t, style)
  if (ball) {
    const [from, to] = CATCH.map((s, i) => ball.at + s + ball.wide * WIDE_S[i])
    if (t <= from) return hold
    if (ball.far) {
      if (t >= ball.at) return pose
      const there = atCatch()
      return blend(hold, there, (t - from) / (ball.at - from), turn(0, there.hips - hold.hips, 1))
    }
    // Both shoes stay where they are, and his weight goes with the ball.
    const body = blend(hold, pose, (t - from) / (to - from), turn(0, pose.hips - hold.hips, 1))
    const prints = hold.legs.map((leg) => leg.print), toes = hold.legs.map((leg) => leg.toe)
    const legs = () => legsFrom({ ...body, legs: hold.legs }, prints, toes, body.hips, style)
    // With the ball in his mitt he keeps his weight between his shoes as he turns to the runner.
    const along = prints[1].clone().sub(prints[0]).setZ(0)
    const out = body.pelvis.clone().sub(prints[0]).setZ(0)
    out.addScaledVector(along, -Math.min(1, Math.max(0, out.dot(along) / along.lengthSq())))
    lower(body, out.setLength(-ease(t, ball.at, ball.at + 0.2) * Math.max(0, out.length() - LEAN_M)))
    lower(body, new V(0, 0, offHeels(legs())))
    lower(body, overFeet(legs()).clampLength(0, 0.4))
    body.legs = legs()
    // Bent far over he does not get shorter.
    const back = body.neck.clone().sub(body.pelvis)
    const short = Math.max(0, SHORTEST_BACK * style.stature - back.length())
    back.setLength(short)
    for (const v of [body.neck, ...body.arms.flatMap((arm) => [arm.shoulder, arm.elbow])]) v.add(back)
    if (ball.wide && t < ball.at) {
      const arm = body.arms[body.gloveArm]
      const upper = arm.shoulder.distanceTo(arm.elbow)
      const hand = hold.arms[body.gloveArm].hand.clone().lerp(ball.spot, ease(t, ball.at + REACH_S[0], ball.at + REACH_S[1]))
        .lerp(arm.hand, 1 - ball.wide * (1 - ease(t, ball.at - 0.1, ball.at)))
      const pole = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5))
      const span = hand.sub(arm.shoulder).clampLength(0, 1.98 * upper)
      arm.hand = arm.shoulder.clone().add(span)
      arm.elbow = joint(arm.shoulder, arm.hand, pole, upper)
    }
    return body
  }
  if (t <= go) return hold
  if (arrive == null) {
    const round = turn(0, plan.faces - hold.hips, 1)
    return blend(hold, pose, t / OFF_S, turn(round, pose.hips - hold.hips, 1))
  }
  const u = (t - go) / (arrive - go)
  const body = blend(hold, pose, evenly(u), turn(0, pose.hips - hold.hips, 1))
  const moves = [TRAIL, LEAD].map((steps) => stepAt(steps, u))
  // Low all the way across, and a little higher in the middle of each hop.
  lower(body, new V(0, 0, style.stature * (0.025 * (moves[0].lift + moves[1].lift) - LOW_M * ease(u, 0, 0.2) * (1 - ease(u, 0.75, 1)))))
  body.legs = legsFrom({ ...body, legs: hold.legs },
    moves.map(({ done }, i) => hold.legs[i].print.clone().lerp(pose.legs[i].print, done)),
    moves.map(({ done }, i) => turn(hold.legs[i].toe, pose.legs[i].toe, done)),
    body.hips, style, moves.map(({ lift }) => HOP_M * lift))
  return body
}

// Close the wide fielding stance first. Step toward home with the left,
// then bring the right in, finishing with that shoe against first. Keep the
// steps on the infield side of the runner even as he reaches the bag.
export function backToHold(from, to, u, style, blend) {
  const body = blend(from, to, evenly(u), turn(0, to.hips - from.hips, 1))
  const steps = [
    [[1, 2, 0.33], [3, 4, 0.68], [5, 6, 1]],
    [[0, 1, 0.22], [2, 3, 0.54], [4, 5, 0.89], [6, 7, 1]],
  ]
  const moves = steps.map(s => stepAt(s, 7 * u))
  const sway = moves[0].lift - moves[1].lift
  const walking = ease(u, 0, 0.18) * (1 - ease(u, 0.84, 1))
  const offset = across(body.hips).multiplyScalar(0.045 * sway)
  offset.z = 0.026 * Math.abs(sway) - 0.045 * walking
  lower(body, offset)
  const feet = moves.map(({ done, lift }, i) => {
    const a = from.legs[i], b = to.legs[i]
    const print = a.print.clone().lerp(b.print, done)
    print.z += 0.08 * lift
    return { hip: body.legs[i].hip.clone().add(offset), print, length: a.length,
      pitch: lerp(a.pitch, b.pitch, done) + 0.1 * lift, toe: turn(a.toe, b.toe, done),
      opening: lerp(a.opening, b.opening, done) }
  })
  // Let the knees take the weight instead of dragging a planted shoe.
  const shift = overFeet(feet.map(leg => ({ ...leg, print: leg.print.clone().setZ(0.092), pitch: 0 })))
  lower(body, shift)
  body.legs = feet.map(leg => {
    leg.hip.add(shift)
    return solveLeg({ ...leg, ankle: leg.print.clone() })
  })
  // A low arm swing, with the eyes returning to the pitcher ahead of the hips.
  body.head = turn(from.head, to.head, ease(u, 0, 0.55))
  body.arms.forEach((arm, i) => {
    const side = i ? 1 : -1
    const swing = forward(body.hips).multiplyScalar(0.09 * side * sway)
    arm.hand.add(swing).addScaledVector(across(body.hips), side * 0.035 * walking)
    arm.hand.z -= 0.07 * walking
    arm.elbow = joint(arm.shoulder, arm.hand, arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)), 0.343 * style.stature)
  })
  return body
}

// The throw-side shoe normally kicks behind him. Check which ankle
// actually rose from release to follow-through before choosing a plant.
// For a low, nearly two-footed finish use the throwing hand.
export function kickingFoot(release, follow, throwingSide) {
  const side = throwingSide === -1 ? 0 : 1
  const rise = i => follow.legs[i].ankle.z - release.legs[i].ankle.z
  return rise(1 - side) > rise(side) + 0.02 ? 1 - side : side
}

// Start with the kicking foot. Keep the other on its print until
// the kicking foot has landed and can take his weight.
export function afterThrowBack(from, to, body, u, free) {
  const right = free === 1
  const plant = from.legs[1 - free].print
  const lead = to.legs[free], trail = to.legs[1 - free]
  const land = ease(u, 0, 0.21)
  const gather = ease(u, 0.25, 0.42)
  const step = ease(u, 0.46, 0.70)
  const follow = ease(u, 0.75, 0.95)

  // The bag is on his right either way. The right shoe can land
  // partway there. The left must land to the left of the planted right.
  const midway = right ? plant.clone().lerp(lead.print, 0.52)
    : plant.clone().addScaledVector(across(from.hips), -0.72 * lead.length)
  const under = plant.clone().lerp(trail.print, right ? 0.62 : 0.52)
  const swing = phase => Math.sin(Math.PI * phase)

  // Move over each supporting foot before the other leaves the dirt.
  // For a lefty the long stride to his right comes on the gather,
  // one beat earlier. Give his hips that time to get over the stride.
  const transfer = right ? ease(u, 0.32, 0.48) : ease(u, 0.24, 0.53)
  const center = plant.clone().lerp(midway, 0.71)
    .lerp(under.clone().lerp(midway, 0.28), transfer)
    .lerp(under.clone().lerp(lead.print, 0.65), ease(u, right ? 0.45 : 0.54, 0.79))
    .lerp(to.pelvis, ease(u, 0.79, 1))
  const shift = center.sub(body.pelvis).multiplyScalar(ease(u, 0.02, 0.28))
  shift.z = -0.055 * ease(u, 0, 0.22) * (1 - ease(u, 0.78, 1))
  lower(body, shift)
  body.legs = body.legs.map((leg, i) => {
    const a = from.legs[i], b = to.legs[i]
    const kicks = i === free
    const print = a.print.clone().lerp(kicks ? midway : under, kicks ? land : gather)
      .lerp(b.print, kicks ? step : follow)
    const done = kicks ? 0.5 * (land + step) : 0.6 * gather + 0.4 * follow
    print.z += kicks ? 0.085 * swing(step) : 0.065 * (swing(gather) + swing(follow))
    return solveLeg({ hip: leg.hip.clone().add(shift), print, ankle: print.clone(), length: a.length,
      toe: turn(a.toe, b.toe, done), opening: lerp(a.opening, b.opening, done),
      pitch: lerp(a.pitch, b.pitch, kicks ? land : gather) })
  })
  return body
}
