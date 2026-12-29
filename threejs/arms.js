import { Euler, Matrix4, Quaternion, Vector3 as V } from 'three'
import { basis, clamp } from './axes.js'
import { ballSeat } from './grips.js'

const minBend = Math.PI / 18
const maxBend = (146 * Math.PI) / 180

// In forearm coordinates X points to the wrist, Y back to the shoulder
// and Z along the elbow hinge. The hand is a rigid offset from the cuff.
// Solve for the contact point (ball, web, or palm) without treating the
// last 8–13 cm as extra forearm length.
export function solveArm(arm, cap, side, stature, glove) {
  const { hand, ballGrip = 0, open = 0.35 } = arm
  const { roll = 0, hinge = 0, deviation = 0 } = glove ?? arm
  const palm = new Matrix4().makeRotationFromEuler(
    new Euler(-side * roll, -side * hinge, deviation, 'XYZ'),
  )
  // Carry the free wrist a little past the forearm as the chest brakes.
  // Apply the spring-weighted rotation before IK so the cuff stays attached.
  if (!glove && arm.followThrough) {
    const finish = new Quaternion().setFromEuler(new Euler(-side * 0.11, side * 0.085, -0.04))
    const turn = new Quaternion().slerp(finish, arm.followThrough)
    palm.multiply(new Matrix4().makeRotationFromQuaternion(turn))
  }
  const offset = glove
    ? new V(0.068, 0, -side * 0.076)
    : new V(
        0.088 + ballSeat.forward * ballGrip,
        ballSeat.side * ballGrip,
        -side * (ballSeat.depth * ballGrip + 0.038 * (1 - open) * (1 - ballGrip)),
      )
  offset.applyMatrix4(palm)
  const axis = hand.clone().sub(cap)
  const distance = axis.length()
  if (distance < 1e-6) axis.set(side, 0, 0)
  axis.normalize()
  const upper = 0.315 * stature
  const lower = 0.272 * stature
  const nearStraight = Math.hypot(
    lower + offset.x + upper * Math.cos(minBend),
    offset.y - upper * Math.sin(minBend),
    offset.z,
  )
  // Ease into full extension. The shoulder blade follows the last part
  // of the reach, including on the longest throws to first.
  const excess = distance - nearStraight
  const add = Math.min(0.068, (excess + Math.hypot(excess, 0.031)) * 0.445)
  const humerus = upper + 0.55 * add
  const forearm = lower + 0.45 * add
  const reach = offset.clone()
  reach.x += forearm
  // Cosine rule in the bend plane. The glove moves the effective
  // reach off-axis, so remove its in-plane angle after solving.
  const cosine =
    (distance * distance - humerus * humerus - reach.lengthSq()) /
    (2 * humerus * Math.hypot(reach.x, reach.y))
  const bend = clamp(
    Math.acos(clamp(cosine, -1, 1)) - Math.atan2(reach.y, reach.x),
    minBend,
    maxBend,
  )
  const upperAxis = new V(Math.cos(bend), -Math.sin(bend), 0)
  reach.addScaledVector(upperAxis, humerus)
  // Orient the hinge using the authored elbow pole. Save the guide
  // separately so fitting the same pose twice is repeatable.
  arm.guide ??= arm.elbow
  const pole = arm.guide.clone().sub(arm.shoulder.clone().lerp(hand, 0.5))
  if (glove?.turn) pole.applyAxisAngle(axis, side * glove.turn)
  const bisector = new V(-Math.sin(bend / 2), -Math.cos(bend / 2), 0)
  const frame = basis(axis, pole).multiply(basis(reach, bisector).transpose())
  cap.addScaledVector(axis, distance - reach.length())
  arm.elbow = cap.clone().addScaledVector(upperAxis.applyMatrix4(frame), humerus)
  arm.wrist = hand.clone().sub(offset.applyMatrix4(frame))
  arm.palm = frame.multiply(palm)
  if (glove) {
    // Web opens toward local -X, fingers point up local Z.
    glove.frame = arm.palm
      .clone()
      .multiply(new Matrix4().makeBasis(new V(0, 0, side), new V(0, -side, 0), new V(1, 0, 0)))
  }
}

