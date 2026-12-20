import { Vector3 as V } from 'three'
import { angle, ease, joint, point, turn } from './motion.js'
import { legTarget } from './legs.js'
import { poseAt } from './tracks.js'
import { profile } from './profiles.js'

// Reserve a non-roster slot on the batting side. Keep him out of the
// recorded actor list, the base occupancy and the lead runner camera.
export function thirdCoach(play) {
  return { id: (play.batter & 256) | 64, fielding: false, coach: true }
}

export function coachBox(base) {
  // Fifteen feet foul, two metres down the line toward home.
  const d = (base - 2) / Math.SQRT2
  const foul = 4.572 / Math.SQRT2
  return new V(-d - foul, d - foul, 0)
}

// A later look supersedes the previous sign, including on a reverse seek.
// Never infer advice from the runner's path or the result of the play.
export function signAt(play, t) {
  const sign = play.homeDecisions?.findLast((s) => s.at <= t)
  return sign && t - sign.at < 1.4 ? sign : null
}

// Repeating a sign one tick later keeps the hands up. Each look still
// has its own response in the replay and can change the caption.
export function gestureStart(play, sign) {
  const signs = play.homeDecisions
  let i = signs.indexOf(sign)
  while (i > 0 && signs[i - 1].go === sign.go && signs[i - 1].runner === sign.runner &&
      signs[i].at - signs[i - 1].at <= 1.1) i--
  return signs[i].at
}

export function coachPose(play, actor, t, base) {
  const sign = signAt(play, t)
  const runner = sign && play.actors.find((a) => a.id === sign.runner)
  const elapsed = sign ? t - gestureStart(play, sign) : 0
  const weight = runner ? ease(elapsed, 0, 0.17) * (1 - ease(t - sign.at, 1.1, 1.4)) : 0
  const spot = coachBox(base)
  const { stature, build } = profile(actor)
  const hips = 2.24
  const watch = runner ? angle(poseAt(runner.track, t).position.sub(spot)) : hips
  const head = turn(hips, watch, weight)
  const chest = turn(hips, head, 0.55)
  const pelvis = point(spot, hips, 0, 0, 0.907 * stature - 0.05 * weight)
  const neck = point(pelvis, chest, 0, 0.082 + 0.084 * weight, 0.496 * stature)
  const legs = [-1, 1].map((side) => legTarget(
    point(pelvis, hips, side * 0.104 * build, 0, 0),
    point(spot, hips, side * 0.274, side * 0.103, 0.092),
    hips + side * 0.23, 0, hips, 0.443 * stature, side * 0.13,
  ))
  const arms = [-1, 1].map((side) => {
    const shoulder = point(neck, chest, side * 0.214 * build, 0, -0.047)
    const aim = (x, y, z) => point(shoulder, chest, side * x, y, z)
    const hand = aim(0.098, 0.18, -0.57)
    // Stop with both hands high. Wind the right arm toward home on a
    // send, pointing down the line with the other hand.
    const phase = elapsed * 8.4
    const target = !sign?.go ? aim(0.19, 0.3, 0.49)
      : side > 0 ? aim(0.25, 0.54 * Math.sin(phase), 0.54 * Math.cos(phase))
        : aim(0.51, 0.32, -0.09)
    hand.lerp(target, weight)
    const pole = point(new V(), chest, side, -0.3, -0.74)
    const elbow = joint(shoulder, hand, pole, 0.343 * stature)
    return { shoulder, hand, elbow, open: 0.48 + 0.52 * weight, roll: 0.8 * weight }
  })
  return { mirror: 1, hips, chest, head, look: 0, pelvis, neck, arms, legs }
}
