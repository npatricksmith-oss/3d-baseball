import { curve } from './kinetics.js'
import { Euler, Matrix4, Quaternion, Vector3 as V } from 'three'
import { across, basis, clamp, ease, forward, lerp } from './axes.js'
import { corrections } from './pose-fit.js'
import { solveArm, shoulderCap } from './arms.js'
import { batDepth, batReach, batSlant } from './grips.js'
import { batAt, interval } from './tracks.js'
import { BUNT_ARMS, BUNT_SLOPES, squared } from './bunt.js'

// Carry a radial direction down the recorded bat path. In particular,
// do not rebuild one by projecting the forearm onto the handle. They
// can line up in the middle of an ordinary swing.
const handles = new WeakMap()
function handleReference(track, mirror, grip, t) {
  if (!handles.has(track)) {
    let previous, radial
    const series = track.map(([at, , rotation]) => {
      const shaft = new V(1, 0, 0).applyQuaternion(new Quaternion(...rotation))
      shaft.x *= mirror
      if (previous)
        radial = radial
          .clone()
          .applyQuaternion(new Quaternion().setFromUnitVectors(previous, shaft))
      else {
        radial = new V(-1, 0, 0).projectOnPlane(shaft)
        if (radial.lengthSq() < 1e-8) radial.set(0, 1, 0)
        radial.normalize()
      }
      previous = shaft
      return [at, shaft, radial]
    })
    handles.set(track, series)
  }
  const [[, shaft, radial]] = interval(handles.get(track), t)
  return radial.clone().applyQuaternion(new Quaternion().setFromUnitVectors(shaft, grip))
}

// The bat also rolls a little about its own length on the way, not the same
// amount in each swing. So his hands are read from the ground up where it
// matters, at contact and at the finish: how far up is round the handle from
// the direction above at those two moments.
const ground = new V(0, 0, 1)
export function handleTurns(track, mirror, { contact, finish }) {
  return [contact, finish].map((t) => {
    const grip = new V(1, 0, 0).applyQuaternion(batAt(track, Math.min(t, track.at(-1)[0])).rotation)
    grip.x *= mirror
    const radial = handleReference(track, mirror, grip, t)
    return Math.atan2(cross(radial, ground).dot(grip), radial.dot(ground))
  })
}
// What they are in the middle swing, which `cues` is written for (radians).
const MIDDLE = [0.4, -0.45]
export function rolled([hit, end], dt) {
  const through = ease(dt, 0.02, 0.16)
  return (hit - MIDDLE[0]) * ease(dt, -0.2, -0.05) * (1 - through) + (end - MIDDLE[1]) * through
}

// The same direction when he turns away from a pitch and takes the bat with
// him: `yaw` is how far he has turned from the recorded path.
function turnedReference(track, mirror, grip, t, yaw = 0) {
  if (!yaw) return handleReference(track, mirror, grip, t)
  const before = grip.clone().applyAxisAngle(up, yaw)
  return handleReference(track, mirror, before, t).applyAxisAngle(up, -yaw)
}