// Shortest distance between 3D line segments [p1, q1] and [p2, q2].
export function segmentDistance(p1, q1, p2, q2) {
  const d1 = q1.clone().sub(p1)
  const d2 = q2.clone().sub(p2)
  const r = p1.clone().sub(p2)
  const a = d1.dot(d1)
  const e = d2.dot(d2)
  const f = d2.dot(r)
  let s = 0
  let t = 0
  if (a <= 1e-12 && e <= 1e-12) return p1.distanceTo(p2)
  if (a <= 1e-12) t = clamp(f / e, 0, 1)
  else {
    const c = d1.dot(r)
    if (e <= 1e-12) s = clamp(-c / a, 0, 1)
    else {
      const b = d1.dot(d2)
      const denom = a * e - b * b
      s = denom !== 0 ? clamp((b * f - c * e) / denom, 0, 1) : 0
      t = (b * s + f) / e
      if (t < 0) {
        t = 0
        s = clamp(-c / a, 0, 1)
      } else if (t > 1) {
        t = 1
        s = clamp((b - c) / a, 0, 1)
      }
    }
  }
  return p1.clone().addScaledVector(d1, s).distanceTo(p2.clone().addScaledVector(d2, t))
}

function legPenalty(cap, elbow, wrist, legs) {
  if (!legs?.length) return 0
  let penalty = 0
  for (const { hip, knee, ankle } of legs) {
    for (const [a, b, rArm] of [
      [cap, elbow, 0.055],
      [elbow, wrist, 0.04],
    ]) {
      for (const [la, lb, rLeg] of [
        [hip, knee, 0.1],
        [knee, ankle, 0.085],
      ]) {
        const gap = rArm + rLeg - segmentDistance(a, b, la, lb)
        if (gap > 0) penalty += gap * gap
      }
    }
  }
  return penalty
}

// Find the least strained way to turn the web toward the incoming ball.
// The search runs once per catch, never frame to frame. Apply the same
// three angles through the approach even when seeking backwards.
const catches = new WeakMap()
export function catchGrip(event, atCatch, stature) {
  if (catches.has(event)) return catches.get(event)
  const p = atCatch()
  const side = p.gloveArm ? 1 : -1
  const arm = p.arms[p.gloveArm]
  const cap = shoulderCap(p, arm)
  // Fingers up for a ball above the waist, down below it. A ball can
  // drop almost straight down. The palm never tips back past 55°, so
  // the fingers can still point up behind it.
  const flight = event.incoming.clone().normalize()
  const incoming = flight.clone()
  const up = event.form?.fingers ?? (event.height < 1.03 ? -1 : 1)
  const flat = Math.hypot(incoming.x, incoming.y)
  if (up > 0 && incoming.z > 0.82 && flat > 1e-3)
    incoming.set((incoming.x / flat) * 0.574, (incoming.y / flat) * 0.574, 0.819)
  const point = new V(0, 0, up).addScaledVector(incoming, -up * incoming.z).normalize()
  const out = p.arms[1].shoulder.clone().sub(p.arms[0].shoulder).normalize().multiplyScalar(side)
  function tryGrip(roll, hinge, turn, deviation) {
    const candidate = {
      roll: clamp(roll, -1.59, 1.59),
      hinge: clamp(hinge, -1.13, 1.14),
      turn: clamp(turn, -1.29, 1.29),
      // A wrist bends about 20° sideways.
      deviation: clamp(deviation, -0.35, 0.35),
    }
    const test = { ...arm }
    const shoulder = cap.clone()
    solveArm(test, shoulder, side, stature, candidate)
    const face = new V(-1, 0, 0).applyMatrix4(candidate.frame)
    const fingers = new V(0, 0, 1).applyMatrix4(candidate.frame)
    const space = test.elbow.clone().sub(cap).dot(out)
    const loss =
      1 -
      face.dot(incoming) +
      // The palm meets the ball first. Then keep the fingers from
      // pointing the wrong way, and only then tidy up the wrist.
      5 * Math.max(0, 0.93 - face.dot(flight)) +
      0.07 * (1 - point.dot(fingers)) +
      2.5 * Math.max(0, 0.2 - up * fingers.z) ** 2 +
      0.03 * candidate.deviation ** 2 +
      0.017 * candidate.turn ** 2 +
      0.012 * candidate.roll ** 2 +
      0.018 * candidate.hinge ** 2 +
      6 * Math.max(0, -0.05 - space) ** 2 +
      8 * (event.tags?.length ? 0 : legPenalty(shoulder, test.elbow, test.wrist, p.legs)) +
      32 * cap.distanceToSquared(shoulder)
    return { ...candidate, loss }
  }
  let best
  const keep = (grip) => {
    if (!best || grip.loss < best.loss) best = grip
  }
  for (let i = -3; i <= 3; i++)
    for (let j = -2; j <= 2; j++)
      for (let k = -2; k <= 2; k++) keep(tryGrip(i * 0.53, j * 0.57, k * 0.645, 0))
  for (const step of [0.286, 0.13, 0.063])
    for (let tries = 0; tries < 4; tries++) {
      const from = best
      const { roll, hinge, turn, deviation } = from
      for (let i = -1; i <= 1; i++)
        for (let j = -1; j <= 1; j++)
          for (let k = -1; k <= 1; k++)
            for (const wrist of [-0.6 * step, 0, 0.6 * step])
              keep(tryGrip(roll + i * step, hinge + j * step, turn + k * step, deviation + wrist))
      if (best === from) break
    }
  catches.set(event, best)
  return best
}

