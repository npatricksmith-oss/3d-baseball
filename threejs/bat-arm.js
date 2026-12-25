import { curve } from './kinetics.js'
import { Euler, Matrix4, Quaternion, Vector3 as V } from 'three'
import { across, basis, clamp, ease, forward, lerp } from './axes.js'
import { corrections } from './pose-fit.js'
import { solveArm, shoulderCap } from './arms.js'
import { batDepth, batReach, batSlant } from './grips.js'
import { interval } from './tracks.js'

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
  [-0.46, -19, 75, -18, 6, 133, 66, 31, -16, 15, 85],
  [-0.24, -11, 67, -21, 10, 139, 84, 23, -10, 21, 85],
  [-0.18, -5, 63, 0, 17, 135, 88, 20, -4, 32, 68],
  [-0.14, 3, 61, 6, 21, 128, 96, 25, 0, 35, 59],
  [-0.09, 26, 76, 9, 35, 123, 118, 47, -1, -2, 69],
  [-0.042, 67, 97, 3, 33, 104, 159, 84, -12, -34, 81],
  [0.006, 112, 100, -16, -8, 63, 202, 101, -20, -41, 54],
  [0.056, 154, 101, -18, -40, 75, 249, 82, -53, -4, 71],
  [0.105, 171, 100, -30, -39, 78, 277, 67, -67, 1, 132],
  [0.154, 179, 96, -10, -40, 64, 287, 54, -60, -1, 138],
  [0.204, 193, 86, 5, -40, 53, 293, 51, -45, 8, 135],
  [0.253, 208, 65, 14, -39, 42, 301, 55, -31, 19, 130],
  [0.303, 218, 48, 20, -39, 38, 314, 61, -17, 25, 121],
  [0.336, 227, 42, 21, -39, 36, 321, 68, -9, 23, 116],
]
const deg = Math.PI / 180
const min = [-Infinity, -106 * deg, -68 * deg, -46 * deg, 10 * deg, -0.32]
const max = [Infinity, 106 * deg, 68 * deg, 42 * deg, 146 * deg, 0.57]
function armCue(t, side) {
  const offset = side > 0 ? 5 : 0
  const x = curve(t, cues).slice(offset, offset + 5).map(angle => angle * deg)
  x.push(0)
  return x
}

const cross = (v, w) => new V().crossVectors(v, w)
// Start at the recorded grip, then work backwards to the shoulder.
// The sixth variable adds a few cm of reach, shared by both segments.
// The forearm frame is the same one used by solveArm for free hands.
function chain(arm, side, stature, x) {
  const { hand, grip, radial } = arm
  const [angle, roll, flex, deviation, bend, stretch] = x
  const base = radial.clone().applyAxisAngle(grip, angle)
  const z = cross(base, grip).normalize()
  const axis = base.applyAxisAngle(z, batSlant)
  const y = cross(z, axis)
  const wrist = hand
    .clone()
    .addScaledVector(axis, -batReach)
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
      away, (Math.sqrt(b * b - a * c) - b) / a, w(0.017))
  }
}

// Relative tolerances for pose, speed and acceleration. Positions
// are metres, angles radians, timing in 60 Hz frame intervals.
const posture = [0.44, 0.58, 0.61, 0.44, 0.53, 0.44]
const stride = [0.37, 0.24, 0.27, 0.26, 0.36, 0.33]
const accel = [0.139, 0.122, 0.131, 0.106, 0.138, 0.164]
const margin = [0, 0.065, 0.062, 0.054, 0.046, 0.069]
const w = (v) => 1 / (v * v)

// How far below that line his top elbow hangs at the end of a swing, in metres.
const HANG = 0.05

