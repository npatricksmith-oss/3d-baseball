import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Color, Group, Matrix4, Mesh, Raycaster, Triangle, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { uniformsFor } from './league.js'
import { layout } from './lettering.js'
import { playerRig } from './rig.js'
import { sideChangePose } from './side-change.js'
import { cuts, kits, pinColor, uniform } from './uniform.js'

const bytes = readFileSync('public/models/athlete.glb')
const { scene } = await new GLTFLoader().parseAsync(Uint8Array.from(bytes).buffer, '')
const source = { scene, maps: {} }

// The league's own list, so that a new or renamed club is checked too.
const clubs = [...readFileSync('../sim/crates/bb_league/src/teams.rs', 'utf8')
  .matchAll(/\("([^"]+)", "([^"]+)", "\w+", kit\((0x\w+), (0x\w+), (0x\w+), "(\w+)"\)\)/g)]
  .map(([, city, nickname, primary, accent, home, cut]) =>
    ({ city, nickname, primary: +primary, accent: +accent, home: +home, cut }))

function dress(uniforms, { home = 1, mirror = 1, far = false, ...traits } = {}) {
  const world = new Group()
  const actor = { id: home * 256 + 5, fielding: true, number: 42, ...traits }
  const move = playerRig(world, source, actor, mirror, 0, far, uniforms)
  // He stands still, facing down the x axis.
  const mover = { actor, gloveArm: 0, from: new Vector3(), to: new Vector3(-14, 0, 0),
    speed: 4.5, depart: 0, arrive: 4, finalFacing: 0 }
  move(sideChangePose(mover, 6), 6)
  world.updateMatrixWorld(true)
  let jersey
  world.traverse((part) => {
    if (part.name === 'jersey') jersey = part
  })
  return { world, move, jersey }
}

// Vertices of one color on the cloth, in the shirt's own pattern.
function inColor(mesh, color) {
  const want = new Color(color)
  const { color: colors, position } = mesh.geometry.attributes
  const found = []
  for (let i = 0; i < colors.count; i++) {
    const c = new Color().fromBufferAttribute(colors, i)
    if (Math.hypot(c.r - want.r, c.g - want.g, c.b - want.b) < 1e-4)
      found.push(new Vector3().fromBufferAttribute(position, i))
  }
  return found
}

test('every club in the league has a cut the viewer knows and a name it can letter', () => {
  assert.equal(clubs.length, 30)
  for (const { city, nickname, cut } of clubs) {
    assert.ok(cuts.includes(cut), cut)
    for (const name of [city, nickname]) {
      // Every sign but a space has strokes of its own.
      for (const sign of name.replaceAll(' ', '')) assert.ok(layout(sign).paths.length, `${sign} in ${name}`)
      const { paths, width } = layout(name)
      const xs = paths.flat().map(([x]) => x)
      assert.ok(Math.max(...xs) <= width / 2 + 0.2 && Math.min(...xs) >= -width / 2 - 0.2)
    }
  }
  assert.deepEqual(layout('??'), { width: 0, paths: [] })
  assert.equal(layout('é').paths.length, layout('E').paths.length)
})

test('the home club wears its nickname and visitors their city, on the chest and clear of the back', () => {
  for (const club of clubs) {
    // Without the cut, whose lines can share the color of the letters.
    const uniforms = uniformsFor([club, club].map((kit) => ({ ...kit, cut: undefined })))
    assert.equal(uniforms[0].word, club.city)
    assert.equal(uniforms[1].word, club.nickname)
    for (const home of [0, 1]) {
      const kit = uniforms[home]
      const plain = [...uniforms]
      plain[home] = { ...kit, word: undefined }
      const letters = ({ jersey }) => inColor(jersey, kit.numeral)
        .filter((v) => v.x < 0 && v.z > 0.34 && v.z < 0.445)
      const chest = letters(dress(uniforms, { home }))
      // The plain shirt has a small crest on the left breast, and nothing on the right.
      const right = (list) => list.filter((v) => v.y > 0.05).length
      assert.equal(right(letters(dress(plain, { home }))), 0)
      assert.ok(right(chest) > 10, kit.word)
      const wide = Math.max(...chest.map((v) => v.y))
      const low = Math.min(...chest.map((v) => v.y))
      assert.ok(wide > 0.05 && low < -0.05, `${kit.word} spans the placket`)
      assert.ok(wide < 0.215 && low > -0.215, `${kit.word} stops short of the sleeves`)
    }
  }
})

