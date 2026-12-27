import { Vector3 as V } from 'three'
import { across, angle, clamp, ease, faceOnward, forward, lerp, point, turn } from './motion.js'
import { cleatRise } from './cleat.js'
import { divesBack } from './field-slide.js'
import { soleHeight, studShift } from './legs.js'
import { withoutReturn } from './past-base.js'
import { approachTrack, ballAt, poseAt } from './tracks.js'

// A runner who goes back to his base on a fly ball gets set to tag up (#492,
// #245): one foot on the base, the other a stride toward the next one, low,
// his body open to the ball and his eyes on it until the catch. The recording
// says when he gets there and when he goes. It puts him on the middle of the
// base and has no stance. Which foot and which way he opens come from the
// coaching guides in MOTION-REFERENCES.md. The measures in metres (at standard
// stature) and seconds are estimates.
export const TAG_UP = Object.freeze({
  // He needs this long on the base, and this long before the ball comes down.
  wait: 0.45,
  air: 0.3,
  // The ankle of the foot on the base from the middle of it, and of the other
  // foot, along the way he will run, and how far each is to its own side.
  back: 0.02,
  stride: 0.52,
  beside: [0.08, 0.15],
  // His hips stand between his feet, this far ahead of the recorded spot.
  ahead: 0.19,
  // How far his hips drop, and how far his neck is ahead of them.
  sink: 0.125,
  lean: 0.2,
  // How much of that he waits in. He gets all the way down as the ball comes
  // down. Much taller, with his feet this far apart, a shoe comes off the dirt.
  early: 0.55,
})
// How far his hips and chest open toward the side of the foot on the base,
// and toward the other side, in radians. His neck and eyes do the rest.
const OPEN = 1.15
const CROSS = 0.75
// The most that a recorded path starts to the right of the next base, rad.
const OUTSIDE = 0.37

const PASS = 0.3 // between the ankles as one shoe goes past the other, m
const BEYOND = 0.18 // his first step lands at least this far past the front shoe, m
const DRIVE_LIFT = 0.13 // how high the sole of each of his first two steps comes, m
const OVER_EDGE = 0.1 // how high he picks up a shoe that stands on the base before it goes to its place, m
const BESIDE = 0.03 // a shoe on the dirt this near the side of the base goes straight up first, m

const plans = new WeakMap()
const next = (base) => {
  const d = base / Math.SQRT2
  return [new V(d, d, 0), new V(0, 2 * d, 0), new V(-d, d, 0), new V()]
}

// When the ball is caught or comes down.
function downAt(play, contact) {
  const first = play.catches?.find((c) => c.at > contact)
  const end = Math.min(first?.at ?? Infinity, play.ball.at(-1)[0])
  for (let t = contact + 0.1; t < end; t += 0.02) if (ballAt(play.ball, t).z < 0.12) return t
  return end
}

export function tagUp(play, actor, contact, base) {
  if (actor.fielding || !base || actor.id === play.batter || play.pitch?.call !== 'InPlay' || !play.ball?.length) return null
  const track = approachTrack(actor, base, play.pitch)
  if (!plans.has(track)) {
    const plan = findStay(play, actor, track, contact, base)
    plans.set(track, plan)
    // Most of the turn is done as he gets there, or his shoe would come down
    // on the base long after he has stopped.
    if (plan) faceOnward(withoutReturn(track, base), plan.from - 0.02, plan.leave, plan.line, plan.side)
  }
  return plans.get(track)
}

