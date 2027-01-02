import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { Group, Mesh, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { baseBody } from './athlete.js'
import { momentAt, stagedPlay } from './moment.js'
import { createPhysicalPlayer, unpackPhysicalJoints } from './physical-athlete.js'
import { measure, measureModel2Surfaces } from './physical-measure.js'
import { physicalLayer } from './physical-model.js'
import { evidence, physicalAt } from './physical-play.js'
import { review } from './review.js'

const bytes = Uint8Array.from(readFileSync('public/models/athlete.glb'))
const { scene } = await new GLTFLoader().parseAsync(bytes.buffer, '')
const asset = { scene, maps: {}, baseBody: baseBody(scene) }

const folder = process.env.BB_PHYSICAL_GAMES
function loadGame(seed) {
  const path = folder && `${folder}/${seed}.json`
  const json = path && existsSync(path)
    ? readFileSync(path, 'utf8')
    : execFileSync(
      'cargo',
      [
        'run', '--quiet', '--manifest-path', '../sim/Cargo.toml', '--locked', '--release',
        '-p', 'bb_game', '--example', 'three_replay', '--',
        '--stdout', String(seed), '--physical-first-base', '--whole-game',
      ],
      { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 },
    )
  return JSON.parse(json)
}

function availableSeeds() {
  if (!folder) return [0, 1]
  const out = []
  for (let s = 0; s < 24; s++) {
    if (existsSync(`${folder}/${s}.json`)) out.push(s)
    else break
  }
  return out.length ? out : [0, 1]
}

test('full Model 2 uniformed players match Rust joints, cleats, and mitt across catches, misses, touches, and between ticks', (t) => {
  // Snapshot neutral baseBody before constructing any physical player to prove it stays untouched.
  const neutralBase = asset.baseBody().attributes.position.array.slice()
  let sharedFaceAfterInit = null

  const world = new Group()
  const base = new Mesh()
  base.name = 'first-base'
  const ball = new Mesh()
  const originalBallGeo = ball.geometry
  world.add(base, ball)
  const draw = physicalLayer(world, ball, asset)

  const stats = {
    games: 0,
    races: 0,
    catches: 0,
    missesOrDeflections: 0,
    receiverTouches: 0,
    runnerTouches: 0,
    tags: 0,
    betweenTickChecks: 0,
    plantedIntervals: 0,
    handsSeen: { receiver: new Set(), runner: new Set() },
    heights: new Set(),
    worstCleatGapErrMm: 0,
    worstPocketDepthErrMm: 0,
    worstPocketOffsetErrMm: 0,
    worstJointTickErrMm: 0,
    worstJointBetweenErrMm: 0,
    worstPlantedSlipMm: 0,
    worstBodyBallDiffMm: 0,
    worstMittLeatherAtPocketMm: 0,
    worstTagDiffMm: 0,
  }

  for (const seed of availableSeeds()) {
    const data = loadGame(seed)
    stats.games++
    const races = data.plays.filter((p) => p.physicalFirst)
    for (const raw of races) {
      const r = evidence(raw)
      if (!r) continue
      stats.races++
      stats.handsSeen.receiver.add(r.receiver.throws)
      stats.handsSeen.runner.add(r.runner.throws)
      stats.heights.add(Math.round(r.receiver.height * 1000))
      stats.heights.add(Math.round(r.runner.height * 1000))
      if (r.hit?.kind === 'Pocket' && r.control != null) stats.catches++
      if (r.missed != null || (r.hit && r.hit.kind !== 'Pocket')) stats.missesOrDeflections++
      if (r.receiverTouch != null) stats.receiverTouches++
      if (r.runnerTouch != null) stats.runnerTouches++
      if (r.tag != null) stats.tags++

      const play = stagedPlay(raw, data.park)
      const info = review(play)
      const label = `seed ${seed} pitch ${r.pitch}`

      // Collect key event times: release, hop, hit, control, touches, tag, missed, plus last tick.
      const eventTimes = [
        r.release, r.hop, r.hit?.t, r.control, r.receiverTouch, r.runnerTouch, r.tag, r.missed,
      ].filter((at) => at != null && (r.nextRelease == null || at < r.nextRelease))

      // Check forward and reverse seeking across key events and their neighboring ticks.
      const ticks = r.frames.filter((f) => f.tick && (r.nextRelease == null || f.t < r.nextRelease))
      const seekOrder = [...eventTimes, ...eventTimes.slice().reverse()]
      for (const at of seekOrder) {
        const sample = physicalAt(play, at)
        assert.ok(sample, `${label} missing physical sample at ${at}`)
        ball.position.copy(sample.ball)
        const model = draw(sample, { wire: false, measured: false, actors: play.actors, t: at })
        if (!sharedFaceAfterInit) {
          sharedFaceAfterInit = scene.getObjectByName('Face').geometry.attributes.position.array.slice()
        }
        assert.equal(model.mode, 'model2')
        assert.equal(base.visible, false)
        assert.ok(model.receiver.group.getObjectByName('jersey'), `${label} receiver missing jersey`)
        assert.ok(model.runner.group.getObjectByName('jersey'), `${label} runner missing jersey`)
        assert.ok(model.receiver.mitt?.mesh, `${label} receiver missing mitt`)
        assert.equal(model.runner.mitt, null)

        const audit = measureModel2Surfaces(model, ball, sample)
        assert.deepEqual(audit.rigidViolations.receiver, [], `${label} receiver rigid violation`)
        assert.deepEqual(audit.rigidViolations.runner, [], `${label} runner rigid violation`)

        const isTick = Boolean(sample.frame.tick)
        if (isTick) {
          stats.worstJointTickErrMm = Math.max(
            stats.worstJointTickErrMm,
            audit.jointErrors.receiver.maxM * 1000,
            audit.jointErrors.runner.maxM * 1000,
          )
          assert.ok(
            audit.jointErrors.receiver.maxM < 1e-4 && audit.jointErrors.runner.maxM < 1e-4,
            `${label} tick joint error too large: ${JSON.stringify(audit.jointErrors)}`,
          )
        } else {
          stats.worstJointBetweenErrMm = Math.max(
            stats.worstJointBetweenErrMm,
            audit.jointErrors.receiver.maxM * 1000,
            audit.jointErrors.runner.maxM * 1000,
          )
          assert.ok(
            audit.jointErrors.receiver.maxM < 0.035 && audit.jointErrors.runner.maxM < 0.035,
            `${label} sub-tick joint error too large: ${JSON.stringify(audit.jointErrors)}`,
          )
        }

        for (const row of audit.rows) {
          const errMm = Math.abs(row.rust - row.mesh) * 1000
          if (row.surfaces.endsWith('/ first')) {
            stats.worstCleatGapErrMm = Math.max(stats.worstCleatGapErrMm, errMm)
            // Sculpted cleat sits strictly inside Rust's 8-vertex octagon prism (never
            // falsely touches on a clearance) and matches rounded heel/toe corners within 4 mm.
            assert.ok(errMm < 4.0, `${label} ${row.surfaces} cleat gap off by ${errMm} mm`)
            if (row.rust > 1e-7) {
              assert.ok(row.mesh >= row.rust - 1e-6 && row.mesh > 0, `${label} visible cleat touched when Rust cleared`)
            }
          } else if (row.surfaces === 'ball center / mitt face plane') {
            stats.worstPocketDepthErrMm = Math.max(stats.worstPocketDepthErrMm, errMm)
            assert.ok(errMm < 1e-3, `${label} mitt face plane off by ${errMm} mm`)
          } else if (row.surfaces === 'ball center / mitt pocket') {
            stats.worstPocketOffsetErrMm = Math.max(stats.worstPocketOffsetErrMm, errMm)
            assert.ok(errMm < 1e-3, `${label} mitt pocket offset off by ${errMm} mm`)
          } else if (row.surfaces === 'ball / visible body') {
            stats.worstBodyBallDiffMm = Math.max(stats.worstBodyBallDiffMm, errMm)
          } else if (row.surfaces === 'visible mitt / visible runner' && at === r.tag) {
            stats.worstTagDiffMm = Math.max(stats.worstTagDiffMm, errMm)
          }
        }
        if (r.hit?.kind === 'Pocket' && at === r.hit.t && audit.mittLeatherBallGap != null) {
          stats.worstMittLeatherAtPocketMm = Math.max(
            stats.worstMittLeatherAtPocketMm,
            audit.mittLeatherBallGap * 1000,
          )
        }
      }

      // Check exact 60 Hz tick joint fidelity on release, middle, and final ticks.
      for (const tickFrame of [ticks[0], ticks[Math.floor(ticks.length / 2)], ticks.at(-1)]) {
        if (!tickFrame) continue
        const sample = physicalAt(play, tickFrame.t)
        ball.position.copy(sample.ball)
        const model = draw(sample, { actors: play.actors, t: tickFrame.t })
        const audit = measureModel2Surfaces(model, ball, sample)
        assert.deepEqual(audit.rigidViolations.receiver, [])
        assert.deepEqual(audit.rigidViolations.runner, [])
        stats.worstJointTickErrMm = Math.max(
          stats.worstJointTickErrMm,
          audit.jointErrors.receiver.maxM * 1000,
          audit.jointErrors.runner.maxM * 1000,
        )
        assert.ok(
          audit.jointErrors.receiver.maxM < 1e-4 && audit.jointErrors.runner.maxM < 1e-4,
          `${label} tick ${tickFrame.t} joint error: ${JSON.stringify(audit.jointErrors)}`,
        )
      }

      // Check between-tick interpolation & planted shoe stability across ticks.
      for (let i = 1; i < ticks.length; i++) {
        const prev = ticks[i - 1], curr = ticks[i]
        for (const role of ['receiver', 'runner']) {
          for (const side of ['left', 'right']) {
            if (prev[role][side].planted && curr[role][side].planted) {
              const sA = physicalAt(play, prev.t)
              const mA = draw(sA, { actors: play.actors, t: prev.t })
              const posA = mA[role].feet[side].position.clone()
              const rotA = mA[role].feet[side].rotation.z
              const sMid = physicalAt(play, (prev.t + curr.t) * 0.5)
              const mMid = draw(sMid, { actors: play.actors, t: sMid.frame.t })
              const slipMm = posA.distanceTo(mMid[role].feet[side].position) * 1000
              const rotDiff = Math.abs(rotA - mMid[role].feet[side].rotation.z)
              stats.worstPlantedSlipMm = Math.max(stats.worstPlantedSlipMm, slipMm)
              stats.plantedIntervals++
              assert.ok(slipMm < 1e-6, `${label} planted ${role} ${side} shoe slipped ${slipMm} mm`)
              assert.ok(rotDiff < 1e-6, `${label} planted ${role} ${side} shoe rotated ${rotDiff} rad`)
            }
          }
        }
      }

      // Check interpolated mid-tick frames near release, impact/miss, and bag touches.
      const probeCenters = [r.release, r.hit?.t, r.receiverTouch, r.runnerTouch].filter(
        (x) => x != null && (r.nextRelease == null || x < r.nextRelease),
      )
      for (const centerT of probeCenters) {
        const idx = ticks.findIndex((f) => f.t > centerT)
        if (idx <= 0) continue
        const midT = (ticks[idx - 1].t + ticks[idx].t) * 0.5
        const midSample = physicalAt(play, midT)
        if (!midSample) continue
        ball.position.copy(midSample.ball)
        const model = draw(midSample, { actors: play.actors, t: midT })
        const audit = measureModel2Surfaces(model, ball, midSample)
        assert.deepEqual(audit.rigidViolations.receiver, [])
        assert.deepEqual(audit.rigidViolations.runner, [])
        stats.worstJointBetweenErrMm = Math.max(
          stats.worstJointBetweenErrMm,
          audit.jointErrors.receiver.maxM * 1000,
          audit.jointErrors.runner.maxM * 1000,
        )
        assert.ok(
          audit.jointErrors.receiver.maxM < 0.035 && audit.jointErrors.runner.maxM < 0.035,
          `${label} between-tick joint error ${JSON.stringify(audit.jointErrors)}`,
        )
        // Endpoint joints (ankles, hips, shoulders, wrists, neck) stay within 2 mm even between ticks.
        for (const role of ['receiver', 'runner']) {
          const act = model[role].jointPositions()
          const rus = midSample.frame[role].joints
          for (const jIdx of [0, 2, 3, 5, 6, 8, 9, 11, 12]) {
            const err = act[jIdx].distanceTo(new Vector3(...rus[jIdx]))
            assert.ok(err < 0.002, `${label} ${role} endpoint joint ${jIdx} between-tick err ${err * 1000} mm`)
          }
        }
        stats.betweenTickChecks++
      }

      // Verify diagnostic Measured shapes toggle and wireframe toggle cleanly switch & restore.
      const atRelease = physicalAt(play, r.release)
      ball.position.copy(atRelease.ball)
      const measuredModel = draw(atRelease, { wire: true, measured: true, actors: play.actors, t: r.release })
      assert.equal(measuredModel.mode, 'measured')
      assert.ok(measure(measuredModel, ball, atRelease).every((row) => !row.mismatch))
      const backToModel2 = draw(atRelease, { wire: false, measured: false, actors: play.actors, t: r.release })
      assert.equal(backToModel2.mode, 'model2')

      // Verify transition before/after physical interval restores base & original ball geometry.
      const before = momentAt(play, Math.max(0, r.frames[0].t - 0.05), info, data.park)
      assert.equal(before.physical, null)
      draw(null)
      assert.equal(base.visible, true)
      assert.equal(ball.geometry, originalBallGeo)

      // Verify ruling/summary removal produces byte-identical Model 2 joint poses (D28).
      const blindPlay = { ...play, summary: '', physicalFirst: { ...r, call: null } }
      const blindSample = physicalAt(blindPlay, r.release)
      const normalModel = draw(atRelease, { actors: play.actors, t: r.release })
      const normalJoints = normalModel.receiver.jointPositions().map((v) => v.toArray())
      const blindModel = draw(blindSample, { actors: blindPlay.actors, t: r.release })
      const blindJoints = blindModel.receiver.jointPositions().map((v) => v.toArray())
      assert.deepEqual(blindJoints, normalJoints, `${label} pose depended on call/summary`)
      draw(null)
    }
  }

  // Verify per-player baking never mutated shared GLB Face or baseBody geometry.
  assert.deepEqual(
    scene.getObjectByName('Face').geometry.attributes.position.array,
    sharedFaceAfterInit,
    'shared athlete.glb Face geometry was mutated by per-player baking',
  )
  assert.deepEqual(
    asset.baseBody().attributes.position.array,
    neutralBase,
    'shared baseBody geometry was mutated',
  )

  t.diagnostic(JSON.stringify({
    ...stats,
    handsSeen: {
      receiver: [...stats.handsSeen.receiver],
      runner: [...stats.handsSeen.runner],
    },
    distinctHeights: stats.heights.size,
  }, (k, v) => (k === 'heights' ? undefined : v)))

  assert.ok(stats.races > 0, 'no physical first-base races found')
  assert.ok(stats.catches > 0, 'no pocket catches found')
  assert.ok(stats.receiverTouches > 0, 'no receiver touches found')
  assert.ok(stats.betweenTickChecks > 0, 'no between-tick checks executed')
  assert.ok(stats.plantedIntervals > 0, 'no planted intervals checked')
})

test('createPhysicalPlayer supports left/right handedness, varied builds, and reusable outfielder role (#1136)', () => {
  const data = loadGame(0)
  const raw = data.plays.find((p) => evidence(p))
  assert.ok(raw, 'expected at least one physical play in seed 0')
  const r = evidence(raw)
  const frame = r.frames.find((f) => f.t === r.release)
  assert.ok(frame)

  for (const throwsHand of ['Right', 'Left']) {
    for (const [height, armScale, mass] of [
      [1.70, 0.94, 78],
      [1.88, 1.00, 96],
      [2.02, 1.07, 114],
    ]) {
      const parent = new Group()
      const profile = {
        ...r.receiver,
        height,
        armScale,
        throws: throwsHand,
        mass,
      }
      // Synthetic actor for an outfielder (CF = slot 8) reusing the same API for #1136.
      const actor = {
        id: 8,
        playerId: 900 + Math.round(height * 100),
        fielding: true,
        number: 24,
        family: 'MAYS',
      }
      const player = createPhysicalPlayer(parent, asset, actor, profile, r.geometry, {
        mittCut: 'outfield',
        headgear: 'cap',
      })
      assert.ok(player.mitt?.mesh, 'outfielder should have sculpted outfield glove')
      assert.equal(player.group.scale.x, 1, 'physical Model 2 never mirrors rig.scale.x')

      // Mirror sample joints when testing alternate height/armScale only via valid unpack check;
      // use the recorded sample directly to verify zero rigid bone violations & proper glove side.
      const u = unpackPhysicalJoints(frame.receiver, throwsHand)
      assert.equal(u.gloveArm, throwsHand === 'Left' ? 1 : 0)

      player.move(
        frame.receiver,
        { pocket: frame.pocket, normal: frame.normal, held: false, inPocket: false, close: 0 },
        frame.t,
        240,
        { lookAt: frame.ball },
      )
      assert.deepEqual(player.rigidViolations(), [], `rigid violation for ${throwsHand} h=${height}`)
      assert.equal(player.mitt.group.scale.y, throwsHand === 'Left' ? -1 : 1)
      assert.ok(player.feet.left.position.distanceTo(new Vector3(...frame.receiver.left.sole)) < 1e-9)
      assert.ok(player.feet.right.position.distanceTo(new Vector3(...frame.receiver.right.sole)) < 1e-9)
      player.dispose()
    }
  }
})
