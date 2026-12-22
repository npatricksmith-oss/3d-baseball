import assert from 'node:assert/strict'
import test from 'node:test'
import { moverMotion } from './change-steps.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { finishRunners } from './runner-finish.js'
import { isSideChange, sideChangePlan } from './side-change.js'
import { activeSignal, umpirePose, umpireSignals, umpires } from './umpires.js'

const BASE = 27.432
const { plays, park } = wholeGame(7)
const breaks = plays.flatMap((p, i) => {
  if (!isSideChange(p, plays[i + 1])) return []
  const play = finishRunners(p, park.base)
  const next = finishRunners(plays[i + 1], park.base)
  return [{ play, next, plan: sideChangePlan(play, next, park), info: review(play) }]
})
const poseIn = ({ play, plan, info }, actor, t) =>
  umpirePose(play, actor, play.duration + t, info.events, park.base ?? BASE, info.timing, plan.umpires)
const joints = (p) => [p.pelvis, p.neck, ...p.arms.flatMap((a) => [a.hand, a.elbow]), ...p.legs.flatMap((l) => [l.ankle, l.knee])]

test('no umpire holds still or keeps his signal up while the teams change sides', () => {
  assert.ok(breaks.length >= 16, `${breaks.length} breaks`)
  let signalling = 0
  for (const b of breaks) {
    const signals = umpireSignals(b.play, b.info.events, park.base)
    for (const actor of umpires()) {
      if (activeSignal(signals, actor.umpireRole, b.play.duration)) signalling++
      assert.equal(poseIn(b, actor, 1.6).signal, null, 'the call is over')
      // Two moments can match where a slow sway turns back. Three cannot.
      for (let t = 1; t < b.plan.duration - 1; t += 1) {
        const a = poseIn(b, actor, t)
        const moved = Math.max(...[0.3, 0.6].map((later) => {
          const c = poseIn(b, actor, t + later)
          const to = joints(c)
          return Math.max(Math.abs(a.head - c.head), ...joints(a).map((p, k) => p.distanceTo(to[k])))
        }))
        assert.ok(moved > 0.002, `${actor.umpireName} umpire froze ${t} s into the break (${moved})`)
      }
    }
  }
  assert.ok(signalling > 0, 'no play ended with a signal still up')
})

test('umpires move without a jump from the last play to their places for the next', () => {
  for (const b of breaks) {
    for (const actor of umpires()) {
      let last = poseIn(b, actor, -0.02)
      for (let t = 0; t <= b.plan.duration; t += 0.02) {
        const pose = poseIn(b, actor, t)
        assert.ok(pose.pelvis.distanceTo(last.pelvis) < 0.13, `${actor.umpireName} jumped at ${t.toFixed(2)}`)
        for (const k of [0, 1])
          assert.ok(pose.legs[k].ankle.distanceTo(last.legs[k].ankle) < 0.2, `${actor.umpireName} foot jumped at ${t.toFixed(2)}`)
        last = pose
      }
      const info = review(b.next)
      const ready = umpirePose(b.next, actor, -3, info.events, park.base, info.timing)
      const end = joints(poseIn(b, actor, b.plan.duration))
      joints(ready).forEach((p, k) => assert.ok(p.distanceTo(end[k]) < 0.02, `${actor.umpireName} is not ready`))
    }
  }
})

test('umpires walk clear of the players and coaches, and the plate umpire leaves the plate', () => {
  let away = 0
  for (const { plan } of breaks) {
    for (const u of plan.umpires) {
      assert.ok(u.back.arrive < plan.duration && u.out.arrive < u.back.depart)
      if (u.role === 0 && u.out.to.distanceTo(u.back.to) > 4) away++
      for (let t = u.out.depart; t < u.back.arrive; t += 0.1) {
        const leg = t < u.back.depart ? u.out : u.back
        const at = moverMotion(leg, t).position
        for (const m of plan.movers) {
          if ((m.hideBeforeDepart && t < m.depart) || (!m.stayAfterArrive && t >= m.arrive)) continue
          assert.ok(at.distanceTo(moverMotion(m, t).position.setZ(0)) > 0.75, `umpire ${u.role} met ${m.key}`)
        }
      }
    }
  }
  assert.ok(away > breaks.length / 2, `plate umpire left ${away} of ${breaks.length} times`)
})
