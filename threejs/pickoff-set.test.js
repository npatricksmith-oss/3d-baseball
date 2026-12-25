import test from 'node:test'
import assert from 'node:assert/strict'
import { savedPlays, wholeGames } from './replay-fixtures.js'
import { playerPose } from './defense.js'
import { soleHeight } from './legs.js'
import { forward } from './motion.js'
import { fitMound, moundHeight } from './mound.js'
import { profile } from './profiles.js'
import { review } from './review.js'
import { playStart } from './swing.js'

const isPickoff = (p) => p.pitch?.call === 'Pickoff'
const pitcherOf = (play) => play.actors.find((a) => a.fielding && (a.id & 127) === 1)

// About one game in five has a throw over. Play whole games, four at a time,
// until two of them have one. Check every throw over in each game played.
const live = []
let park
for (let seed = 1, found = 0; seed <= 40 && found < 2; seed += 4) {
  for (const game of await wholeGames([seed, seed + 1, seed + 2, seed + 3])) {
    const throws = game.plays.filter(isPickoff)
    park = game.park
    live.push(...throws)
    if (throws.length) found++
  }
}

// The same throws by a left-hander: to the same base, and in a mirror (to
// third from first). Games rarely have one, but the rules allow them all.
function reflect(play, change) {
  const copy = structuredClone(play)
  for (const { track } of copy.actors) for (const key of track) change(key[1])
  for (const [, at, velocity] of copy.ball) {
    change(at)
    change(velocity)
  }
  pitcherOf(copy).throwingSide *= -1
  return copy
}
function otherHand(play) {
  const copy = structuredClone(play)
  const pitcher = pitcherOf(copy)
  pitcher.throwingSide *= -1
  // The release crosses to the other side of the line of the throw.
  const root = pitcher.track.at(-1)[1]
  const [, at, [vx, vy]] = copy.ball[0]
  const across = ((at[0] - root[0]) * -vy + (at[1] - root[1]) * vx) / (vx * vx + vy * vy)
  at[0] += 2 * across * vy
  at[1] -= 2 * across * vx
  return copy
}

const setups = [
  ...live.map((play) => ({ play, kind: 'live' })),
  ...savedPlays.pickoffs.map((play) => ({ play, kind: 'saved' })),
  ...live.map((play) => ({ play: otherHand(play), kind: 'other hand' })),
  ...live.map((play) => ({ play: reflect(play, (v) => { v[0] = -v[0] }), kind: 'mirrored' })),
].map(({ play, kind }) => {
  const pitcher = pitcherOf(play)
  const { events } = review(play)
  return {
    play,
    kind,
    pitcher,
    hand: pitcher.throwingSide,
    throwAt: play.ball[0][0],
    stature: profile(pitcher).stature,
    // As the viewer draws him, standing on the mound.
    pose(t) {
      const pose = playerPose(play, pitcher, t, events[0]?.at ?? 0.45, events, park.base)
      fitMound(pose, park, t)
      return pose
    },
  }
})

const throwing = (p, pose) => pose.arms[p.hand > 0 ? 1 : 0]
const gaps = (pose) =>
  pose.legs.map(({ ankle, heel }) =>
    ankle.z + pose.moundLift - moundHeight(ankle.x, ankle.y, park) - soleHeight(heel))
const where = (p, t) => ` at ${t.toFixed(2)} s, ${p.kind} pickoff by ${p.play.pitch.pitcher}`
function* times(from, to, step = 1 / 60) {
  for (let t = from; t < to; t += step) yield t
  yield to
}

test('the sampled whole games have throws over', () => {
  assert.ok(live.length > 0, 'no pickoff in 40 whole games')
})

test('his shoes stay on the mound from the sign to the throw', () => {
  for (const p of setups) {
    for (const t of times(playStart(p.play), p.throwAt)) {
      const [low, high] = gaps(p.pose(t)).sort((a, b) => a - b)
      assert.ok(low > -0.006, `a shoe is ${low.toFixed(3)} m into the dirt` + where(p, t))
      // The front foot skims in as he comes set. He turns with a low hop.
      assert.ok(low < (t <= 0 ? 0.002 : 0.05), `he floats ${low.toFixed(3)} m up` + where(p, t))
      if (t <= 0) assert.ok(high < 0.045, `a shoe hangs ${high.toFixed(3)} m up` + where(p, t))
    }
    for (const t of [playStart(p.play), -0.5, -0.2, 0])
      for (const gap of gaps(p.pose(t))) assert.ok(Math.abs(gap) < 0.002, 'a shoe is off the dirt' + where(p, t))
  }
})

