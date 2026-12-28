import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
import { distanceMarkers, fenceGeometry, foulGeometry } from './field.js'
import { fieldLights, lightTowerPositions, standOutline } from './stands.js'
import { CANOPY_START, PIT_DEEP } from './dugout-layout.js'
import { exportReplay } from './replay-fixtures.js'

function near(x, y) {
  assert.ok(Math.abs(x - y) < 1e-5, `${x} vs ${y}`)
}

function point(v, i, [x, y], z) {
  near(v.getX(i), x)
  near(v.getY(i), y)
  near(v.getZ(i), z)
}

test('the rendered boundary follows all exported fields, including the dugout gaps', () => {
  const names = new Set()
  for (const id of [...Array(30).keys(), 255]) {
    const { park, plays } = exportReplay(1, null, id === 255 ? undefined : id)
    assert.equal(park.id, id)
    assert.ok(plays.length && plays.every((p) => p.ball.length))
    assert.ok(park.name && !names.has(park.name))
    names.add(park.name)
    const { fence, heights, foulWalls } = park
    const marks = distanceMarkers(park)
    assert.deepEqual(marks.map(m => m.feet), [fence[0], fence[fence.length >> 1], fence.at(-1)]
      .map(p => Math.round(Math.hypot(...p) / .3048)))
    for (const m of marks) assert.ok(m.h > 0 && Number.isFinite(m.yaw))
    const fenceGeom = fenceGeometry(park)
    const front = fenceGeom.getAttribute('position')
    const uv = fenceGeom.getAttribute('uv')
    const color = fenceGeom.getAttribute('color')
    const expectedWall = new T.Color(Number.isInteger(park.wallColor) ? park.wallColor : '#163d43')
    assert.equal(front.count, (fence.length - 1) * 16)
    assert.equal(uv.count, front.count)
    assert.equal(fenceGeom.groups.length, 2)
    assert.equal(fenceGeom.groups[0].count + fenceGeom.groups[1].count, fenceGeom.getIndex().count)
    for (let i = 1; i < fence.length; i++) {
      const j = (i - 1) * 16
      point(front, j, fence[i - 1], 0)
      point(front, j + 1, fence[i], 0)
      point(front, j + 6, fence[i], heights[i])
      point(front, j + 7, fence[i - 1], heights[i - 1])
      near(color.getX(j), expectedWall.r)
      near(color.getY(j), expectedWall.g)
      near(color.getZ(j), expectedWall.b)
      assert.ok(uv.getX(j + 1) > uv.getX(j))
    }
    const wall = foulGeometry(foulWalls)
    const v = wall.getAttribute('position')
    const normal = wall.getAttribute('normal')
    let j = 0, openings = 0
    for (const { from, to, height, roof } of foulWalls) {
      if (roof) {
        assert.equal(height, 0)
        assert.ok(normal.getZ(j) > 0)
        const out = new T.Vector3(from[1] - to[1], to[0] - from[0], 0).normalize()
        const canopy = new T.Mesh(wall, new T.MeshBasicMaterial())
        for (const [index, p] of [from, to, to, from].entries()) {
          const depth = index < 2 ? CANOPY_START : PIT_DEEP
          point(v, j + index, new T.Vector3(...p).addScaledVector(out, depth).toArray(), roof)
        }
        // A single rectangular strip from one end to the other.
        for (const s of [.01, .25, .5, .75, .99]) {
          const mid = new T.Vector3(...from).lerp(new T.Vector3(...to), s)
          const covered = d => new T.Raycaster(mid.clone().addScaledVector(out, d).setZ(20),
            new T.Vector3(0, 0, -1)).intersectObject(canopy).length > 0
          assert.equal(covered(.05), false)
          assert.equal(covered(CANOPY_START - .01), false)
          assert.equal(covered(CANOPY_START + .01), true)
          assert.equal(covered(2.6), true)
        }
        openings++
      } else {
        point(v, j, from, 0)
        point(v, j + 1, to, 0)
        // Faces, including the net above the backstop, point into play.
        const [x, y] = from
        assert.ok(-x * normal.getX(j) + (park.rubber - y) * normal.getY(j) > 0)
        if (height > 3.2) j += 4
        point(v, j + 2, to, height)
        point(v, j + 3, from, height)
      }
      j += 4
    }
    assert.equal(j, v.count)
    assert.equal(openings, 2)
    // Both ends of each seating section must stay behind its wall.
    const outline = [...fence, ...foulWalls.map((p) => p.to)]
    const rim = standOutline(park)
    for (let i = 1; i < outline.length; i++) {
      const [x, y] = outline[i - 1], [u, w] = outline[i]
      for (const [a, b] of [rim[i - 1], rim[i]])
        assert.ok((u - x) * (b - y) - (w - y) * (a - x) > 0, `park ${id}, edge ${i}`)
    }
  }
})

test('stadium light towers stand behind the seats, aim inward, and stay unlit during day games', () => {
  for (const id of [...Array(30).keys(), 255]) {
    const { park } = exportReplay(1, null, id === 255 ? undefined : id)
    const rim = standOutline(park)
    const placements = lightTowerPositions(park)
    assert.equal(placements.length, 6)
    for (const pos of placements) {
      // Every tower must sit well outside the inner stand rim.
      const minDistToRim = Math.min(...rim.map(([rx, ry]) => Math.hypot(pos.x - rx, pos.y - ry)))
      assert.ok(minDistToRim > 12, `park ${id}, tower ${pos.bearingDeg} too close to rim: ${minDistToRim}`)
    }

    const dayLights = fieldLights(park)
    dayLights.updateMatrixWorld(true)
    assert.equal(dayLights.children.length, 6)
    let lenses = 0
    const target = new T.Vector3(0, park.rubber + 6, 0)
    const lensNormal = new T.Vector3()
    const lensPos = new T.Vector3()
    const toTarget = new T.Vector3()
    dayLights.traverse((obj) => {
      if (!obj.userData?.isLightLens) return
      lenses++
      assert.equal(obj.material.emissiveIntensity, 0)
      lensNormal.set(0, 1, 0).transformDirection(obj.matrixWorld)
      obj.getWorldPosition(lensPos)
      toTarget.subVectors(target, lensPos).normalize()
      assert.ok(lensNormal.dot(toTarget) > 0.9, `lens not aimed at infield in park ${id}`)
      assert.ok(lensNormal.z < 0, `lens not pitched downward in park ${id}`)
    })
    assert.equal(lenses, 6 * 28)

    const nightLights = fieldLights(park, { lit: true })
    let nightLit = 0
    nightLights.traverse((obj) => {
      if (obj.userData?.isLightLens && obj.material.emissiveIntensity > 0) nightLit++
    })
    assert.equal(nightLit, 6 * 28)
  }
})
