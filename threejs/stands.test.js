import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
import { crowd } from './crowd.js'
import { frontage } from './frontage.js'
import { boxLayout } from './field-boxes.js'
import { exportReplay } from './replay-fixtures.js'
import { fieldLights, lightTowerPositions, standOutline, stands } from './stands.js'

function withStubDocument(fn) {
  const prev = globalThis.document
  const noop = () => {}
  globalThis.document = {
    createElement() {
      return {
        width: 0,
        height: 0,
        getContext() {
          return {
            fillStyle: '',
            globalCompositeOperation: '',
            fillRect: noop,
            beginPath: noop,
            roundRect: noop,
            fill: noop,
            ellipse: noop,
            createLinearGradient: () => ({ addColorStop: noop }),
          }
        },
      }
    },
  }
  try {
    return fn()
  } finally {
    if (prev === undefined) delete globalThis.document
    else globalThis.document = prev
  }
}

function assertFiniteGeometry(root, label) {
  root.traverse((obj) => {
    if (!obj.isMesh) return
    const pos = obj.geometry?.attributes?.position
    assert.ok(pos && pos.count > 0, `${label}: empty mesh ${obj.name}`)
    for (let i = 0; i < pos.count; i++) {
      assert.ok(
        Number.isFinite(pos.getX(i)) && Number.isFinite(pos.getY(i)) && Number.isFinite(pos.getZ(i)),
        `${label}: non-finite vertex in ${obj.name}`,
      )
    }
  })
}

function parkBackY(park) {
  return park.foulWalls?.length
    ? Math.min(...park.foulWalls.flatMap((w) => [w.from[1], w.to[1]]))
    : -18.288
}

function standSeat(park, side) {
  const rubber = park.rubber ?? 18.44
  const backY = parkBackY(park)
  if (side === 'home') return new T.Vector3(0, backY - 4.8, 8.0)
  const first = park.foulWalls[0]
  const last = park.foulWalls.at(-1)
  const wall = side === 'lf' ? { from: last.from, to: last.to } : { from: first.to, to: first.from }
  const wx = wall.from[0] + (wall.to[0] - wall.from[0]) * 0.28
  const wy = wall.from[1] + (wall.to[1] - wall.from[1]) * 0.28
  const outline = standOutline(park)
  const nearest = outline.reduce(
    (best, pt) => {
      const d = Math.hypot(pt[0] - wx, pt[1] - wy)
      return d < best.d ? { d, pt } : best
    },
    { d: Infinity, pt: [wx, wy] },
  ).pt
  const out = new T.Vector2(nearest[0], nearest[1] - rubber).normalize()
  return new T.Vector3(nearest[0] + out.x * 4.8, nearest[1] + out.y * 4.8, 8.0)
}

function segmentClear(from, to, meshes) {
  const dir = to.clone().sub(from)
  const dist = dir.length()
  const raycaster = new T.Raycaster(from, dir.normalize(), 0.05, dist - 0.05)
  return raycaster.intersectObjects(meshes, true)
}

// The reaction phase is assigned in row order before spatial batching,
// so it identifies the same spectator across different section sizes.
function outfield(world) {
  const people = new Map()
  const m = new T.Matrix4()
  const color = new T.Color()
  let total = 0
  for (const block of world.getObjectsByProperty('name', 'spectators')) {
    const phase = block.geometry.attributes.phase
    assert.ok(!block.material.defines?.FIELD_BOX)
    total += block.count
    for (let i = 0; i < block.count; i++) {
      block.getMatrixAt(i, m)
      if (m.elements[13] < Math.abs(m.elements[12])) continue
      block.getColorAt(i, color)
      people.set(phase.getX(i), [...m.elements, ...color.toArray()])
    }
  }
  assert.ok(people.size > 0)
  return { total, people }
}

test('field boxes add spectators without changing outfield occupancy, poses or colors', () => {
  for (const id of [...Array(30).keys(), undefined]) {
    const { park } = exportReplay(1, null, id)
    const before = new T.Group(), after = new T.Group()
    crowd(before, park, standOutline(park), .75)
    withStubDocument(() => stands(after, park, .75))
    assert.deepEqual(outfield(after), outfield(before), park.name)
    const sides = new Set()
    for (const block of after.getObjectsByProperty('name', 'box-spectators')) {
      assert.ok(block.material.defines.FIELD_BOX)
      for (let i = 0; i < block.count; i++) sides.add(Math.sign(block.instanceMatrix.array[i * 16 + 12]))
    }
    assert.deepEqual(sides, new Set([-1, 1]), park.name)
    const walk = group => group.getObjectByName('concourse').instanceColor.array
    assert.deepEqual(walk(after), walk(before))
  }
})