export function shoulderCap(p, arm) {
  return arm.shoulder.clone().lerp(p.neck, 0.055).add(p.pelvis.clone().sub(p.neck).setLength(0.045))
}

// A pose puts its two shoulder joints level with the base of the neck. On a real man the
// shoulders are well below it when his arms are low: 12.6% of the length of his trunk, which
// is where a man who stands at ease has them. Drawn at the level of the pose, each man in a
// play had his shoulders up at his jaw and no neck (MOTION-REFERENCES.md, "Shoulders in
// play"). A raised arm takes its shoulder up with it.
// This gives how far down the trunk each drawn shoulder goes. It reads the pose only, before
// the arms are solved, so that the same pose gives the same answer each time.
const SETTLED = 0.126, RAISED_FROM = 0.75, RAISED_FULL = -0.5
const STRAIGHT_ARM = 0.9, BENT_ARM = 1.75, BEND_MORE = 0.5
const LEG_ROOM = 0.19
const LYING = 0.45, UPRIGHT = 0.75
const CLOTH_FROM = 0.6
export function shoulderSettle(p) {
  const down = p.pelvis.clone().sub(p.neck)
  const trunk = down.length()
  down.divideScalar(trunk)
  const below = p.arms.reduce((sum, arm) => sum + arm.shoulder.clone().sub(p.neck).dot(down), 0) / p.arms.length
  // A man who slides or dives has his trunk along the ground, and the tags on him are fitted to
  // the arms and sleeves that he has there. His shoulders stay as the pose has them.
  const level = clamp((-down.z - LYING) / (UPRIGHT - LYING), 0, 1)
  const upright = level * level * (3 - 2 * level)
  return p.arms.map((arm) => {
    // 1 with the upper arm down at his side, less than 0 with it above level. The solvers put
    // the drawn elbow in place of the pose's: for a pose that is drawn again, use what it was.
    const seen = drawn.get(arm)
    const hangs = seen?.elbow === arm.elbow ? seen.hangs : (arm.guide ?? arm.elbow).clone().sub(arm.shoulder).normalize().dot(down)
    const u = clamp((RAISED_FROM - hangs) / (RAISED_FROM - RAISED_FULL), 0, 1)
    const most = Math.max(0, SETTLED * trunk - Math.max(0, below)) * upright
    const raised = u * u * (3 - 2 * u)
    const settle = down.clone().multiplyScalar(most * (1 - raised))
    settle.hangs = hangs
    // The joint of an arm that comes up to level goes up under the cloth: the top of the arm
    // comes to the top of the shoulder, and the shoulder of the shirt stays where it was. Only
    // an arm above level takes the shoulder of the shirt up with it. `cloth` is how far the
    // shirt's shoulder stays below the arm's.
    const lift = clamp((u - CLOTH_FROM) / (1 - CLOTH_FROM), 0, 1)
    settle.cloth = down.clone().multiplyScalar(most * raised * (1 - lift * lift * (3 - 2 * lift)))
    return settle
  })
}
const drawn = new WeakMap()

