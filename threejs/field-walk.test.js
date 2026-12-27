import assert from 'node:assert/strict'
import test from 'node:test'
import { across, angle, forward } from './axes.js'
import { fieldingEvents } from './events.js'
import { soleHeight, studShift } from './legs.js'
import { wholeGame } from './replay-fixtures.js'
import { STATURE } from './profiles.js'
import { review } from './review.js'
import { fieldingAt } from './tags.js'
import { poseAt } from './tracks.js'

// A return throw on open grass followed by a straight carry. The
// recording cuts mid-stride, without a final standing sample.
function carry(speed, throwingSide, stature) {
  const track = [[0, [0, 64, 0], 0], [2, [0, 64, 0], 0], [8, [0, 64 - 6 * speed, 0], 0]]
  const actor = { id: 6, fielding: true, track, throwingSide, physique: { stature } }
  const ball = [0, 2, 2.05, 8].map(t => [
    t, [0, t < 2 ? 90 : 64 - (t - 2) * speed, 1.2], [0, 0, 0],
  ])
  const play = { actors: [actor], catches: [{ id: actor.id, at: 2 }], ball, duration: 8 }
  const events = fieldingEvents(play, 0.5)
  return t => fieldingAt(play, events, t, 0.5)
}

const span = values => Math.max(...values) - Math.min(...values)

test('walking in rolls from heel to toe with a planted shoe and opposite arm swing', () => {
  for (const [speed, side] of [[0.8, 1], [1.38, -1], [1.38, 1]]) {
    const sample = carry(speed, side, STATURE[side < 0 ? 1 : 0])
    const support = [null, null]
    const free = [], glove = [], height = [], pitch = []
    let landings = 0, overlap = 0, opposite = 0
    for (let i = 0; i <= 480; i++) {
      const { pose, ball } = sample(4 + i / 120)
      const { legs, arms, gloveArm, pelvis } = pose
      assert.equal(ball, arms[gloveArm].hand)
      assert.ok(pose.glove.close > 0.6)
      height.push(pelvis.z)
      const swing = pelvis.y - arms[1 - gloveArm].hand.y
      free.push(swing)
      glove.push(pelvis.y - ball.y)
      if (swing * (legs[1 - gloveArm].ankle.y - legs[gloveArm].ankle.y) > 0) opposite++
      for (const [j, leg] of legs.entries()) {
        const { ankle, toe, heel } = leg
        assert.ok(Math.abs(ankle.x) < 0.14, 'stay under the hip through the final swing')
        const gap = ankle.z - soleHeight(heel)
        assert.ok(gap >= -1e-6 && gap < 0.09)
        if (gap > 1e-5) {
          support[j] = null
          continue
        }
        const stud = ankle.clone().addScaledVector(forward(toe), -studShift(heel)).setZ(0)
        pitch.push(heel)
        if (!support[j]) {
          support[j] = stud
          landings++
        }
        assert.ok(stud.distanceTo(support[j]) < 0.001, 'support slips')
      }
      assert.ok(support.some(Boolean), 'walk has a flight phase')
      if (support.every(Boolean)) overlap++
    }
    assert.ok(landings >= 7 && landings <= 10 && overlap > 20)
    assert.ok(Math.min(...pitch) < -0.1 && Math.max(...pitch) > 0.35)
    assert.ok(opposite > 380 && span(free) > 0.21 * speed && span(free) > span(glove))
    assert.ok(span(height) > 0.023 && span(height) < 0.06)
  }
})

test('a return jog has the same steps through the turn at 30, 60 and 120 Hz and in reverse', () => {
  const sample = carry(3.5, 1, 1)
  const frames = hz => Array.from({ length: 6 * hz + 1 }, (_, i) => sample(2 + i / hz).pose)
  const expected = frames(30)
  for (const hz of [60, 120]) {
    const poses = frames(hz)
    assert.deepEqual(poses.filter((_, i) => i % (hz / 30) === 0), expected)
  }
  for (let i = expected.length - 1; i >= 0; i--) assert.deepEqual(sample(2 + i / 30).pose, expected[i])
})

test('fielders jogging in with the last throw leave the wide catch stance', ctx => {
  const { park, plays } = wholeGame(3)
  let checked = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const e of events) {
      if (e.throwAt != null || e.heldAt == null || e.diving || e.riseAt || e.bag ||
          e.tags.length || e.touches.length || (e.actor.id & 127) <= 2) continue
      const root = t => poseAt(e.actor.track, t).position
      const start = e.at + 1.75
      const end = start + 2
      if (end > play.duration || root(start).distanceTo(root(end)) < 6) continue
      // Not a man who stops: he sets his feet apart again.
      if (root(end - 0.2).distanceTo(root(end)) < 0.5) continue
      const along = root(end).sub(root(start)).normalize()
      const wide = across(angle(along))
      const hands = []
      let steps = 0, flight = 0
      const down = [false, false]
      for (let i = 0; i < 120; i++) {
        const t = start + i / 60
        const { pose, ball } = fieldingAt(play, events, t, timing.contact, park.base)
        assert.equal(ball, pose.arms[pose.gloveArm].hand)
        hands.push(pose.arms[1 - pose.gloveArm].hand.clone().sub(pose.pelvis).dot(along))
        for (const [j, leg] of pose.legs.entries()) {
          assert.ok(Math.abs(leg.ankle.clone().sub(root(t)).dot(wide)) < 0.15)
          const contact = leg.ankle.z - soleHeight(leg.heel) < 0.001
          if (contact && !down[j]) steps++
          down[j] = contact
        }
        if (!down.some(Boolean)) flight++
      }
      assert.ok(steps >= 5 && steps <= 7 && flight > 0 && flight < 60)
      assert.ok(span(hands) > 0.35)
      checked++
    }
  }
  assert.ok(checked, 'need a sustained return jog')
  ctx.diagnostic(`${checked} return jogs`)
})
