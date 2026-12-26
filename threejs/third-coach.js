import { Vector3 as V } from 'three'
import { angle, clamp, ease, joint, lerp, point } from './motion.js'
import { HIP_HALF, legTarget } from './legs.js'
import { between, gazeAt, neckTurn } from './crew-look.js'
import { turningPoint } from './dugouts.js'
import { poseAt } from './tracks.js'
import { profile } from './profiles.js'

// Reserve non-roster slots on the batting side. Keep coaches out of the
// recorded actor list, the base occupancy and the lead runner camera.
export function thirdCoach(play) {
  return { id: (play.batter & 256) | 64, fielding: false, coach: true, coachBase: 3 }
}

export function firstCoach(play) {
  return { id: (play.batter & 256) | 65, fielding: false, coach: true, coachBase: 1 }
}

export function coachBox(base) {
  // Fifteen feet foul, two metres down the line toward home.
  const d = (base - 2) / Math.SQRT2
  const foul = 4.572 / Math.SQRT2
  return new V(-d - foul, d - foul, 0)
}

export function firstCoachBox(base) {
  // Mirror of the third-base coach's box on the first-base side.
  const d = (base - 2) / Math.SQRT2
  const foul = 4.572 / Math.SQRT2
  return new V(d + foul, d - foul, 0)
}

// A later look supersedes the previous sign, including on a reverse seek.
// Never infer advice from the runner's path or the result of the play.
export function signAt(play, t) {
  const sign = play.homeDecisions?.findLast((s) => s.at <= t)
  return sign && t - sign.at < 1.4 ? sign : null
}

// The first-base coach's sign to a batter on his way to first: both arms up to
// round the bag, an arm in circles to go for second. It stays up until the
// batter is at the bag, or for `HOLD_S` if he never gets there.
const HOLD_S = 1.4
const firstSignEnd = (sign) => sign.choice?.at ?? sign.at + HOLD_S

// What to say of it at `t`. The batter's own choice stays a secret until he makes it.
export function firstSignText(play, t) {
  const sign = play.firstSign
  if (!sign || t < sign.at || t >= firstSignEnd(sign) + (sign.choice ? HOLD_S : 0)) return null
  const said = `Coach: ${sign.go ? 'go for second' : 'round first'}`
  if (!sign.choice || t < sign.choice.at) return said
  return `${said} · Runner ${sign.choice.go ? 'goes on' : 'stays at first'}`
}

// Both coaches stand square to the mound, with home on one side of them and
// second base on the other.
export const coachFacing = (box) => angle(new V(0, 18.44, 0).sub(box))

// Repeating a sign one tick later keeps the hands up. Each look still has its
// own response in the replay and can change the caption. A different sign
// rises over the last one, so his arms swing from one to the other.
function gestures(play, t, third) {
  if (!third) {
    const s = play.firstSign
    const end = s && firstSignEnd(s)
    if (!s || t <= s.at || t >= end + 0.3) return []
    return [{ go: s.go, runner: s.runner, from: s.at, weight: ease(t, s.at, s.at + 0.17) * (1 - ease(t, end, end + 0.3)) }]
  }
  const out = []
  for (const s of play.homeDecisions ?? []) {
    if (s.at > t) break
    const last = out.at(-1)
    if (last && last.go === s.go && last.runner === s.runner && s.at - last.until <= 1.1) last.until = s.at
    else out.push({ go: s.go, runner: s.runner, from: s.at, until: s.at })
  }
  return out.map((g) => ({ ...g, weight: ease(t, g.from, g.from + 0.17) * (1 - ease(t, g.until + 1.1, g.until + 1.4)) }))
    .filter((g) => g.weight > 0)
}

// When a coach claps: his club got a hit or a run and a runner has reached the
// coach's own base, or the batter walked, was hit or homered. It says nothing
// before the play has shown it, and gives no advice to a runner.
const applause = new WeakMap()
export function clapsAt(play, coachBase, base, events = [], signals = []) {
  const key = [coachBase, base, events.length, signals.length].join()
  const known = applause.get(play)
  if (known?.has(key)) return known.get(key)
  const moment = turningPoint(play, (play.batter >> 8) & 1, events, signals)
  let at = null
  if (moment && moment.kind !== 'deflate') {
    const free = /\bhome run\b/i.test(play.summary ?? '') || !moment.isHit && play.pitch?.call !== 'InPlay'
    const d = base / Math.SQRT2
    const bag = new V(coachBase === 1 ? d : -d, d, 0)
    const reached = free ? 0 : Math.min(...play.actors.filter((a) => !a.fielding).map((a) => {
      const away = a.track.findIndex(([, [x, y]]) => Math.hypot(x - bag.x, y - bag.y) > 6)
      return a.track.find(([, [x, y]], i) => away >= 0 && i > away && Math.hypot(x - bag.x, y - bag.y) < 1.2)?.[0] ?? Infinity
    }))
    if (Number.isFinite(reached)) at = Math.max(moment.at, reached) + 0.2
    // The first-base coach puts his hands down from a sign first: a fly he sent the batter
    // to second on can be a home run while his arm still winds.
    if (at != null && coachBase === 1 && play.firstSign) at = Math.max(at, firstSignEnd(play.firstSign) + 0.1)
  }
  if (known) known.set(key, at)
  else applause.set(play, new Map([[key, at]]))
  return at
}