test('the pitch and runner cameras skip both foul lines but keep every visible section', () => {
  for (const id of [...Array(30).keys(), undefined]) {
    const { park } = exportReplay(1, null, id)
    const world = new T.Group()
    withStubDocument(() => stands(world, park, .75))
    const names = ['box-treads', 'side-screen', 'field-box-seats', 'box-spectators']
    const blocks = world.children.filter(block => names.includes(block.name))
    assert.deepEqual(new Set(blocks.map(b => b.name)), new Set(names))
    function view(from, target, fov) {
      const camera = new T.PerspectiveCamera(fov, 1.9, .1, 500)
      camera.position.copy(world.localToWorld(new T.Vector3(...from)))
      camera.up.set(0, 0, 1).transformDirection(world.matrixWorld)
      camera.lookAt(world.localToWorld(target.clone()))
      camera.updateMatrixWorld()
      return new T.Frustum().setFromProjectionMatrix(
        camera.projectionMatrix.clone().multiply(camera.matrixWorldInverse))
    }
    for (const angle of [0, -Math.PI / 2]) {
      world.rotation.x = angle
      world.updateMatrixWorld(true)
      const pitch = view([0, 130, 12], new T.Vector3(0, 0, 1), 2)
      const runner = view([3, 14, 7], new T.Vector3(0, park.base * Math.SQRT2, .92), 6.8)
      for (const block of blocks) {
        const label = park.name + ' ' + block.name
        assert.equal(block.intersectsFrustum(pitch), false, 'pitch ' + label)
        assert.equal(block.intersectsFrustum(runner), false, 'runner ' + label)
        if (block.isInstancedMesh) {
          const first = new T.Matrix4()
          block.getMatrixAt(0, first)
          const seat = new T.Vector3().setFromMatrixPosition(first)
          assert.ok(block.intersectsFrustum(view([0, 18, 5], seat, 1)), label)
        }
      }
      const net = world.getObjectByName('side-screen')
      const stairs = world.getObjectByName('box-treads')
      const positions = net.geometry.attributes.position
      for (let i = 0; i < positions.count; i++) {
        if (i % 4 >= 2) continue
        const bottom = new T.Vector3().fromBufferAttribute(positions, i)
        const end = view([0, 18, 5], bottom, 1)
        assert.ok(net.intersectsFrustum(end) && stairs.intersectsFrustum(end), park.name)
      }
    }
  }
})

