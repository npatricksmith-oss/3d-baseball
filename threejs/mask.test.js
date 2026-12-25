import test from 'node:test'
import assert from 'node:assert/strict'
import { Line3, Vector3 as V } from 'three'
import { headCentre, headTurnOf, helmetPivot } from './head.js'
import { MASK, maskPlan } from './mask.js'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'

// Pop-ups near the plate come about once in two games. Search whole games
// until there are six of them (#233), and the catcher has caught one.
const ups = [], others = []
const caught = () => ups.filter(({ plan, events }) => events[0]?.actor.id === plan.catcher.id && events[0].caughtInAir)
for (let seed = 1; (ups.length < 6 || !caught().length) && seed < 40; seed += 4) {
  for (const { plays, park } of await wholeGames([seed, seed + 1, seed + 2, seed + 3]))
    plays.forEach((recorded, i) => {
      if (recorded.pitch?.contact == null) return
      const play = stagedPlay(recorded, park, plays[i + 1])
      const info = review(play)
      const { contact } = info.timing
      const plan = maskPlan(play, info.events, contact)
      const catcher = play.actors.find((a) => a.fielding && (a.id & 127) === 2)
      const pose = (t) => momentAt(play, t, info, park).poseOf(catcher)
      const row = { play, plan, contact, events: info.events, pose, name: `game ${seed}+, pitch ${play.index} (${play.summary})` }
      ;(plan ? ups : others).push(row)
    })
}
const gapTo = (p, a, b) => new Line3(a, b).closestPointToPoint(p, true, new V()).distanceTo(p)
const bare = (pose) => pose.arms[1 - pose.gloveArm].hand
const worn = (pose) => headCentre(helmetPivot(pose), headTurnOf(pose))
const middle = ({ mask }) => new V(-0.1, 0, -0.025).applyQuaternion(mask.turned).add(mask.position)

test('he takes his mask off for a pop-up he can catch near the plate', () => {
  assert.ok(ups.length, 'no pop-up found')
  for (const { plan, contact, events, name } of ups) {
    assert.ok(plan.grab - contact >= 0.85 && plan.grab - contact <= 1.55, `mask in hand after ${(plan.grab - contact).toFixed(2)} s: ${name}`)
    assert.ok(plan.toss - contact >= 1.25 && plan.toss - contact <= 1.8, `mask thrown after ${(plan.toss - contact).toFixed(2)} s: ${name}`)
    const own = events.find((e) => e.actor.id === plan.catcher.id)
    if (own) assert.ok(own.at - plan.toss > MASK.spare - 1e-9, `he has no time left for the ball: ${name}`)
  }
  assert.ok(caught().length, 'no pop-up that the catcher caught')
})

test('he keeps it on for every other ball', () => {
  assert.ok(others.length)
  for (const { play, contact, pose, name } of others)
    for (const t of [contact - 0.3, contact + 1.4, play.duration]) assert.equal(pose(t).mask, undefined, name)
})

test('his bare hand takes the mask from his face, and it comes away without a jump', () => {
  for (const { plan, pose, name } of ups) {
    assert.equal(pose(plan.grab - 0.01).mask, undefined, `off before he has it: ${name}`)
    const first = pose(plan.grab + 0.001)
    assert.ok(first.mask.position.distanceTo(worn(first)) < 0.02, `it leaves his face with a jump: ${name}`)
    let last
    for (let t = plan.grab; t < plan.toss; t += 1 / 60) {
      const now = pose(t)
      const gap = bare(now).distanceTo(middle(now))
      assert.ok(gap < 0.2, `the mask is ${gap.toFixed(2)} m from his hand at ${t.toFixed(2)} s: ${name}`)
      // Against his own body, which may be on the run.
      const away = now.mask.position.clone().sub(worn(now))
      if (last) assert.ok(away.distanceTo(last) < 0.12, `the mask jumps at ${t.toFixed(2)} s: ${name}`)
      last = away
    }
    const [held, thrown] = [pose(plan.toss - 0.001), pose(plan.toss + 0.001)]
    assert.ok(held.mask.position.distanceTo(thrown.mask.position) < 0.03, `it leaves his hand with a jump: ${name}`)
  }
})

test('the mask falls clear of him, comes to rest on the ground and stays there', () => {
  for (const { play, plan, pose, name } of ups) {
    let last = middle(pose(plan.toss))
    for (let t = plan.toss; t < plan.toss + 2; t += 1 / 60) {
      const at = middle(pose(t))
      assert.ok(at.z > 0.03, `the mask is in the ground at ${t.toFixed(2)} s: ${name}`)
      const { pelvis, neck, legs } = pose(t)
      const clear = Math.min(gapTo(at, pelvis, neck) - 0.03,
        ...legs.flatMap(({ hip, knee, ankle }) => [gapTo(at, hip ?? pelvis, knee), gapTo(at, knee, ankle)]))
      assert.ok(clear > 0.15, `the mask is ${clear.toFixed(2)} m from the middle of his leg or trunk at ${t.toFixed(2)} s: ${name}`)
      assert.ok(at.distanceTo(last) < 0.16, `it jumps at ${t.toFixed(2)} s: ${name}`)
      last = at
    }
    const rest = [plan.toss + 1.6, plan.toss + 2, Math.max(play.duration, plan.toss + 3)].map((t) => pose(t).mask)
    for (const mask of rest) {
      assert.ok(mask.position.distanceTo(rest[0].position) < 1e-6, `it does not lie still: ${name}`)
      const z = middle({ mask }).z
      assert.ok(z < 0.07, `it hangs ${z.toFixed(2)} m up: ${name}`)
    }
  }
})
