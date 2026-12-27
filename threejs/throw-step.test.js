import assert from 'node:assert/strict'
import test from 'node:test'
import { playerPose } from './defense.js'
import { angle, forward } from './motion.js'
import { profile } from './profiles.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

// Every overhand throw off the bags by an infielder on his feet, in eight games.
const throws = []
let recorded = 0
for (const { park, plays } of await wholeGames([1, 2, 3, 4, 5, 6, 7, 8])) {
  for (const play of plays) {
    const { timing, events } = review(play)
    if (!timing) continue
    recorded += play.catches.filter((c) => c.hurry != null).length
    for (const e of events) {
      const { actor, at, throwAt, hurry } = e
      const role = actor.id & 127
      if (role < 3 || role > 6 || hurry == null || !e.target || e.bag || e.diving || e.riseAt ||
          e.touches?.length || e.tags?.length || ballAt(play.ball, throwAt).z < 1.25) continue
      const toward = forward(angle(e.target))
      const spot = (t) => poseAt(actor.track, t).position
      const move = spot(throwAt + 0.1).sub(spot(throwAt - 0.1)).setZ(0).divideScalar(0.2)
      const along = move.dot(toward)
      const hand = actor.throwingSide ?? e.throwingSide ?? 1
      throws.push({
        hurry, along, hold: throwAt - at,
        stray: move.addScaledVector(toward, -along).length(),
        front: hand > 0 ? 0 : 1,
        toward,
        height: profile(actor).stature * 1.83,
        pose: (dt) => playerPose(play, actor, throwAt + dt, timing.contact, events, park.base),
        label: `play ${play.index} fielder ${actor.id}`,
      })
    }
  }
}

const bend = ({ hip, knee, ankle }) =>
  180 - hip.clone().sub(knee).angleTo(ankle.clone().sub(knee)) * (180 / Math.PI)
const travel = (a, b) => Math.hypot(a.x - b.x, a.y - b.y)
// Set, and going at his target at the pace of a step into the throw.
const stepping = throws.filter((t) => t.hurry < 0.1 && t.along > 1 && t.along < 3 && t.stray < 0.4)

test('the recording says how hurried a throw was', () => {
  assert.ok(recorded > 0, 'no throw has it')
  assert.ok(throws.every(({ hurry }) => hurry >= 0 && hurry <= 1))
  assert.ok(throws.some(({ hurry }) => hurry > 0.8), 'no hurried throw')
})

test('with time he strides at his target and the front foot holds through the throw', () => {
  assert.ok(stepping.length, 'no set throws')
  const short = []
  for (const { pose, front, toward, height, label } of stepping) {
    const plant = pose(0).legs[front].ankle
    // One who still goes at nearly 3 m/s has it down only 0.10 s before the ball goes.
    for (const dt of [-0.1, -0.06, 0.05, 0.1])
      assert.ok(travel(pose(dt).legs[front].ankle, plant) < 0.02, `${label}: front foot moves ${dt} s from release`)
    // The back foot is still where he pushed off as the front one lands.
    const back = pose(-0.18).legs[1 - front].ankle
    const stride = plant.clone().sub(back).dot(toward) / height
    // Infielders on film step out about half their height, less than an outfielder.
    assert.ok(stride > 0.35, `${label}: stride is ${stride.toFixed(2)} of his height`)
    if (stride < 0.45) short.push(label)
    // He throws with his chest over the front foot or behind it, and goes on past it.
    const over = (dt) => pose(dt).neck.clone().sub(plant).dot(toward)
    assert.ok(over(0) < 0.2, `${label}: already past his front foot at release`)
    assert.ok(over(0.15) > 0.05, `${label}: chest stays behind the front foot`)
  }
  assert.ok(short.length <= 0.05 * stepping.length, `short strides: ${short.join(', ')}`)
})

test('the front knee stays steady while he throws over it', () => {
  for (const { pose, front, label } of stepping) {
    let last
    for (let dt = -0.1; dt <= 0.1; dt += 1 / 120) {
      const knee = bend(pose(dt).legs[front])
      if (last != null) {
        const rate = Math.abs(knee - last) * 120
        assert.ok(rate < 1000, `${label}: knee turns ${rate.toFixed(0)} degrees a second at ${dt.toFixed(2)}`)
      }
      last = knee
    }
  }
})

test('a man on the run in a hurry does not stop to plant', () => {
  const running = throws.filter((t) => t.hurry > 0.5 && Math.hypot(t.along, t.stray) > 2.5)
  assert.ok(running.length, 'no hurried throws on the run')
  // A set man's front foot is down for a third of a second. His is up and away sooner.
  const down = ({ pose, front }) => {
    const plant = pose(0).legs[front].ankle
    let count = 0
    for (let dt = -0.2; dt <= 0.35; dt += 1 / 120) if (pose(dt).legs[front].ankle.distanceTo(plant) < 0.02) count++
    return count / 120
  }
  const slowest = Math.max(...running.map(down))
  const mean = stepping.reduce((sum, t) => sum + down(t), 0) / stepping.length
  assert.ok(slowest < mean, `hurried ${slowest.toFixed(2)} s, set ${mean.toFixed(2)} s`)
})