test('the surname reads left to right above the number on either hand', () => {
  const plain = { ...clubs[0], cut: undefined }
  for (const uniforms of [kits, uniformsFor([plain, plain])]) {
    for (const mirror of [-1, 1]) {
      const back = (family) => inColor(dress(uniforms, { family, mirror }).jersey,
        uniforms[1].numeral ?? '#fff9e9').filter((v) => v.x > 0.06 && v.z < 0.51)
      const old = back()
      const marked = back('L')
      const number = marked.filter((v) => v.z < 0.41)
      const name = marked.filter((v) => v.z >= 0.41)
      assert.ok(name.length > 8 && number.length > 8)
      assert.equal(number.length, old.length, 'same digits on older shirts')
      assert.ok(Math.min(...old.map((v) => v.z)) > Math.min(...number.map((v) => v.z)))
      // From behind, an L's foot points right (+y before mirroring).
      const right = (list) => Math.max(...list.map((v) => v.y * mirror))
      assert.ok(right(name.filter((v) => v.z < 0.45)) > right(name.filter((v) => v.z > 0.46)) + 0.01)
    }
  }
})

test('a wide surname stays beneath the shoulder panel, clear of the digits and straps', () => {
  const kit = { ...kits[0], cut: 'yoke', numeral: '#ffd88b' }
  const style = { body: { chest: 1, depth: 1, waist: 1 }, family: 'WWWWWWWWWW' }
  for (const catcher of [false, true]) {
    const marks = (number) => {
      const { body } = uniform(new Group(), { ...style, number }, kit, catcher, 1)
      return inColor(body.parent, kit.numeral).filter((v) => v.x > 0.06)
    }
    // The line at the edge of the panel uses the same colour and is sewn first.
    const back = marks(42).slice(marks(null).length)
    const letters = back.filter((v) => v.z >= 0.36)
    const digits = back.filter((v) => v.z < 0.36)
    assert.ok(letters.length > 100 && digits.length > 10)
    assert.ok(Math.min(...letters.map((v) => v.z)) > Math.max(...digits.map((v) => v.z)) + 0.008)
    assert.ok(letters.every((v) => v.z < 0.448 && Math.abs(v.y) < (catcher ? 0.1 : 0.178)))
  }
})

test('the club name reads from left to right on both hands and points off the cloth', () => {
  // An L has its foot on the reader's right. Both players face -x here.
  const club = { ...clubs[0], cut: undefined, nickname: 'L' }
  const uniforms = uniformsFor([club, club])
  for (const mirror of [-1, 1]) {
    const { world, jersey } = dress(uniforms, { mirror })
    const marks = inColor(jersey, uniforms[1].numeral).filter((v) => v.x < 0 && v.z > 0.36 && v.z < 0.44)
    assert.ok(marks.length > 10)
    const low = marks.filter((v) => v.z < 0.38), high = marks.filter((v) => v.z > 0.41)
    const mean = (list) => list.reduce((sum, v) => sum + v.y, 0) / list.length
    // Someone who looks at his chest has the wearer's left on the right (-y),
    // unless the whole rig is mirrored.
    assert.ok((mean(high) - mean(low)) * mirror > 0.003, `mirror ${mirror}`)
    assert.equal(Math.sign(new Matrix4().copy(jersey.matrixWorld).determinant()), mirror)
    const { position, normal, color } = jersey.geometry.attributes
    const want = new Color(uniforms[1].numeral)
    let checked = 0
    for (let i = 0; i < position.count; i++) {
      const c = new Color().fromBufferAttribute(color, i)
      if (Math.abs(c.r - want.r) + Math.abs(c.g - want.g) + Math.abs(c.b - want.b) > 1e-4) continue
      if (position.getX(i) > -0.1 || position.getZ(i) < 0.36 || position.getZ(i) > 0.44) continue
      assert.ok(normal.getX(i) < 0, 'a letter must face out of the chest')
      checked++
    }
    assert.ok(checked > 10)
    world.clear()
  }
})

test('each cut changes the shirt, and an older recording keeps the plain one', () => {
  const colors = { primary: 0x164878, accent: 0xff7711, home: 0xe2eaf1 }
  const [oldAway, oldHome] = uniformsFor([colors, colors])
  for (const kit of [oldAway, oldHome]) {
    assert.equal(kit.word, undefined)
    assert.equal(kit.cut, undefined)
    assert.equal(kit.sleeve, kit.primary)
  }
  const count = (cut) => dress(uniformsFor([colors, { ...colors, cut }])).jersey.geometry.attributes.position.count
  const plain = count()
  assert.ok(plain > 0)
  assert.equal(count('checks'), plain)
  for (const cut of ['pins', 'bands', 'yoke']) assert.ok(count(cut) > plain, cut)
  const kitOf = (cut) => uniformsFor([{ ...colors, cut }, { ...colors, cut }])
  for (const [away, home] of [kitOf('raglan'), kitOf('yoke')]) {
    assert.notEqual(away.sleeve, away.primary)
    assert.notEqual(home.sleeve, home.primary)
  }
  const pins = kitOf('pins')
  assert.ok(inColor(dress(pins).jersey, pinColor(pins[1])).length > 100)
})

