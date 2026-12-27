import test from 'node:test'
import assert from 'node:assert/strict'
import { sideOf } from './axes.js'
import { playerPose } from './defense.js'
import { missedDives } from './events.js'
import { firstWith, gamesUntil } from './movement-fixtures.js'
import { forward, turn } from './motion.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

const flat = (v) => v.clone().setZ(0)
const speed = (ball, from, to) => flatStep(ball, from, to).divideScalar(to - from)
const flatStep = (ball, from, to) => flat(ballAt(ball, to).sub(ballAt(ball, from)))

// The ball leaves his glove another way, or much slower, than it came.
function touched({ ball }, { at }) {
  const before = speed(ball, at - 0.03, at - 0.01)
  const after = speed(ball, at + 0.01, at + 0.03)
  return after.length() < 0.6 * before.length() || before.angleTo(after) > 0.3
}

// Every dive for the ball in a game, with the ball he then holds.
function dives({ seed, park, plays }) {
  return plays.flatMap((play) => {
    const { timing, events } = review(play)
    const missed = missedDives(play)
    const own = (miss) => events.find((e) => e.actor === miss.actor && e.diving && e.at > miss.at && e.at < miss.up)
    const grabs = missed.map(own)
    return [
      ...missed.map((miss, i) => ({ dive: miss, hold: grabs[i] })),
      ...events.filter((e) => e.diving && !grabs.includes(e)).map((e) => ({ dive: e, hold: e })),
    ].map(({ dive, hold }) => ({
      play, dive, hold, where: `seed ${seed} play #${play.index}`,
      up: Math.max(hold?.riseAt ?? 0, dive.up ?? 0),
      pose: (t) => playerPose(play, dive.actor, t, timing.contact, events, park.base),
    }))
  })
}

// How far his chest looks toward the place the ball comes from (`incoming`).
function towardBall(pose, incoming) {
  const front = pose.neck.clone().sub(pose.pelvis).normalize().cross(sideOf(pose, pose.chest))
  return front.dot(flat(incoming).normalize())
}

const kinds = {
  thrown: ({ hold }) => hold?.throwAt != null,
  caught: ({ dive, hold }) => hold === dive,
  grabbed: ({ dive, hold }) => hold && hold !== dive,
  untouched: ({ play, dive }) => dive.missed && !touched(play, dive),
  // The ball was in reach without a step, so the recording gives his own spot for the glove.
  still: ({ play, dive }) => dive.missed && play.missedDives.some(({ at, glove: [x, y] }) =>
    at === dive.at && poseAt(dive.actor.track, at).position.distanceTo({ x, y, z: 0 }) < 0.5),
}
let found
const all = () => (found ??= gamesUntil([1, 2, 3, 4], Object.values(kinds).map((is) => (game) => dives(game).some(is)))
  .then((games) => games.flatMap(dives)))
const only = async (is) => {
  const list = (await all()).filter(is)
  assert.ok(list.length, 'no such dive in the games')
  return list
}

// When he is down: 0.3 s after the ball. From one he meets high in the air he falls first,
// from its height to that of his chest on the ground, 0.3 m.
const downAt = ({ at, point }) => at + Math.max(0.3, Math.sqrt((2 * Math.max(0, point.z - 0.3)) / 9.8))

test('every dive lays him out on the ground, and he is on his feet again after it', async (t) => {
  const list = await only(() => true)
  for (const { dive, up, pose, play, where } of list) {
    if (downAt(dive) < play.duration) {
      const down = pose(downAt(dive))
      assert.ok(down.pelvis.z < 0.4, `${where}: belt ${down.pelvis.z.toFixed(2)} m up`)
      assert.ok(down.neck.z < 0.6, `${where}: neck ${down.neck.z.toFixed(2)} m up`)
      // Real men land on one thigh while the other leg still swings up behind them,
      // with its knee about as high as the belt was (MLB replays by eye).
      const [low, high] = down.legs.map((leg) => leg.knee.z).sort((a, b) => a - b)
      assert.ok(low < 0.35, `${where}: both knees up, the lower one ${low.toFixed(2)} m`)
      assert.ok(high < 0.5, `${where}: knee ${high.toFixed(2)} m up`)
    }
    // He may bend down again at once for a ball at his feet. One who picks it up
    // before he is up rises from there.
    const belt = [-0.05, 0.05, 0.15, 0.3].map((after) => pose(up + after).pelvis.z)
    if (up + 0.3 < play.duration) assert.ok(Math.max(...belt) > 0.65, `${where}: not up`)
  }
  t.diagnostic(`${list.length} dives`)
})

