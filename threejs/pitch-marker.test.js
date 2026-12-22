import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
import { BALL_RADIUS } from './ball-trail.js'
import { createPitchMarker, markAt, pitchLocation } from './pitch-marker.js'
import { wholeGame } from './replay-fixtures.js'
import { STRIKE_ZONE } from './strike-zone.js'

const { plays } = wholeGame(1)

test('every pitch is marked where it crosses the plate, red for strikes and blue for balls', (t) => {
  const { halfWidth, bottom, top } = STRIKE_ZONE
  const seen = {}
  let called = 0, agree = 0
  for (const play of plays) {
    const { call, contact } = play.pitch
    const mark = pitchLocation(play)
    if (call === 'Pickoff') {
      assert.equal(mark, null)
      continue
    }
    assert.ok(mark, call + ' has no location')
    seen[call] = (seen[call] ?? 0) + 1
    assert.equal(mark.strike, !['Ball', 'HitByPitch'].includes(call))
    assert.ok(mark.at > 0.25 && mark.at < 0.8, 'crosses at ' + mark.at)
    if (contact != null) assert.ok(mark.at <= contact + 1e-6, 'marked no later than contact')
    assert.ok(Math.abs(mark.x) < 2 && mark.z >= 0 && mark.z < 3, `at ${mark.x}, ${mark.z}`)
    if (call !== 'Ball' && call !== 'CalledStrike') continue
    const inBox = Math.abs(mark.x) <= halfWidth + BALL_RADIUS &&
      mark.z >= bottom - BALL_RADIUS && mark.z <= top + BALL_RADIUS
    called++
    agree += Number(inBox === mark.strike)
  }
  for (const call of ['Ball', 'CalledStrike', 'SwingingStrike', 'Foul', 'InPlay']) assert.ok(seen[call], 'no ' + call)
  // The box is one fixed size, so a very tall or short hitter's edge pitch can differ.
  assert.ok(agree / called > 0.9, `marks agree with the box on ${agree}/${called}`)
  t.diagnostic(`${JSON.stringify(seen)}, box and call agree on ${agree}/${called}`)
})

test('the mark appears at the plate and stays until the pitcher starts his next motion', () => {
  let carried = 0, cleared = 0
  plays.forEach((play, i) => {
    const mark = pitchLocation(play), previous = plays[i - 1]
    if (mark) {
      assert.notEqual(markAt(play, mark.at - 0.001, previous), mark)
      assert.equal(markAt(play, mark.at, previous), mark)
      assert.equal(markAt(play, play.duration, previous), mark)
    }
    if (!previous) return
    const early = markAt(play, play.deliveryStart, previous)
    if (previous.batter === play.batter) {
      assert.equal(early, pitchLocation(previous))
      carried++
    } else {
      assert.equal(early, null)
      cleared++
    }
    assert.equal(markAt(play, -1, previous), null)
  })
  assert.ok(carried && cleared)
})

test('the marker is a baseball-sized disc on the strike-zone plane', () => {
  const world = new T.Group()
  const show = createPitchMarker(world)
  const group = world.getObjectByName('pitch-marker')
  assert.equal(group.visible, false)
  show({ x: 0.3, z: 0.9, strike: true })
  assert.deepEqual(group.position.toArray(), [0.3, STRIKE_ZONE.plateY, 0.9])
  const [disc] = group.children
  assert.equal(disc.geometry.parameters.radius, BALL_RADIUS)
  assert.ok(disc.material.color.r > disc.material.color.b, 'strike is red')
  show({ x: 0.3, z: 0.9, strike: false })
  assert.ok(disc.material.color.b > disc.material.color.r, 'ball is blue')
  show(null)
  assert.equal(group.visible, false)
})
