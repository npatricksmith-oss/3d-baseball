import { Vector3 as V } from 'three'
import { segmentDistance } from './arms.js'
import { RESET_ROCK_S } from './bat-arm.js'
import { CATCHER, readPitch } from './catcher.js'
import { handOver, playerPose } from './defense.js'
import { kneelingThrow } from './knee-throw.js'
import { solveLeg } from './legs.js'
import { ease, forward, lerp, point, turn } from './motion.js'
import { moundHeight } from './mound.js'
import { profile } from './profiles.js'
import { review } from './review.js'
import { playStart } from './swing.js'
import { fieldingAt } from './tags.js'
import { ballAt, pitchEnd, poseAt } from './tracks.js'
import { easeWrist } from './wrist.js'

// After a pitch that ends in his mitt the catcher comes up on his knees and
// throws the ball back, and the pitcher takes it and gets ready again (#191, #234).
// The recording stops just after the catch, so all of this is the viewer's own.
// Seconds and metres per second. The catcher's times come from film (see
// MOTION-REFERENCES.md): the ball goes 1.3 to 2 s after the catch. The others are
// estimates.
export const RETURN = Object.freeze({
  // From the end of the held catch to tall on his knees, and to the ball leaving his hand.
  rise: 0.56,
  release: 1.2,
  // From the middle of this the ball is in his bare hand and no longer in the mitt.
  handoff: [0.3, 0.4],
  // An easy throw. A pitch is about twice as fast.
  speed: 21,
  // He stays on his knees this long after the throw, and takes this long to crouch again.
  watch: 0.9,
  crouch: 0.6,
  // The pitcher brings his hands in this long after the catch.
  gather: 0.12,
  settle: 0.45,
  // The hitter holds his finish this long, then brings the bat back.
  follow: 0.15,
  reset: 1.1,
})

const UP = new V(0, 0, 1)
// How far a hand keeps from the bones of his legs, in metres.
const HAND_ROOM = 0.18
// How high a shoe comes up as he goes down on a knee or gets off it, in metres.
const DRAG = 0.03
const role = (actor) => (actor.fielding ? actor.id & 127 : 0)
const G = 9.81

// Does the ball go straight back to the pitcher after this pitch?
function goesBack(play) {
  const { pitch } = play
  const tip = pitch?.call === 'FoulTip'
  if (!pitch?.before || !pitch.after || pitch.contact != null && !tip || pitch.hitBatter || pitch.lineScore) return false
  if (!tip && !['Ball', 'CalledStrike', 'SwingingStrike'].includes(pitch.call)) return false
  const { before, after } = pitch
  // The third out ends the half. Nobody throws it back.
  if (after.inning !== before.inning || after.top !== before.top || after.outs >= 3) return false
  // With a man stealing the catcher watches him, unless he lets him go. A walk
  // only moves men along.
  const letGo = play.catches?.every((c) => c.throwAt == null && !c.tags?.length) && after.outs === before.outs
  return letGo || before.balls === 3 && pitch.call === 'Ball' ||
    before.bases.every((id, i) => id == null || after.bases[i] === id)
}

