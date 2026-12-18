import { ease, joint } from './motion.js'
import { profile } from './profiles.js'
import { poseAt } from './tracks.js'
import { playerPose } from './defense.js'

// Steals have only two ball samples for the exchange, at catch and release.
// Bring the bare hand to the pocket as the catcher gathers the ball.
export function exchangeAt(play, events, t) {
  const catchEvent = events[0]
  if (!play.pitch || play.pitch.contact != null || catchEvent?.throwAt == null) return null
  const { actor, at, throwAt } = catchEvent
  if ((actor.id & 127) !== 2 || t < at || t >= throwAt) return null
  const pose = playerPose(play, actor, t, at, events)
  const glove = pose.arms[pose.gloveArm].hand
  const arm = pose.arms[1 - pose.gloveArm]
  // The fielding pose gathers at chest height about a quarter second
  // after the catch. Leave room for the windup on quicker releases.
  const transfer = at + Math.min(0.25, (throwAt - at) / 2)
  const span = Math.min(0.1, transfer - at)
  const weight = 1 - ease(Math.abs(t - transfer), 0, span)
  if (weight) {
    const pole = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5))
    arm.hand.lerp(glove, weight)
    arm.elbow = joint(arm.shoulder, arm.hand, pole, 0.343 * profile(actor).stature)
  }
  return { actor, pose, ball: t < transfer ? glove : arm.hand }
}

// TagContact supplies the time and runner, but no glove track. Sweep from
// the recorded catch or carry to the near side of the runner. Work relative
// to the holder so a fielder chasing a runner keeps moving during the tag.
export function tagAt(play, events, t, contact) {
  for (const event of events) {
    if (t <= event.at || t >= (event.throwAt ?? Infinity)) continue
    for (const [i, tag] of event.tags.entries()) {
      const previous = event.tags[i - 1]
      const next = event.tags[i + 1]
      const start = Math.max(previous ? (previous.at + tag.at) / 2 : event.at, tag.at - 0.28)
      const end = next ? (next.at + tag.at) / 2 : event.throwAt ?? Infinity
      const hold = end === Infinity && tag.at >= play.ball.at(-1)[0]
      const weight = ease(t, start, tag.at) *
        (hold ? 1 : 1 - ease(t, tag.at, Math.min(end, tag.at + 0.29)))
      if (!weight) continue
      const runner = play.actors.find((a) => a.id === tag.runner)
      const { actor } = event
      const offset = poseAt(runner.track, tag.at).position.sub(poseAt(actor.track, tag.at).position)
      offset.setLength(Math.max(0, offset.length() - 0.17))
      const point = poseAt(actor.track, t).position.add(offset).setZ(event.terminal ? 0.52 : 0.9)
      const pose = playerPose(play, actor, t, contact, events)
      reach(pose, actor, point, weight)
      return { actor, pose, ball: pose.arms[pose.gloveArm].hand }
    }
  }
  return null
}

// The glove model places the pocket at the hand. Lean with the reach,
// then solve the elbow again with the same arm length as the catch.
function reach(pose, actor, point, weight) {
  const arm = pose.arms[pose.gloveArm]
  const length = 0.343 * profile(actor).stature
  const pole = arm.elbow.clone().sub(arm.shoulder.clone().lerp(arm.hand, 0.5)).normalize()
  arm.hand.lerp(point, weight)
  const reach = arm.hand.clone().sub(arm.shoulder)
  const lean = reach.setLength(Math.max(0, reach.length() - 2 * length))
  pose.neck.add(lean)
  arm.shoulder.add(lean)
  const other = pose.arms[1 - pose.gloveArm]
  other.shoulder.add(lean)
  other.hand.add(lean)
  other.elbow.add(lean)
  arm.elbow = joint(arm.shoulder, arm.hand, pole, length)
  pose.glove.close = Math.max(pose.glove.close, weight)
}