test('the undershirt fills the collar and ends at the piping on both sides', () => {
  // Probe the visible surface of the shirt in its rest pose. Compare the
  // direction of each RGB vector to allow for shadows in the folds.
  const club = { primary: 0x194887, accent: 0xd65542, home: 0xfbf8f5 }
  for (const kit of [...kits, ...cuts.map(cut => uniformsFor([club, { ...club, cut }])[1])]) {
    const { jersey, move } = dress([kit, kit])
    const shirt = new Mesh(jersey.geometry, jersey.material)
    function check(origin, dye, direction = [1, 0, 0]) {
      const ray = new Raycaster(new Vector3(...origin), new Vector3(...direction))
      const [{ face: { a, b, c }, barycoord }] = ray.intersectObject(shirt)
      const rgb = Triangle.getInterpolatedAttribute(shirt.geometry.attributes.color, a, b, c, barycoord, new Vector3())
      const expected = new Vector3(...new Color(dye).toArray()).normalize()
      assert.ok(rgb.normalize().distanceTo(expected) < 0.001, `${kit.cut ?? kit.primary} from ${origin}`)
    }
    check([-1, 0, 0.463], kit.dark)
    for (const side of [-1, 1]) {
      check([-1, side * 0.02, 0.488], kit.dark)
      // The collar is lower at the throat than at the back of the neck, so it opens lower.
      check([-1, side * 0.045, 0.47], kit.cut === 'yoke' ? kit.trim : kit.primary)
      check([-1, side * 0.045, 0.5], kit.dark)
      check([-0.04, side * 0.06, 1], kit.dark, [0, 0, -1])
    }
    move.dispose()
  }
})

test('the seat of the trousers is one piece of cloth, with no split between the buttocks', () => {
  // Owner, 2026-12-28: "we don't need to see the split between their butt cheeks".
  for (const kit of kits) {
    const { world, move } = dress([kit, kit])
    const legs = []
    world.traverse((part) => { if (part.name === 'trousers') legs.push(part) })
    assert.equal(legs.length, 2)
    for (const leg of legs) {
      // The back of one trouser leg in its rest pose, between the belt and where the legs part.
      const { position } = leg.geometry.attributes
      const rear = []
      for (let i = 0; i < position.count; i++) {
        const v = new Vector3().fromBufferAttribute(position, i)
        if (v.z > 0.34 && v.z < 0.38 && v.x > 0.06) rear.push(v)
      }
      const depthAt = (y) => Math.max(...rear.filter((v) => Math.abs(v.y - y) < 0.012).map((v) => v.x))
      const deepest = Math.max(...rear.map((v) => v.x))
      // One edge of this strip is the middle of the seat. The cloth is as far back there as anywhere.
      const middle = Math.max(depthAt(Math.min(...rear.map((v) => v.y))), depthAt(Math.max(...rear.map((v) => v.y))))
      assert.ok(deepest - middle < 0.01, `the middle of the seat is ${((deepest - middle) * 100).toFixed(1)} cm in`)
    }
    move.dispose()
  }
})

test('caps and helmets are in the club color, close up and across the field', () => {
  const club = clubs[0]
  const uniforms = uniformsFor([club, club])
  for (const home of [0, 1]) for (const fielding of [true, false]) {
    const { world } = dress(uniforms, { home, fielding, far: true })
    let field
    world.traverse((part) => { if (part.name === 'Field') field = part })
    const panels = scene.getObjectByName('Field').geometry.attributes._panel
    const want = new Color(club.primary).getHSL({})
    let checked = 0
    for (let i = 0; i < panels.count; i++) {
      if (panels.getX(i) !== 8) continue
      const got = new Color().fromBufferAttribute(field.geometry.attributes.color, i).getHSL({})
      assert.ok(Math.abs(got.h - want.h) < 0.02)
      checked++
    }
    assert.ok(checked > 0)
  }
  // The exhibition clubs have no league colors and keep their own.
  assert.ok(kits.every((kit) => kit.cap === undefined && kit.word === undefined))
})
