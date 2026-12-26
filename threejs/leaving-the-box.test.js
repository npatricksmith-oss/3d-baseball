import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { swingPose } from './swing.js'

// A hitter who leaves the box: on a ball in play, on a foul he starts to
// run out, or at a walk to a base he was given. His legs are two solid
// things: one cannot pass through the other on the way out. Whole games
// supply the hitters, from both boxes, and plays are found by what
// happens on them.

// The shortest distance between two straight bones, each given by its ends.
function apart(p1, q1, p2, q2) {
  const d1 = q1.clone().sub(p1)
  const d2 = q2.clone().sub(p2)
  const r = p1.clone().sub(p2)
  const a = d1.lengthSq()
  const e = d2.lengthSq()
  const b = d1.dot(d2)
  const c = d1.dot(r)
  const f = d2.dot(r)
  const den = a * e - b * b
  const clamp = (v) => Math.max(0, Math.min(1, v))
  let s = den > 1e-12 ? clamp((b * f - c * e) / den) : 0
  let u = (b * s + f) / e
  if (u < 0) {
    u = 0
    s = clamp(-c / a)
  } else if (u > 1) {
    u = 1
    s = clamp((b - c) / a)
  }
  return p1.clone().addScaledVector(d1, s).distanceTo(p2.clone().addScaledVector(d2, u))
}

// Shin and lower thigh are each about 10 cm through, so with their
// middles this far apart there is daylight between them.
const CLEAR = 0.12
const ran = { first: 0, third: 0 }
const walked = { first: 0, third: 0 }
// Few hitters are given first base, so play on until some have walked out of each box.
const enough = () => ['first', 'third'].every((box) => ran[box] >= 10 && walked[box] >= 2)

test('a hitter leaving the box never puts one leg through the other', () => {
  for (let seed = 1; seed <= 2 || (seed <= 12 && !enough()); seed++) {
    const { park, plays } = wholeGame(seed)
    for (const play of plays) {
      const { batting } = review(play)
      if (!batting) continue
      const hitter = play.actors.find((a) => a.id === play.batter)
      const [x, y] = hitter.track[0][1]
      if (!hitter.track.some(([, p]) => Math.hypot(p[0] - x, p[1] - y) > 0.3)) continue
      const box = x > 0 ? 'first' : 'third'
      // His first steps: from the swing, or from when the recording sends
      // a hitter who took the pitch on his way.
      const swung = Boolean(play.pitch.swing)
      const moved = hitter.track.findIndex(([, p]) => p[0] !== x || p[1] !== y)
      const from = swung ? batting.contact : hitter.track[moved - 1][0]
      const until = Math.min(play.duration, swung ? batting.finish + 1.5 : from + 2.5)
      if (swung) ran[box]++
      else walked[box]++
      for (let t = from; t <= until; t += 0.01) {
        const [a, b] = swingPose(play, hitter, t, batting, park.base).legs
        const at = ' at ' + t.toFixed(2) + ' s of game ' + seed + ', play ' + play.index + ' (' + play.summary + ')'
        const shins = apart(a.knee, a.ankle, b.knee, b.ankle)
        assert.ok(shins > CLEAR, 'his shins are ' + (shins * 100).toFixed(1) + ' cm apart' + at)
        // The thighs meet at the hips anyway: look below their top part.
        for (const [shin, thigh] of [[a, b], [b, a]]) {
          const low = new V().lerpVectors(thigh.hip, thigh.knee, 0.4)
          const gap = apart(shin.knee, shin.ankle, low, thigh.knee)
          assert.ok(gap > CLEAR, 'a shin is ' + (gap * 100).toFixed(1) + ' cm from the other thigh' + at)
        }
      }
    }
  }
})

test('the games had hitters running and walking out of both boxes to check', () => {
  for (const box of ['first', 'third']) {
    assert.ok(ran[box] >= 10, 'only ' + ran[box] + ' ran out of the ' + box + '-base-side box')
    assert.ok(walked[box] >= 2, 'only ' + walked[box] + ' walked out of the ' + box + '-base-side box')
  }
})