// Seconds from contact. For each arm, angle around the handle,
// forearm roll, wrist flex and deviation, then elbow bend (degrees).
const cues = [
  [-0.46, 8, 47, -37, -14, 126, 36, -23, -12, 15, 89],
  [-0.24, 30, 35, -37, -14, 121, 57, -6, -12, 25, 70],
  [-0.18, 34, 27, -40, -14, 122, 61, -9, -10, 25, 73],
  [-0.14, 31, 32, -45, -14, 133, 58, -15, -10, 18, 87],
  [-0.09, 39, 26, -47, -10, 148, 66, -18, -8, -10, 115],
  [-0.06, 72, 26, -50, 4, 149, 99, 22, -8, -28, 125],
  [-0.035, 106, 52, -50, 5, 142, 133, 57, -10, -33, 121],
  [-0.015, 120, 67, -48, -6, 122, 147, 62, -10, -34, 102],
  [0.004, 129, 83, -45, -20, 89, 156, 70, -10, -35, 70],
  [0.025, 150, 92, -36, -34, 53, 184, 75, -15, -40, 42],
  [0.05, 185, 95, -18, -42, 42, 245, 55, -20, -34, 45],
  [0.08, 205, 95, -17, -42, 56, 280, 40, -25, -25, 90],
  [0.115, 215, 95, -13, -42, 54, 300, 46, -28, -16, 115],
  [0.154, 220, 90, -8, -40, 49, 305, 52, -28, -8, 113],
  [0.204, 220, 82, -3, -38, 44, 309, 60, -26, -2, 107],
  [0.253, 222, 70, 3, -36, 38, 315, 66, -20, 0, 105],
  [0.336, 224, 60, 9, -36, 34, 326, 68, -8, 1, 101],
]
const deg = Math.PI / 180
// How far each upper arm points up (above 0) or down, in degrees, for the top
// and the bottom hand: elbows up in his stance, the back one tucked to his ribs
// as the bat comes round, and neither over his hands at contact. Read from MLB
// clips, with Fortenbaugh 2011 for the back arm (docs/research/swing).
const slopes = [
  [-0.46, -14, -30],
  [-0.2, -14, -24],
  [-0.14, -22, -22],
  [-0.09, -50, -24],
  [-0.045, -68, -32],
  [0, -60, -36],
  [0.05, -45, -25],
  [0.1, -28, -12],
  [0.16, -15, -4],
  [0.34, -5, 0],
]
const min = [-Infinity, -98 * deg, -68 * deg, -46 * deg, 10 * deg, -0.32]
const max = [Infinity, 98 * deg, 68 * deg, 42 * deg, 146 * deg, 0.57]
function armCue(t, side) {
  const offset = side > 0 ? 5 : 0
  const x = curve(t, cues).slice(offset, offset + 5).map(angle => angle * deg)
  x.push(0)
  return x
}

// In a bunt he goes from his stance to the bat across the plate, and stays there.
// `up` is where straight up is, round the handle, when the ball comes.
function buntCue(square, up, i) {
  const x = armCue(cues[0][0], i ? 1 : -1)
  const [angle, ...joints] = BUNT_ARMS[i].map((v) => v * deg)
  const turn = up + angle - x[0]
  x[0] += square * Math.atan2(Math.sin(turn), Math.cos(turn))
  joints.forEach((v, m) => { x[m + 1] = lerp(x[m + 1], v, square) })
  return x
}

const cross = (v, w) => new V().crossVectors(v, w)
// Start at the recorded grip, then work backwards to the shoulder.
// The sixth variable adds a few cm of reach, shared by both segments.
// The forearm frame is the same one used by solveArm for free hands.
function chain(arm, side, stature, x) {
  const { hand, grip, radial } = arm
  const [angle, roll, flex, deviation, bend, stretch] = x
  const lead = side === 1 ? 1 : 0
  const base = radial.clone().applyAxisAngle(grip, angle)
  const z = cross(base, grip).normalize()
  const { slide = lead } = arm
  const axis = base.applyAxisAngle(z, lerp(...batSlant, slide))
  const y = cross(z, axis)
  const wrist = hand
    .clone()
    .addScaledVector(axis, -lerp(...batReach, slide))
    .addScaledVector(z, side * batDepth)
  const thumb = y.clone().applyAxisAngle(z, -deviation)
  const fore = axis
    .clone()
    .applyAxisAngle(z, -deviation)
    .applyAxisAngle(thumb, -side * flex)
  const inside = thumb.clone().applyAxisAngle(fore, -side * roll)
  const normal = cross(fore, inside)
  const upper = fore.clone().applyAxisAngle(normal, -bend)
  const elbow = wrist.clone().addScaledVector(fore, -(0.272 + 0.045 * stretch) * stature)
  const cap = elbow.clone().addScaledVector(upper, -(0.315 + 0.055 * stretch) * stature)
  const palm = new Matrix4().makeBasis(axis, y, z)
  return { cap, elbow, wrist, palm, fore, upper, thumb, normal, z }
}