test('stands build railings, pole closures, roof, press box, and open-steel towers across all parks', () => {
  const ids = [...Array(30).keys(), 255]
  for (const id of ids) {
    const { park } = exportReplay(1, null, id === 255 ? undefined : id)
    const world = new T.Group()
    withStubDocument(() => stands(world, park))
    world.updateMatrixWorld(true)

    const frontRail = world.getObjectByName('front-railings')
    const aisleRail = world.getObjectByName('aisle-railings')
    const closures = world.getObjectByName('pole-closures')
    const roof = world.getObjectByName('stand-roof')
    const pressBox = world.getObjectByName('press-box')
    const lights = world.getObjectByName('field-lights')
    for (const [name, obj] of [
      ['front-railings', frontRail],
      ['aisle-railings', aisleRail],
      ['pole-closures', closures],
      ['stand-roof', roof],
      ['press-box', pressBox],
      ['field-lights', lights],
    ]) {
      assert.ok(obj, `park ${id}: missing ${name}`)
      assertFiniteGeometry(obj, `park ${id} ${name}`)
    }

    // Roof must stop short of both foul poles so corner seats stay open.
    const poleY = Math.min(park.fence[0][1], park.fence.at(-1)[1])
    const roofBox = new T.Box3().setFromObject(roof)
    assert.ok(
      roofBox.max.y < poleY - 10,
      `park ${id}: roof max.y ${roofBox.max.y.toFixed(1)} too close to pole ${poleY.toFixed(1)}`,
    )

    // Press box has a glass window band facing the field behind home.
    const glass = pressBox.getObjectByName('press-box-glass')
    assert.ok(glass, `park ${id}: missing press-box-glass`)
    const glassBox = new T.Box3().setFromObject(glass)
    assert.ok(Math.abs((glassBox.min.x + glassBox.max.x) / 2) < 0.1, `park ${id}: press box glass not centered`)
    assert.ok(glassBox.max.y < parkBackY(park) - 10, `park ${id}: press box glass too close to backstop`)

    const deck = world.getObjectByName('foul-deck')
    const frame = world.getObjectByName('backstop-frame')
    assert.equal(frame.material.side, T.FrontSide)
    assert.equal(segmentClear(standSeat(park, 'home'), new T.Vector3(0, 0, 1), [frame]).length, 0)
    const eye = world.getObjectByName('batters-eye')
    const eyeBox = new T.Box3().setFromObject(eye)
    assert.ok(eyeBox.min.x < -12 && eyeBox.max.x > 12 && eyeBox.max.z === 11)
    assert.ok(eye.material.roughness > .9)
    for (const side of ['left', 'right']) {
      const pen = world.getObjectByName(side + '-bullpen')
      const rubbers = pen.children.filter(m => m.name === 'practice-mound')
      const plates = pen.children.filter(m => m.name === 'practice-plate')
      assert.equal(rubbers.length, 2)
      assert.equal(plates.length, 2)
      for (const [i, mound] of rubbers.entries()) {
        const a = mound.position, b = plates[i].position
        assert.ok(Math.abs(Math.hypot(a.x - b.x, a.y - b.y) - 60.5 * .3048) < .001)
        for (const p of [a, b]) {
          const hits = new T.Raycaster(p.clone().setZ(18), new T.Vector3(0, 0, -1))
            .intersectObject(pen.getObjectByName('pen-turf'))
          assert.ok(hits.length, 'practice lane outside bullpen in park ' + id)
        }
      }
    }
    // The deck starts at the exact field edge, covers the strip to
    // the seating rim, and leaves both dugout openings intact.
    const outline = standOutline(park)
    const homeRimY = Math.min(...outline.map(([, y]) => y))
    const backGap = parkBackY(park) - homeRimY
    assert.ok(backGap > 0.8 && backGap < 1.5, `park ${id}: home backstop gap ${backGap.toFixed(2)} m`)
    const nFence = park.fence.length
    for (let wi = 0; wi < park.foulWalls.length; wi++) {
      const w = park.foulWalls[wi]
      const a = new T.Vector3(...w.from), b = new T.Vector3(...w.to)
      const outerA = new T.Vector3(...outline[nFence + wi - 1])
      const outerB = new T.Vector3(...outline[nFence + wi])
      for (const t of [.05, .5, .95]) {
        for (const depth of [.05, .5, .95]) {
          const origin = a.clone().lerp(b, t).lerp(outerA.clone().lerp(outerB, t), depth).setZ(15)
          const hits = new T.Raycaster(origin, new T.Vector3(0, 0, -1)).intersectObject(deck)
          if (w.roof) assert.equal(hits.length, 0)
          else assert.ok(hits.some(hit => Math.abs(hit.point.z - Math.min(w.height, 3.2)) < .001),
            'gap behind foul panel ' + wi + ' in park ' + id)
        }
      }
      if (w.height !== 0) continue
      const [x, y] = w.from, [u, v] = w.to
      const len = Math.hypot(u - x, v - y)
      const nx = (y - v) / len, ny = (u - x) / len
      for (const rIdx of [nFence + wi - 1, nFence + wi]) {
        const [rx, ry] = outline[rIdx]
        const perp = (rx - x) * nx + (ry - y) * ny
        assert.ok(perp >= 3.0 && perp <= 3.6, `park ${id}: dugout roof clearance ${perp.toFixed(2)} m`)
      }
    }
    const cfIdx = park.fence.reduce((b, pt, i) => (pt[1] > park.fence[b][1] ? i : b), 0)
    const cfGap = Math.hypot(outline[cfIdx][0] - park.fence[cfIdx][0], outline[cfIdx][1] - park.fence[cfIdx][1])
    assert.ok(cfGap > 1.8 && cfGap < 2.2, `park ${id}: CF fence gap ${cfGap.toFixed(2)} m`)

    // Pole closures stay outside fair ground behind both foul poles.
    const closurePos = closures.children[0].geometry.attributes.position
    for (let i = 0; i < closurePos.count; i++) {
      const x = closurePos.getX(i)
      const y = closurePos.getY(i)
      const onFairInfield = y > Math.abs(x) && Math.hypot(x, y - park.rubber) < 60
      assert.ok(!onFairInfield, `park ${id}: pole closure vertex intrudes into fair play (${x}, ${y})`)
    }

    // Sightline check: roof, press box, railings, and pole closures must not block cameras.
    const boxes = world.children.filter(obj => obj.name === 'field-box-seats')
    const wells = world.children.filter(obj => obj.name === 'photo-well')
    assert.ok(boxes.length >= 2)
    assert.equal(wells.length, 2)
    const screen = world.getObjectByName('side-screen')
    const stairs = world.getObjectByName('box-treads')
    const trim = world.getObjectByName('stadium-trim')
    assert.equal(screen.material.side, T.FrontSide)
    assert.equal(screen.material.depthWrite, false)
    assertFiniteGeometry(stairs, park.name)
    const style = frontage(park)
    const levels = [new Set(), new Set()]
    for (const block of boxes) {
      assert.equal(block.material.color.getHex(), style.seat)
      const matrix = new T.Matrix4()
      for (let i = 0; i < block.count; i++) {
        block.getMatrixAt(i, matrix)
        levels[Number(matrix.elements[12] > 0)].add(matrix.elements[14])
      }
    }
    for (const side of levels) assert.equal(side.size, 4)
    const { sections, upper } = boxLayout(park, outline)
    const points = screen.geometry.attributes.position
    assert.equal(points.count, sections.size * 4)
    let vertex = 0
    for (const [j, { a, b, n, z, w }] of sections) {
      const start = new T.Vector3(...w.from)
      const out = new T.Vector3(w.from[1] - w.to[1], w.to[0] - w.from[0], 0).normalize()
      for (const [k, seat] of [a, b].entries()) {
        const bottom = new T.Vector3().fromBufferAttribute(points, vertex + k)
        assert.ok(bottom.distanceTo(seat.clone().setZ(z)) < 1e-5)
        const offset = bottom.sub(start).dot(out)
        assert.ok(offset > .35 && offset <= 3.401, 'net must stay behind the wall')
        if (w.roof) assert.ok(offset >= 3.399)
        const depth = new T.Vector3(...upper[j + k]).sub(seat).dot(n)
        assert.ok(Math.abs(depth - 4 * style.tread) < 1e-5, 'pinched row')
      }
      vertex += 4
    }
    const blockers = [frontRail, aisleRail, closures, roof, pressBox, trim, screen, stairs, ...wells, ...boxes]
    const backY = parkBackY(park)
    const cf = Math.max(...park.fence.map(([, y]) => y))
    const maxWidth = Math.max(...park.fence.map(([x]) => Math.abs(x)))
    const extentScale = Math.max(cf / 121.92, maxWidth / 71.1)
    const targetY = 41 * extentScale
    const cameras = [
      ['broadcast-high', new T.Vector3(0, backY - 9.0, 19.8)],
      ['broadcast-change', new T.Vector3(0, backY - 8.5, 16.5)],
      ['stands-home', standSeat(park, 'home')],
      ['stands-lf', standSeat(park, 'lf')],
      ['stands-rf', standSeat(park, 'rf')],
      ['birds-eye', new T.Vector3(0, targetY - 86 * extentScale, 50 * extentScale)],
    ]
    const targets = [
      ['home', new T.Vector3(0, 0, 0.5)],
      ['second', new T.Vector3(0, park.base * Math.SQRT2, 0.5)],
    ]
    for (const [camName, camPos] of cameras) {
      for (const [tgtName, tgtPos] of targets) {
        const hits = segmentClear(camPos, tgtPos, blockers)
        assert.equal(
          hits.length,
          0,
          `park ${id}: ${camName} -> ${tgtName} blocked by ${hits[0]?.object?.name || hits[0]?.object?.parent?.name}`,
        )
      }
    }
  }
})

