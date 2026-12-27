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
  test('a hitter who takes a pitch strides as on a swing, holds still and is given first base at a jog, game ' + seed, () => {
    const { park, plays } = wholeGame(seed)
    for (const play of plays) {
      const { batting } = review(play)
      // He does not take a pitch that he squares round to bunt (bunt.test.js).
      if (!batting || play.pitch.swing || play.pitch.bunt) continue
      const hitter = play.actors.find((a) => a.id === play.batter)
      const { stature } = profile(hitter)
      const pose = (t) => swingPose(play, hitter, t, batting, park.base)
      const at = (t) => ' at ' + t.toFixed(2) + ' s of play ' + play.index + ' (' + play.summary + ')'
      const stance = pose(-0.6)
      // When the ball is at the front of the plate.
      const plate = play.ball.find(([, p]) => p[1] < 0.44)?.[0] ?? batting.finish
      let up = 0
      const [x, y] = hitter.track[0][1]
      const moved = hitter.track.findIndex(([, p]) => p[0] !== x || p[1] !== y)
      // He stands where he is until the recording sends him, if it does.
      const went = moved < 0 ? Infinity : hitter.track[moved - 1][0]
      const end = moved < 0 ? batting.finish : play.duration
      for (let t = 0; t <= end; t += 0.01) {
        const now = pose(t)
        if (t < went) {
          // The same stride as on a swing (Q42), and no swing: the pitch went by.
          assert.ok(now.legs[0].ankle.z < flat + 0.005, 'his back foot is off the ground' + at(t))
          up = Math.max(up, now.legs[1].ankle.z - flat)
          if (t > plate - 0.05)
            assert.ok(now.legs[1].ankle.z < flat + 0.005, 'his front foot is still up' + at(t))
          // His hips turn away as he loads and hardly open.
          const opened = now.hips - stance.hips
          assert.ok(opened > -0.95 && opened < 0.25, 'his hips turn as in a swing' + at(t))
        } else {
          // An easy jog to first, upright. He is not beating out a grounder.
          assert.ok(lean(now) < 30, 'he leans ' + lean(now).toFixed(0) + ' degrees' + at(t))
          assert.ok(now.pelvis.z > 0.88 * stature, 'he crouches' + at(t))
          for (const leg of now.legs)
            // As in checked-swing.test.js: on film a jogger's shin is level behind him.
            assert.ok(leg.ankle.z < 0.72 * stature, 'a foot comes up to ' + leg.ankle.z.toFixed(2) + ' m' + at(t))
        }
      }
      assert.ok(up > 0.03, 'he does not stride' + at(0))
      if (moved < 0) {
        // He holds still over the plate, closed, with the bat back.
        const last = pose(batting.finish)
        assert.ok(last.pelvis.distanceTo(pose(batting.finish - 0.1).pelvis) < 0.02, 'he is still moving' + at(batting.finish))
        assert.ok(last.hips < stance.hips + 0.05, 'he ends turned to the pitcher' + at(batting.finish))
        // Then he steps back into his stance.
        const back = swingPose(play, hitter, 0, batting, park.base, true)
        for (const [i, leg] of back.legs.entries())
          assert.ok(leg.ankle.distanceTo(stance.legs[i].ankle) < 0.04, 'he does not step back' + at(batting.finish))
        assert.ok(back.pelvis.distanceTo(stance.pelvis) < 0.04, 'he does not settle back' + at(batting.finish))
        stayed++
      } else given++
    }
  })
}

test('the games had taken pitches and hitters given first base to check', () => {
  assert.ok(stayed >= 50, 'only ' + stayed + ' taken pitches')
  assert.ok(given >= 3, 'only ' + given + ' hitters given first base')
})