// As his arms go out after the ball the heel of the top hand comes off the
// handle and the bat lies along his hand, as it does in the other one.
const slides = (dt) => ease(dt, 0, 0.04)
// The lead hand holds it across the fingers while he waits, or his front arm
// would not reach back to it, and has it along the hand by contact.
const settles = (dt) => ease(dt, -0.16, -0.04)

// The same chain for a hand still on the bat, or one that has carried it.
export const gripChain = (arm, side, stature) => arm.carry ?? chain(arm, side, stature, arm.cue)

// A change in angle moves a point along axis × radius. These six
// derivatives per point let us correct an entire swing at load time
// without finite differencing the model in the playback loop.
function derivatives(p, arm, side, stature) {
  const { fore, normal, thumb, z, upper, wrist, elbow } = p
  const reach = p.cap.clone().sub(wrist)
  const cap = [
    cross(arm.grip, p.cap.clone().sub(arm.hand)),
    cross(reach, fore).multiplyScalar(side),
    cross(reach, thumb).multiplyScalar(side),
    cross(reach, z),
    cross(normal, elbow.clone().sub(p.cap)),
    upper
      .clone()
      .multiplyScalar(-0.055 * stature)
      .addScaledVector(fore, -0.045 * stature),
  ]
  const low = elbow.clone().sub(wrist)
  const joint = [
    cross(arm.grip, elbow.clone().sub(arm.hand)),
    new V(),
    cross(low, thumb).multiplyScalar(side),
    cross(low, z),
    new V(),
    fore.clone().multiplyScalar(-0.045 * stature),
  ]
  const axes = [
    arm.grip,
    fore.clone().multiplyScalar(-side),
    thumb.clone().multiplyScalar(-side),
    z.clone().negate(),
    normal.clone().negate(),
    new V(),
  ]
  const gradient = (v, bend = false) =>
    axes.map((axis, i) => (i === 4 && !bend ? new V() : cross(axis, v)))
  return {
    cap,
    joint,
    normal: gradient(normal),
    upper: gradient(upper, true),
    fore: gradient(fore),
    hand: cross(arm.grip, wrist.clone().sub(arm.hand)),
  }
}

// Half the width and half the depth of the shirt at his waist, with room for
// the arm itself, in metres.
const WAIST = [0.22, 0.18]

function obstacles(fit, at, p, d, row) {
  const { elbow, wrist, cap } = p
  const { head, out, ribs, neck, keep } = row
  const diff = elbow.clone().sub(cap)
  const outdist = elbow.clone().sub(ribs).dot(out)
  if (keep && outdist < 0.143) fit.plane(at, d.joint, out, 0.143 - outdist, keep * w(0.042))
  const through = diff.dot(out)
  if (through < -0.203)
    fit.plane(
      at,
      d.joint.map((v, i) => v.clone().sub(d.cap[i])),
      out,
      -0.203 - through,
      w(0.017),
    )
  // At the closest point of each segment, move both ends in
  // proportion. Keep the elbow on the outside of the rib cage.
  function outside(center, a, b, radius, da, db) {
    const to = a.clone().sub(center)
    const axis = b.clone().sub(a)
    const u = clamp(-to.dot(axis) / axis.lengthSq(), 0, 1)
    to.addScaledVector(axis, u)
    const dist = to.length()
    if (dist >= radius) return
    const normal = to.normalize()
    if (keep > 0.37 && normal.dot(out) < 0.22) normal.addScaledVector(out, 1.37).normalize()
    const grad = da.map((v, i) =>
      db
        ? v.clone().lerp(db[i], u)
        : i === 0
          ? v.clone().lerp(d.hand, u)
          : v.clone().multiplyScalar(1 - u),
    )
    fit.plane(at, grad, normal, radius - dist, w(0.017))
  }
  outside(head, elbow, wrist, 0.185, d.joint)
  outside(head, cap, elbow, 0.178, d.cap, d.joint)
  outside(neck, elbow, wrist, 0.176, d.joint)
  outside(ribs, elbow, wrist, 0.191, d.joint)
  outside(ribs, cap, elbow, 0.153, d.cap, d.joint)
  // Below the ribs his elbow and forearm go round the front of his shirt.
  const { pelvis, spine, front } = row
  for (const share of [0, 0.4]) {
    const from = elbow.clone().lerp(wrist, share).sub(pelvis)
    const height = from.dot(spine) / row.trunk
    const [x, y] = [from.dot(out) / WAIST[0], from.dot(front) / WAIST[1]]
    const r = Math.hypot(x, y)
    if (height < 0 || height > 0.75 || r >= 1) continue
    const away = out.clone().multiplyScalar(x / WAIST[0]).addScaledVector(front, y / WAIST[1]).normalize()
      .addScaledVector(front, 0.8).addScaledVector(out, 0.5).normalize()
    // How far along that way the edge of the shirt is.
    const [dx, dy] = [away.dot(out) / WAIST[0], away.dot(front) / WAIST[1]]
    const [a, b, c] = [dx * dx + dy * dy, x * dx + y * dy, r * r - 1]
    fit.plane(at, d.joint.map((v, i) => i === 0 ? v.clone().lerp(d.hand, share) : v.clone().multiplyScalar(1 - share)),
      away, (Math.sqrt(b * b - a * c) - b) / a, w(0.01))
  }
}

