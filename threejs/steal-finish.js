import { Vector3 as V } from 'three'
import { playerPose } from './defense.js'
import { dugoutSpecs } from './dugouts.js'
import { FEET_FIRST_UP_S, HEAD_FIRST_UP_S, stealSlide } from './field-slide.js'
import { solveLeg } from './legs.js'
import { angle, ease, point, turn } from './motion.js'
import { moundHeight } from './mound.js'
import { profile } from './profiles.js'
import { nextSetup, settle } from './return-throw.js'
import { review } from './review.js'
import { walkOff } from './scorer-finish.js'
import { fieldingAt } from './tags.js'
import { ballAt, pitchEnd, poseAt } from './tracks.js'
import { SIGNAL_DURATION, UMPIRE_CALL_LAG } from './umpires.js'

// The recording of a steal stops half a second after the slide. In the
// viewer's copy the runner gets up, the umpire finishes his call, a runner who
// is out walks to his dugout and the man with the ball gives it back to the
// pitcher. Then comes the next pitch (#243). Seconds and metres per second.
// No source gave these: they are estimates.
export const TOSS = Object.freeze({
  // From the tag until he starts to throw, up from his knee, and until the ball leaves his hand.
  hold: 0.92,
  release: 0.85,
  // His motion is this much slower than on a throw for an out.
  slow: 0.75,
  // His feet get ready for it in this time.
  ready: 0.5,
  // An easy throw, slower than the catcher's.
  speed: 16,
  // How far from the runner he stands then, in metres.
  room: 0.95,
  // The pitcher turns to him this long before that, and takes this long. His
  // glove stays down until `wait` before the catch.
  look: 0.2,
  turn: 0.8,
  wait: 0.4,
  // He turns to the plate again this long after the catch.
  gather: 0.15,
  settle: 0.8,
})
// He gets up on the bag beside the fielder. Start the first step away
// at about half his walking pace, in metres a second.
const STEP_AWAY = 0.85
const UP_S = 0.2 // he is on his feet this long before the play ends
const STANCE_M = 0.2 // each of the pitcher's shoes from his middle
const G = 9.81
const UP = new V(0, 0, 1)
const role = (actor) => (actor.fielding ? actor.id & 127 : 0)

const halfGoesOn = ({ pitch: { before, after } }) =>
  after && after.inning === before.inning && after.top === before.top && after.outs < 3

// steal::slide_track records a straight 0.45 s glide, cut off at an earlier
// tag. Restore the same line and speed in the viewer before planning the
// get-up, the throw back and the walk off. The tag keeps its own clock.
function throughTag(actor, slide, end, base) {
  const d = base / Math.SQRT2
  const bag = slide.from ? [-d, d, 0] : [0, 2 * d, 0]
  const track = actor.track.filter(([t]) => t <= slide.start)
  track.push([end, bag, actor.track.at(-1)[2]])
  return { ...actor, track }
}

