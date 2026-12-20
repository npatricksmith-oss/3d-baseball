import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { swingPose } from './swing.js'

// A hitter who swings and leaves the box, on a ball in play or a foul he
// starts to run out. His legs are two solid things: one cannot pass
// through the other on the way out. Whole games supply the swings, from
// both boxes, and plays are found by what happens on them.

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

// Shin and lower thigh are each about 10 cm through, so their middles
// this close already brush. Closer than this and one is inside the other.
const CLEAR = 0.06
const left = { first: 0, third: 0 }

for (const seed of [1, 2]) {
  test('a hitter leaving the box never puts one leg through the other, game ' + seed, () => {
    const { park, plays } = wholeGame(seed)
    for (const play of plays) {
      const { batting } = review(play)
      if (!batting || !play.pitch.swing) continue
      const hitter = play.actors.find((a) => a.id === play.batter)
      const [x, y] = hitter.track[0][1]
      if (!hitter.track.some(([, p]) => Math.hypot(p[0] - x, p[1] - y) > 0.3)) continue
      left[x > 0 ? 'first' : 'third']++
      const until = Math.min(play.duration, batting.finish + 1.5)
      for (let t = batting.contact; t <= until; t += 0.01) {
        const [a, b] = swingPose(play, hitter, t, batting, park.base).legs
        const at = ' at ' + t.toFixed(2) + ' s of play ' + play.index + ' (' + play.summary + ')'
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
  })
}

test('the games had hitters leaving both boxes to check', () => {
  assert.ok(left.first >= 10, 'only ' + left.first + ' left the first-base-side box')
  assert.ok(left.third >= 10, 'only ' + left.third + ' left the third-base-side box')
})