function findStay(play, actor, track, contact, base) {
  const end = track.at(-1)[0]
  const down = downAt(play, contact)
  const at = (t) => poseAt(track, t).position.setZ(0)
  const speed = (t) => at(t + 0.05).distanceTo(at(t - 0.05)) / 0.1
  // Only the base he led from: with two out a man can run on to the next one.
  const bags = next(base)
  const start = at(track[0][0])
  const i = bags.findIndex((bag) => bag.distanceTo(start) < 1)
  if (i < 0 || i > 2) return null
  let from = null
  for (let t = contact + 0.1; t < Math.min(end, down - TAG_UP.air) && from == null; t += 0.01)
    if (at(t).distanceTo(bags[i]) < 0.12 && speed(t) < 0.4) from = t
  if (from == null) return null
  const spot = at(from)
  // He may stay until his recording ends.
  let leave = from
  while (leave < end && at(leave).distanceTo(spot) < 0.04) leave += 0.01
  if (leave >= end) leave = Infinity
  if (leave - from < TAG_UP.wait) return null
  if (divesBack(play).some((e) => e.runner === actor.id && e.up > from - 0.3 && e.leave < down)) return null
  // The way he will run. He stands along it.
  const straight = angle(bags[i + 1].clone().sub(bags[i]))
  let gone = leave
  while (gone < leave + 2 && at(gone).distanceTo(bags[i]) < 1.2) gone += 0.02
  const line = straight + (leave < Infinity ? clamp(turn(0, angle(at(gone).sub(bags[i])) - straight, 1), 0, OUTSIDE) : OUTSIDE / 2)
  // Which way round to the ball from the way he will run, -pi to pi, + is right.
  const ball = turn(0, angle(ballAt(play.ball, down).sub(bags[i])) - line, 1)
  // The foot on the base is the left one. It is the right one on a ball to his
  // right at third, down the left-field line, and at first.
  const side = (i === 2 && ball > 0.35) || i === 0 ? 1 : -1
  // He opens to the side of that foot, unless the other way is much nearer.
  const near = side * ball > 0 ? Math.abs(ball) : 2 * Math.PI - Math.abs(ball)
  const way = near - OPEN <= 2 * Math.PI - near - CROSS ? side : -side
  const round = way === side ? near : 2 * Math.PI - near
  const open = way * Math.min(0.6 * round, way === side ? OPEN : CROSS)
  return { from, leave, down, line, side: way, foot: side, open, bag: bags[i], track, quick: clamp((leave - from) / 0.75, 0.6, 1) }
}

// How far he is into the stance: 0 to 1, and out of it again as he goes.
const inStance = ({ from, leave, quick }, t) =>
  ease(t, from - 0.1, from + 0.45 * quick) * (1 - ease(t, leave, leave + 0.55))
// How far his body is turned to the ball.
const opened = (plan, t) => plan.open *
  ease(t, plan.from - 0.05, plan.from + 0.5 * plan.quick) * (1 - ease(t, plan.leave - 0.05, plan.leave + 0.3))

// Where his body points, for his eyes. `course` is the way he runs.
export const tagFacing = (plan, course) => (t) => course(t) + opened(plan, t)