// Relative tolerances for pose, speed and acceleration. Positions
// are metres, angles radians, timing in 60 Hz frame intervals.
const posture = [0.5, 0.7, 0.36, 0.3, 0.8, 0.44]
const stride = [1, 0.24, 0.27, 0.26, 0.36, 0.33]
const accel = [0.4, 0.122, 0.131, 0.106, 0.138, 0.164]
const margin = [0, 0.065, 0.062, 0.054, 0.046, 0.069]
const w = (v) => 1 / (v * v)

// How far the bottom hand is turned round the handle from the top hand. His
// hands do not turn on the bat before he hits the ball.
const KNUCKLES = 27 * deg
const HELD = w(0.05)

// How far below that line his top elbow hangs at the end of a swing, in metres.
const HANG = 0.05

// Where his elbow is on the circle that his shoulder and his wrist leave it, with
// his upper arm at this slope: on the outside of his body.
const ELBOW = w(0.06)
function elbowFor(cap, wrist, slope, out, stature) {
  const [upper, fore] = [0.315 * stature, 0.272 * stature]
  const line = wrist.clone().sub(cap)
  const reach = Math.min(line.length(), (upper + fore) * 0.995)
  line.normalize()
  const along = (upper * upper - fore * fore + reach * reach) / (2 * reach)
  const radius = Math.sqrt(Math.max(0, upper * upper - along * along))
  const rise = new V(0, 0, 1).projectOnPlane(line)
  const steep = rise.length()
  if (steep < 1e-3 || radius < 1e-3) return cap.clone().addScaledVector(line, along)
  rise.divideScalar(steep)
  const side = cross(line, rise)
  if (side.dot(out) < 0) side.negate()
  const c = clamp((upper * Math.sin(slope) - along * line.z) / (radius * steep), -0.98, 0.98)
  return cap.clone().addScaledVector(line, along).addScaledVector(rise, radius * c)
    .addScaledVector(side, radius * Math.sqrt(1 - c * c))
}