test('fieldLights uses shared open-steel lattice masts and keeps tower positions and lit state', () => {
  const { park } = exportReplay(1)
  const expected = lightTowerPositions(park)
  assert.equal(expected.length, 6)

  for (const lit of [false, true]) {
    const lights = fieldLights(park, { lit })
    const masts = []
    let lenses = 0
    lights.traverse((obj) => {
      if (obj.userData?.isLatticeFrame) masts.push(obj)
      if (obj.userData?.isLightLens) {
        lenses++
        assert.equal(obj.material.emissiveIntensity > 0, lit)
      }
    })
    assert.equal(masts.length, 6)
    assert.equal(lenses, 6 * 28)
    // All six towers share one merged lattice geometry with corner legs, rings, and X-bracing.
    const shared = masts[0].geometry
    assert.ok(shared.attributes.position.count > 1500, `expected open lattice vertex count, got ${shared.attributes.position.count}`)
    for (const mast of masts) {
      assert.equal(mast.geometry, shared)
      assert.equal(mast.name, 'tower-lattice')
    }
    for (const pos of expected) {
      const tower = lights.getObjectByName(`light-tower-${pos.bearingDeg}`)
      assert.ok(tower, `missing light-tower-${pos.bearingDeg}`)
      assert.ok(tower.getObjectByName('light-bank'), `missing light-bank on ${pos.bearingDeg}`)
    }
  }
})
