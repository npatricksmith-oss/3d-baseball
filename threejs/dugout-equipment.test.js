import assert from 'node:assert/strict'
import test from 'node:test'
import { Box3, Vector3 } from 'three'
import {
  PIT_DEEP, PIT_FLOOR, ROOF_THICK, activeBenchCrew, buildDugouts, dugoutPose, dugoutRoster, dugoutSpecs,
} from './dugouts.js'
import { exportReplay } from './replay-fixtures.js'
import { moverMotion, sideChangePlan } from './side-change.js'

// Project the rendered vertices back onto the exported foul panel. The
// first-base and third-base panels wind in opposite directions from home.
function local(d, point) {
  const v = point.clone().sub(d.plateOrigin)
  return new Vector3(v.dot(d.awayAlong), v.dot(d.out), v.z)
}

function bounds(d, dugout, name) {
  const mesh = dugout.getObjectByName(name)
  assert.ok(mesh?.isMesh, name)
  const points = mesh.geometry.attributes.position
  const box = new Box3()
  for (let i = 0; i < points.count; i++) {
    const p = new Vector3().fromBufferAttribute(points, i).applyMatrix4(mesh.matrixWorld)
    box.expandByPoint(local(d, p))
  }
  assert.ok(!box.isEmpty())
  return box
}

function interiors(park) {
  const group = buildDugouts(null, park)
  group.updateMatrixWorld(true)
  return dugoutSpecs(park).map(d => {
    const dugout = group.getObjectByName(d.team ? 'dugout-home' : 'dugout-away')
    const measure = name => bounds(d, dugout, name)
    const rack = measure('helmet-rack')
    const helmets = measure('batting-helmets')
    const bats = measure('bat-rack')
    const water = measure('water-station')
    const back = measure('bench-back')
    const plank = measure('bench-plank')
    assert.ok(rack.containsBox(helmets))
    assert.ok(bats.max.z < rack.min.z && bats.max.x < plank.min.x && rack.max.x < plank.min.x)
    assert.ok(water.min.x > plank.max.x && water.max.z > plank.max.z)
    assert.ok(back.min.z > plank.max.z && back.min.y > plank.max.y - 0.03)
    const fixtures = [rack, bats, water, back]
    for (const { min, max } of fixtures) {
      assert.ok(min.x > 0 && max.x < d.length)
      assert.ok(min.z >= PIT_FLOOR - 1e-6 && max.z < d.roof - ROOF_THICK)
      assert.ok(min.y >= plank.min.y && max.y <= PIT_DEEP + 1e-6)
    }
    return fixtures
  })
}

test('racks and water fit beside both benches in all parks and older recordings', () => {
  for (const id of [...Array(30).keys(), undefined]) {
    const { park } = exportReplay(1, null, id)
    const boundary = structuredClone(park.foulWalls)
    interiors(park)
    assert.deepEqual(park.foulWalls, boundary)
  }
  interiors({})
})

test('both full benches, managers and players changing sides clear the fixtures', () => {
  const { plays, park } = exportReplay(1, 1)
  const boxes = interiors(park)
  const roster = dugoutRoster(plays)
  for (const team of [0, 1]) {
    const play = { actors: [], batter: team << 8, pitch: { contact: 0 }, summary: 'Home run' }
    const crew = activeBenchCrew(roster, play, park).filter(a => a.team === team)
    assert.ok(crew.some(a => a.manager) && crew.some(a => a.reserve))
    for (const actor of crew) {
      for (const t of [-1, 0.5, 2.5]) {
        const pose = dugoutPose(play, actor, t)
        const points = [pose.pelvis, pose.neck, ...pose.arms.flatMap(a => [a.elbow, a.hand])]
        for (const point of points) {
          const p = local(actor.dugout, point)
          for (const box of boxes[team]) assert.ok(box.distanceToPoint(p) > 0.14)
        }
      }
    }
  }

  const walked = new Set()
  for (let i = 1; i < plays.length; i++) {
    const plan = sideChangePlan(plays[i - 1], plays[i], park)
    if (!plan) continue
    for (const mover of plan.movers) {
      for (let step = 0; step <= 100; step++) {
        const t = mover.depart + (mover.arrive - mover.depart) * step / 100
        const { position } = moverMotion(mover, t)
        for (const d of plan.specs) {
          const p = local(d, position)
          if (p.y > 1 && p.x > 0 && p.x < d.length) walked.add(d.team)
          for (const box of boxes[d.team]) assert.ok(box.distanceToPoint(p) > 0.8, mover.kind)
        }
      }
    }
  }
  assert.equal(walked.size, 2)
})