// Draw the stance into `run`, the running pose of gait.js at `t`. `gaitAt`
// gives that pose at another moment.
export function getSet(run, plan, t, stature, gaitAt) {
  const { from, leave, down, line, foot, bag, quick } = plan
  // He is out of it when both shoes have joined the steps of his run. From a slow
  // start the second one comes down late.
  const gone = plan.exit?.get(stature)
  if (t < from - 0.3 || t > Math.max(leave + 1.5, gone?.front.land ?? 0, gone?.back.next ?? 0)) return
  const body = inStance(plan, t)
  // On a long wait he gets down just before the catch. If he does not go then,
  // he comes up again.
  const ready = lerp(TAG_UP.early, 1, ease(t, Math.min(down, leave) - 0.9, Math.min(down, leave) - 0.35)) *
    (1 - (1 - TAG_UP.early) * ease(t, down + 0.3, down + 1.1) * Number(leave > down + 0.8))
  run.set = body * ready
  run.setFoot = foot
  run.shuffle *= 1 - body
  run.brake *= 1 - body
  run.watch *= 1 - body
  // Out of his lead he turns from the infield to the next base.
  run.face = lerp(run.face, run.heading, body) + opened(plan, t)
  run.root = run.root.clone().addScaledVector(forward(line), TAG_UP.ahead * stature * body)

  // Where each shoe stands in the stance.
  const own = (side) => {
    const back = side === foot
    return {
      ankle: point(bag, line, side * TAG_UP.beside[Number(!back)] * stature, (back ? TAG_UP.back : TAG_UP.stride) * stature, 0.092),
      toe: line + (back ? 0.55 * plan.open + side * 0.12 : 0.25 * plan.open + side * 0.1),
    }
  }
  // The steps are planned once. A man is drawn with one stature.
  plan.exit ??= new Map()
  if (Number.isFinite(leave) && !plan.exit.has(stature)) plan.exit.set(stature, wayOut(plan, own, gaitAt, stature))
  const out = plan.exit.get(stature)
  // The shoe that goes to his stride can stand partly on the base. He picks it
  // up first, or it scrapes off the edge.
  const strideAt = from + 0.08 * quick
  plan.onBag ??= new Map()
  if (!plan.onBag.has(stature)) {
    const { ankle, toe, heel } = gaitAt(strideAt).foot(-foot)
    plan.onBag.set(stature, clamp(cleatRise({ ankle, toe, heel, bank: 0 }, ankle.clone().sub(bag)) / 0.09, 0, 1))
  }
  // Either shoe can stand on the dirt right beside the base. It goes straight
  // up before it goes on, or it slides into the side.
  const startOn = from - 0.26 * quick
  plan.beside ??= new Map()
  if (!plan.beside.has(stature)) plan.beside.set(stature, new Map([[foot, startOn], [-foot, strideAt]].map(([side, at]) => {
    const { ankle, toe, heel } = gaitAt(at).foot(side)
    const off = ankle.clone().sub(bag).setZ(0)
    const nearer = off.clone().setLength(Math.max(0, off.length() - BESIDE))
    const rise = (offset) => cleatRise({ ankle, toe, heel, bank: 0 }, offset)
    return [side, rise(off) <= 0 && rise(nearer) > 0 ? { ankle, toe } : null]
  })))
  const step = run.foot
  // The way each shoe turns on its way to the stance: with the step he is in.
  // The shorter way can change in the middle of a turn, and the shoe snaps round.
  plan.turnsTo ??= new Map()
  const turnsTo = (side, toe, land) => {
    const key = `${side} ${stature}`
    if (!plan.turnsTo.has(key)) plan.turnsTo.set(key, turn(gaitAt(land).foot(side).toe, toe, 1))
    return plan.turnsTo.get(key)
  }
  run.foot = (side) => {
    const back = side === foot
    // The foot on the base first, then the stride.
    const start = back ? startOn : strideAt
    const land = start + (back ? 0.32 : 0.36) * quick
    const go = out?.[back ? 'back' : 'front']
    const ran = step(side)
    if (go?.further && t > go.lift) {
      ran.ankle = ran.ankle.clone().addScaledVector(forward(line), go.further * (1 - ease(t, go.off, go.next)))
    }
    if (t <= start || (go && t >= go.land)) return ran
    const print = own(side)
    const shoe = go && t > go.lift ? drive(planted(print, go.heel, t, go), go.print, ran, (t - go.lift) / (go.land - go.lift))
      : t < land ? setDown(ran, planted(print), turnsTo(side, print.toe, land), (t - start) / (land - start))
      : planted(print, go?.heel, t, go)
    // The back shoe goes past the front one, and then the front one past it.
    if (go && t > go.lift) {
      const u = (t - go.lift) / (go.land - go.lift)
      const other = back ? planted(own(-side), out.front.heel, t, out.front).ankle : out.back.print?.ankle
      if (other) goRound(shoe.ankle, other, line, side, u)
    } else if (back && t < land) {
      // The other shoe may still stand where he came in.
      const u = (t - start) / (land - start)
      const off = shoe.ankle.clone().sub(step(-side).ankle).setZ(0)
      const close = Math.max(0, 0.26 - off.length())
      shoe.ankle.addScaledVector(off.normalize(), close * ease(u, 0, 0.25) * (1 - ease(u, 0.88, 1)))
    } else if (!back && t < land) {
      const u = (t - start) / (land - start)
      goRound(shoe.ankle, planted(own(-side)).ankle, line, side, u)
      const over = OVER_EDGE * plan.onBag.get(stature) * ease(u, 0, 0.13) * (1 - ease(u, 0.5, 0.95))
      shoe.clear = Math.max(shoe.clear, over)
      shoe.ankle.z = Math.max(shoe.ankle.z, soleHeight(shoe.heel) + over)
    }
    const beside = t < land ? plan.beside.get(stature).get(side) : null
    if (beside) {
      const u = (t - start) / (land - start)
      const stay = 1 - ease(u, 0.07, 0.3)
      shoe.ankle.x = lerp(shoe.ankle.x, beside.ankle.x, stay)
      shoe.ankle.y = lerp(shoe.ankle.y, beside.ankle.y, stay)
      shoe.toe = turn(shoe.toe, beside.toe, stay)
      const over = OVER_EDGE * ease(u, 0, 0.13) * (1 - ease(u, 0.5, 0.95))
      shoe.clear = Math.max(shoe.clear, over)
      shoe.ankle.z = Math.max(shoe.ankle.z, soleHeight(shoe.heel) + over)
    }
    return shoe
  }
}