// Give the viewer's copy of the play the time for the throw. The recording
// and everything read from it stay as they were.
export function returnThrow(play, nextPlay) {
  if (!goesBack(play) || !play.actors || !play.ball?.length) return play
  const seen = review(play)
  const event = seen.events[0]
  if (seen.events.length !== 1 || !event.receive || role(event.actor) !== 2) return play
  const read = readPitch(play, event, event.at)
  const pitcher = play.actors.find((a) => role(a) === 1)
  if (read.block || !pitcher) return play

  const catcher = event.actor
  const from = event.at + read.frameTime + CATCHER.stick
  const throwAt = from + RETURN.release
  const home = poseAt(catcher.track, 0).position
  const mound = poseAt(pitcher.track, 0).position
  const line = mound.clone().sub(home).setZ(0)
  const heading = Math.atan2(line.y, -line.x)
  const arm = catcher.throwingSide ?? 1
  const style = profile(catcher)
  const tall = style.stature
  // The ball leaves from where the hand is then.
  const bare = { gloveArm: arm > 0 ? 0 : 1, arms: [{}, {}] }
  const kneels = (pose, t) => kneelingThrow(pose, catcher, home, heading, t - throwAt, style)
  const release = kneels(bare, throwAt).arms[1 - bare.gloveArm].hand
  // The pitcher takes it in front of his chest, a little to his glove side.
  const other = profile(pitcher).stature
  const taken = point(mound, heading + Math.PI, -0.14 * (pitcher.throwingSide ?? 1), 0.42, 1.3 * other)
  const flight = Math.hypot(taken.x - release.x, taken.y - release.y) / RETURN.speed
  const at = throwAt + flight
  const velocity = taken.clone().sub(release).divideScalar(flight)
  velocity.z += 0.5 * G * flight
  const landing = velocity.clone().setZ(velocity.z - G * flight)
  const chest = point(home, heading, 0.05 * arm, 0.36, 1.2 * tall)

  // The same play with this throw in it, for the ordinary throwing and
  // catching motions to work from.
  const none = [0, 0, 0]
  const thrown = {
    ...play,
    ball: [
      ...play.ball.filter(([t]) => t < event.at),
      [event.at, event.point.toArray(), none],
      [from, chest.toArray(), none],
      [throwAt - 0.02, release.toArray(), none],
      [throwAt, release.toArray(), velocity.toArray()],
      [at, taken.toArray(), landing.toArray()],
      [at + 0.02, taken.toArray(), none],
    ],
  }
  const plain = { offset: 0, touches: [], tags: [], stretchDistance: 0, terminal: false }
  const events = [
    { ...plain, actor: catcher, at: from, throwAt, height: chest.z, point: chest, incoming: line.clone().negate(),
      facing: line, target: velocity, releaseHeight: release.z },
    { ...plain, actor: pitcher, at, height: taken.z, point: taken,
      incoming: ballAt(thrown.ball, at - 0.12).sub(taken) },
  ]
  const end = Math.max(at + RETURN.gather + RETURN.settle, throwAt + RETURN.watch + RETURN.crouch)
  return {
    ...play,
    recordedEnd: play.recordedEnd ?? play.duration,
    // With men on base the recording goes on until they are back.
    duration: Math.max(play.duration, end),
    // When the glove pops, for the sound.
    returnAt: at,
    returnThrow: { from, throwAt, at, end, kneels, catcher, pitcher, thrown, events, seen, next: nextSetup(play, nextPlay, catcher, pitcher) },
  }
}

// How a man stands as the next pitch begins. A live game does not have that
// pitch yet, and he can be about to leave the game. Then he sets up the way he
// did for this pitch, with the count and the bases as they are now.
export function nextSetup(play, nextPlay, catcher, pitcher) {
  const now = { ...play, index: (play.index ?? 0) + 1, pitch: { ...play.pitch, before: play.pitch.after } }
  const setups = new Map()
  const setup = (from) => {
    if (!setups.has(from)) {
      const { timing, events, ballEnd } = review(from)
      const contact = timing?.contact ?? pitchEnd(from, events) ?? Math.min(ballEnd, from.ball.at(-1)[0])
      setups.set(from, { start: playStart(from), contact, events })
    }
    return setups.get(from)
  }
  const same = (man) => man && nextPlay?.pitch && nextPlay.actors.find((a) => a.fielding === man.fielding && a.id === man.id && a.playerId === man.playerId)
  return {
    pose(man, base) {
      const actor = same(man)
      const from = actor ? nextPlay : now
      const { start, contact, events } = setup(from)
      return playerPose(from, actor || man, start, contact, events, base)
    },
    ready: Boolean(same(catcher) && same(pitcher)),
  }
}