test('he keeps his chest to a ball that crosses in front of him', async () => {
  const crossing = ({ dive, pose }) => dive.incoming && flat(dive.incoming).lengthSq() > 1 &&
    Math.abs(flat(dive.incoming).normalize().dot(forward(pose(dive.at).chest))) < 0.6
  for (const { dive, pose, where } of await only(crossing)) {
    const seen = towardBall(pose(dive.at), dive.incoming)
    assert.ok(seen > 0.1, `${where}: chest ${seen.toFixed(2)} toward the ball`)
  }
})

test('the short plays have the dives that miss too, and he lies down in them', () => {
  for (const play of firstWith('a dive that misses in the short plays', (p) => missedDives(p).length)) {
    const { timing, events } = review(play)
    for (const dive of missedDives(play))
      if (downAt(dive) < play.duration) assert.ok(playerPose(play, dive.actor, downAt(dive), timing.contact, events).pelvis.z < 0.4)
  }
})

test('a ball that goes by him does not pass through his glove', async () => {
  for (const { dive, pose, play, where } of await only(kinds.untouched)) {
    let nearest = Infinity
    for (let t = dive.at - 0.1; t < Math.min(dive.at + 0.2, play.duration); t += 1 / 120) {
      const p = pose(t)
      nearest = Math.min(nearest, p.arms[p.gloveArm].hand.distanceTo(ballAt(play.ball, t)))
    }
    assert.ok(nearest > 0.1, `${where}: glove ${nearest.toFixed(2)} m from the ball`)
  }
})

test('he gets a ball he knocked down before he is up, with the glove on it', async () => {
  for (const { hold, pose, play, where } of await only(kinds.grabbed)) {
    const p = pose(hold.at)
    const gap = p.arms[p.gloveArm].hand.distanceTo(ballAt(play.ball, hold.at))
    assert.ok(gap < 0.2, `${where}: glove ${gap.toFixed(2)} m from the ball`)
    assert.ok(p.pelvis.z < 0.75, `${where}: standing at the ball`)
  }
})

test('he is on his feet before he throws', async () => {
  for (const { hold, pose, where } of await only(kinds.thrown)) {
    const { pelvis } = pose(hold.throwAt)
    assert.ok(pelvis.z > 0.65, `${where}: belt ${pelvis.z.toFixed(2)} m up at the throw`)
  }
})

test('no part of him jumps, stretches or goes through the ground in a dive', async () => {
  const dt = 1 / 60
  for (const { dive, up, pose, play, where } of await only(() => true)) {
    let last
    for (let t = dive.at - 0.4; t < Math.min(up + 0.1, play.duration); t += dt) {
      const p = pose(t)
      const when = `${where} ${(t - dive.at).toFixed(2)} s`
      for (const leg of p.legs) {
        assert.ok(leg.knee.z > 0.06, `${when}: knee ${leg.knee.z.toFixed(2)} m`)
        assert.ok(leg.hip.distanceTo(leg.ankle) < 2.08 * leg.length, `${when}: leg too long`)
      }
      if (last) {
        const chest = Math.abs(turn(0, p.chest - last.chest, 1)) / dt
        assert.ok(chest < 20, `${when}: chest turns ${chest.toFixed(0)} rad/s`)
        for (const i of [0, 1]) {
          const hand = p.arms[i].hand.distanceTo(last.arms[i].hand) / dt
          assert.ok(hand < 28, `${when}: hand at ${hand.toFixed(0)} m/s`)
          const knee = p.legs[i].knee.distanceTo(last.legs[i].knee) / dt
          assert.ok(knee < 26, `${when}: knee at ${knee.toFixed(0)} m/s`)
        }
      }
      last = p
    }
  }
})