const CLAP_S = 2.2 // estimate
const LOOK_S = 0.36 // estimate

export function coachPose(play, actor, t, base, events = [], signals = []) {
  const third = actor.coachBase === 3
  const spot = third ? coachBox(base) : firstCoachBox(base)
  const { stature, build } = profile(actor)
  const hips = coachFacing(spot)
  const signs = gestures(play, t, third)
  const signing = signs.reduce((w, s) => Math.max(w, s.weight), 0)
  // Hands on his knees for the pitch, then up to watch the play.
  const set = ease(t, -0.35, -0.05) * (1 - ease(t, 0.55, 0.9)) * (1 - signing)
  const start = clapsAt(play, actor.coachBase, base, events, signals)
  const clap = start == null ? 0
    : ease(t, start, start + 0.3) * (1 - ease(t, start + CLAP_S, start + CLAP_S + 0.5)) * (1 - signing)

  const gaze = gazeAt(play, t, spot, new V(0, 0.3, 0.9))
  let turned = between(hips, neckTurn(hips, gaze.heading, 1.35))
  for (const s of signs) {
    const runner = play.actors.find((a) => a.id === s.runner)
    if (!runner) continue
    const heading = angle(poseAt(runner.track, t).position.sub(spot))
    // His head takes longer than his arms: the next man can be on his other side.
    turned = lerp(turned, between(hips, neckTurn(hips, heading, 1.35)), s.weight * ease(t, s.from, s.from + LOOK_S))
  }
  const head = hips + turned
  const chest = hips + 0.55 * turned
  const pelvis = point(spot, hips, 0, 0, 0.907 * stature - 0.06 * stature * set - 0.05 * signing)
  const neck = point(pelvis, chest, 0, 0.07 + 0.1 * set + 0.09 * signing, (0.496 - 0.02 * set) * stature)
  const far = Math.max(1.5, Math.hypot(gaze.point.x - spot.x, gaze.point.y - spot.y))
  const look = clamp(Math.atan2(gaze.point.z - neck.z - 0.16, far), -0.35, 0.45) * (1 - signing)
  const legs = [-1, 1].map((side) => legTarget(
    point(pelvis, hips, side * HIP_HALF * build, 0, 0),
    point(spot, hips, side * lerp(0.23, 0.27, Math.max(set, signing)), side * 0.05, 0.092),
    hips + side * 0.22, 0, hips, 0.443 * stature, side * 0.13,
  ))
  const beat = 0.5 + 0.5 * Math.sin((t - (start ?? 0)) * 13)
  const arms = [-1, 1].map((side) => {
    const shoulder = point(neck, chest, side * 0.214 * build, 0, -0.047)
    const aim = (x, y, z) => point(shoulder, chest, side * x, y, z)
    const knee = legs[side < 0 ? 0 : 1].knee
    const hand = aim(0.06, 0.05, -0.56 * stature)
      .lerp(knee.clone().add(new V(0, 0, 0.08)), set)
      .lerp(aim(-0.17 + 0.09 * beat, 0.34, -0.1 * stature), clap)
    // Stop with both hands high. Wind the right arm toward home on a
    // send, pointing down the line with the other hand. At first the arm on
    // the batter's side winds and the other hand points to second.
    for (const s of signs) {
      const phase = (t - s.from) * 8.4
      const target = !s.go ? aim(0.19, 0.3, 0.49)
        : side === (third ? 1 : -1) ? aim(0.25, 0.54 * Math.sin(phase), 0.54 * Math.cos(phase))
          : third ? aim(0.51, 0.32, -0.09)
            : new V(0, Math.SQRT2 * base, 0).sub(spot).setLength(0.61).add(shoulder).setZ(shoulder.z + 0.06)
      hand.lerp(target, s.weight)
    }
    // Elbows hang by his sides, and go out only for a sign or his knees.
    const pole = point(new V(), chest, side * 0.25, -0.75, -0.65)
      .lerp(point(new V(), chest, side * 0.95, -0.31, -0.66), Math.max(set, signing)).normalize()
    const elbow = joint(shoulder, hand, pole, lerp(0.33, 0.343, signing) * stature)
    return { shoulder, hand, elbow, open: lerp(0.47 + 0.25 * clap, 1, signing), roll: 0.8 * signing + 1.3 * clap }
  })
  return { mirror: 1, hips, hipPitch: 0.14 * set, chest, head, look, pelvis, neck, arms, legs }
}