function plan(keys, i, stature) {
  const side = i ? 1 : -1
  const rows = keys.map(([t, s]) => {
    const arm = s.arms[i]
    const cap = shoulderCap(s, arm)
    const cue = armCue(arm.dt, side)
    const dt = arm.dt
    const keep = i ? ease(dt, 0.164, 0.258) : ease(dt, -0.18, -0.08) * (1 - ease(dt, -0.01, 0.067))
    const guide = i
      ? w(0.071) * ease(dt, 0.141, 0.249)
      : w(0.064) * ease(dt, -0.23, -0.11) * (1 - ease(dt, -0.006, 0.08))
    if (i) {
      const finish = ease(dt, 0.14, 0.34)
      cue[0] += finish * 0.23
      cue[2] += finish * 0.29
      cue[3] += finish * 0.19
    } else {
      const seat = ease(dt, -0.19, -0.097) * (1 - ease(dt, -0.016, 0.049))
      cue[0] -= 0.17 * seat
      cue[2] -= 0.489 * seat
      cue[3] += 0.2 * seat
    }
    const head = s.neck.clone().addScaledVector(s.neck.clone().sub(s.pelvis).normalize(), 0.106)
    head.z += 0.09
    return {
      t,
      arm,
      cap,
      cue,
      head,
      x: cue.slice(),
      keep,
      guide,
      hang: i ? 0 : ease(dt, 0.1, 0.2),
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
  const iterations = 10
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
        fit.target(at + m, dx, w(posture[m]))
        fit.target(at + m, 0, 12)
        const limit = clamp(x[m], min[m], max[m])
        if (x[m] !== limit) fit.target(at + m, limit - x[m], soft * w(margin[m]))
        if (j) {
          const v = x[m] - last.x[m]
          const delta = (t - last.t) * 60
          const acc = j > 1 ? v - last.x[m] + rows[j - 2].x[m] : 0
          fit.path(at + m, v, acc, w(stride[m] * delta), j > 1 ? w(accel[m] * delta * delta) : 0)
          if (m === 0 && Math.abs(v) > 0.29) fit.path(at, v - clamp(v, -0.29, 0.29), 0, w(0.052), 0)
        }
      }
      const error = cap.clone().sub(p.cap)
      // Late in the swing his hands are far round. The shoulder stays with his body.
      fit.point(at, d.cap, error, w(lerp(0.021, 0.016, ease(arm.dt, 0.1, 0.2))))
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
        if (drop < HANG) fit.plane(at, d.joint, down, HANG - drop, row.hang * w(0.03))
      }
      fit.point(at, d.joint, arm.elbow.clone().sub(p.elbow), w(0.197) + row.guide)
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
// `back` is a hitter who brings the bat back to his stance: the same bat with
// other steps under it, so it has a plan of its own. `until` is when he lets
// the bat go: after a pitch he took he can stand up with it first.
export function battingArms(track, mirror, timing, t, arms, stature, pose, batYaw = 0, back = false, until = timing.finish) {
  const angles = curve(t, armPlan(plans, track, mirror, timing, stature, (at) => pose(at, false), -2.4, until))
  if (back) {
    const home = curve(t, armPlan(plansBack, track, mirror, timing, stature, (at) => pose(at, true), 0, timing.finish))
    const u = ease(timing.finish - t, 0, 0.1)
    for (const i of angles.keys()) angles[i] = lerp(angles[i], home[i], u)
  }
  const radial = turnedReference(track, mirror, arms[0].grip, t, batYaw)
  for (const [i, arm] of arms.entries()) {
    arm.radial = radial
    arm.cue = angles.slice(6 * i, 6 * (i + 1))
  }
}
function armPlan(plans, track, mirror, timing, stature, pose, from, until) {
  if (!plans.has(track)) {
    const keys = []
    function sample(t) {
      const s = pose(t)
      const radial = turnedReference(track, mirror, s.arms[0].grip, t, s.batYaw)
      for (const arm of s.arms) {
        arm.radial = radial
        arm.dt = Math.min(t, timing.finish) - timing.contact
      }
      keys.push([t, s])
    }
    for (let t = from; t < -0.01; t += 1 / 15) sample(t)
    const count = Math.max(1, Math.ceil(until * 60))
    for (let j = 0; j <= count; j++) sample(until * (j / count))
    const a = plan(keys, 0, stature),
      b = plan(keys, 1, stature)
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
      .slerp(new Quaternion(), u)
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
