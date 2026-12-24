import assert from 'node:assert/strict'
import { readFileSync, readdirSync, statSync } from 'node:fs'
import test from 'node:test'
import { Color, Group, Matrix4, SRGBColorSpace, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { dressAthlete } from './athlete.js'
import { fieldKit } from './distance.js'
import { BUILD, STATURE, physique, profile } from './profiles.js'
import { playerRig } from './rig.js'
import { sideChangePose } from './side-change.js'
import { kits, undershirtColor } from './uniform.js'

const dir = 'public/models/'
const bytes = readFileSync(dir + 'athlete.glb')
const { scene } = await new GLTFLoader().parseAsync(Uint8Array.from(bytes).buffer, '')
const source = { scene, maps: {} }

test('the shared athlete has a valid neutral bind and four normalized weights per vertex', () => {
  scene.updateMatrixWorld()
  const { skeleton } = scene.getObjectByName('Face')
  assert.equal(skeleton.bones.length, 53)
  for (const [i, bone] of skeleton.bones.entries()) {
    const transform = new Matrix4().multiplyMatrices(bone.matrixWorld, skeleton.boneInverses[i])
    const identity = new Matrix4().elements
    assert.ok(transform.elements.every((x, j) => Math.abs(x - identity[j]) < 0.000001))
  }
  scene.traverse((part) => {
    if (!part.isSkinnedMesh) return
    const { skinIndex, skinWeight, position } = part.geometry.attributes
    for (let i = 0; i < position.count; i++) {
      let sum = 0
      for (let j = 0; j < 4; j++) {
        assert.ok(skinIndex.getComponent(i, j) < skeleton.bones.length)
        sum += skinWeight.getComponent(i, j)
      }
      assert.ok(Math.abs(sum - 1) < 0.000001)
    }
  })
  const total = readdirSync(dir).reduce((n, name) => n + statSync(dir + name).size, 0)
  assert.ok(total < 2 * 1024 * 1024, total + ' bytes in the player download')
})

test('teammates share geometry and have independent bones, facial blends and glove hands', () => {
  const group = new Group()
  const make = (id, glove) =>
    dressAthlete(group, source, profile({ id, fielding: true }), kits[0], false, glove)
  const a = make(1, 1)
  const b = make(2, 0)
  a.detail(0, 500)
  b.detail(0, 500)
  const [first, second] = group.children
  const face = first.getObjectByName('Face')
  const other = second.getObjectByName('Face')
  assert.equal(face.geometry, other.geometry)
  assert.notDeepEqual(face.morphTargetInfluences, other.morphTargetInfluences)
  assert.notEqual(a.skeleton.bones[0], b.skeleton.bones[0])
  assert.equal(first.getObjectByName('Hand_l').visible, true)
  assert.equal(second.getObjectByName('Hand_l').visible, false)
  a.detail(1, 90)
  assert.equal(first.getObjectByName('FaceLow').visible, true)
  assert.equal(other.visible, true)
})

test('all eight roster faces use their own atlas and keep their shape across a blink', () => {
  const shapes = new Set()
  for (let id = 0; id < 8; id++) {
    const style = profile({ id, fielding: false })
    const group = new Group()
    const key = 'skin' + style.face
    assert.equal(readFileSync(dir + key + '.webp').toString('ascii', 8, 12), 'WEBP')
    const atlas = { name: key }
    const { detail } = dressAthlete(group, { scene, maps: { [key]: atlas } }, style, kits[0], true)
    const face = group.getObjectByName('Face')
    assert.equal(face.material.map, atlas)
    const { morphTargetDictionary: names, morphTargetInfluences: pose } = face
    assert.ok(pose.every(Number.isFinite))
    assert.equal(pose[names.Trim] === 1, style.beard === 'beard')
    const initial = [...pose]
    shapes.add(JSON.stringify(initial))
    detail(-1.45 - (style.number % 9) / 18, 500)
    assert.ok(pose[names.Blink] > 0.99)
    detail(0, 500)
    assert.deepEqual(pose, initial)
  }
  assert.equal(shapes.size, 8)
})

test('every look keeps its features inside the drawn range, and countrymen differ', () => {
  const ends = { Square: [-0.19, 1.19], Lean: [0, 1.16], Full: [-0.32, 1.07], Bridge: [-0.63, 0.91] }
  const shapes = new Set(), faces = new Set()
  for (const [i, country] of ['US', 'DO', 'JP'].entries()) {
    for (let playerId = 40 * i; playerId < 40 * (i + 1); playerId++) {
      const style = profile({ id: 7, fielding: true, playerId, country })
      const group = new Group(), key = 'skin' + style.face, atlas = { name: key }
      dressAthlete(group, { scene, maps: { [key]: atlas } }, style, kits[0], false)
      const face = group.getObjectByName('Face')
      assert.equal(face.material.map, atlas)
      const { morphTargetDictionary: names, morphTargetInfluences: pose } = face
      for (const [name, [low, high]] of Object.entries(ends)) assert.ok(pose[names[name]] >= low && pose[names[name]] <= high)
      shapes.add(Object.keys(ends).map((name) => pose[names[name]].toFixed(3)).join())
      faces.add(style.face)
    }
  }
  assert.equal(shapes.size, 120)
  assert.equal(faces.size, 9)
})

test('hair stays visible when the face switches detail in either direction', () => {
  const group = new Group()
  const { detail } = dressAthlete(group, source, profile({ id: 1, fielding: true }), kits[0], false, 0)
  for (const density of [190, 189, 128, 127, 90, 190]) {
    detail(0, density)
    assert.equal(group.getObjectByName('FaceLow').visible, density < 128)
    assert.equal(group.getObjectByName('Hand_r').visible, density >= 190)
    assert.equal(group.getObjectByName('Hand_rLow').visible, density < 190)
    assert.equal(group.getObjectByName('Hair').visible, true)
  }
})

function isWhiteOrGray(color) {
  const { r, g, b } = new Color(color).getRGB({ r: 0, g: 0, b: 0 }, SRGBColorSpace)
  const srgb = [r, g, b].map((v) => Math.round(v * 255))
  const brightness = (299 * srgb[0] + 587 * srgb[1] + 114 * srgb[2]) / 1000
  const spread = Math.max(...srgb) - Math.min(...srgb)
  return brightness >= 180 || (brightness >= 100 && spread <= 24)
}

test('pitchers always wear zero or two matching sleeves while non-pitchers still vary', () => {
  const seenPitcherSleeves = new Set()
  for (const team of [0, 1]) {
    const id = (team << 8) | 1
    for (const actor of [
      { id, fielding: true },
      ...[0, 1, 2, 3, 4, 5, 6, 7].map((playerId) => ({ id, fielding: true, playerId })),
    ]) {
      const style = profile(actor)
      assert.equal(style.pitcher, true)
      assert.ok(style.sleeves === 0 || style.sleeves === 3, `unexpected sleeves ${style.sleeves}`)
      seenPitcherSleeves.add(style.sleeves)
      const group = new Group()
      dressAthlete(group, source, style, kits[team], false, 0)
      assert.equal(group.getObjectByName('Arm_l').material, group.getObjectByName('Arm_r').material)
    }
  }
  assert.deepEqual([...seenPitcherSleeves].sort(), [0, 3])
  const fielderSleeves = new Set(
    [2, 3, 4, 5, 6, 7, 8, 9].map((slot) => profile({ id: slot, fielding: true }).sleeves),
  )
  assert.deepEqual([...fielderSleeves].sort(), [0, 1, 2, 3])
})

test('pitchers never get a white or gray undershirt on close, far, or long-sleeve cuff meshes', () => {
  for (const kit of kits) assert.equal(undershirtColor(kit, true), kit.dark)
  for (const badDark of ['#ffffff', '#f4f1e7', '#dadfe2', '#b0b0b0', '#888888']) {
    const colorPrimary = undershirtColor({ primary: '#194887', trim: '#81d1f2', dark: badDark, pants: '#dadfe2' }, true)
    assert.equal(colorPrimary, '#194887')
    assert.equal(isWhiteOrGray(colorPrimary), false)
    const lightKit = { primary: '#f0efea', trim: '#68b7d8', dark: badDark, pants: '#f0efea' }
    const fallback = undershirtColor(lightKit, true)
    assert.equal(isWhiteOrGray(fallback), false)

    const pitcherStyle = profile({ id: 257, fielding: true, playerId: 3 })
    assert.equal(pitcherStyle.sleeves, 3)

    const closeGroup = new Group()
    dressAthlete(closeGroup, source, pitcherStyle, lightKit, false, 0)
    for (const side of ['Arm_l', 'Arm_r']) {
      assert.equal(isWhiteOrGray(closeGroup.getObjectByName(side).material.color), false)
    }

    const farMesh = source.scene.getObjectByName('Field').clone()
    fieldKit(farMesh, pitcherStyle, lightKit, false)
    const panels = source.scene.getObjectByName('Field').geometry.attributes._panel
    const colors = farMesh.geometry.attributes.color
    let checkedArmVerts = 0
    for (let i = 0; i < panels.count; i++) {
      const panel = panels.getX(i)
      if (panel !== 4 && panel !== 5) continue
      const c = new Color().fromBufferAttribute(colors, i)
      assert.equal(isWhiteOrGray(c), false)
      checkedArmVerts++
    }
    assert.ok(checkedArmVerts > 0, 'expected far-mesh arm vertices to check')
  }

  // Long-sleeved home league pitcher must use the dark undershirt color on forearm cuffs, not white home jersey color.
  const homeKit = { primary: '#f0efea', trim: '#68b7d8', dark: '#9f172c', pants: '#f0efea' }
  const world = new Group()
  playerRig(world, source, { id: 257, fielding: true, playerId: 3 }, 1, 0, false, [kits[0], homeKit])
  const darkExpected = new Color(homeKit.dark)
  const whiteJersey = new Color(homeKit.primary)
  const checkedCuffs = []
  world.traverse((obj) => {
    if (!obj.isMesh || obj.isSkinnedMesh || obj.name || !obj.geometry.attributes.color) return
    const pos = obj.geometry.attributes.position
    const col = obj.geometry.attributes.color
    if (pos.count === 0) return
    let minZ = Infinity
    let maxZ = -Infinity
    for (let i = 0; i < pos.count; i++) {
      const z = pos.getZ(i)
      if (z < minZ) minZ = z
      if (z > maxZ) maxZ = z
    }
    if (minZ < -0.02 && maxZ < 0.07) {
      for (let i = 0; i < col.count; i++) {
        const c = new Color().fromBufferAttribute(col, i)
        const distDark = Math.hypot(c.r - darkExpected.r, c.g - darkExpected.g, c.b - darkExpected.b)
        const distWhite = Math.hypot(c.r - whiteJersey.r, c.g - whiteJersey.g, c.b - whiteJersey.b)
        assert.ok(distDark < 0.001, `expected dark cuff color, got #${c.getHexString()}`)
        assert.ok(distWhite > 0.1, 'cuff should not use white home jersey color')
      }
      checkedCuffs.push(obj)
    }
  })
  assert.equal(checkedCuffs.length, 2, 'expected both pitcher forearm cuffs to be checked')
})

test('skinned uniforms have finite pattern coordinates and share mipmapped fabric maps', () => {
  const fabrics = new Set()
  for (const id of [1, 257]) {
    const player = new Group()
    const move = playerRig(player, source, { id, fielding: true }, 1, 0)
    let garments = 0
    player.traverse(part => {
      if (!part.isSkinnedMesh || !part.material.normalMap) return
      const { uv, position } = part.geometry.attributes
      assert.equal(uv.count, position.count)
      assert.ok(uv.array.every(Number.isFinite))
      assert.ok(part.material.isMeshStandardMaterial)
      const { map, normalMap, roughnessMap, aoMap } = part.material
      assert.equal(roughnessMap, aoMap)
      for (const texture of [map, normalMap, roughnessMap]) {
        assert.ok(texture.generateMipmaps)
        fabrics.add(texture)
      }
      garments++
    })
    assert.ok(garments > 0)
    move.dispose()
  }
  assert.equal(fabrics.size, 3)
})

test('jersey folds follow the shoulders on reverse seeks without shifting the hem', () => {
  const world = new Group()
  const actor = { id: 5, fielding: true }
  const mover = { actor, gloveArm: 0, from: new Vector3(), to: new Vector3(-14, 0, 0),
    speed: 4.5, depart: 0, arrive: 4, finalFacing: 1.7 }
  const move = playerRig(world, source, actor, 1, 0)
  let jersey
  world.traverse(part => {
    if (part.skeleton?.bones.length === 4 && part.morphTargetInfluences?.length) jersey = part
  })
  assert.ok(jersey)
  const { attributes, morphAttributes } = jersey.geometry
  assert.equal(morphAttributes.position.length, 2)
  for (const [i, shape] of morphAttributes.position.entries()) {
    assert.ok(morphAttributes.normal[i].array.every(Number.isFinite))
    assert.ok(shape.array.every(Number.isFinite))
    let folded = 0
    for (let j = 0; j < shape.count; j++) {
      const point = new Vector3().fromBufferAttribute(attributes.position, j)
      const shift = point.distanceTo(new Vector3().fromBufferAttribute(shape, j))
      if (point.z <= 0.09 || Math.abs(point.y) < 0.1) assert.equal(shift, 0)
      if (shift > 0.003) folded++
    }
    assert.ok(folded > 0)
  }
  function sample(t) {
    move(sideChangePose(mover, t), t)
    const weights = [...jersey.morphTargetInfluences]
    assert.ok(weights.every(w => w >= 0 && w <= 1))
    return weights
  }
  const stride = sample(1)
  assert.notDeepEqual(sample(4.3), stride)
  assert.deepEqual(sample(1), stride)
  move.dispose()
})

test('one player keeps his proportions across roles, independently of face selection', () => {
  const builds = new Map()
  for (let playerId = 0; playerId < 80; playerId++) {
    const defender = { playerId, id: 5, fielding: true }
    const body = physique(defender)
    assert.deepEqual(physique({ playerId, id: 257, fielding: false }), body)
    assert.ok(Object.values(body).every(x => x >= 0.88 && x <= 1.14))
    const { face } = profile(defender)
    if (!builds.has(face)) builds.set(face, new Set())
    builds.get(face).add(body.chest / body.waist)
  }
  for (const tapers of builds.values()) assert.ok(tapers.size > 2)
})

test('changing muscle and waist size changes the silhouette without moving contact bones', () => {
  const actor = { id: 5, fielding: true, playerId: 18 }
  const mover = { actor, gloveArm: 0, from: new Vector3(), to: new Vector3(-14, 0, 0),
    speed: 4.5, depart: 0, arrive: 4, finalFacing: 1.7 }
  function measure(scale, far) {
    const world = new Group()
    const shape = Object.fromEntries(Object.keys(physique(actor)).map(key => [key, scale]))
    const move = playerRig(world, source, { ...actor, physique: shape }, 1, 0, far)
    const markers = []
    const radii = []
    for (const t of [1.2, 4.2, 1.2]) {
      move(sideChangePose(mover, t), t)
      world.updateMatrixWorld()
      const bone = name => world.getObjectByName(name)
      for (const name of ['hand_l', 'hand_r', 'foot_l', 'foot_r', 'head', 'mitt'])
        markers.push(bone(name).getWorldPosition(new Vector3()))
      for (const name of ['spine_03', 'upperarm_l', 'thigh_l'])
        radii.push(Math.abs(bone(name).matrixWorld.determinant()))
      if (!far) radii.push(bone('waist').scale.x)
    }
    move.dispose()
    return { markers, radii }
  }
  for (const far of [false, true]) {
    const lean = measure(0.86, far), strong = measure(1.24, far)
    lean.markers.forEach((p, i) => assert.ok(p.distanceTo(strong.markers[i]) < 1e-6))
    lean.radii.forEach((r, i) => assert.ok(r > 0 && strong.radii[i] > r))
  }
})

test('league players keep their individual frames when they change roles or teams', () => {
  const faces = new Map()
  for (let playerId = 0; playerId < 128; playerId++) {
    const { face, stature, build } = profile({ id: 5, playerId, fielding: true })
    const runner = profile({ id: 257, playerId })
    assert.equal(runner.face, face)
    assert.equal(runner.build, build)
    assert.equal(runner.stature, stature)
    assert.ok(stature >= 0.96 && stature <= 1.06 && build >= 0.92 && build <= 1.13)
    if (!faces.has(face)) faces.set(face, { heights: new Set(), widths: new Set() })
    const { heights, widths } = faces.get(face)
    heights.add(stature.toFixed(2))
    widths.add(build.toFixed(2))
  }
  for (const { heights, widths } of faces.values()) {
    assert.ok(heights.size >= 4 && widths.size >= 4)
  }
  const actor = { id: 5, playerId: 0, fielding: true }
  const tall = profile({ ...actor, physique: { stature: 2, build: NaN } })
  assert.equal(tall.stature, STATURE[1])
  assert.equal(tall.build, profile(actor).build)
  assert.equal(profile({ ...actor, physique: { build: 0 } }).build, BUILD[0])
})
