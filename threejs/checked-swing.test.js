import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { batDrop, leaves } from './bat-drop.js'
import { soleHeight } from './legs.js'
import { profile } from './profiles.js'
import { checkedSwings } from './replay-fixtures.js'
import { review } from './review.js'
import { swingPose } from './swing.js'

// Swings the hitter starts and holds up. The game stops his bat before
// the moment the swing was timed to meet the ball. Most end with him
// still in the box. On ball four he is given first base.
const { park } = JSON.parse(readFileSync('public/replay.json'))
const flat = soleHeight(0)
const lean = ({ neck, pelvis }) =>
  (Math.atan2(Math.hypot(neck.x - pelvis.x, neck.y - pelvis.y), neck.z - pelvis.z) * 180) / Math.PI
// How far the hips have opened toward the pitcher from where the stance had them.
const opened = (now, stance) => Math.atan2(Math.sin(now.hips - stance.hips), Math.cos(now.hips - stance.hips))
const heldUp = checkedSwings.filter((p) => p.pitch.swing && p.bat.at(-1)[0] < p.pitch.swing[1])
const seen = { stayed: new Set(), given: new Set() }

test('a hitter who holds up his swing brings the bat back and steps back into his stance', () => {
  assert.equal(heldUp.length, checkedSwings.length, 'a saved play is not a held-up swing')
  for (const play of heldUp) {
    const { batting } = review(play)
    const hitter = play.actors.find((a) => a.id === play.batter)
    const { stature } = profile(hitter)
    const pose = (t) => swingPose(play, hitter, t, batting, park.base)
    const at = (t) => ' at ' + t.toFixed(2) + ' s of play ' + play.index + ' (' + play.summary + ')'
    assert.ok(batting.checked && !batting.take, 'not read as a held-up swing' + at(0))
    const stance = swingPose(play, hitter, 0, batting, park.base, true)
    for (const [i, leg] of pose(-0.6).legs.entries())
      assert.ok(leg.ankle.distanceTo(stance.legs[i].ankle) < 0.04, 'he steps back to another place' + at(0))
    const stopped = pose(batting.finish)
    const went = leaves(hitter.track)
    const box = Math.sign(hitter.track[0][1][0])
    ;(went == null ? seen.stayed : seen.given).add(box)
    // He is back in his stance 0.59 s after the bat stopped. Sent to first,
    // he starts to turn that way a tenth of a second before he moves.
    const back = batting.finish + 0.59
    const until = went ?? Math.max(play.duration, back + 0.5)
    let settled = 0
    for (let t = batting.finish; t < until; t += 0.01) {
      const now = pose(t)
      // No swing follows: the hips go no further round, the back foot
      // stays where it was and the front foot only steps back.
      if (t < until - 0.1) assert.ok(opened(now, stance) < Math.max(0, opened(stopped, stance)) + 0.02, 'his hips keep turning' + at(t))
      assert.ok(now.legs[0].ankle.z < stopped.legs[0].ankle.z + 0.005, 'his back foot comes up' + at(t))
      assert.ok(now.legs[1].ankle.z < flat + 0.08, 'his front foot comes up' + at(t))
      assert.ok(now.arms.every((arm) => arm.grip), 'a hand is off the bat' + at(t))
      if (t < back || t > until - 0.1 + 1e-6) continue
      settled++
      for (const [i, leg] of now.legs.entries())
        assert.ok(leg.ankle.distanceTo(stance.legs[i].ankle) < 0.01, 'a foot is out of his stance' + at(t))
      assert.ok(Math.abs(opened(now, stance)) < 0.05, 'he is still turned' + at(t))
    }
    assert.ok(settled, 'he was sent to first before he was back in his stance' + at(until))
    const drop = batDrop(play, hitter, batting)
    if (went == null) {
      assert.equal(drop, null, 'he lets go of the bat' + at(until))
      continue
    }
    // Given first base, he tosses the bat aside as he goes and jogs
    // down the line upright. He is not beating out a grounder.
    assert.equal(drop.kind, 'walk', 'he drops the bat as after a swing' + at(went))
    assert.equal(drop.at, went, 'he lets go of the bat before he goes' + at(drop.at))
    for (let t = went; t <= play.duration; t += 0.01) {
      const now = pose(t)
      assert.ok(lean(now) < 30, 'he leans ' + lean(now).toFixed(0) + ' degrees' + at(t))
      assert.ok(now.pelvis.z > 0.88 * stature, 'he crouches' + at(t))
      for (const leg of now.legs)
        assert.ok(leg.ankle.z < 0.5, 'a foot comes up to ' + leg.ankle.z.toFixed(2) + ' m' + at(t))
    }
  }
})

test('the saved held-up swings cover both boxes, staying and given first base', () => {
  for (const [what, boxes] of Object.entries(seen))
    assert.deepEqual([...boxes].sort(), [-1, 1], 'held-up swings that ' + what + ' cover boxes ' + [...boxes])
})