// Lowers one solved arm's shoulder by `settle`. The hand, the wrist and the palm stay exactly
// where the solver put them, so each catch, tag, grip and release is as it was: only the
// elbow moves, on the circle that the two bones allow.
// A straight arm stays as straight as it was: 1 cm less from shoulder to wrist bends it by 16
// degrees, and a throw at its release or a glove at full reach must not get a bent elbow from
// this. Its shoulder goes round the wrist, not toward it. An arm that is bent already can
// bend more. No arm gets straighter: a hand above the shoulder is as far from it as before.
export function settleArm(arm, cap, settle, legs = []) {
  goDown(arm, cap, settle, legs)
  drawn.set(arm, { elbow: arm.elbow, hangs: settle.hangs })
}
function goDown(arm, cap, settle, legs) {
  if (settle.lengthSq() < 1e-12) return
  const upper = arm.elbow.distanceTo(cap), lower = arm.wrist.distanceTo(arm.elbow)
  const across = (bend) => Math.sqrt(upper * upper + lower * lower + 2 * upper * lower * Math.cos(bend))
  const from = cap.distanceTo(arm.wrist)
  const now = Math.acos(clamp((from * from - upper * upper - lower * lower) / (2 * upper * lower), -1, 1))
  const eased = clamp((now - STRAIGHT_ARM) / (BENT_ARM - STRAIGHT_ARM), 0, 1)
  const least = across(Math.min(Math.max(now, maxBend), now + BEND_MORE * eased * eased * (3 - 2 * eased)))
  const pole = arm.elbow.clone().sub(cap)
  const solve = (share) => {
    const axis = cap.clone().addScaledVector(settle, share).sub(arm.wrist)
    const distance = clamp(axis.length(), Math.min(least, from), from)
    if (axis.lengthSq() < 1e-12) return null
    const shoulder = arm.wrist.clone().addScaledVector(axis.normalize(), distance)
    axis.negate()
    const along = (upper * upper - lower * lower + distance * distance) / (2 * distance)
    const out = Math.sqrt(Math.max(0, upper * upper - along * along))
    const side = pole.clone().addScaledVector(axis, -pole.dot(axis))
    if (side.lengthSq() < 1e-10) return null
    return { shoulder, elbow: shoulder.clone().addScaledVector(axis, along).addScaledVector(side.normalize(), out) }
  }
  // A man who bends low has his forearms just in front of his thighs. His elbows do not go
  // nearer to a leg for this than they were, or than a forearm's width from the trousers.
  const bones = legs.flatMap((leg) => [[leg.hip, leg.knee], [leg.knee, leg.ankle]])
  const room = (elbow) => Math.min(Infinity, ...bones.map(([a, b]) => between(elbow, arm.wrist, a, b)))
  const needed = Math.min(room(arm.elbow), LEG_ROOM) - 1e-9
  let best = solve(1)
  if (best && room(best.elbow) < needed) {
    let low = 0, high = 1
    best = null
    for (let i = 0; i < 14; i++) {
      const middle = (low + high) / 2
      const trial = solve(middle)
      if (trial && room(trial.elbow) >= needed) [low, best] = [middle, trial]
      else high = middle
    }
  }
  if (!best) return
  cap.copy(best.shoulder)
  arm.elbow = best.elbow
}

// The least distance between two straight pieces, a to b and c to d.
function between(a, b, c, d) {
  const u = b.clone().sub(a), v = d.clone().sub(c), w = a.clone().sub(c)
  const uu = u.dot(u), uv = u.dot(v), vv = v.dot(v), uw = u.dot(w), vw = v.dot(w)
  const base = uu * vv - uv * uv
  let s = base > 1e-12 ? clamp((uv * vw - vv * uw) / base, 0, 1) : 0
  let t = vv > 1e-12 ? clamp((uv * s + vw) / vv, 0, 1) : 0
  s = uu > 1e-12 ? clamp((uv * t - uw) / uu, 0, 1) : 0
  return w.addScaledVector(u, s).addScaledVector(v, -t).length()
}
