import test from 'node:test'
import assert from 'node:assert/strict'
import { Raycaster, Vector3 as V } from 'three'
import { frontage } from './frontage.js'
import { exportReplay } from './replay-fixtures.js'
import {
  PIT_FLOOR, ROOF_THICK, STAIR_HEADROOM, STEP_RISE, STEP_RUN,
  activeBenchCrew, buildDugouts, dugoutPose, dugoutRoster, dugoutSpecs, gateHalfWidth,
} from './dugouts.js'
import { moverMotion, sideChangePlan, sideChangePose } from './side-change.js'

const ids = [...Array(30).keys(), undefined]

test('each club gets a stable frontage and older parks fall back to Cedar Hollow', () => {
  const styles = new Set()
  for (const id of ids) {
    const { park } = exportReplay(1, null, id)
    const style = frontage(park)
    assert.equal(style, frontage({ id }))
    styles.add(JSON.stringify(style))
    assert.ok(style.tread >= .82 && style.tread <= .88)
    assert.ok(style.bays >= 2 && style.bays <= 4)
  }
  assert.equal(styles.size, ids.length)
  assert.equal(frontage({ id: 255 }), frontage({}))
  assert.equal(frontage({ id: -1 }), frontage())
})

test('both benches see the field and both stair flights meet their recorded openings', ctx => {
  const roster = dugoutRoster(exportReplay(1, 1).plays)
  let minHead = Infinity, minHand = Infinity, poses = 0
  for (const id of ids) {
    const { park } = exportReplay(1, null, id)
    const group = buildDugouts(null, park)
    group.updateMatrixWorld(true)
    for (const d of dugoutSpecs(park)) {
      const shell = group.getObjectByName(d.team ? 'dugout-home' : 'dugout-away').getObjectByName('dugout-structure')
      // The opening must be clear from above right down to each tread.
      for (const x of [0, gateHalfWidth(d.length) - .1, -gateHalfWidth(d.length) + .1]) {
        for (let y = STEP_RUN / 2; y < STAIR_HEADROOM; y += STEP_RUN) {
          const p = d.mid.clone().addScaledVector(d.along, x).addScaledVector(d.out, y).setZ(5)
          const hits = new Raycaster(p, new V(0, 0, -1)).intersectObject(shell)
          const tread = Math.max(PIT_FLOOR, -Math.ceil(y / STEP_RUN) * STEP_RISE)
          assert.ok(Math.abs(hits[0]?.point.z - tread) < .001)
        }
      }
      // Fill every seat at once, including the reserves. Follow the pose
      // convention in dugouts.test.js for the height of a player's cap.
      const play = { actors: [], batter: d.team << 8, pitch: { contact: 0 }, summary: 'Home run' }
      const crew = activeBenchCrew(roster, play, park).filter(actor => actor.team === d.team)
      assert.equal(crew.length, 14)
      for (const actor of crew) {
        for (const t of [-1, .5, 2.5]) {
          const { neck, arms } = dugoutPose(play, actor, t)
          const underside = d.roof - ROOF_THICK
          minHead = Math.min(minHead, underside - neck.z - .24)
          for (const arm of arms) minHand = Math.min(minHand, underside - arm.hand.z)
          poses++
          if (t !== -1) continue
          // Field-level eye point opposite the seat, 7.5 m off the wall.
          const eye = neck.clone().add(new V(0, 0, .15))
          const depth = eye.clone().sub(d.mid).dot(d.out)
          const direction = d.face.clone().setZ((1.57 - eye.z) / (7.5 + depth)).normalize()
          const hits = new Raycaster(eye, direction, 0, 5).intersectObject(shell)
          assert.equal(hits.length, 0, park.name + ' blocked seat ' + actor.benchIndex)
        }
      }
    }
  }
  assert.ok(minHead > 0 && minHand > 0)
  ctx.diagnostic(poses + ' poses, minimum clearance in m above caps ' + minHead + ', hands ' + minHand)
})

test('players entering and leaving both dugouts clear the padded gates in every park', ctx => {
  const { plays } = exportReplay(1, 1)
  let margin = Infinity, samples = 0
  for (const id of ids) {
    const { park } = exportReplay(1, null, id)
    const sides = new Set()
    for (const [i, play] of plays.entries()) {
      const plan = sideChangePlan(play, plays[i + 1], park)
      if (!plan) continue
      for (const mover of plan.movers) {
        if (!mover.route) continue
        const d = plan.specs[mover.team]
        for (let t = mover.depart; t < mover.arrive; t += 1 / 30) {
          if (moverMotion(mover, t).position.clone().sub(d.mid).dot(d.out) < -.8) continue
          const { neck } = sideChangePose(mover, t, plan)
          const offset = neck.clone().sub(d.mid)
          if (offset.dot(d.out) < -.2 || offset.dot(d.out) >= STAIR_HEADROOM) continue
          margin = Math.min(margin, gateHalfWidth(d.length) - Math.abs(offset.dot(d.along)))
          samples++
          sides.add(mover.team)
        }
      }
    }
    assert.equal(sides.size, 2)
  }
  assert.ok(margin > .35)
  ctx.diagnostic(samples + ' doorway samples, minimum neck-to-gate distance in m ' + margin)
})
