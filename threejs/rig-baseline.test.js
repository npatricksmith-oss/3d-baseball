import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Group, Quaternion, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { baseBody } from './athlete.js'
import { bareHanded } from './bare-hand.js'
import { fitMound } from './mound.js'
import { bareBatting } from './rigid-bat.js'
import { ballAt } from './tracks.js'
import { momentAt, stagedPlay } from './moment.js'
import { review } from './review.js'
import { playerRig } from './rig.js'
import {
  batGapCm,
  createAccumulator,
  measureRigFrame,
  recordContact,
  recordFrame,
  restProfile,
  rigidViolations,
  summarizeAccumulator,
} from './rig-baseline.js'

const bytes = Uint8Array.from(readFileSync('public/models/athlete.glb'))
const { scene } = await new GLTFLoader().parseAsync(bytes.buffer, '')
const asset = { scene, maps: {}, baseBody: baseBody(scene) }
const { plays, park } = JSON.parse(readFileSync('public/replay.json'))
const bindSkeleton = scene.getObjectByName('Field').skeleton
const profile = restProfile(bindSkeleton)

test('model 2 rest profile reads 53 bones and real connected link lengths', () => {
  assert.equal(profile.boneCount, 53)
  assert.ok(profile.links.length > 0)
  for (const link of profile.links) {
    assert.ok(Number.isFinite(link.restLength) && link.restLength > 0.02, `${link.parent}->${link.child}`)
  }
  // Sanity-check key model 2 rest lengths in metres.
  const byGroup = Object.fromEntries(profile.links.map((l) => [l.group, l.restLength]))
  assert.ok(Math.abs(byGroup.neck - 0.1030) < 0.001)
  assert.ok(Math.abs(byGroup.upperarm - 0.2553) < 0.001)
  assert.ok(Math.abs(byGroup.lowerarm - 0.2682) < 0.001)
  assert.ok(Math.abs(byGroup.thigh - 0.4242) < 0.001)
  assert.ok(Math.abs(byGroup.calf - 0.4445) < 0.001)
  assert.ok(Math.abs(byGroup.clavicle - 0.1749) < 0.001)
})

