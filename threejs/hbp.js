import { Quaternion, Vector3 as V } from 'three'
import { clamp, ease } from './axes.js'
import { BALL_RADIUS } from './ball-trail.js'
import { profile } from './profiles.js'
import { ballAt } from './tracks.js'

const Z_AXIS = new V(0, 0, 1)
const GRAVITY = 9.81
const DIRT_RESTITUTION = 0.44
const BOUNCE_HORIZONTAL_SCALE = 0.62
const ROLL_DECEL = 3.0

function firstMove(track) {
  const [x, y] = track[0][1]
  const i = track.findIndex(([, at]) => at[0] !== x || at[1] !== y)
  return i > 0 ? track[i - 1][0] : null
}

function impactZone(actor, z) {
  const { stature } = profile(actor)
  const frac = clamp(z / stature, 0.05, 1)
  return { frac, zone: frac < 0.45 ? 'low' : frac < 0.72 ? 'mid' : 'high' }
}

// Describe a hit-by-pitch impact for a batter who did not swing.
// Returns null for ordinary pitches, walks, and swings.
export function hbpInfo(play, actor, timing) {
  const pitch = play?.pitch
  if (!timing?.take || (!pitch?.hitBatter && pitch?.call !== 'HitByPitch')) return null
  if (!play.ball?.length || !actor?.track?.length) return null
  const depth = actor.track[0][1][1]
  const hit = play.ball.find(([, p]) => p[1] <= depth) ?? play.ball.at(-1)
  const at = hit[0]
  const z = hit[1][2]
  const { frac, zone } = impactZone(actor, z)
  const went = firstMove(actor.track)
  return { at, z, frac, zone, went }
}

// Detect whether the recording already includes a post-impact deflection,
// bounce, or extended roll after the batter depth instead of continuing the
// unobstructed free-flight pitch straight to the catcher.
function hasRecordedHbpTrack(ball, hitIdx) {
  const hit = ball[hitIdx]
  const last = ball.at(-1)
  if (!hit || !last || hitIdx >= ball.length - 1) return false
  if (last[0] > hit[0] + 0.2) return true
  const hv = hit[2]
  if (!hv) return false
  const hitSpeed = Math.hypot(hv[0], hv[1], hv[2])
  if (hitSpeed <= 1e-6) return false
  let prevVz = hv[2]
  for (let i = hitIdx + 1; i < ball.length; i++) {
    const v = ball[i][2]
    if (!v) continue
    const speed = Math.hypot(v[0], v[1], v[2])
    if (speed <= 1e-6) return true
    const dot = (v[0] * hv[0] + v[1] * hv[1] + v[2] * hv[2]) / (speed * hitSpeed)
    if (speed < hitSpeed * 0.65 || dot < 0.85 || (prevVz < -0.5 && v[2] > 0.2)) return true
    prevVz = v[2]
  }
  return false
}

// A ball coming off a body: up to three hops on the dirt, then a roll.
export function looseBall(origin, [vx, vy, vz], at) {
  const arcs = []
  let t = at
  let x = origin.x
  let y = origin.y
  let z = origin.z
  for (let bounce = 0; bounce < 3; bounce++) {
    const height = Math.max(0, z - BALL_RADIUS)
    const dt = (vz + Math.sqrt(Math.max(0, vz * vz + 2 * GRAVITY * height))) / GRAVITY
    arcs.push({ t0: t, t1: t + dt, x, y, z, vx, vy, vz })
    t += dt
    x += vx * dt
    y += vy * dt
    z = BALL_RADIUS
    const impactVz = vz - GRAVITY * dt
    vz = -impactVz * DIRT_RESTITUTION
    vx *= BOUNCE_HORIZONTAL_SCALE
    vy *= BOUNCE_HORIZONTAL_SCALE
    if (vz < 0.35) break
  }

  const speed = Math.hypot(vx, vy)
  const rollDur = speed > 1e-4 ? speed / ROLL_DECEL : 0
  const dirX = speed > 1e-4 ? vx / speed : 0
  const dirY = speed > 1e-4 ? vy / speed : 0
  const roll = { t0: t, t1: t + rollDur, x, y, speed, dirX, dirY }
  const restDist = 0.5 * speed * rollDur
  const rest = new V(x + dirX * restDist, y + dirY * restDist, BALL_RADIUS)
  return { at, origin, arcs, roll, rest }
}