// From one pose to another in step `u`, 0 to 1. The feet go one after the
// other. Each knee is solved again on the way, because getting up out of a
// deep crouch turns a thigh too far to blend two knees.
export function settle(from, to, u, lift = 0.13) {
  if (u >= 1) return to
  const pose = handOver(from, to, u, turn(0, to.hips - from.hips, 1))
  const all = ease(u, 0, 1)
  pose.legs = pose.legs.map(({ hip, toe }, i) => {
    const [a, b] = [from.legs[i], to.legs[i]]
    const step = i === to.gloveArm ? ease(u, 0, 0.55) : ease(u, 0.45, 1)
    const print = a.print.clone().lerp(b.print, step)
    print.z += lift * Math.sin(Math.PI * step) *
      ease(Math.hypot(a.print.x - b.print.x, a.print.y - b.print.y), 0.03, 0.2)
    return solveLeg({
      hip, toe, print, ankle: print.clone(), length: b.length,
      pitch: lerp(a.pitch, b.pitch, step), opening: lerp(a.opening, b.opening, all),
    })
  })
  // The straight way for a hand goes through a knee that comes up beside it.
  // He takes it round the front.
  const ahead = forward(pose.hips)
  for (const { hand, elbow } of pose.arms) {
    let near = Infinity
    for (const { hip, knee, ankle } of pose.legs)
      near = Math.min(near, segmentDistance(hand, hand, hip, knee), segmentDistance(hand, hand, knee, ankle))
    const push = HAND_ROOM * (1 - ease(near, 0.5 * HAND_ROOM, 1.5 * HAND_ROOM)) * Math.sin(Math.PI * all)
    hand.addScaledVector(ahead, push)
    elbow.addScaledVector(ahead, 0.5 * push)
  }
  return pose
}

// Down on his knees or up off them: the shoes stay near the dirt, and the mitt turns
// by way of a relaxed hand, not the long way round.
function onKnees(from, to, u) {
  if (u >= 1) return to
  const pose = settle(from, to, u, DRAG)
  Object.assign(pose.glove, easeWrist(from.glove, to.glove, ease(u, 0, 1)))
  return pose
}

// The catcher, the pitcher and the ball at one moment of the throw. Null
// before the catcher starts to get up.
export function returnAt(play, t, base, park) {
  const plan = play.returnThrow
  if (!plan || t < plan.from) return null
  const { from, throwAt, at, end, kneels, catcher, pitcher, thrown, events, seen, next } = plan
  const pose = (actor, time) => {
    const mine = events.find((e) => e.actor === actor)
    const held = fieldingAt(thrown, [mine], time, 0, base)
    return held?.pose ?? playerPose(thrown, actor, time, 0, [mine], base)
  }

  let man = kneels(pose(catcher, t), t)
  if (t < from + RETURN.rise) {
    const down = fieldingAt(play, seen.events, t, seen.events[0].at, base).pose
    man = onKnees(down, man, (t - from) / RETURN.rise)
  }
  const back = throwAt + RETURN.watch
  const crouch = t > back ? next.pose(catcher, base) : null
  if (crouch) man = onKnees(man, crouch, (t - back) / RETURN.crouch)

  let taker = pose(pitcher, t)
  const set = t > at + RETURN.gather ? next.pose(pitcher, base) : null
  if (set) taker = settle(taker, set, (t - at - RETURN.gather) / (end - at - RETURN.gather))
  delete taker.heldBall

  // From the mitt to the bare hand as they come together at his chest.
  const lift = moundHeight(taker.pelvis.x, taker.pelvis.y, park)
  let ball
  if (t < throwAt) {
    ball = man.arms[man.gloveArm].hand.clone()
      .lerp(man.arms[1 - man.gloveArm].hand, ease(t, from + RETURN.handoff[0], from + RETURN.handoff[1]))
  } else if (t < at) {
    // The mound lifts the pitcher, and his glove with him.
    ball = ballAt(thrown.ball, t).addScaledVector(UP, lift * (t - throwAt) / (at - throwAt))
  } else {
    ball = taker.arms[taker.gloveArm].hand.clone().addScaledVector(UP, lift)
  }
  const possession = t < throwAt
    ? { actor: catcher, glove: t < from + (RETURN.handoff[0] + RETURN.handoff[1]) / 2 }
    : t >= at ? { actor: pitcher, glove: true } : null
  return { ball, possession, poses: new Map([[catcher.id, man], [pitcher.id, taker]]) }
}

// The hitter comes back to his stance the way he left it while he waits.
export function hitterReset({ finish }, t, end = 0) {
  // Early enough to have it out of the way before the catcher is up.
  const from = finish + RETURN.follow
  const ready = from + RETURN.reset
  // With a long wait for a runner, let the bat tip back over his shoulder
  // and come forward again. Both the hands and bat use this setup clock.
  const wait = end - ready
  if (wait > 1 && t > ready && t < end) {
    const rock = Math.sin(Math.PI * (t - ready) / wait)
    return -Math.min(RESET_ROCK_S, wait / Math.PI) * rock * rock
  }
  return lerp(finish, 0, ease(t, from, ready))
}