test('Stage 0 baseline records stretch, shear, local offset drift and contact residuals on bare model 2', () => {
  assert.ok(plays.length > 0)
  const acc = createAccumulator()
  const seenRoles = new Set()
  const seenMirrors = new Set()
  let swingSamples = 0
  let releaseSamples = 0
  let catchSamples = 0
  let gripChecks = 0

  const v = new Vector3()
  const palmPos = new Vector3()

  for (const recorded of plays) {
    const play = stagedPlay(recorded, park)
    const info = bareBatting(play, review(play))
    const { timing, events } = info
    const keyTimes = new Set([0])
    if (timing?.launch != null) keyTimes.add(timing.launch)
    if (timing?.contact != null) keyTimes.add(timing.contact)
    if (timing?.finish != null) keyTimes.add(timing.finish)
    for (const event of events) {
      if (event.at != null) keyTimes.add(event.at)
    }
    const sampleTimes = [...keyTimes].sort((a, b) => a - b)

    const p0 = momentAt(play, 0, info, park, false, false, false).poseOf
    const world = new Group()
    const rigs = []
    for (const actor of play.actors) {
      if (actor.umpire || actor.coach || actor.manager) continue
      const init = p0(actor)
      if (!init) continue
      const g = new Group()
      world.add(g)
      const move = playerRig(g, asset, actor, init.mirror, init.gloveArm, false)
      const role = actor.fielding ? `F${actor.id & 127}` : actor.id === play.batter ? 'BAT' : 'RUN'
      seenRoles.add(role)
      seenMirrors.add(init.mirror)
      const bodyObj = g.getObjectByName('base-body')
      const playerProfile = restProfile(bodyObj.skeleton)
      rigs.push({
        g,
        move,
        actor,
        role,
        mirror: init.mirror,
        gloveArm: init.gloveArm,
        stature: actor.physique?.stature ?? 1,
        playerProfile,
      })
    }

    const armLengths = new Set(rigs.map((r) => {
      const l = r.playerProfile.links.find((x) => x.group === 'upperarm')
      return (l.restLength * r.stature).toFixed(4)
    }))
    if (rigs.length >= 2) assert.ok(armLengths.size > 1, 'expected individualized player arm lengths')

    for (const t of sampleTimes) {
      const { poseOf, playTime, possession } = momentAt(play, t, info, park, false, false, false)
      const poseByActor = new Map()
      const fkByActor = new Map()
      for (const { g, move, actor, role, gloveArm, stature, playerProfile } of rigs) {
        const pose = poseOf(actor)
        if (!pose) continue
        fitMound(pose, park, playTime)
        poseByActor.set(actor.id, pose)
        const fk = move(pose, t)
        fkByActor.set(actor.id, fk)
        g.updateMatrixWorld(true)
        const body = g.getObjectByName('base-body')
        assert.ok(body)
        assert.equal(body.skeleton.bones.length, 53)

        const sample = measureRigFrame(body.skeleton, playerProfile, stature)
        assert.ok(sample.finite, `non-finite bone transform for ${role} at t=${t}`)
        const ctx = `${role} t=${t.toFixed(2)}s s=${stature.toFixed(2)}`
        const violations = rigidViolations(sample, stature, 1e-4)
        assert.deepEqual(violations, [], `rigid violation at ${ctx}: ${violations.join(', ')}`)
        recordFrame(acc, sample, ctx)

        // Cleat <-> FK foot bone attachment (exact) and FK foot <-> pose ankle residual.
        const shoes = g.getObjectsByProperty('name', 'cleat')
        assert.equal(shoes.length, 2)
        const rigObj = g.children[0]
        const footNames = ['foot_l', 'foot_r']
        shoes.forEach((shoe, i) => {
          const fkFoot = new Vector3().setFromMatrixPosition(g.getObjectByName(footNames[i]).matrixWorld)
          rigObj.worldToLocal(fkFoot)
          const attachErr = shoe.position.distanceTo(fkFoot)
          recordContact(acc, 'cleat_fk_foot', attachErr, ctx)
          assert.ok(attachErr <= 0.001, `cleat/foot gap ${(attachErr * 100).toFixed(3)} cm at ${ctx}`)
          recordContact(acc, 'fk_foot_to_pose_ankle', fkFoot.distanceTo(pose.legs[i].ankle), ctx)
        })

        // Fielding mitt <-> FK hand anchor (D28: glove follows the hand) and FK wrist <-> pose wrist residual.
        const mitt = g.getObjectByName('mitt')
        if (mitt && actor.fielding) {
          const err = mitt.position.distanceTo(fk.hands[gloveArm])
          recordContact(acc, 'mitt_fk_hand', err, ctx)
          assert.ok(err <= 0.001, `mitt/FK hand gap ${(err * 100).toFixed(3)} cm at ${ctx}`)
        }
        for (const [i, suffix] of ['_l', '_r'].entries()) {
          const fkHand = new Vector3().setFromMatrixPosition(g.getObjectByName('hand' + suffix).matrixWorld)
          rigObj.worldToLocal(fkHand)
          recordContact(acc, 'fk_hand_to_pose_wrist', fkHand.distanceTo(pose.arms[i].wrist), `${ctx} ${suffix}`)
        }

        // Separate the actual grip error from wrist distance to the old target.
        if (fk.heldBat) {
          if (actor.id === play.batter && t === timing?.contact) {
            const gap = batGapCm(fk.heldBat, ballAt(play.ball, t))
            recordContact(acc, 'bat_surface_to_ball', gap / 100, ctx)
          }
          recordContact(acc, 'bat_grip_to_handle_axis', fk.heldBat.gapCm / 100, ctx)
          assert.ok(fk.heldBat.gapCm < 0.1, `grip gap ${fk.heldBat.gapCm} cm at ${ctx}`)
        }
        if (role === 'BAT' && timing && (t === timing.launch || t === timing.contact || t === timing.finish)) {
          swingSamples++
          for (const [i, suffix] of ['_l', '_r'].entries()) {
            const { hand, grip } = pose.arms[i]
            if (!grip) continue
            gripChecks++
            palmPos.setFromMatrixPosition(g.getObjectByName('hand' + suffix).matrixWorld)
            g.children[0].worldToLocal(palmPos)
            v.copy(palmPos).sub(hand).projectOnPlane(grip)
            recordContact(acc, 'bat_wrist_to_requested_axis', v.length(), `${ctx} ${suffix}`)
          }
        }

        // Pitcher release hand ball-seat distance to recorded ball (world space includes moundLift).
        if (role === 'F1' && t === 0) {
          releaseSamples++
          const ball = ballAt(play.ball, t)
          if (ball) {
            const handWorld = fk.hands[1 - gloveArm].clone()
            handWorld.x *= pose.mirror
            handWorld.z += pose.moundLift ?? 0
            const err = handWorld.distanceTo(ball)
            recordContact(acc, 'pitch_release_fk_hand_ball', err, ctx)
          }
        }
      }

      // Catch event FK mitt-to-ball distance (world space includes moundLift).
      for (const event of events) {
        if (event.reachOnly || event.at !== t) continue
        const rig = rigs.find((r) => r.actor.id === event.actor.id)
        if (!rig) continue
        const pose = poseByActor.get(rig.actor.id)
        const fk = fkByActor.get(rig.actor.id)
        if (!pose || !fk) continue
        catchSamples++
        assert.equal(possession?.actor, event.actor, 'wrong holder on reception')
        assert.equal(possession.glove, !bareHanded(event), 'wrong hand on reception')
        const ball = ballAt(play.ball, t)
        if (ball) {
          const handWorld = fk.hands[possession.glove ? rig.gloveArm : 1 - rig.gloveArm].clone()
          handWorld.x *= pose.mirror
          handWorld.z += pose.moundLift ?? 0
          const err = handWorld.distanceTo(ball)
          recordContact(acc, 'catch_fk_hand_ball', err, `${rig.role} t=${t.toFixed(2)}s`)
        }
      }
    }

    for (const { move } of rigs) move.dispose()
  }

  // Ensure every behavioral category was exercised.
  for (const role of ['BAT', 'F1', 'F2', 'F3']) assert.ok(seenRoles.has(role), `missing role ${role}`)
  assert.ok(swingSamples > 0, 'no swing event samples found')
  assert.ok(gripChecks > 0, 'no active bat grip samples found')
  assert.ok(releaseSamples > 0, 'no pitch release samples found')
  assert.ok(catchSamples > 0, 'no catch event samples found')
  assert.ok(seenMirrors.size >= 1)

  const summary = summarizeAccumulator(acc)
  console.log(`\n[Stage 2 individualized rigid IK] frames=${summary.frames} roles=${seenRoles.size} mirrors=[${[...seenMirrors].join(',')}]`)
  console.log(`  maxShear=${summary.maxShear.toFixed(4)} (${summary.shearCtx})`)
  console.log(`  maxLocalOffsetDrift=${summary.maxLocalOffsetDriftCm.toFixed(3)} cm (${summary.offsetCtx})`)
  console.log(`  maxLocalScaleDev=${summary.maxLocalScaleDev.toFixed(4)} (${summary.scaleCtx})`)
  for (const g of summary.groups) {
    console.log(
      `  link ${g.name.padEnd(17)} rest=${g.restCm.toFixed(1).padStart(5)}cm  raw=${g.min.toFixed(2)}/${g.avg.toFixed(2)}/${g.max.toFixed(2)}x  norm=${g.minNorm.toFixed(2)}/${g.avgNorm.toFixed(2)}/${g.maxNorm.toFixed(2)}x`,
    )
  }
  for (const c of summary.contacts) {
    console.log(
      `  contact ${c.name.padEnd(24)} n=${String(c.count).padStart(4)}  med=${c.medianCm.toFixed(3)}cm  max=${c.maxCm.toFixed(3)}cm (${c.maxCtx})`,
    )
  }
})

test('bat contact measures the surface of the turned barrel and its end cap', () => {
  const bat = { position: new Vector3(1, 2, 3), rotation: new Quaternion().setFromAxisAngle(new Vector3(0, 0, 1), Math.PI / 2) }
  assert.equal(batGapCm(bat, new Vector3(1.06, 2.8, 3)), 0)
  assert.ok(Math.abs(batGapCm(bat, new Vector3(1, 2.8636 + 0.037 + 0.01, 3)) - 1) < 1e-8)
  assert.ok(Math.abs(batGapCm(bat, new Vector3(1.0588, 2.2, 3)) - 1) < 1e-8)
})