// Build a pure, seek-safe post-impact ball plan for a hit batter.
// Returns `{ recorded: true, at, end }` when the replay already contains a
// post-impact path, or a ballistic glance/drop + bounce + roll plan otherwise.
// Returns null for non-HBP plays and contradictory HBP-steal exports.
export function hbpBallPlan(play, actor, ballEnd = Infinity) {
  const pitch = play?.pitch
  if (!pitch?.hitBatter && pitch?.call !== 'HitByPitch') return null
  if (play.catches?.[0]?.throwAt != null) return null
  const ball = play.ball
  if (!ball?.length || !actor?.track?.length) return null

  const depth = actor.track[0][1][1]
  const foundIdx = ball.findIndex(([, p]) => p[1] <= depth)
  const hitIdx = foundIdx >= 0 ? foundIdx : ball.length - 1
  const hit = ball[hitIdx]
  if (hasRecordedHbpTrack(ball, hitIdx)) {
    return { recorded: true, at: hit[0], end: ball.at(-1)[0] }
  }

  const at = Math.min(hit[0], ballEnd)
  const origin = ballAt(ball, at)
  origin.z = Math.max(origin.z, BALL_RADIUS)
  const { zone } = impactZone(actor, origin.z)
  const boxSide = Math.sign(actor.track[0][1][0]) || 1
  const hv = hit[2]
  const inSpeed = hv ? Math.hypot(hv[0], hv[1], hv[2]) : 36
  const speedScale = clamp((Number.isFinite(inSpeed) && inSpeed > 1 ? inSpeed : 36) / 36, 0.7, 1.2)

  // Low strikes drop almost straight off the foot/shin; mid and high glance
  // back toward the plate side so the ball immediately clears the recoiling body.
  const baseVel =
    zone === 'low'
      ? [-boxSide * 1.1, -2.0, -0.8]
      : zone === 'mid'
        ? [-boxSide * 1.6, -2.8, 0.7]
        : [-boxSide * 2.1, -3.4, 1.3]
  const vx = baseVel[0] * speedScale
  const vy = baseVel[1] * speedScale
  const vz = baseVel[2] * speedScale

  return { recorded: false, zone, ...looseBall(origin, [vx, vy, vz], at) }
}

// Sample a synthesized deflection plan at replay time `t`.
export function hbpBallAt(plan, t) {
  if (!plan || plan.recorded) return null
  if (t <= plan.at) return plan.origin.clone()
  for (const arc of plan.arcs) {
    if (t <= arc.t1) {
      const dt = t - arc.t0
      return new V(
        arc.x + arc.vx * dt,
        arc.y + arc.vy * dt,
        Math.max(BALL_RADIUS, arc.z + arc.vz * dt - 0.5 * GRAVITY * dt * dt),
      )
    }
  }
  const { roll } = plan
  if (t < roll.t1) {
    const dt = t - roll.t0
    const dist = roll.speed * dt - 0.5 * ROLL_DECEL * dt * dt
    return new V(roll.x + roll.dirX * dist, roll.y + roll.dirY * dist, BALL_RADIUS)
  }
  return plan.rest.clone()
}

// Smooth flinch (evade) and post-impact recoil/glance (wince) weights.
// Both fade back to zero by `went` so the jog to first starts upright.
export function hbpMotion(info, t) {
  if (!info) return null
  const { at, zone, went } = info
  const end = went != null ? Math.max(at + 0.35, went) : at + 0.75
  const holdEnd = Math.max(at + 0.14, Math.min(at + 0.28, end - 0.18))
  const decay = 1 - ease(t, holdEnd, end)
  const evade = ease(t, at - 0.16, at + 0.10) * decay
  const wince = ease(t, at - 0.02, at + 0.11) * decay
  if (evade <= 1e-6 && wince <= 1e-6) return null

  // In local batter space (+X is the box, -X is the plate, +Y is the pitcher),
  // negative yaw turns the batter's back toward the incoming pitch.
  let pelvisX = 0.09 * evade
  let pelvisY = -0.04 * evade
  let pelvisZ = -0.04 * evade
  let neckX = 0.07 * evade
  let neckY = -0.03 * evade
  let neckZ = -0.03 * evade
  let hipYaw = -0.24 * evade
  let chestYaw = -0.68 * evade
  let headYaw = -0.55 * (evade - wince) - 0.35 * wince
  let look = -0.28 * wince

  if (zone === 'low') {
    pelvisZ = -0.065 * evade
    neckX = 0.03 * evade - 0.05 * wince
    neckY = 0.02 * evade + 0.03 * wince
    neckZ = -0.06 * wince
    look = -0.62 * wince
  } else if (zone === 'high') {
    pelvisX = 0.11 * evade
    pelvisZ = -0.09 * evade
    neckX = 0.13 * evade
    neckZ = -0.07 * evade
    headYaw = -0.7 * evade
    look = -0.15 * wince
  }

  return {
    evade,
    wince,
    pelvisShift: new V(pelvisX, pelvisY, pelvisZ),
    neckShift: new V(neckX, neckY, neckZ),
    hipYaw,
    chestYaw,
    headYaw,
    look,
    // Keep the bat riding smoothly with the turning shoulders while both hands grip it.
    batYaw: chestYaw * 0.72,
    batShift: new V(pelvisX + (neckX - pelvisX) * 0.5, pelvisY + (neckY - pelvisY) * 0.5, pelvisZ + (neckZ - pelvisZ) * 0.5),
  }
}

// Transform a held bat pose (in world coordinates) to match the batter's HBP recoil.
// `pivot` is the actor's base world X/Y standing point.
export function applyHbpBat(bat, motion, actor, mirror) {
  if (!bat || !motion) return bat
  const [x0, y0] = actor.track[0][1]
  // Mirror local X shift and negate yaw when converting local (+X batter) to world.
  const worldYaw = -mirror * motion.batYaw
  const q = new Quaternion().setFromAxisAngle(Z_AXIS, worldYaw)
  const pivot = new V(x0, y0, 0)
  const position = bat.position.clone().sub(pivot).applyQuaternion(q).add(pivot)
  position.x += mirror * motion.batShift.x
  position.y += motion.batShift.y
  position.z += motion.batShift.z
  return {
    position,
    rotation: q.multiply(bat.rotation.clone()),
  }
}