export function finishSteals(play, park, nextPlay) {
  if (!play.pitch?.before || !play.actors) return play
  const tags = (play.catches ?? []).flatMap((c) => c.tags ?? [])
  const { bases } = play.pitch.after ?? {}
  const slides = []
  const runners = play.actors.map((actor) => {
    const slide = stealSlide(play, actor)
    if (!slide || slide.up != null) return actor
    const out = bases && !bases.includes(actor.id) && tags.some((tag) => tag.runner === actor.id)
    const end = out ? slide.end + slide.short / slide.speed : slide.end
    const runner = out ? throughTag(actor, slide, end, park.base) : actor
    slides.push({ actor: runner, out, up: end + (slide.headFirst ? HEAD_FIRST_UP_S : FEET_FIRST_UP_S) })
    return runner
  })
  const backAtFirst = play.pitch.call === 'Pickoff' && tags.some(tag => tag.runner === bases?.[0])
  if (!slides.length && !backAtFirst) return play
  play = { ...play, actors: runners }
  const goesOn = halfGoesOn(play)
  const toss = goesOn ? tossPlan(play, park, nextPlay) : null
  const duration = Math.max(play.duration, toss?.end ?? 0,
    ...slides.map(({ up }) => up + UP_S),
    ...tags.map(({ at }) => at + UMPIRE_CALL_LAG + SIGNAL_DURATION))
  const longer = {
    ...play, duration, recordedEnd: play.recordedEnd ?? play.duration,
    ...(toss && { toss, returnThrow: toss, returnAt: toss.at }),
  }
  // The third out sends everybody off together (side-change.js).
  if (!goesOn || !bases) return longer
  let { actors } = longer
  for (const { actor, out, up } of slides) {
    if (!out) continue
    const dugout = dugoutSpecs(park)[(actor.id >> 8) & 1]
    if (!dugout) continue
    const to = dugout.threshold.clone().setZ(0)
    const from = poseAt(actor.track, up).position.setZ(0)
    // He steps away as he gets up: the man who tagged him can stand right beside him.
    const start = { from, heading: angle(to.clone().sub(from)), speed: STEP_AWAY, at: up, yaw: actor.track.at(-1)[2], gone: 0 }
    const knots = walkOff({ ...longer, actors }, park, actor, start, to, duration)
    const walks = { ...actor, recorded: actor.recorded ?? actor.track,
      track: [...actor.track.filter(([t]) => t < up - 0.01), [up, from.toArray(), start.yaw], ...knots] }
    actors = actors.map((a) => (a === actor ? walks : a))
  }
  return { ...longer, actors }
}

// The man who has the ball at the end throws it to the pitcher.
function tossPlan(play, park, nextPlay) {
  const seen = review(play)
  const last = seen.events.at(-1)
  const tag = last?.tags?.at(-1)
  const pitcher = play.actors.find((a) => role(a) === 1)
  if (!tag || last.throwAt != null || !last.actor.fielding || !pitcher || last.actor === pitcher || role(last.actor) === 2) return null
  const catcher = play.actors.find((a) => role(a) === 2)
  const contact = seen.timing?.contact ?? pitchEnd(play, seen.events)
  const body = (actor, t) => fieldingAt(play, seen.events.filter((e) => e.actor === actor), t, contact, park.base, park)?.pose ??
    playerPose(play, actor, t, contact, seen.events, park.base)

  const from = tag.at + TOSS.hold
  const throwAt = from + TOSS.release
  // He throws from where the tag left him, or a step farther from the runner.
  const spot = body(last.actor, from).pelvis.clone().setZ(0)
  const runner = play.actors.find((a) => a.id === tag.runner)
  const off = spot.clone().sub(poseAt(runner.track, from).position).setZ(0)
  if (off.length() < TOSS.room) spot.add(off.clone().setLength(TOSS.room - off.length()))
  const mound = poseAt(pitcher.track, from).position.setZ(0)
  const line = mound.clone().sub(spot)
  const heading = angle(line)
  const arm = last.actor.throwingSide ?? 1
  const release = point(spot, heading, 0.27 * arm, 0.42, 1.76 * profile(last.actor).stature)
  const taken = point(mound, heading + Math.PI, -0.14 * (pitcher.throwingSide ?? 1), 0.42, 1.3 * profile(pitcher).stature)
  const flight = Math.hypot(taken.x - release.x, taken.y - release.y) / TOSS.speed
  const at = throwAt + flight
  const velocity = taken.clone().sub(release).divideScalar(flight)
  velocity.z += 0.5 * G * flight
  const landing = velocity.clone().setZ(velocity.z - G * flight)
  const chest = point(spot, heading, 0.05 * arm, 0.36, 1.2 * profile(last.actor).stature)
  const still = (actor, place) => ({ ...actor, recorded: undefined, track: [[0, place.toArray(), actor.track.at(-1)[2]]] })
  const thrower = still(last.actor, spot)
  const taker = still(pitcher, mound)
  const none = [0, 0, 0]
  const thrown = {
    ...play,
    actors: play.actors.map((a) => (a === last.actor ? thrower : a === pitcher ? taker : a)),
    catches: [],
    ball: [
      [0, chest.toArray(), none],
      [throwAt - 0.02, release.toArray(), none],
      [throwAt, release.toArray(), velocity.toArray()],
      [at, taken.toArray(), landing.toArray()],
      [at + 0.02, taken.toArray(), none],
    ],
  }
  const plain = { offset: 0, touches: [], tags: [], stretchDistance: 0, terminal: false }
  const events = [
    { ...plain, actor: thrower, at: from, throwAt, height: chest.z, point: chest, incoming: line.clone().negate(),
      facing: line, target: velocity, releaseHeight: release.z },
    { ...plain, actor: taker, at, height: taken.z, point: taken, incoming: ballAt(thrown.ball, at - 0.12).sub(taken),
      facing: line.clone().negate() },
  ]
  return { from, throwAt, at, end: at + TOSS.gather + TOSS.settle, catcher, pitcher, thrower: last.actor,
    thrown, events, body, next: nextSetup(play, nextPlay, catcher, pitcher) }
}

