import test from 'node:test'
import assert from 'node:assert/strict'
import { EASE_S, restsFrom } from './at-ease.js'
import { momentAt, stagedPlay } from './moment.js'
import { breakPlan } from './pitching-change.js'
import { profile } from './profiles.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { playStart } from './swing.js'

const [game] = await wholeGames([2])
const { park } = game
const hits = game.plays.flatMap((raw, i) => {
  const next = game.plays[i + 1]
  if (raw.pitch?.contact == null || !next || raw.pitch.call !== 'InPlay') return []
  const play = stagedPlay(raw, park, next)
  return [{ play, next, info: review(play) }]
})
const joints = ({ pelvis, neck, arms, legs, mirror }) => [pelvis, neck, ...arms.flatMap((a) => [a.elbow, a.hand]), ...legs.map((l) => l.ankle)]
  .map((p) => p.clone().setX(p.x * mirror))
const side = ({ hand, shoulder }) => Math.hypot(hand.x - shoulder.x, hand.y - shoulder.y)

test('after the play a fielder stands up with his arms down', () => {
  let men = 0
  for (const { play, info } of hits) for (const actor of play.actors) {
    const from = restsFrom(play, actor, info.events)
    if (from == null) continue
    const pose = momentAt(play, from + EASE_S + 0.1, info, park).poseOf(actor)
    if (pose.prone) continue
    men++
    const { stature } = profile(actor)
    const name = `play ${play.index}, man ${actor.id & 127}`
    assert.ok(pose.pelvis.z > 0.9 * stature, `${name}: his hips are at ${pose.pelvis.z.toFixed(2)} m`)
    for (const arm of pose.arms) {
      assert.ok(arm.hand.z < pose.pelvis.z + 0.05, `${name}: his hand is at ${arm.hand.z.toFixed(2)} m`)
      assert.ok(side(arm) < 0.3, `${name}: his hand is ${side(arm).toFixed(2)} m from under his shoulder`)
    }
  }
  assert.ok(men > 200, `${men} men`)
})

test('a fielder who stands after the play has his legs almost straight below him', () => {
  // Owner, 2026-12-28: "Thighs -- they are too far protruding". A man who waits does not sit
  // in a half squat: his thighs do not lean far out in front of his belt.
  const V = (a, b) => b.clone().sub(a)
  const bends = []
  for (const { play, info } of hits) for (const actor of play.actors) {
    const from = restsFrom(play, actor, info.events)
    if (from == null) continue
    const pose = momentAt(play, from + EASE_S + 1, info, park).poseOf(actor)
    if (pose.prone) continue
    for (const leg of pose.legs) bends.push(V(leg.hip, leg.knee).angleTo(V(leg.knee, leg.ankle)) * 180 / Math.PI)
  }
  bends.sort((a, b) => a - b)
  assert.ok(bends.length > 200, `${bends.length} legs`)
  const middle = bends[bends.length >> 1]
  assert.ok(middle > 4 && middle < 20, `the knees of a man who stands are bent ${middle.toFixed(0)} degrees`)
})

test('fielders go on from their bodies in the play when they set off', () => {
  let men = 0
  let early = 0
  const DT = 1 / 60
  for (const { play, next, info } of hits.slice(0, 30)) {
    const plan = breakPlan(play, next, park, { hitters: true })
    for (const mover of plan?.movers ?? []) {
      if (mover.leaves == null) continue
      men++
      if (mover.leaves < 0) early++
      const actor = play.actors.find((a) => a.id === mover.actor.id)
      const body = (t) => joints(t <= mover.leaves ? momentAt(play, play.duration + t, info, park).poseOf(actor) : mover.pose(t))
      let last = null
      for (let t = mover.leaves - 3 * DT; t < mover.depart + 0.05; t += DT) {
        const now = body(t)
        if (last) now.forEach((p, i) => {
          const speed = p.distanceTo(last[i]) / DT
          assert.ok(speed < (i < 2 ? 4 : 8), `play ${play.index}, man ${actor.id & 127}: joint ${i} moves at ${speed.toFixed(1)} m/s at ${(t - mover.leaves).toFixed(2)} s`)
        })
        last = now
      }
    }
  }
  assert.ok(men > 100 && early > men / 3, `${early} of ${men} men set off early`)
})

test('fielders are in the pose of the next pitch as it begins', () => {
  for (const { play, next } of hits.slice(0, 30)) {
    const plan = breakPlan(play, next, park, { hitters: true })
    const { poseOf } = momentAt(next, playStart(next), review(next), park)
    for (const mover of plan?.movers ?? []) {
      const actor = mover.actor.fielding && mover.stayAfterArrive && next.actors.find((a) => a.id === mover.actor.id)
      if (!actor) continue
      const [at, then] = [mover.pose(plan.duration), poseOf(actor)].map(joints)
      at.forEach((p, i) => assert.ok(p.distanceTo(then[i]) < 0.02,
        `play ${play.index}, man ${actor.id & 127}: joint ${i} jumps ${p.distanceTo(then[i]).toFixed(2)} m`))
    }
  }
})
