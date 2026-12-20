import test from 'node:test'
import assert from 'node:assert/strict'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { swingPose } from './swing.js'
import { profile } from './profiles.js'
import { soleHeight } from './legs.js'

// Pitches the hitter never offers at. Whole games supply them: most end
// with him still in the box, and a few with first base given to him
// (ball four, hit by the pitch). Plays are found by what happens on them.
const flat = soleHeight(0)
const lean = ({ neck, pelvis }) =>
  (Math.atan2(Math.hypot(neck.x - pelvis.x, neck.y - pelvis.y), neck.z - pelvis.z) * 180) / Math.PI
let stayed = 0
let given = 0

for (const seed of [1, 2, 3]) {
  test('a hitter who takes a pitch keeps his feet down and is given first base at a jog, game ' + seed, () => {
    const { park, plays } = wholeGame(seed)
    for (const play of plays) {
      const { batting } = review(play)
      if (!batting || play.pitch.swing) continue
      const hitter = play.actors.find((a) => a.id === play.batter)
      const { stature } = profile(hitter)
      const pose = (t) => swingPose(play, hitter, t, batting, park.base)
      const at = (t) => ' at ' + t.toFixed(2) + ' s of play ' + play.index + ' (' + play.summary + ')'
      const stance = pose(0)
      const [x, y] = hitter.track[0][1]
      const moved = hitter.track.findIndex(([, p]) => p[0] !== x || p[1] !== y)
      // He stands where he is until the recording sends him, if it does.
      const went = moved < 0 ? Infinity : hitter.track[moved - 1][0]
      const end = moved < 0 ? batting.finish : play.duration
      for (let t = 0; t <= end; t += 0.01) {
        const now = pose(t)
        if (t < went) {
          // No stride, no hop and no swing: the pitch went by.
          for (const leg of now.legs)
            assert.ok(leg.ankle.z < flat + 0.005, 'a foot is off the ground' + at(t))
          assert.ok(Math.abs(now.hips - stance.hips) < 0.6, 'his hips turn as in a swing' + at(t))
        } else {
          // An easy jog to first, upright. He is not beating out a grounder.
          assert.ok(lean(now) < 30, 'he leans ' + lean(now).toFixed(0) + ' degrees' + at(t))
          assert.ok(now.pelvis.z > 0.88 * stature, 'he crouches' + at(t))
          for (const leg of now.legs)
            assert.ok(leg.ankle.z < 0.5, 'a foot comes up to ' + leg.ankle.z.toFixed(2) + ' m' + at(t))
        }
      }
      if (moved < 0) {
        // The take ends as it began, in his stance, ready for the next pitch.
        const last = pose(batting.finish)
        assert.ok(last.pelvis.distanceTo(stance.pelvis) < 0.01, 'he does not settle back' + at(batting.finish))
        assert.ok(Math.abs(last.hips - stance.hips) < 0.05, 'he ends turned' + at(batting.finish))
        stayed++
      } else given++
    }
  })
}

test('the games had taken pitches and hitters given first base to check', () => {
  assert.ok(stayed >= 50, 'only ' + stayed + ' taken pitches')
  assert.ok(given >= 3, 'only ' + given + ' hitters given first base')
})