// The three men and the ball at one moment. Null before the pitcher turns.
export function tossAt(play, t, base, park) {
  const plan = play.toss
  if (!plan) return null
  const { from, throwAt, at, end, catcher, pitcher, thrower, thrown, events, body, next } = plan
  const looks = from - TOSS.look
  if (t < looks) return null
  const pose = ({ actor }, time, mine) =>
    fieldingAt(thrown, [mine], time, 0, base)?.pose ?? playerPose(thrown, actor, time, 0, [mine], base)
  const [throwing, taking] = events
  const poses = new Map()

  // He turns early and waits for the ball. The ordinary catch leaves his shoes
  // toward the plate, so he takes this one with both under his hips.
  let taker = pose(taking, Math.max(t, at - TOSS.wait), taking)
  const { pelvis, hips } = pose(taking, at, taking)
  taker.legs = taker.legs.map(({ hip, print, length, opening }, i) => {
    const side = i ? 1 : -1
    const shoe = point(pelvis, hips, side * STANCE_M, 0, 0).setZ(print.z)
    return solveLeg({ hip, toe: hips + side * 0.2, print: shoe, ankle: shoe.clone(), length, pitch: 0, opening })
  })
  if (t < looks + TOSS.turn) taker = settle(body(pitcher, t), taker, (t - looks) / TOSS.turn)
  if (t > at + TOSS.gather) taker = settle(taker, next.pose(pitcher, base), (t - at - TOSS.gather) / TOSS.settle)
  delete taker.heldBall
  poses.set(pitcher.id, taker)
  if (catcher && t > at) poses.set(catcher.id, settle(body(catcher, t), next.pose(catcher, base), (t - at) / (end - at)))
  if (t < from) return { ball: null, poses }

  const motion = t < throwAt ? throwAt + (t - throwAt) * TOSS.slow : t
  const man = settle(body(thrower, from), pose(throwing, motion, throwing), (t - from) / TOSS.ready)
  poses.set(thrower.id, man)
  const handoff = from + 0.3
  const lift = moundHeight(taker.pelvis.x, taker.pelvis.y, park)
  const glove = (p) => p.arms[p.gloveArm].hand.clone()
  let ball
  if (t < throwAt) ball = glove(man).lerp(man.arms[1 - man.gloveArm].hand, ease(t, handoff - 0.05, handoff + 0.05))
  else if (t < at) ball = ballAt(thrown.ball, t).addScaledVector(UP, lift * (t - throwAt) / (at - throwAt))
  else ball = glove(taker).addScaledVector(UP, lift)
  const possession = t < throwAt
    ? { actor: thrower, glove: t < handoff }
    : t >= at ? { actor: pitcher, glove: true } : null
  return { ball, possession, poses }
}
