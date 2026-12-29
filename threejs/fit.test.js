import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Group, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { EASE_S, restsFrom } from './at-ease.js'
import { across, turn } from './axes.js'
import { drawCleat } from './cleat.js'
import { playerPose } from './defense.js'
import { comesUp, receivingStance } from './footwork.js'
import { soleHeight } from './legs.js'
import { momentAt, stagedPlay } from './moment.js'
import { fittedBody, physique } from './profiles.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { playerRig } from './rig.js'
import { geometry } from './shapes.js'
import { umpirePose, umpires } from './umpires.js'
import { kits, umpireKit } from './uniform.js'

test('fitting the uniform preserves individual differences in all eight dimensions', () => {
  const actor = { id: 1, fielding: true }
  const neutral = Object.fromEntries(Object.keys(physique(actor)).map((key) => [key, 1]))
  const fit = fittedBody({ ...actor, physique: neutral })
  for (const key of Object.keys(neutral)) {
    assert.ok(fit[key] > 0.8 && fit[key] <= 1)
    for (const ratio of [0.88, 1.14]) {
      const body = fittedBody({ ...actor, physique: { ...neutral, [key]: ratio } })
      assert.deepEqual(body, { ...fit, [key]: fit[key] * ratio })
    }
  }
})

test('only the plate umpire fills out the chest of the polo at both distances', async () => {
  const { scene } = await new GLTFLoader().parseAsync(
    Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
    '',
  )
  const { plays, park } = JSON.parse(readFileSync('public/replay.json'))
  assert.ok(plays.length)
  for (const far of [false, true]) {
    const crew = umpires().map((actor) => {
      const world = new Group()
      const move = playerRig(world, { scene, maps: {} }, actor, 1, undefined, far)
      const plate = actor.umpireRole === 0
      for (const play of plays) {
        const pose = umpirePose(play, actor, -1.6, [], park.base)
        move(pose, -1.6)
        if (!plate) {
          for (const arm of pose.arms) {
            const out = arm.elbow.clone().sub(pose.neck).dot(across(pose.chest))
            assert.ok(Math.abs(out) < 0.34, 'field umpire flares his elbows at rest')
          }
        }
      }
      world.updateMatrixWorld()
      const spine = world.getObjectByName('spine_03').matrixWorld
      const size = (column) => new Vector3().setFromMatrixColumn(spine, column).length()
      move.dispose()
      return { plate, width: size(0), depth: size(2) }
    })
    const plate = crew.find((u) => u.plate)
    const bases = crew.filter((u) => !u.plate)
    assert.equal(bases.length, 3)
    for (const base of bases) {
      assert.ok(base.width < plate.width)
      assert.ok(base.depth < plate.depth * 0.9)
    }
  }
})

test('after a stretch at first the back foot steps in and the knees track over the feet', (t) => {
  const games = [2, 3, 4, 5].map(wholeGame)
  let catches = 0
  for (const { play, park } of games.flatMap(({ plays, park }) => plays.map((play) => ({ play, park })))) {
    const { timing, events } = review(play)
    for (const event of events) {
      if (!receivingStance(event)?.stepThrough) continue
      catches++
      const at = (dt) => playerPose(play, event.actor, event.at + dt, timing.contact, events, park.base)
      const catchPose = at(0)
      const glove = catchPose.gloveArm
      const back = 1 - glove
      // After a long one his chest comes up first and that foot later.
      const { times } = comesUp(event)
      const done = times[1] + 0.02
      const finish = at(done)
      assert.ok(catchPose.legs[back].print.distanceTo(at(0.08).legs[back].print) < 1e-3)
      assert.ok(finish.pelvis.z > at(0.35).pelvis.z + 0.02)
      const toe = finish.legs[back].toe
      assert.ok(Math.abs(turn(finish.hips, toe, 1) - finish.hips) < 0.4)
      for (const leg of finish.legs) {
        const offset = leg.knee.clone().sub(leg.ankle).dot(across(finish.hips))
        // The longer his stride was, the more that foot still has to come in.
        assert.ok(Math.abs(offset) < 0.09)
      }
      for (const fps of [30, 60, 120]) {
        let previous = catchPose
        for (let i = 1; i <= done * fps; i++) {
          const pose = at(i / fps)
          assert.ok(pose.legs[glove].print.distanceTo(catchPose.legs[glove].print) < 1e-6)
          const angle = previous.legs[back].toe
          assert.ok(Math.abs(turn(angle, pose.legs[back].toe, 1) - angle) * fps < 12)
          previous = pose
        }
      }
    }
  }
  assert.ok(catches)
  t.diagnostic(catches + ' stretch recoveries sampled at 30, 60 and 120 Hz')
})

