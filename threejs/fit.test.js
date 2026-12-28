import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Group, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { across, turn } from './axes.js'
import { drawCleat } from './cleat.js'
import { playerPose } from './defense.js'
import { comesUp, receivingStance } from './footwork.js'
import { soleHeight } from './legs.js'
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
    assert.ok(fit[key] < 1)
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
