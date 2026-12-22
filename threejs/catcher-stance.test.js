import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { catcherQuiet, catcherSettle, playerPose } from './defense.js'
import { catcherStance } from './catcher.js'
import { soleHeight } from './legs.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { setupStart } from './swing.js'

// Nathan, 2026-12-21: the catcher leans his chest farther forward over his
// knees and moves his feet a little while the pitcher gets ready. Check every
// pitch with a catcher in his crouch, in the default reel and a whole game.
function* setups() {
  const reel = JSON.parse(readFileSync('public/replay.json')).plays
  for (const play of [...reel, ...wholeGame(26416).plays]) {
    if (!play.pitch || play.pitch.call === 'Pickoff' || !play.ball?.length) continue
    const catcher = play.actors.find((a) => a.fielding && (a.id & 127) === 2)
    if (!catcher) continue
    // Match the viewer's clock for the moment the pitch ends.
    const { timing, events, ballEnd } = review(play)
    const contact = timing?.contact ?? events[0]?.at ?? Math.min(ballEnd, play.ball.at(-1)[0])
    const start = play.deliveryStart ?? setupStart
    const pose = (t) => playerPose(play, catcher, t, contact, events)
    yield { play, catcher, start, contact, pose }
  }
}

const hz = 120

test('the catcher leans forward over his knees from the setup to the release', () => {
  let checked = 0
  for (const { start, contact, pose, catcher } of setups()) {
    // He faces out from behind the plate toward the field.
    const [x, y] = catcher.track[0][1]
    const out = Math.hypot(x, y)
    for (let t = start; t <= 0; t += 0.05) {
      const { neck, pelvis } = pose(t)
      const spine = neck.clone().sub(pelvis)
      const ahead = -(spine.x * x + spine.y * y) / out
      const lean = (Math.atan2(ahead, spine.z) * 180) / Math.PI
      assert.ok(lean > 17 && lean < 30, `lean ${lean.toFixed(1)} deg at ${t.toFixed(2)} s`)
    }
    checked++
  }
  assert.ok(checked, 'no catcher setups found')
})

test('the catcher re-sets his feet on the dirt, then stays planted for the delivery', () => {
  let checked = 0,
    planted = 0
  const stances = new Set()
  for (const { play, catcher, start, pose } of setups()) {
    const stance = catcherStance(play, catcher)
    stances.add(stance)
    const set = pose(catcherQuiet)
    // A pitch far off the target can make him shift his feet to receive it.
    // Check the planted feet only on pitches without that shift.
    const shifts = pose(-0.12).legs.some((leg, j) => leg.ankle.distanceTo(set.legs[j].ankle) > 0.003)
    let moved = 0
    let previous = pose(start)
    for (let i = 0; start + i / hz <= 0; i++) {
      const t = start + i / hz
      const now = pose(t)
      const [left, right] = now.legs
      // His own steps never bring the shoes together or across.
      const apart = stance === 'primary' ? 0.32 : 0.44
      if (t < catcherQuiet) assert.ok(left.ankle.distanceTo(right.ankle) > apart, 'feet together at ' + t)
      for (const [j, leg] of now.legs.entries()) {
        if (t < catcherQuiet) {
          // A smooth path with no jumps between frames.
          assert.ok(leg.ankle.distanceTo(previous.legs[j].ankle) < 0.012, 'foot jumps at ' + t)
          const shift = Math.hypot(leg.ankle.x - set.legs[j].ankle.x, leg.ankle.y - set.legs[j].ankle.y)
          moved = Math.max(moved, shift)
          assert.ok(shift < 0.09, 'long step at ' + t)
          // Never under the dirt. A shoe off the dirt comes up a few centimetres at most.
          const rise = leg.ankle.z - soleHeight(leg.heel)
          assert.ok(rise > -0.002 && rise < 0.04, `sole ${rise.toFixed(3)} m at ${t}`)
          // On the balls of his feet: the heels stay a little off the dirt.
          // The foot behind a knee that is down stands on its toes.
          if (stance === 'knee' && j === now.gloveArm) assert.ok(leg.heel > 1.2 && leg.heel < 1.6, 'toes at ' + t)
          else assert.ok(leg.heel > 0.08 && leg.heel < 0.4, 'heel at ' + t)
        } else if (!shifts) {
          const d = leg.ankle.distanceTo(set.legs[j].ankle)
          assert.ok(d < 0.003, `foot moves ${d.toFixed(4)} m at ${t} on play ${play.index}`)
          assert.ok(Math.abs(leg.heel - set.legs[j].heel) < 0.001, 'heel moves at ' + t)
        }
      }
      previous = now
    }
    // Every setup long enough for a step shows at least one.
    if (catcherQuiet - start > 0.3) assert.ok(moved > 0.02, 'feet never move from ' + start)
    checked++
    if (!shifts) planted++
  }
  assert.ok(checked, 'no catcher setups found')
  assert.ok(planted, 'no pitch received without a shift')
  assert.ok(stances.has('knee') && stances.has('secondary'), 'both stances')
})

test('the catcher\'s own steps end before the pitcher lifts his leg', () => {
  for (let seed = 0; seed < 200; seed += 1.37)
    for (const from of [-4.9, -3.9, -2.4, -1.65, -1.4])
      for (const side of [-1, 1]) {
        const quiet = catcherSettle(seed, side, catcherQuiet, from)
        for (const t of [catcherQuiet, -1, -0.5, 0, 0.5])
          assert.deepEqual(catcherSettle(seed, side, t, from), quiet)
        assert.deepEqual([quiet.lateral, quiet.ahead, quiet.lift], [0, 0, 0])
      }
})