// Off the ground with the heel up, through under the hips and onto the next
// print. Over the last part it joins the step of the run.
function drive(from, print, step, u) {
  if (!print) return swing(from, step, u, 0.16)
  const heel = lerp(from.heel, 0, ease(u, 0.3, 0.95)) + 0.4 * Math.sin(Math.PI * u) ** 2
  const clear = DRIVE_LIFT * Math.sin(Math.PI * Math.min(1, u + 0.12 * u * (1 - u)))
  const ankle = from.ankle.clone().lerp(print.ankle, lerp(u, ease(u, 0, 1), 0.8)).setZ(soleHeight(heel) + clear)
  return swing({ ankle, toe: turn(from.toe, print.toe, ease(u, 0.1, 0.9)), heel, clear }, step, ease(u, 0.6, 1), 0)
}

// Swing a shoe past the other one on its own side of it.
function goRound(ankle, other, line, side, u) {
  const off = ankle.clone().sub(other)
  const beside = side * off.dot(across(line))
  const near = 1 - ease(Math.abs(off.dot(forward(line))), 0.2, 0.9)
  ankle.addScaledVector(across(line), side * Math.max(0, PASS - beside) * near * ease(u, 0, 0.25) * (1 - ease(u, 0.75, 1)))
}

// He drives off the foot on the base. It comes through and lands past the other
// one, which pushes off behind him. From there on he runs as recorded.
function wayOut(plan, own, gaitAt, stature) {
  const { leave, foot, line, bag, track } = plan
  const along = (p) => p.clone().sub(bag).dot(forward(line))
  const { steps, stepSide, print } = gaitAt(leave)
  const landing = (side, after, past) =>
    steps.findIndex((at, j) => j < steps.length - 2 && stepSide(j) === side && at > after && along(print(j, side).ankle) > past)
  const front = along(own(-foot).ankle)
  const first = landing(foot, leave + 0.26, front - 0.05)
  if (first < 0) return { back: { lift: leave, land: leave + 0.4, heel: 0 }, front: { lift: leave + 0.1, land: leave + 0.5, heel: 0 } }
  const second = steps.findIndex((at, j) => j > first && stepSide(j) === -foot)
  const reaches = (far) => {
    let t = leave
    while (t < leave + 2 && along(poseAt(track, t).position) < far) t += 0.01
    return t
  }
  // A short first step of the recording comes down beside the front shoe. It is
  // drawn past it, and the next step of that foot makes up the difference.
  const landed = print(first, foot)
  const further = Math.max(0, front + BEYOND * stature - along(landed.ankle))
  const down = { ...landed, ankle: landed.ankle.clone().addScaledVector(forward(line), further) }
  const again = steps.findIndex((at, j) => j > second && stepSide(j) === foot)
  const back = {
    lift: Math.max(leave + 0.02, Math.min(reaches(0.32 * stature), steps[first] - 0.3)),
    land: steps[first],
    heel: 0.75,
    print: down,
    further,
    off: steps[second] - 0.1,
    next: steps[again],
  }
  const lift = clamp(reaches(front + 0.5 * stature), steps[first] - 0.1, steps[second] - 0.2)
  return { back, front: { lift, land: steps[second], heel: 0.85, print: print(second, -foot) } }
}

// A shoe on the ground. Its heel comes up as he pushes off.
function planted({ ankle, toe }, push = 0, t = 0, go = null) {
  const heel = go ? push * ease(t, go.lift - 0.2, go.lift + 0.02) : 0
  return { ankle: ankle.clone().addScaledVector(forward(toe), studShift(heel)).setZ(soleHeight(heel)), toe, heel, clear: 0 }
}

// Out of the running step onto a print of the stance, with the shoe turned to `toe`.
function setDown(from, to, toe, u) {
  return { ...swing(from, to, u, 0.13), toe: lerp(from.toe, toe, ease(u, 0, 1)) }
}

function swing(from, to, u, height) {
  const travel = ease(u, 0, 1)
  const lift = Math.sin(Math.PI * clamp(u, 0, 1)) ** 2 * height * ease(from.ankle.distanceTo(to.ankle), 0.02, 0.25)
  const heel = lerp(from.heel, to.heel, travel)
  const ankle = from.ankle.clone().lerp(to.ankle, travel)
  const clear = Math.max(lift, lerp(from.clear ?? 0, to.clear ?? 0, travel))
  ankle.z = Math.max(ankle.z, soleHeight(heel) + clear)
  return { ankle, toe: turn(from.toe, to.toe, travel), heel, clear }
}