test('he is side-on in the set, with his hands together, and stops before he steps', () => {
  for (const p of setups) {
    const sign = p.pose(playStart(p.play))
    const still = p.pose(-0.7)
    const apart = (pose) => pose.arms[0].hand.distanceTo(pose.arms[1].hand)
    assert.ok(apart(sign) > 0.3 * p.stature, 'his hands are together for the sign' + where(p, playStart(p.play)))
    assert.ok(apart(still) < 0.12, 'his hands are apart in the set' + where(p, -0.7))
    for (const [pose, t] of [[sign, playStart(p.play)], [still, -0.7]]) {
      // His chest and belt face third base for a right-hander, first for a
      // left-hander, and his glove side points at the plate.
      for (const turn of [pose.hips, pose.chest]) {
        const facing = forward(turn)
        assert.ok(facing.x * -p.hand > 0.97, `he faces (${facing.x.toFixed(2)}, ${facing.y.toFixed(2)})` + where(p, t))
      }
      const back = pose.legs[p.hand > 0 ? 1 : 0].ankle
      const front = pose.legs[p.hand > 0 ? 0 : 1].ankle
      assert.ok(back.y - front.y > 0.4 * p.stature, 'his front foot is not toward the plate' + where(p, t))
      assert.ok(Math.abs(back.x - front.x) < 0.1, 'his feet are not in line with the plate' + where(p, t))
    }
    for (const t of times(-0.7, 0)) {
      const pose = p.pose(t)
      for (const i of [0, 1]) {
        assert.ok(pose.legs[i].ankle.distanceTo(still.legs[i].ankle) < 0.002, 'a foot moves in the set' + where(p, t))
        assert.ok(pose.arms[i].hand.distanceTo(still.arms[i].hand) < 0.002, 'a hand moves in the set' + where(p, t))
      }
    }
  }
})

test('the ball stays in his throwing hand and leaves it at the recorded release', () => {
  for (const p of setups) {
    const [at, release] = p.play.ball[0]
    const inHand = (pose) => {
      const { x, y, z } = throwing(p, pose).hand
      return Math.hypot(x - release[0], y - release[1], z + pose.moundLift - release[2])
    }
    const miss = inHand(p.pose(at))
    assert.ok(miss < 0.001, `the hand misses the release by ${miss.toFixed(3)} m` + where(p, at))
    for (const t of times(playStart(p.play), at - 0.001)) {
      const pose = p.pose(t)
      assert.equal(pose.heldBall, throwing(p, pose).hand, 'the ball is not in his hand' + where(p, t))
    }
    assert.equal(p.pose(at).heldBall, undefined)
  }
})

test('he steps to the base and throws without a jump between frames', () => {
  for (const p of setups) {
    const step = 1 / 120
    const [, , velocity] = p.play.ball[0]
    const along = Math.hypot(velocity[0], velocity[1])
    let last = p.pose(playStart(p.play))
    for (const t of times(playStart(p.play) + step, p.play.duration, step)) {
      const pose = p.pose(t)
      const near = (a, b, limit, name) =>
        assert.ok(a.distanceTo(b) < limit, `${name} jumps ${a.distanceTo(b).toFixed(3)} m` + where(p, t))
      near(pose.pelvis, last.pelvis, 0.04, 'the belt')
      near(pose.neck, last.neck, 0.05, 'the neck')
      for (const i of [0, 1]) {
        near(pose.legs[i].ankle, last.legs[i].ankle, 0.07, 'an ankle')
        near(pose.legs[i].knee, last.legs[i].knee, 0.07, 'a knee')
        near(pose.arms[i].elbow, last.arms[i].elbow, 0.1, 'an elbow')
        near(pose.arms[i].hand, last.arms[i].hand, 0.15, 'a hand')
      }
      last = pose
    }
    // His front foot lands toward the base before the ball goes.
    const stance = p.pose(p.throwAt)
    const front = p.hand > 0 ? 0 : 1
    const from = p.pose(0).legs[front].ankle
    const to = stance.legs[front].ankle
    const gained = ((to.x - from.x) * velocity[0] + (to.y - from.y) * velocity[1]) / along
    assert.ok(gained > 0.25, `he steps ${gained.toFixed(2)} m to the base` + where(p, p.throwAt))
    assert.ok(Math.abs(gaps(stance)[front]) < 0.006, 'he throws before his foot is down' + where(p, p.throwAt))
    assert.ok(gaps(stance)[1 - front] < 0.03, 'he does not push off his back foot' + where(p, p.throwAt))
  }
})