function plan(keys, i, stature, together) {
  const side = i ? 1 : -1
  const rows = keys.map(([t, s], j) => {
    const arm = s.arms[i]
    const cap = shoulderCap(s, arm)
    const { dt, bunt } = arm
    const cue = bunt ? buntCue(bunt.square, bunt.up, i) : armCue(dt, side)
    const keep = bunt ? 0 : i ? ease(dt, 0.164, 0.258) : ease(dt, -0.18, -0.08) * (1 - ease(dt, -0.01, 0.067))
    cue[0] += arm.rolled
    if (together) cue[0] = lerp(together.angle[j], cue[0], ease(dt, 0.035, 0.09))
    const head = s.neck.clone().addScaledVector(s.neck.clone().sub(s.pelvis).normalize(), 0.106)
    head.z += 0.09
    return {
      t,
      arm,
      cap,
      cue,
      head,
      x: together ? together.from[j].slice() : cue.slice(),
      hold: together ? HELD * (1 - ease(dt, 0.035, 0.09)) : 0,
      keep,
      slope: (bunt ? lerp(slopes[0][i + 1], BUNT_SLOPES[i], bunt.square) : curve(dt, slopes)[i]) * deg,
      firm: bunt ? 1 : 1 - 0.9 * ease(dt, 0.01, 0.04) * (1 - ease(dt, 0.1, 0.18)),
      hang: i || bunt ? 0 : ease(dt, 0.1, 0.2),
      neck: s.neck,
      out: across(s.chest).multiplyScalar(side),
      ribs: s.neck.clone().lerp(s.pelvis, 0.39),
      pelvis: s.pelvis,
      spine: s.neck.clone().sub(s.pelvis).normalize(),
      trunk: s.neck.distanceTo(s.pelvis),
      front: forward(s.chest),
    }
  })
  const fit = corrections(keys.length, 6)
  // Damped Gauss–Newton. Increase the cost of approaching a stop
  // in stages, then project each knot into the permitted interval.
  // Linear interpolation also stays inside those bounds.
  const iterations = 14
  for (let k = 0; k < iterations; k++) {
    const soft = k < 3 ? 0.38 : k < 7 ? 3 : 30
    fit.clear()
    for (let j = 0; j < rows.length; j++) {
      const at = j * 6
      const row = rows[j],
        last = rows[j - 1]
      const { arm, cap, cue, x, t } = row
      const p = chain(arm, side, stature, x)
      const d = derivatives(p, arm, side, stature)
      for (let m = 0; m < 6; m++) {
        const dx = cue[m] - x[m]
        fit.target(at + m, dx, w(posture[m]) + (m ? 0 : row.hold))
        fit.target(at + m, 0, 12)
        const limit = clamp(x[m], min[m], max[m])
        if (x[m] !== limit) fit.target(at + m, limit - x[m], soft * w(margin[m]))
        if (j) {
          const v = x[m] - last.x[m]
          const delta = (t - last.t) * 60
          const acc = j > 1 ? v - last.x[m] + rows[j - 2].x[m] : 0
          fit.path(at + m, v, acc, w(stride[m] * delta), j > 1 ? w(accel[m] * delta * delta) : 0)
          if (m === 0 && Math.abs(v) > 0.9) fit.path(at, v - clamp(v, -0.9, 0.9), 0, w(0.052), 0)
        }
      }
      const error = cap.clone().sub(p.cap)
      fit.point(at, d.cap, error, w(0.007))
      obstacles(fit, at, p, d, row)
      // Also regularize the shoulder offset and the three arm axes
      // during the fast crossing, when a stationary wrist can hide a
      // sudden flip of the entire elbow plane.
      row.d = d
      row.p = p
      row.error = error
      if (j && t > 0) {
        const speed = error.clone().sub(last.error)
        fit.change(at, d.cap, last.d.cap, speed, w(0.034))
        if (j > 1 && last.t > 0)
          fit.change(
            at,
            d.cap,
            last.d.cap,
            speed
              .clone()
              .sub(last.error)
              .add(rows[j - 2].error),
            w(0.022),
            rows[j - 2].d.cap,
          )
        for (const key of ['upper', 'normal', 'fore']) {
          const vel = last.p[key].clone().sub(p[key])
          fit.change(at, d[key], last.d[key], vel, w(0.39))
          if (vel.length() > 0.5)
            fit.change(at, d[key], last.d[key], vel.clone().setLength(vel.length() - 0.5), w(0.086))
        }
      }
      // As the bat comes round, his top arm lies across his chest with the elbow
      // hanging below the line from the shoulder to the hand. With the elbow
      // up over that line the shoulder would be rolled in by half a turn.
      if (row.hang) {
        const line = p.wrist.clone().sub(p.cap).normalize()
        const down = new V(0, 0, -1).addScaledVector(line, line.z).normalize()
        const drop = p.elbow.clone().sub(p.cap).dot(down)
        if (drop < HANG) fit.plane(at, d.joint, down, HANG - drop, row.hang * w(0.0095))
      }
      fit.point(at, d.joint, elbowFor(cap, p.wrist, row.slope, row.out, stature).sub(p.elbow), ELBOW * row.firm)
    }
    const dx = fit.solve()
    for (let j = 0; j < rows.length; j++) {
      const x = rows[j].x
      for (let m = 0; m < 6; m++) {
        x[m] += clamp(0.63 * dx[6 * j + m], -0.216, 0.216)
        if (k === iterations - 1) x[m] = clamp(x[m], min[m], max[m])
      }
    }
  }
  return rows.map((r) => r.x)
}