test('the mesh follows the ground solver through heel strike, stance and toe-off', () => {
  for (const kit of [...kits, umpireKit]) {
    const mesh = geometry((draw) => drawCleat(draw, kit), true)
    const p = mesh.attributes.position
    for (let degrees = -40; degrees <= 90; degrees++) {
      const pitch = (degrees * Math.PI) / 180
      const s = Math.sin(pitch),
        c = Math.cos(pitch)
      let bottom = Infinity
      for (let i = 0; i < p.count; i++) bottom = Math.min(bottom, p.getX(i) * s + p.getZ(i) * c)
      assert.ok(Math.abs(soleHeight(pitch) + bottom) < 1e-6, 'sole contact at ' + degrees)
    }
    mesh.dispose()
  }
})

// The length of a tape round the surface at one height: the outline of the points where the
// triangles cross that height, as a tape lies on it.
function tape(triangles, height, keep = () => true) {
  const points = []
  for (const corners of triangles) {
    for (let k = 0; k < 3; k++) {
      const a = corners[k], b = corners[(k + 1) % 3]
      if ((a.z - height) * (b.z - height) >= 0) continue
      const p = a.clone().lerp(b, (height - a.z) / (b.z - a.z))
      if (keep(p)) points.push(p)
    }
  }
  points.sort((a, b) => a.x - b.x || a.y - b.y)
  const turnOf = (o, a, b) => (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
  const half = (list) => {
    const edge = []
    for (const p of list) {
      while (edge.length > 1 && turnOf(edge.at(-2), edge.at(-1), p) <= 0) edge.pop()
      edge.push(p)
    }
    return edge.slice(0, -1)
  }
  const outline = [...half(points), ...half(points.toReversed())]
  return outline.reduce((sum, p, i) => sum + Math.hypot(p.x - outline.at(i - 1).x, p.y - outline.at(i - 1).y), 0)
}

// The triangles of the trunk and the legs as they are drawn, without the arms.
function trunkAndLegs(world, far) {
  const triangles = []
  const arms = /arm|hand|clavicle|thumb|index|middle|ring|pinky/
  world.traverse((mesh) => {
    if (!mesh.isSkinnedMesh || !mesh.visible) return
    const name = mesh.name || mesh.parent.name
    if (far ? name !== 'Field' : !['waist', 'jersey', 'trousers', 'seat'].includes(name)) return
    const { index, attributes: { skinIndex, skinWeight } } = mesh.geometry
    const onArm = (i) => {
      let most = 0
      for (let k = 1; k < 4; k++) if (skinWeight.getComponent(i, k) > skinWeight.getComponent(i, most)) most = k
      return arms.test(mesh.skeleton.bones[skinIndex.getComponent(i, most)].name)
    }
    for (let t = 0; t < index.count; t += 3) {
      const corners = [0, 1, 2].map((k) => index.getX(t + k))
      if (far && corners.some(onArm)) continue
      triangles.push(corners.map((i) => mesh.getVertexPosition(i, new Vector3()).applyMatrix4(mesh.matrixWorld)))
    }
  })
  return triangles
}

// The volume of the far body in litres, without the cap. The far body is one closed surface, so
// its volume is exact. The hand in the glove is not drawn and its wrist is open: measured from
// the middle of the hips, that hole is an error of less than half a litre.
function farLitres(world, model, middle) {
  let field
  world.traverse((mesh) => {
    if (mesh.isSkinnedMesh && mesh.visible && (mesh.name || mesh.parent.name) === 'Field') field = mesh
  })
  const { index } = field.geometry
  const at = (i) => field.getVertexPosition(i, new Vector3()).applyMatrix4(field.matrixWorld).sub(middle)
  let volume = 0
  for (let t = 0; t < index.count; t += 3) {
    const corners = [0, 1, 2].map((k) => index.getX(t + k))
    if (corners.some((i) => model.getX(i) > 7)) continue
    const [a, b, c] = corners.map(at)
    volume += a.dot(b.cross(c)) / 6
  }
  return Math.abs(volume) * 1000
}

test('the far body stays in one piece where its panels meet', async () => {
  const { scene } = await new GLTFLoader().parseAsync(
    Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
    '',
  )
  // Points that the model has in the same place, on the same bones: one point of the surface,
  // which two panels of colour share.
  const model = scene.getObjectByName('Field').geometry.attributes
  const joined = new Map()
  for (let i = 0; i < model.position.count; i++) {
    const key = [model.position, model.skinIndex, model.skinWeight]
      .map((a) => Array.from({ length: a.itemSize }, (_, k) => a.getComponent(i, k).toFixed(5)).join())
      .join(';')
    joined.set(key, [...(joined.get(key) ?? []), i])
  }
  const seams = [...joined.values()].filter((points) => points.length > 1)
  assert.ok(seams.length > 20, 'the model has no shared edges')
  const game = wholeGame(2)
  const neutral = Object.fromEntries(Object.keys(physique({ id: 1, fielding: true })).map((key) => [key, 1]))
  const kinds = new Set()
  let reshaped = 0
  for (const actor of [...game.plays[0].actors, ...umpires()]) {
    const world = new Group()
    const man = actor.umpireRole == null ? { ...actor, physique: neutral } : actor
    const move = playerRig(world, { scene, maps: {} }, man, 1, undefined, true)
    const drawn = world.getObjectByName('Field').geometry.attributes.position
    kinds.add(actor.umpireRole == null ? 'player' : 'umpire')
    const at = (i) => new Vector3().fromBufferAttribute(drawn, i)
    for (const points of seams) {
      const first = at(points[0])
      for (const i of points) assert.ok(at(i).distanceTo(first) < 1e-4, `a crack at height ${model.position.getY(i).toFixed(2)}`)
      if (first.distanceTo(new Vector3().fromBufferAttribute(model.position, points[0])) > 0.003) reshaped++
    }
    move.dispose()
  }
  assert.deepEqual([...kinds].sort(), ['player', 'umpire'])
  assert.ok(reshaped, 'no shared edge is in a part that the game gives a new shape')
})

test('a man of the usual size has the thighs, the seat and the belt of an athlete at both distances', async () => {
  const { scene } = await new GLTFLoader().parseAsync(
    Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
    '',
  )
  // 1.87 m and 94 kg: the middle of the players (sim, `physique` in three_replay/body.rs).
  const usual = { ...Object.fromEntries(Object.keys(physique({ id: 1 })).map((key) => [key, 1])), stature: 1.042, build: 1.02 }
  const game = wholeGame(2)
  const panels = scene.getObjectByName('Field').geometry.attributes._panel
  const stood = new Set()
  for (let i = 0; i < game.plays.length - 1; i++) {
    const play = stagedPlay(game.plays[i], game.park, game.plays[i + 1])
    const info = review(play)
    for (const actor of play.actors) {
      // Each fielding position one time, when its man stands at ease after the play.
      if (!actor.fielding || stood.has(actor.id & 127)) continue
      const from = restsFrom(play, actor, info.events)
      if (from == null) continue
      const man = { ...actor, physique: usual }
      const at = from + EASE_S + 0.3
      const pose = momentAt(play, at, info, game.park).poseOf(man)
      const hips = pose.legs.map((leg) => leg.hip)
      const hip = (hips[0].z + hips[1].z) / 2
      if (pose.prone || hip < 0.97) continue
      stood.add(actor.id & 127)
      // Which side of the middle of the hips a point is on.
      const line = hips[0].clone().sub(hips[1]).setZ(0).normalize()
      const side = (p) => (p.x - (hips[0].x + hips[1].x) / 2) * line.x + (p.y - (hips[0].y + hips[1].y) / 2) * line.y
      const [near, far] = [false, true].map((distant) => {
        const world = new Group()
        const move = playerRig(world, { scene, maps: {} }, man, pose.mirror ?? 1, pose.gloveArm, distant)
        move(pose, at)
        world.updateMatrixWorld(true)
        const triangles = trunkAndLegs(world, distant)
        const litres = distant && farLitres(world, panels, hips[0].clone().add(hips[1]).multiplyScalar(0.5))
        move.dispose()
        // The tape of the survey: round one thigh just under the seat, round the seat where it
        // is largest, and round the belt.
        const levels = []
        for (let z = hip - 0.27; z < hip + 0.005; z += 0.03) levels.push(tape(triangles, z))
        return {
          thigh: Math.max(...[-1, 1].map((s) => tape(triangles, hip - 0.18, (p) => s * side(p) > 0.004))),
          seat: Math.max(...levels.slice(4)),
          belt: tape(triangles, hip + 0.04),
          navel: tape(triangles, hip + 0.13),
          levels,
          litres,
        }
      })
      // ANSUR II, the leaner third of the 218 men of this size: thigh 65 cm, seat 105 cm and
      // waist 91 cm on the skin. The cloth adds 2 to 6 cm.
      assert.ok(near.thigh > 0.65 && near.thigh < 0.7, `thigh ${near.thigh.toFixed(3)}`)
      assert.ok(near.seat > 1.08 && near.seat < 1.14, `seat ${near.seat.toFixed(3)}`)
      assert.ok(near.belt < 0.84 * near.seat, `belt ${near.belt.toFixed(3)} of seat ${near.seat.toFixed(3)}`)
      // The far body is the same man: he must not get thinner when the camera goes away.
      assert.ok(Math.abs(far.thigh - near.thigh) < 0.04, `far thigh ${far.thigh.toFixed(3)}`)
      assert.ok(Math.abs(far.seat - near.seat) < 0.06, `far seat ${far.seat.toFixed(3)}`)
      assert.ok(Math.abs(far.belt - near.belt) < 0.05, `far belt ${far.belt.toFixed(3)}`)
      near.levels.forEach((girth, k) => assert.ok(Math.abs(far.levels[k] - girth) < 0.08, `level ${k}`))
      // The waist at the navel is 91 cm on the skin in the survey, 32 cm wide and 22 deep. The
      // model's own waist is 82 cm there, so the far body had the waist of a much lighter man
      // under the hips of this one. The shirt of the near body is loose, and its size at one
      // level changes by some centimetres with how the man stands.
      assert.ok(far.navel > 0.84 && far.navel < 0.94, `far waist ${far.navel.toFixed(3)}`)
      assert.ok(near.navel - far.navel < 0.15, `waist ${near.navel.toFixed(3)} near, ${far.navel.toFixed(3)} far`)
      // What the far body weighs. The simulation makes this man 94 kg (1.87 m, body-mass index
      // 27). A body holds about 3 litres of air in its lungs, and the rest of a male athlete of
      // this size is 1.065 kg for each litre (14.6% fat: Prior and others, 2001). Long trousers
      // add about 2 litres of cloth.
      const kilograms = (far.litres - 3) * 1.065
      assert.ok(kilograms > 89 && kilograms < 99, `the far body weighs ${kilograms.toFixed(1)} kg`)
    }
  }
  assert.ok(stood.size >= 7, `only ${stood.size} positions stood at ease`)
})
