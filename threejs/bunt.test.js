import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { shoulderCap } from './arms.js'
import { gripChain } from './bat-arm.js'
import { profile } from './profiles.js'
import { bunts } from './replay-fixtures.js'
import { review } from './review.js'
import { swingBat, swingPose } from './swing.js'

const { park } = JSON.parse(readFileSync('public/replay.json'))
const deg = 180 / Math.PI
const apart = (a, b) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b))) * deg
const all = bunts.map((play) => {
  const { batting } = review(play)
  const hitter = play.actors.find((a) => a.id === play.batter)
  const pose = (t) => swingPose(play, hitter, t, batting, park.base)
  const at = (t) => ` at ${t.toFixed(2)} s of "${play.summary}" (play ${play.index})`
  return { play, batting, hitter, pose, at, stature: profile(hitter).stature }
})

test('the saved bunts are of every kind', () => {
  for (const side of [-1, 1])
    for (const stays of [true, false])
      assert.ok(all.some(({ batting, hitter }) =>
        Math.sign(hitter.track[0][1][0]) === side && batting.checked === stays), 'a kind is missing')
})

test('he squares to the pitcher, sits, and slides his top hand up the bat', () => {
  for (const { play, batting, hitter, pose, at, stature } of all) {
    if (play.pitch.bunt.back != null) continue
    const { contact, launch } = batting
    const [stance, meets] = [pose(launch - 0.1), pose(contact)]
    assert.ok(apart(meets.chest, stance.chest) > 40, 'his chest does not turn to the pitcher' + at(contact))
    assert.ok(stance.pelvis.z - meets.pelvis.z > 0.08 * stature, 'he does not bend his knees' + at(contact))
    const bat = swingBat(play, hitter, contact)
    const [top, bottom] = meets.arms.map((arm, i) => gripChain(arm, i ? 1 : -1, stature).wrist)
    assert.ok(top.distanceTo(bottom) > 0.25, 'his hands are together' + at(contact))
    assert.ok(bat.position.z < meets.neck.z, 'he holds the bat above his shoulders' + at(contact))
  }
})

test('both hands are on the bat until the ball is on its way, and his arms reach it', () => {
  for (const { batting, pose, at, stature } of all) {
    const until = batting.checked ? batting.finish : batting.contact + 0.12
    for (let t = batting.launch - 0.2; t < until; t += 1 / 30) {
      const now = pose(t)
      for (const [i, arm] of now.arms.entries()) {
        assert.ok(arm.grip, 'a hand is off the bat' + at(t))
        const gap = gripChain(arm, i ? 1 : -1, stature).cap.distanceTo(shoulderCap(now, arm))
        assert.ok(gap < 0.11, `his arm ends ${gap.toFixed(2)} m from his shoulder` + at(t))
      }
    }
  }
})

test('his body moves without jumps from his stance to his first steps', () => {
  const h = 1 / 60
  for (const { play, batting, pose, at } of all)
    for (let t = batting.launch - 0.4; t < Math.min(batting.finish + 0.6, play.duration - h); t += h) {
      const [a, b, c] = [pose(t - h), pose(t), pose(t + h)]
      for (const part of ['neck', 'pelvis']) {
        const jump = a[part].clone().add(c[part]).addScaledVector(b[part], -2).length() / h / h
        assert.ok(jump < 330, `his ${part} jumps (${jump.toFixed(0)} m/s2)` + at(t))
      }
    }
})

test('a hitter who stays in the box goes back into his stance', () => {
  for (const { play, batting, pose, at } of all) {
    if (!batting.checked) continue
    const [, home] = play.pitch.bunt.home
    const [before, after] = [pose(batting.launch - 0.05), pose(home + 0.1)]
    for (const part of ['neck', 'pelvis'])
      assert.ok(after[part].distanceTo(before[part]) < 0.08, `his ${part} is not back` + at(home))
    for (const [i, leg] of after.legs.entries())
      assert.ok(leg.ankle.distanceTo(before.legs[i].ankle) < 0.08, 'a foot is not back' + at(home))
    assert.ok(apart(after.chest, before.chest) < 12, 'his chest is not back' + at(home))
  }
})
