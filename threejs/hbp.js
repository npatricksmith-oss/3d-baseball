import { Quaternion, Vector3 as V } from 'three'
import { clamp, ease } from './axes.js'
import { profile } from './profiles.js'

const Z_AXIS = new V(0, 0, 1)

function firstMove(track) {
  const [x, y] = track[0][1]
  const i = track.findIndex(([, at]) => at[0] !== x || at[1] !== y)
  return i > 0 ? track[i - 1][0] : null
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
  const { stature } = profile(actor)
  const frac = clamp(z / stature, 0.05, 1)
  const zone = frac < 0.45 ? 'low' : frac < 0.72 ? 'mid' : 'high'
  const went = firstMove(actor.track)
  return { at, z, frac, zone, went }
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
