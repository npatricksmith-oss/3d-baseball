// A camera cut must not undress the catcher (#688, #930). Check the drawn
// surfaces on the two rigs, including after a seek back to the crouch.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Color, Group, Raycaster, Vector3 as V } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { readPitch } from './catcher.js'
import { headCentre, headTurnOf, helmetPivot } from './head.js'
import { maskPlan } from './mask.js'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { BACK_RISE, playerRig } from './rig.js'
import { backCurve } from './spine.js'
import { kits } from './uniform.js'

const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer, '',
)

// Probe along the surface normal toward the body, excluding ordinary
// occlusion by his arms, mitt or the other leg in front of him.
function first(objects, at, inward) {
  return new Raycaster(at.clone().addScaledVector(inward, -0.32), inward).intersectObjects(objects)[0]
}

function dressed(actor, pose, far) {
  const world = new Group()
  const move = playerRig(world, { scene, maps: {} }, actor, pose.mirror, pose.gloveArm, far)
  const find = (name) => world.getObjectByName(name)
  const helmet = find('catcher-helmet'), mask = find('catcher-mask')
  const jersey = find('jersey')
  const kit = kits[(actor.id >> 8) & 1]
  const shell = new Color(kit.gear ?? kit.dark)
  if (far) {
    const panels = scene.getObjectByName('Field').geometry.attributes._panel
    const indices = find('Field').geometry.index.array
    assert.ok(!indices.some((i) => panels.getX(i) === 8), 'field cap pokes through the helmet')
  }
  const cloth = []
  world.traverse((o) => {
    if (o.isSkinnedMesh && o.skeleton.bones.length === 4) cloth.push(o)
  })
  return (p, t, label) => {
    move(p, t, far ? 24 : 400)
    world.updateMatrixWorld(true)
    // Raycasting must use the current pose after a seek.
    world.traverse((o) => { if (o.isSkinnedMesh) o.boundingSphere = null })
    const centre = headCentre(helmetPivot(p), headTurnOf(p))
    assert.ok(helmet.visible && helmet.position.distanceTo(centre) < 1e-6, label)
    assert.ok(mask.visible && mask.position.distanceTo(p.mask?.position ?? centre) < 1e-6, label)
    assert.ok(first([helmet], centre, new V(0, 0, -1).applyQuaternion(helmet.quaternion)), label)
    assert.ok(first([mask], mask.localToWorld(new V(0, 0, -0.026)), new V(1, 0, 0).applyQuaternion(mask.quaternion)), label)

    // The back as it is drawn: the base of the neck is higher than the pose has it.
    const curve = backCurve({ ...p, neck: p.neck.clone().addScaledVector(p.neck.clone().sub(p.pelvis), BACK_RISE) })
    // Up to just below the yoke, which has the colour of the shirt.
    for (const u of [0.44, 0.53, 0.62]) {
      const { point, back } = curve(u)
      const hit = first(far ? [jersey, find('Field')] : [jersey, find('Shirt')], point, back)
      assert.equal(hit?.object.name, 'jersey', label + ' chest ' + u)
      const dye = new Color().fromBufferAttribute(jersey.geometry.attributes.color, hit.face.a)
      assert.equal(dye.getHex(), shell.getHex(), label + ' shirt through pad ' + u)
    }
    for (const [i, leg] of p.legs.entries()) {
      const guard = find(i ? 'catcher-right' : 'catcher-left')
      assert.ok(guard.visible && guard.position.distanceTo(leg.ankle) < 1e-6, label)
      const knee = find(i ? 'calf_r' : 'calf_l').getWorldPosition(new V())
      assert.ok(guard.localToWorld(new V(0, 0, 0.45)).distanceTo(knee) < 1e-6, label)
      const { position } = guard.geometry.attributes
      const v = new V()
      let bottom = Infinity
      for (let j = 0; j < position.count; j++) {
        v.fromBufferAttribute(position, j).applyMatrix4(guard.matrixWorld)
        bottom = Math.min(bottom, v.z)
      }
      assert.ok(bottom >= -0.002, label + ' guard below dirt ' + bottom)
      const inward = new V(1, 0, 0).applyQuaternion(guard.quaternion)
      const targets = far ? [guard, find('Field')] : [guard, cloth[i], find('Leggings')]
      for (const z of [0.12, 0.25, 0.34, 0.44]) {
        const hit = first(targets, guard.localToWorld(new V(0, 0, z)), inward)
        assert.equal(hit?.object.name, guard.name, label + ' shin ' + z)
      }
    }
  }
}

test('the helmet, chest and leg pads stay on through blocks, throws and foul chases at both distances', () => {
  const counts = { block: 0, throw: 0, chase: 0, toss: 0 }
  const rigs = new Map()
  for (let seed = 1; seed <= 10 && Object.values(counts).includes(0); seed++) {
    const { plays, park } = wholeGame(seed)
    for (const [i, raw] of plays.entries()) {
      const recorded = raw.actors.find((a) => a.fielding && (a.id & 127) === 2)
      if (!recorded || !raw.pitch) continue
      const { events, timing } = review(raw)
      const read = readPitch(raw, events[0], timing?.contact ?? 0)
      const thrown = events.find((e) => e.actor.id === recorded.id && e.throwAt != null)
      const [, [x, y]] = recorded.track[0]
      const chase = raw.pitch.call === 'Foul' && recorded.track.some(([, [a, b]]) => Math.hypot(a - x, b - y) > 1)
      if (!read.block && !thrown && !chase && !maskPlan(raw, events, timing?.contact)) continue
      const play = stagedPlay(raw, park, plays[i + 1])
      const catcher = play.actors.find((a) => a.id === recorded.id)
      const info = review(play)
      const plan = maskPlan(play, info.events, info.timing?.contact)
      const times = new Set()
      if (read.block) { counts.block++; times.add(read.at) }
      if (thrown) { counts.throw++; times.add(thrown.throwAt) }
      if (chase) { counts.chase++; times.add(raw.pitch.contact + 1) }
      if (plan) { counts.toss++; times.add(plan.toss + 0.2) }
      times.add(0)
      for (const t of times) {
        const p = momentAt(play, t, info, park).poseOf(catcher)
        assert.equal(Boolean(p.mask), Boolean(plan && t >= plan.grab), 'only the planned mask comes off')
        for (const far of [false, true]) {
          const key = [catcher.id, catcher.playerId, p.gloveArm, far].join('/')
          if (!rigs.has(key)) rigs.set(key, dressed(catcher, p, far))
          rigs.get(key)(p, t, key + ' ' + raw.summary + ' at ' + t)
        }
      }
    }
  }
  for (const [kind, count] of Object.entries(counts)) assert.ok(count, 'no ' + kind)
})