// Cache by immutable replay track, never by the last displayed time.
// The idle waggle needs only 15 samples/s. The transition through
// impact uses 60. Evaluate the original bat at the exact display time.
const plans = new WeakMap()
const plansBack = new WeakMap()
// With both feet planted after the return, a full load can pull the
// shoulder out of reach. Keep the idle rock within this much setup (s).
export const RESET_ROCK_S = 0.4

// `back` is a hitter who brings the bat back to his stance: the same bat with
// other steps under it, so it has a plan of its own. `until` is when he lets
// the bat go: after a pitch he took he can stand up with it first.
export function battingArms(track, mirror, timing, t, arms, stature, pose, batYaw = 0, back = false, until = timing.finish) {
  const angles = curve(t, armPlan(plans, track, mirror, timing, stature, (at) => pose(at, false), -2.4, until))
  if (back) {
    // Plan the idle rock too, so the wrists follow the bat past zero.
    const home = curve(t, armPlan(plansBack, track, mirror, timing, stature, (at) => pose(at, true), -RESET_ROCK_S, timing.finish))
    const u = ease(timing.finish - t, 0, 0.1)
    for (const i of angles.keys()) angles[i] = lerp(angles[i], home[i], u)
  }
  const radial = turnedReference(track, mirror, arms[0].grip, t, batYaw)
  for (const [i, arm] of arms.entries()) {
    arm.radial = radial
    arm.cue = angles.slice(6 * i, 6 * (i + 1))
    arm.slide = timing.take ? 0 : timing.bunt ? i * squared(timing, t) : (i ? settles : slides)(Math.min(t, timing.finish) - timing.contact)
  }
}
function armPlan(plans, track, mirror, timing, stature, pose, from, until) {
  if (!plans.has(track)) {
    const keys = []
    const turns = timing.take ? null : handleTurns(track, mirror, timing)
    function sample(t) {
      const s = pose(t)
      const radial = turnedReference(track, mirror, s.arms[0].grip, t, s.batYaw)
      for (const arm of s.arms) {
        arm.radial = radial
        arm.dt = Math.min(t, timing.finish) - timing.contact
        arm.rolled = turns && !timing.bunt ? rolled(turns, arm.dt) : 0
        if (timing.bunt) arm.bunt = { square: squared(timing, t), up: turns[0] }
        arm.slide = timing.bunt ? (arm === s.arms[0] ? 0 : arm.bunt.square) : turns ? (arm === s.arms[0] ? slides : settles)(arm.dt) : 0
      }
      keys.push([t, s])
    }
    for (let t = from; t < -0.01; t += timing.bunt && t > timing.launch - 0.1 ? 1 / 30 : 1 / 15) sample(t)
    const count = Math.max(1, Math.ceil(until * 60))
    for (let j = 0; j <= count; j++) sample(until * (j / count))
    const free = [0, 1].map((i) => plan(keys, i, stature))
    const apart = timing.bunt // One hand far up the bat: each turns on it as it must.
    const angle = apart ? null : keys.map(([, s]) => (armCue(s.arms[0].dt, -1)[0] + armCue(s.arms[1].dt, 1)[0] - KNUCKLES) / 2 + s.arms[0].rolled)
    const [a, b] = apart ? free : free.map((from, i) => plan(keys, i, stature, { from, angle: angle.map((x) => x + i * KNUCKLES) }))
    plans.set(
      track,
      keys.map(([t], i) => [t, ...a[i], ...b[i]]),
    )
  }
  return plans.get(track)
}
const up = new V(0, 0, 1)
const rotation = (axis, pole) => new Quaternion().setFromRotationMatrix(basis(axis, pole))

