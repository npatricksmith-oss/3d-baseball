import assert from 'node:assert/strict'
import test from 'node:test'
import { shoulderCap, solveArm } from './arms.js'
import { playerPose } from './defense.js'
import { soleHeight } from './legs.js'
import { gamesUntil } from './movement-fixtures.js'
import { profile } from './profiles.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'

// Balls caught over the head (#254), as shares of the man's size: 1 is a man of
// average height. Up to here he needs only his arm, and up to here his toes too.
const FLAT = 2.2
const TOES = 2.35

function highCatches({ park, plays }) {
  return plays.flatMap((play) => {
    const { timing, events } = review(play)
    if (!timing) return []
    return events.flatMap((event) => {
      const { stature } = profile(event.actor)
      const high = event.height / stature
      if (high < 1.95 || event.bag || event.diving || event.receive || event.reachOnly || event.riseAt != null) return []
      const at = (dt) => {
        const pose = playerPose(play, event.actor, event.at + dt, timing.contact, events, park.base)
        pose.off = Math.min(...pose.legs.map(({ ankle, heel }) => ankle.z - soleHeight(heel)))
        return pose
      }
      return [{ name: `play ${play.index} (${play.summary}), ${event.height.toFixed(2)} m`, event, high, stature, at }]
    })
  })
}

// Twelve games have about 50 high balls in reach; in fewer, one man in stride weighs too much.
const games = await gamesUntil([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], [
  (game) => highCatches(game).some(({ high }) => high > 2.5),
  (game) => highCatches(game).some(({ high, event }) => high > 2.1 && event.terminal),
], 100, wholeGames)
const catches = games.flatMap(highCatches)
const find = (what, test) => {
  const found = catches.filter(test)
  assert.ok(found.length, 'no ' + what)
  return found
}

test('the glove meets a high ball at the height in the recording', (t) => {
  for (const { name, event, stature, at } of catches) {
    const pose = at(0)
    const arm = pose.arms[pose.gloveArm]
    const shoulder = shoulderCap(pose, arm)
    const from = shoulder.clone()
    solveArm(arm, shoulder, pose.gloveArm ? 1 : -1, stature, pose.glove)
    assert.ok(arm.hand.distanceTo(event.point) < 0.03, name + ' misses')
    assert.ok(shoulder.distanceTo(from) < 0.06, name + ' arm too long')
  }
  t.diagnostic(catches.length + ' catches')
})

test('he keeps a foot on the ground for a ball he can reach', (t) => {
  const found = find('high balls in reach', ({ high }) => high < TOES)
  // A man on the run can have both feet up in the middle of a stride.
  const up = found.filter(({ at }) => at(0).off > 0.03)
  assert.ok(up.length <= 0.1 * found.length, up.map(({ name }) => name).join('\n'))
  t.diagnostic(`${found.length} catches, ${up.length} in stride`)
})

test('he goes up on his toes before he leaves the ground', (t) => {
  const found = find('balls near the top of his reach', ({ high }) => high > FLAT + 0.1)
  let jumps = 0
  for (const { name, high, stature, at } of found) {
    const { legs, off } = at(0)
    assert.ok(Math.max(...legs.map((leg) => leg.heel)) > 0.2, name + ' flat on his feet')
    if (high > 2.5) {
      jumps++
      assert.ok(off > 0.05, name + ' no jump')
    }
    assert.ok(off < Math.max(0.03, (high - FLAT) * stature + 0.05) + 0.1, `${name} jumps ${off.toFixed(2)} m`)
  }
  assert.ok(jumps, 'no jumps')
  t.diagnostic(`${found.length} catches, ${jumps} jumps`)
})

test('he comes down again, also when the catch ends the play', (t) => {
  for (const { name, at } of catches) {
    let low = Infinity
    for (let dt = 0.3; dt <= 0.7; dt += 0.05) low = Math.min(low, at(dt).off)
    assert.ok(low < 0.02, `${name} stays ${low.toFixed(2)} m up`)
  }
  t.diagnostic(catches.length + ' catches')
})
