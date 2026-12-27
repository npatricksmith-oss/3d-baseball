import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { batDrop, CHECK, CHECK_S, leaves } from './bat-drop.js'
import { batToss } from './bat-toss.js'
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

const deg = 180 / Math.PI
// The angle between his hitting stance and where he looks, toward the catcher.
const looksBack = (now, before) => Math.atan2(Math.sin(before.head - now.head), Math.cos(before.head - now.head)) * deg

test('a hitter who holds up his swing stops, looks the ball into the mitt and steps back into his stance', () => {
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
    const { finish, contact } = batting
    const stopped = pose(finish + 0.06)
    const went = leaves(hitter.track)
    const box = Math.sign(hitter.track[0][1][0])
    ;(went == null ? seen.stayed : seen.given).add(box)

    // His body is heavier than the bat. It slows down with it and never stops
    // dead: in 1/120 s his hips and shoulders change speed by less than 150
    // degrees a second.
    for (const part of ['hips', 'chest']) {
      const speed = (t) => (pose(t + 1 / 240)[part] - pose(t - 1 / 240)[part]) * 120 * deg
      for (let t = finish - 0.1; t < finish + 0.2; t += 1 / 120)
        assert.ok(Math.abs(speed(t + 1 / 120) - speed(t)) < 150, 'his ' + part + ' stop dead' + at(t))
    }

    // He is back in his stance CHECK_S after the bat stopped, if he is not
    // sent to first before that. Then he goes from where he stands, and
    // starts to turn that way a tenth of a second before he moves.
    const home = finish + CHECK_S
    const steps = home - CHECK.step
    // On the way there he tosses the bat away, from where it stopped (bat-toss.js).
    const lowers = batToss(play, hitter, batting)?.from ?? Infinity
    const until = went ?? Math.max(play.duration, home + 0.5)
    const returns = until >= home
    let settled = 0
    for (let t = finish + 0.06; t < until - 0.1; t += 0.01) {
      const now = pose(t)
      // No swing follows: the hips go no further round, the back foot
      // stays where it was and the front foot only steps back.
      assert.ok(opened(now, stance) < Math.max(0, opened(stopped, stance)) + 0.02, 'his hips keep turning' + at(t))
      assert.ok(now.legs[0].ankle.z < stopped.legs[0].ankle.z + 0.005, 'his back foot comes up' + at(t))
      assert.ok(now.legs[1].ankle.z < flat + 0.08, 'his front foot comes up' + at(t))
      assert.ok(now.arms[1].grip && (now.arms[0].grip || t > lowers), 'a hand is off the bat' + at(t))
      // The front foot stays where the stride put it until he steps back.
      if (t < steps || !returns)
        assert.ok(now.legs[1].ankle.distanceTo(stopped.legs[1].ankle) < 0.01, 'his front foot moves' + at(t))
      // He has turned his head to follow the ball into the mitt. Sent to
      // first, he looks up the line a little before he goes.
      if (t > contact + 0.06 && t < Math.min(steps, went == null ? steps : went - 0.3))
        assert.ok(looksBack(now, stance) > 40, 'he does not look at the ball' + at(t))
      if (t < home) continue
      settled++
      for (const [i, leg] of now.legs.entries())
        assert.ok(leg.ankle.distanceTo(stance.legs[i].ankle) < 0.01, 'a foot is out of his stance' + at(t))
      assert.ok(Math.abs(opened(now, stance)) < 0.05, 'he is still turned' + at(t))
      assert.ok(Math.abs(looksBack(now, stance)) < 5, 'he does not look at the pitcher again' + at(t))
    }
    if (returns && until > home + 0.12) assert.ok(settled, 'he is never back in his stance' + at(until))
    // He holds the bat over the plate while the pitch goes by. Then it is back
    // at his shoulder, where it was as he started.
    const hands = (t) => pose(t).arms[1].hand
    const off = (t) => hands(t).distanceTo(hands(batting.launch))
    assert.ok(hands(finish).distanceTo(hands(finish + CHECK.hold)) < 0.002, 'the bat does not stay stopped' + at(finish))
    const back = Math.min(steps, went ?? steps)
    if (back <= lowers) assert.ok(off(back) < 0.002, 'the bat is not back at his shoulder' + at(back))
    const drop = batDrop(play, hitter, batting)
    if (went == null) {
      assert.equal(drop, null, 'he lets go of the bat' + at(until))
      continue
    }
    // Given first base, he tosses the bat to the bat boy as he goes and jogs
    // down the line upright. He is not beating out a grounder.
    assert.equal(drop.kind, 'walk', 'he drops the bat as after a swing' + at(went))
    assert.ok(drop.at > went, 'he lets go of the bat before he goes' + at(drop.at))
    for (let t = went; t <= play.duration; t += 0.01) {
      const now = pose(t)
      assert.ok(lean(now) < 30, 'he leans ' + lean(now).toFixed(0) + ' degrees' + at(t))
      assert.ok(now.pelvis.z > 0.88 * stature, 'he crouches' + at(t))
      for (const leg of now.legs)
        // On film the shin of a jogger is level behind him, or a little higher (MOTION-REFERENCES.md, "Walk and jog").
        assert.ok(leg.ankle.z < 0.72 * stature, 'a foot comes up to ' + leg.ankle.z.toFixed(2) + ' m' + at(t))
    }
  }
})

test('the saved held-up swings cover both boxes, staying and given first base', () => {
  for (const [what, boxes] of Object.entries(seen))
    assert.deepEqual([...boxes].sort(), [-1, 1], 'held-up swings that ' + what + ' cover boxes ' + [...boxes])
})