// On release interpolate the shoulder rotation through a low elbow
// pole in chest space. Interpolating the two wrist positions directly
// would pull the arm through the body on the first stride.
export function swingArm(p, arm, cap, side, stature) {
  const start = arm.finishGrip ?? arm
  const a = gripChain(start, side, stature)
  if (arm.grip) {
    cap.copy(a.cap)
    arm.elbow = a.elbow
    arm.palm = a.palm
    arm.wrist = a.wrist
    return
  }
  const { finishTurn, finishNeck, running, release: u } = arm
  const target = shoulderCap(p, running)
  solveArm(running, target, side, stature)
  const from = a.cap.clone().sub(finishNeck).applyAxisAngle(up, finishTurn).add(p.neck)
  cap.copy(from).lerp(target, u)
  const upper = running.elbow.clone().sub(target)
  const fore = running.wrist.clone().sub(running.elbow)
  const shoulder = rotation(a.upper, a.fore).premultiply(
    new Quaternion().setFromAxisAngle(up, finishTurn),
  )
  const out = across(p.chest).multiplyScalar(side)
  const forwardHand = forward(p.chest)
  const pivot = rotation(
    out
      .clone()
      .multiplyScalar(0.57)
      .addScaledVector(forwardHand, side < 0 ? 0.73 : -0.11)
      .setZ(-1),
    forwardHand.addScaledVector(out, 0.156).setZ(-0.08),
  )
  const end = rotation(upper, fore)
  if (start.carry) {
    // The bat was already down at his side. The arm goes straight from
    // there into its swing, and the hand turns thumb up on the way.
    const frame = new Matrix4().makeRotationFromQuaternion(shoulder.slerp(end, u))
      .multiply(new Matrix4().makeRotationZ(lerp(a.upper.angleTo(a.fore), upper.angleTo(fore), u)))
    const before = new Matrix4().makeRotationFromQuaternion(rotation(a.upper, a.fore))
      .multiply(new Matrix4().makeRotationZ(a.upper.angleTo(a.fore)))
    const wrist = new Quaternion().setFromRotationMatrix(before.invert().multiply(a.palm))
      .slerp(rotation(upper, fore).multiply(new Quaternion().setFromAxisAngle(up, upper.angleTo(fore))).invert()
        .multiply(new Quaternion().setFromRotationMatrix(running.palm)), u)
    arm.elbow = cap.clone().add(new V(lerp(a.elbow.distanceTo(a.cap), upper.length(), u), 0, 0)
      .applyQuaternion(shoulder))
    arm.wrist = arm.elbow.clone().add(new V(lerp(a.wrist.distanceTo(a.elbow), fore.length(), u), 0, 0)
      .applyMatrix4(frame))
    arm.palm = frame.multiply(new Matrix4().makeRotationFromQuaternion(wrist))
    return
  }
  // The release spring drives both arcs of a spherical quadratic
  // Bézier. Use the same parameter for the cuff and the shoulder.
  const turning = shoulder.slerp(pivot, u).slerp(pivot.slerp(end, u), u)
  const [, roll, flex, dev, bend] = start.cue
  // Fold the free hand back toward the ribs before the first arm pump.
  const runningBend = lerp(bend, upper.angleTo(fore), u)
  const angle = lerp(runningBend, 1.61, side < 0 ? 2.4 * u * (1 - u) : 0)
  const reach = lerp(a.elbow.distanceTo(a.cap), upper.length(), u)
  const length = lerp(a.wrist.distanceTo(a.elbow), fore.length(), u)
  arm.elbow = new V(reach, 0, 0).applyQuaternion(turning).add(cap)
  const frame = new Matrix4()
    .makeRotationFromQuaternion(turning)
    .multiply(new Matrix4().makeRotationZ(angle))
  arm.wrist = new V(length, 0, 0).applyMatrix4(frame).add(arm.elbow)
  const hold = 1 - u
  arm.palm = frame.multiply(
    new Matrix4().makeRotationFromEuler(
      new Euler(hold * side * roll, hold * side * flex, hold * dev, 'XYZ'),
    ),
  )
}
export const armCues = (t) => curve(t, cues)
