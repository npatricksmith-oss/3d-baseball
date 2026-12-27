import test from 'node:test'
import assert from 'node:assert/strict'
import { catcherDone } from './catcher.js'
import { easeDown } from './ease-down.js'
import { impacts } from './impacts.js'
import { kneeUp } from './knee-throw.js'
import { profile } from './profiles.js'
import { wholeGame } from './replay-fixtures.js'
import { hitterReset, returnAt, returnThrow } from './return-throw.js'
import { review } from './review.js'
import { fieldingAt } from './tags.js'

const { park, plays } = wholeGame(26416)
const all = plays.map((raw, i) => {
  const next = plays[i + 1]
  const before = easeDown(raw, park, next)
  return { raw, next, before, play: returnThrow(before, next), name: `play ${i}` }
})
const thrown = all.filter(({ play }) => play.returnThrow)
const step = 1 / 60
const role = (id) => id & 127

test('every pitch he catches cleanly goes back to the pitcher, and nothing else does', () => {
  assert.ok(thrown.length, 'no throw back found')
  let menOn = 0, stayed = 0
  for (const { raw, play, before, name } of all) {
    const { pitch } = raw
    const event = review(raw).events[0]
    const over = pitch.after.outs >= 3 || pitch.after.inning !== pitch.before.inning || pitch.after.top !== pitch.before.top
    const wanted = pitch.contact == null && event?.receive && !over && !pitch.hitBatter
    if (!play.returnThrow) {
      assert.equal(play, before, name)
      stayed++
      continue
    }
    assert.ok(wanted, `${name}: ${pitch.call} thrown back`)
    if (pitch.before.bases.some((id) => id != null)) menOn++
  }
  assert.ok(menOn, 'no throw back with men on')
  assert.ok(stayed, 'no play without one')
})

test('it changes nothing that was recorded and leaves time for the held catch', () => {
  for (const { before, play, name } of thrown) {
    const plan = play.returnThrow
    for (const key of ['ball', 'actors', 'catches', 'pitch', 'bat']) assert.equal(play[key], before[key], name)
    assert.ok(play.duration >= before.duration, name)
    assert.equal(play.recordedEnd, before.recordedEnd ?? before.duration, name)
    assert.ok(plan.from < catcherDone(play, review(play).events[0]), name)
    assert.ok(plan.throwAt < plan.at && plan.at < plan.end && plan.end <= play.duration, name)
  }
})

test('the ball goes from his mitt to his hand to the pitcher, without a jump', () => {
  for (const { play, name } of thrown) {
    const { from, throwAt, at, end, seen } = play.returnThrow
    let last = fieldingAt(play, seen.events, from - 1e-6, seen.events[0].at).ball.clone()
    for (let t = from; t <= end; t += step) {
      const { ball } = returnAt(play, t, park.base, park)
      const speed = ball.distanceTo(last) / step
      assert.ok(speed < 26, `${name}: ball at ${speed.toFixed(0)} m/s at ${(t - from).toFixed(2)}`)
      last = ball.clone()
    }
    const hand = (t, id, arm) => {
      const pose = returnAt(play, t, park.base, park).poses.get(id)
      return pose.arms[arm === 'glove' ? pose.gloveArm : 1 - pose.gloveArm].hand
    }
    const { catcher, pitcher } = play.returnThrow
    const released = returnAt(play, throwAt, park.base, park).ball
    assert.ok(released.distanceTo(hand(throwAt - 1e-4, catcher.id, 'bare')) < 0.03, `${name}: release`)
    const caught = returnAt(play, at - 1e-4, park.base, park).ball
    const mitt = hand(at, pitcher.id, 'glove')
    assert.ok(Math.hypot(caught.x - mitt.x, caught.y - mitt.y) < 0.03, `${name}: catch`)
  }
})

// A live game gets its next pitch only after this one is over.
const live = thrown.map(({ before, name }) => ({ play: returnThrow(before), name: `live ${name}` }))

test('he comes up on his knees to throw and both are ready for the next pitch, with no limb jumping', () => {
  let ready = 0
  for (const { play, name } of [...thrown, ...live]) {
    const { from, throwAt, end, seen, next, catcher, pitcher } = play.returnThrow
    const start = fieldingAt(play, seen.events, from, seen.events[0].at).pose
    const up = returnAt(play, throwAt, park.base, park).poses.get(catcher.id)
    const { stature } = profile(catcher)
    assert.ok(up.pelvis.z > 0.5 * stature && up.pelvis.z < 0.6 * stature, `${name}: hips at ${up.pelvis.z.toFixed(2)} m`)
    assert.ok(start.pelvis.z < up.pelvis.z, name)
    const down = up.legs.filter(({ knee }) => knee.z < 0.16).length
    assert.ok(down === (kneeUp(catcher) ? 1 : 2), `${name}: ${down} knees on the ground`)
    let last = null
    for (let t = from; t <= end + step; t += step) {
      const { poses } = returnAt(play, t, park.base, park)
      for (const [id, pose] of poses) {
        const was = last?.get(id)
        if (!was) continue
        const near = (a, b, limit, what) => assert.ok(a.distanceTo(b) < limit * step,
          `${name}: ${role(id) === 2 ? 'catcher' : 'pitcher'}'s ${what} at ${(a.distanceTo(b) / step).toFixed(1)} m/s, ${(t - from).toFixed(2)} s in`)
        near(pose.pelvis, was.pelvis, 5, 'belt')
        near(pose.neck, was.neck, 5, 'neck')
        for (const i of [0, 1]) {
          near(pose.legs[i].ankle, was.legs[i].ankle, 11, 'ankle')
          near(pose.legs[i].knee, was.legs[i].knee, 11, 'knee')
          near(pose.arms[i].hand, was.arms[i].hand, 26, 'hand')
          near(pose.arms[i].elbow, was.arms[i].elbow, 18, 'elbow')
        }
      }
      last = poses
    }
    if (next.ready) ready++
    for (const man of [catcher, pitcher]) {
      const goal = next.pose(man, park.base)
      const done = last.get(man.id)
      assert.ok(done.pelvis.distanceTo(goal.pelvis) < 0.01, `${name}: not back in his place`)
      for (const i of [0, 1]) assert.ok(done.legs[i].ankle.distanceTo(goal.legs[i].ankle) < 0.01, name)
    }
  }
  assert.ok(ready, 'no next pitch by the same two')
})

test('the hitter brings the bat back smoothly and the glove pops when the ball arrives', () => {
  let swings = 0
  for (const { play, next, name } of thrown) {
    const info = review(play)
    if (!info.batting.take) swings++
    let last = hitterReset(info.batting, info.batting.finish)
    assert.equal(last, info.batting.finish, name)
    for (let t = info.batting.finish; t <= play.duration; t += step) {
      const clock = hitterReset(info.batting, t)
      assert.ok(clock <= last && last - clock < 0.03, `${name}: bat jumps back`)
      last = clock
    }
    assert.equal(last, 0, `${name}: not back in his stance`)
    const pops = impacts(play, info, park, next).filter((c) => c.kind === 'return')
    assert.deepEqual(pops.map((c) => c.at), [play.returnThrow.at], name)
  }
  assert.ok(swings, 'no swing and a miss')
})
