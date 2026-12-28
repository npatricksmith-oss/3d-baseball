import test from 'node:test'
import assert from 'node:assert/strict'
import { Raycaster, Vector3 as V } from 'three'
import { stairClearance, gateOffset, gateHalfWidth, CANOPY_START, RAIL_TOP, RAIL_STEP } from './dugout-layout.js'
import { frontage } from './frontage.js'
import { exportReplay } from './replay-fixtures.js'
import {
  PIT_FLOOR, ROOF_THICK, STEP_RISE, STEP_RUN,
  activeBenchCrew, buildDugouts, dugoutPose, dugoutRoster, dugoutSpecs,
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
      const gates = [-gateOffset(d.length), gateOffset(d.length)]
      const edge = gateHalfWidth(d.length) - .1
      for (const x of gates.flatMap(g => [g - edge, g, g + edge])) {
        for (let y = STEP_RUN / 2; y < CANOPY_START; y += STEP_RUN) {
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
      for (const posture of ['lean', 'stand', undefined]) {
        assert.ok(crew.some(a => !a.manager && a.rail === posture))
      }
      for (const actor of crew) {
        for (const t of [-1, .5, 2.5]) {
          const { neck, arms } = dugoutPose(play, actor, t)
          const underside = d.roof - ROOF_THICK
          minHead = Math.min(minHead, underside - neck.z - .24)
          for (const arm of arms) minHand = Math.min(minHand, underside - arm.hand.z)
          poses++
          if (t !== -1) continue
          if (actor.rail) {
            const local = actor.spot.clone().sub(d.mid)
            assert.equal(actor.floorZ, RAIL_STEP)
            assert.ok(stairClearance(d.length, local.dot(d.along)) < -.4)
            assert.ok(local.dot(d.out) < .7)
            if (actor.rail === 'lean') {
              for (const { hand, elbow } of arms) {
                const forearm = elbow.clone().lerp(hand, .5).sub(d.mid)
                assert.ok(forearm.dot(d.out) > .01 && forearm.dot(d.out) < .2)
                assert.ok(forearm.z > RAIL_TOP + .04 && forearm.z < RAIL_TOP + .08)
              }
            }
          }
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
          const { neck, pelvis, arms, legs } = sideChangePose(mover, t, plan)
          // Guard not only the head but shoulders, handrails, feet and
          // the front edge of the second row at the bottom of the steps.
          const joints = [pelvis, ...arms.flatMap(a => [a.shoulder, a.elbow, a.hand]),
            ...legs.flatMap(l => [l.hip, l.knee, l.ankle])]
          for (const joint of joints) {
            const relative = joint.clone().sub(d.mid)
            const depth = relative.dot(d.out)
            if (depth < -.08 || depth > 1.34) continue
            assert.ok(stairClearance(d.length, relative.dot(d.along)) > .08,
              park.name + ' limb against rail or bench ' + mover.kind)
          }
          const offset = neck.clone().sub(d.mid)
          if (offset.dot(d.out) < -.2 || offset.dot(d.out) >= CANOPY_START) continue
          margin = Math.min(margin, stairClearance(d.length, offset.dot(d.along)))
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

test('only the unrecorded tail drops away through an open dugout, never the roof or field', async () => {
  const { belowDugoutLip, dugoutDrop } = await import('./ease-down.js')
  const { BALL_RADIUS } = await import('./ball-trail.js')
  for (const id of ids) {
    const { park } = exportReplay(1, null, id)
    for (const d of dugoutSpecs(park)) {
      for (const z of [.036888, d.roof + .036888]) {
        for (const depth of [-.1, .2304, .89, CANOPY_START - .001, CANOPY_START, 2.5]) {
          const point = d.mid.clone().addScaledVector(d.out, depth).setZ(z)
          const track = [[1, point.toArray(), [0, 0, 0]]]
          const exact = structuredClone(track)
          const drop = dugoutDrop(track, park)
          assert.equal(Boolean(drop), depth > 0 && depth < CANOPY_START)
          assert.deepEqual(track, exact)
          assert.equal(belowDugoutLip(drop, point, 1), false)
          assert.equal(point.z, z)
          if (!drop) continue
          if (z > 1) {
            assert.equal(belowDugoutLip(drop, point, 1.25), false)
            assert.ok(point.z > BALL_RADIUS && point.z < z)
          }
          assert.ok(belowDugoutLip(drop, point, 1.6))
        }
      }
    }
  }
})
