import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { Group, Matrix4, Mesh, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { baseBody } from './athlete.js'
import { momentAt, stagedPlay } from './moment.js'
import { createPhysicalPlayer, unpackPhysicalJoints } from './physical-athlete.js'
import { measure, measureModel2Surfaces, measurePhysicalPlayer } from './physical-measure.js'
import { physicalLayer } from './physical-model.js'
import { evidence, physicalAt } from './physical-play.js'
import { review } from './review.js'
import { equipment as sharedEquipment, shell as sharedShell, textile as sharedTextile } from './surfaces.js'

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

// Gather games by behavior until every required physical outcome & variation is seen
// (AGENTS.md rule 9: never pick plays by hardcoded seed, play index, or player name).
function loadGamesByBehavior() {
  const games = []
  const maxSeeds = folder ? 24 : 14
  let catches = 0, misses = 0, recTouches = 0, runTouches = 0, tags = 0
  const recThrows = new Set(), runThrows = new Set(), batSides = new Set()
  const heights = new Set()
  for (let seed = 0; seed < maxSeeds; seed++) {
    if (folder && !existsSync(`${folder}/${seed}.json`)) break
    const g = loadGame(seed)
    games.push({ seed, data: g })
    for (const play of g.plays) {
      const r = evidence(play)
      if (!r) continue
      if (r.hit?.kind === 'Pocket') catches++
      if (r.missed != null || (r.hit && r.hit.kind !== 'Pocket')) misses++
      if (r.events.some(([, l]) => l === 'Held touch' || l === '1B shoe on')) recTouches++
      if (r.events.some(([, l]) => l === 'Runner shoe on')) runTouches++
      if (r.tag != null) tags++
      recThrows.add(r.receiver.throws)
      runThrows.add(r.runner.throws)
      const runnerActor = play.actors?.find((a) => (a.playerId ?? a.id) === (r.runner.playerId ?? r.runner.id))
      if (runnerActor?.track?.[0]?.[1]) batSides.add(runnerActor.track[0][1][0] < 0 ? 'RHB' : 'LHB')
      heights.add(Math.round(r.receiver.height * 100))
      heights.add(Math.round(r.runner.height * 100))
    }
    const satisfied = catches > 0 && misses > 0 && recTouches > 0 && runTouches > 0 && tags > 0 &&
      recThrows.size === 2 && runThrows.size === 2 && batSides.size === 2 && heights.size >= 10
    if (!folder && satisfied) break
  }
  return games
}

function snapshotPlayerPose(player) {
  ;(player.group.parent ?? player.group).updateMatrixWorld(true)
  return {
    joints: player.jointPositions().map((v) => v.toArray()),
    leftShoe: player.feet.left.matrixWorld.elements.slice(),
    rightShoe: player.feet.right.matrixWorld.elements.slice(),
    mittVisible: player.mitt ? player.mitt.group.visible : null,
    mittMatrix: player.mitt ? player.mitt.group.matrixWorld.elements.slice() : null,
    mittMorph: player.mitt ? player.mitt.mesh.morphTargetInfluences[0] : null,
  }
}

function assertPoseEqual(a, b, label) {
  assert.equal(a.joints.length, b.joints.length, `${label} joint count`)
  for (let i = 0; i < a.joints.length; i++) {
    for (let k = 0; k < 3; k++) {
      assert.ok(Math.abs(a.joints[i][k] - b.joints[i][k]) < 1e-9, `${label} joint[${i}][${k}] mismatch`)
    }
  }
  for (const key of ['leftShoe', 'rightShoe']) {
    for (let i = 0; i < 16; i++) {
      assert.ok(Math.abs(a[key][i] - b[key][i]) < 1e-9, `${label} ${key}[${i}] mismatch`)
    }
  }
  assert.equal(a.mittVisible, b.mittVisible, `${label} mittVisible mismatch`)
  if (a.mittVisible && a.mittMatrix && b.mittMatrix) {
    for (let i = 0; i < 16; i++) {
      assert.ok(Math.abs(a.mittMatrix[i] - b.mittMatrix[i]) < 1e-9, `${label} mittMatrix[${i}] mismatch`)
    }
    assert.ok(Math.abs(a.mittMorph - b.mittMorph) < 1e-9, `${label} mittMorph mismatch`)
  }
}

test('full Model 2 uniformed players satisfy D28 3D triangle contacts, rigid bones, reverse seek, blind ruling, and material isolation', (t) => {
  const neutralBase = asset.baseBody().attributes.position.array.slice()
  let sharedFaceAfterInit = null

  const world = new Group()
  const base = new Mesh()
  base.name = 'first-base'
  const ball = new Mesh()
  const originalBallGeo = ball.geometry
  world.add(base, ball)
  const draw = physicalLayer(world, ball, asset)

  const games = loadGamesByBehavior()
  assert.ok(games.length > 0, 'expected at least one game')

  const stats = {
    games: games.length,
    races: 0,
    catches: 0,
    missesOrDeflections: 0,
    receiverTouches: 0,
    runnerTouches: 0,
    tags: 0,
    shoeChecks: 0,
    betweenTickChecks: 0,
    plantedIntervals: 0,
    reverseChecks: 0,
    blindChecks: 0,
    oldReplayChecks: 0,
    handsSeen: { receiver: new Set(), runner: new Set(), batSide: new Set() },
    heightsSeen: new Set(),
    massesSeen: new Set(),
    worstCleatErrMm: 0,
    worstPocketDepthErrMm: 0,
    worstPocketOffsetErrMm: 0,
    worstJointTickErrMm: 0,
    worstJointBetweenErrMm: 0,
    worstSkullCenterErrMm: 0,
    worstPlantedSlipMm: 0,
    minMittZmm: Infinity,
    worstTagAtContactMm: 0,
    minPreTagClearMm: Infinity,
  }

  let testedWireframeIsolation = false
  let testedDiagnosticToggle = false
  let testedUnavailableBlend = false

  for (const { seed, data } of games) {
    // Test an older/non-physical play (without physicalFirst) in both default and measured modes.
    if (stats.oldReplayChecks === 0) {
      const legacyPlay = data.plays.find((p) => !p.physicalFirst)
      if (legacyPlay) {
        assert.equal(evidence(legacyPlay), null)
        assert.equal(physicalAt(legacyPlay, 1.0), null)
        for (const measured of [false, true]) {
          assert.equal(draw(null, { measured }), undefined)
          assert.equal(base.visible, true)
          assert.equal(ball.geometry, originalBallGeo)
        }
        stats.oldReplayChecks++
      }
    }

    const plays = data.plays.map((play, index) => ({ play, index, r: evidence(play) })).filter((x) => x.r)
    for (const { play, index, r } of plays) {
      stats.races++
      stats.handsSeen.receiver.add(r.receiver.throws)
      stats.handsSeen.runner.add(r.runner.throws)
      stats.heightsSeen.add(Math.round(r.receiver.height * 100))
      stats.heightsSeen.add(Math.round(r.runner.height * 100))
      stats.massesSeen.add(Math.round(r.receiver.mass))
      stats.massesSeen.add(Math.round(r.runner.mass))

      const runnerActor = play.actors?.find((a) => (a.playerId ?? a.id) === (r.runner.playerId ?? r.runner.id))
      if (runnerActor?.track?.[0]?.[1]) {
        stats.handsSeen.batSide.add(runnerActor.track[0][1][0] < 0 ? 'RHB' : 'LHB')
      }

      if (r.hit?.kind === 'Pocket') stats.catches++
      if (r.missed != null || (r.hit && r.hit.kind !== 'Pocket')) stats.missesOrDeflections++
      if (r.events.some(([, l]) => l === 'Held touch' || l === '1B shoe on')) stats.receiverTouches++
      if (r.events.some(([, l]) => l === 'Runner shoe on')) stats.runnerTouches++
      if (r.tag != null) stats.tags++

      const info = review(play, data.park)
      const useStaged = stats.races <= 6 || r.tag != null
      const staged = useStaged ? stagedPlay(play, data.park, data.plays[index + 1] ?? null) : play
      const label = `seed ${seed} pitch ${r.pitch}`

      // Collect all recorded event moments (catches, misses, deflections, shoe-on/off, tags)
      // plus Rust's ±1 ms event probes (regular & boundary frames) and midpoints between ticks.
      const moments = new Set(r.events.map(([at]) => at))
      if (r.hit) moments.add(r.hit.t)
      if (r.control != null) moments.add(r.control)
      if (r.missed != null) moments.add(r.missed)
      if (r.tag != null) {
        moments.add(r.tag)
        // Include pre-tag frames before r.tag to catch any early tag intersection.
        for (const f of r.frames) {
          if (f.t < r.tag - 0.005 && f.t >= r.tag - 0.12 && f.measure?.tag > 0.025) moments.add(f.t)
        }
      }
      // Include a midpoint between consecutive ticks near the deciding moment.
      const keyT = r.hit?.t ?? r.missed ?? r.release
      const nearIdx = r.frames.findIndex((f) => f.t >= keyT)
      let blendTime = null
      if (nearIdx > 0 && r.frames[nearIdx].t - r.frames[nearIdx - 1].t > 1e-3) {
        blendTime = 0.5 * (r.frames[nearIdx - 1].t + r.frames[nearIdx].t)
        moments.add(blendTime)
      }

      const sortedMoments = [...moments].filter((at) => at >= r.frames[0].t && at <= r.frames.at(-1).t).sort((a, b) => a - b)

      // Strip call/summary to enforce D28 blind-ruling invariance.
      const blindPlay = structuredClone(play)
      delete blindPlay.physicalFirst.call
      delete blindPlay.physicalFirst.summary
      const blindInfo = review(blindPlay, data.park)
      const blindStaged = useStaged ? stagedPlay(blindPlay, data.park, data.plays[index + 1] ?? null) : blindPlay

      const forwardPoses = new Map()

      for (const at of sortedMoments) {
        const m = momentAt(staged, at, info, data.park, false, true, true)
        assert.ok(m.physical, `${label} missing physical moment at ${at}`)
        assert.equal(m.possession, null, `${label} legacy possession must stay null during physical play`)
        ball.position.copy(m.ball)

        const model = draw(m.physical, { measured: false, actors: play.actors, t: at })
        assert.equal(model.mode, 'model2')
        assert.equal(base.visible, false)

        if (!sharedFaceAfterInit) {
          const face = asset.scene.getObjectByName('Face')
          sharedFaceAfterInit = face.geometry.attributes.position.array.slice()
        }

        const audit = measureModel2Surfaces(model, ball, m.physical)
        assert.equal(audit.rigidViolations.receiver.length, 0, `${label} receiver rigid violation`)
        assert.equal(audit.rigidViolations.runner.length, 0, `${label} runner rigid violation`)

        stats.worstSkullCenterErrMm = Math.max(
          stats.worstSkullCenterErrMm,
          audit.jointErrors.receiver.skullCenterErr * 1000,
          audit.jointErrors.runner.skullCenterErr * 1000,
        )
        assert.ok(Number.isFinite(audit.jointErrors.receiver.skullCenterErr))
        assert.ok(audit.jointErrors.receiver.skullCenterErr < 0.08, `${label} receiver skull center err`)
        assert.ok(audit.jointErrors.runner.skullCenterErr < 0.08, `${label} runner skull center err`)

        const isTick = Boolean(m.physical.frame.tick)
        const hasMeasure = Boolean(m.physical.frame.measure)
        if (isTick) {
          stats.worstJointTickErrMm = Math.max(
            stats.worstJointTickErrMm,
            audit.jointErrors.receiver.maxM * 1000,
            audit.jointErrors.runner.maxM * 1000,
          )
          assert.ok(
            audit.jointErrors.receiver.maxM < 1e-4 && audit.jointErrors.runner.maxM < 1e-4,
            `${label} tick joint error too large`,
          )
        } else {
          stats.betweenTickChecks++
          stats.worstJointBetweenErrMm = Math.max(
            stats.worstJointBetweenErrMm,
            audit.jointErrors.receiver.maxM * 1000,
            audit.jointErrors.runner.maxM * 1000,
          )
          assert.ok(
            audit.jointErrors.receiver.maxM < 0.04 && audit.jointErrors.runner.maxM < 0.04,
            `${label} sub-tick joint error too large`,
          )
        }
        // Verify unavailable references on interpolated blends are reported explicitly (never undefined).
        if (!hasMeasure && !testedUnavailableBlend) {
          const bodyRow = audit.rows.find((row) => row.surfaces === 'ball / visible body')
          const leatherRow = audit.rows.find((row) => row.surfaces === 'ball / mitt leather')
          assert.ok(bodyRow && bodyRow.rust === null && bodyRow.unavailable === true && bodyRow.mismatch === false)
          assert.ok(leatherRow && leatherRow.rust === null && Number.isFinite(leatherRow.mesh))
          testedUnavailableBlend = true
        }

        // Verify ball / mitt leather is exposed in panel rows whenever the mitt is visible.
        assert.ok(
          audit.rows.some((row) => row.surfaces === 'ball / mitt leather'),
          `${label} missing ball / mitt leather panel row`,
        )

        // Exact 3D triangle-vs-box shoe contact-state parity & mitt plane accuracy.
        for (const row of audit.rows) {
          if (row.unavailable) continue
          const errMm = Math.abs(row.rust - row.mesh) * 1000
          if (row.surfaces.endsWith('/ first')) {
            stats.shoeChecks++
            stats.worstCleatErrMm = Math.max(stats.worstCleatErrMm, errMm)
            assert.equal(row.contactMismatch, false, `${label} ${row.surfaces} contact state flipped (rust=${row.rust} mesh=${row.mesh})`)
            assert.ok(errMm < 0.1, `${label} ${row.surfaces} 3D triangle-box gap off by ${errMm} mm`)
          } else if (row.surfaces === 'ball center / mitt face plane') {
            stats.worstPocketDepthErrMm = Math.max(stats.worstPocketDepthErrMm, errMm)
            assert.ok(errMm < 1e-3, `${label} mitt face plane off by ${errMm} mm`)
          } else if (row.surfaces === 'ball center / mitt pocket') {
            stats.worstPocketOffsetErrMm = Math.max(stats.worstPocketOffsetErrMm, errMm)
            assert.ok(errMm < 1e-3, `${label} mitt pocket offset off by ${errMm} mm`)
          }
        }

        // Mitt must stay above dirt whenever Rust's pocket clears rimRadius.
        if (m.physical.frame.pocket[2] >= r.geometry.glove.rimRadius && audit.mittMinZ != null) {
          stats.minMittZmm = Math.min(stats.minMittZmm, audit.mittMinZ * 1000)
          assert.ok(audit.mittMinZ >= -1e-4, `${label} mitt sank below dirt (${(audit.mittMinZ * 1000).toFixed(2)} mm)`)
        }

        // Tag timing check: clear before tag (no early intersection), touching at held tag.
        if (r.tag != null && m.physical.frame.measure) {
          if (at < r.tag - 0.005 && m.physical.frame.measure.tag > 0.025) {
            stats.minPreTagClearMm = Math.min(stats.minPreTagClearMm, audit.mittTagGap * 1000)
            assert.equal(audit.mittTagIntersecting, false, `${label} early tag intersection at t=${at}`)
            assert.ok(audit.mittTagGap > 0, `${label} early tag gap=0 at t=${at}`)
          } else if (Math.abs(at - r.tag) < 1e-6) {
            stats.worstTagAtContactMm = Math.max(stats.worstTagAtContactMm, audit.mittTagGap * 1000)
            assert.ok(audit.mittTagGap < 0.01, `${label} held tag failed to meet runner (${audit.mittTagGap * 1000} mm)`)
          }
        }

        // Save pose snapshots at deciding events for exact reverse-seek & blind-ruling checks.
        if (at === keyT || at === r.control || at === r.tag) {
          forwardPoses.set(at, {
            receiver: snapshotPlayerPose(model.receiver),
            runner: snapshotPlayerPose(model.runner),
          })
        }

        // Verify wireframe isolation on shared materials (equipment, textile, shell).
        if (!testedWireframeIsolation && isTick) {
          draw(m.physical, { measured: false, wire: true, actors: play.actors, t: at })
          assert.equal(sharedEquipment.wireframe, false, 'shared equipment material mutated by wire:true')
          assert.equal(sharedTextile.wireframe, false, 'shared textile material mutated by wire:true')
          assert.equal(sharedShell.wireframe, false, 'shared shell material mutated by wire:true')
          draw(null)
          assert.equal(sharedEquipment.wireframe, false, 'shared equipment left in wireframe after draw(null)')
          assert.equal(sharedTextile.wireframe, false, 'shared textile left in wireframe after draw(null)')
          assert.equal(sharedShell.wireframe, false, 'shared shell left in wireframe after draw(null)')
          // Restore current frame cleanly.
          draw(m.physical, { measured: false, wire: false, actors: play.actors, t: at })
          testedWireframeIsolation = true
        }

        // Verify diagnostic toggle (Model 2 <-> Measured shapes) on a real tick.
        if (!testedDiagnosticToggle && isTick) {
          const diagModel = draw(m.physical, { measured: true, wire: false, actors: play.actors, t: at })
          assert.equal(diagModel.mode, 'measured')
          const diagRows = measure(diagModel, ball, m.physical)
          assert.ok(diagRows.length > 0 && diagRows.every((row) => !row.mismatch))
          const backModel = draw(m.physical, { measured: false, wire: false, actors: play.actors, t: at })
          assert.equal(backModel.mode, 'model2')
          testedDiagnosticToggle = true
        }
      }

      // Reverse-seek exact pose & equipment reproduction for BOTH receiver and runner.
      for (const [at, expected] of [...forwardPoses.entries()].reverse()) {
        const m = momentAt(staged, at, info, data.park, false, true, true)
        ball.position.copy(m.ball)
        const model = draw(m.physical, { measured: false, actors: play.actors, t: at })
        assertPoseEqual(snapshotPlayerPose(model.receiver), expected.receiver, `${label} reverse receiver t=${at}`)
        assertPoseEqual(snapshotPlayerPose(model.runner), expected.runner, `${label} reverse runner t=${at}`)
        stats.reverseChecks++

        // Blind-ruling check: stripping call/summary reproduces identical poses & equipment.
        const mb = momentAt(blindStaged, at, blindInfo, data.park, false, true, true)
        ball.position.copy(mb.ball)
        const blindModel = draw(mb.physical, { measured: false, actors: blindPlay.actors, t: at })
        assertPoseEqual(snapshotPlayerPose(blindModel.receiver), expected.receiver, `${label} blind receiver t=${at}`)
        assertPoseEqual(snapshotPlayerPose(blindModel.runner), expected.runner, `${label} blind runner t=${at}`)
        stats.blindChecks++
      }

      // Planted-shoe zero-slip invariant across consecutive recorded ticks.
      for (let i = 1; i < r.frames.length; i++) {
        const prev = r.frames[i - 1]
        const cur = r.frames[i]
        for (const role of ['receiver', 'runner']) {
          for (const side of ['left', 'right']) {
            if (prev[role][side].planted && cur[role][side].planted) {
              const d = Math.hypot(
                cur[role][side].sole[0] - prev[role][side].sole[0],
                cur[role][side].sole[1] - prev[role][side].sole[1],
                cur[role][side].sole[2] - prev[role][side].sole[2],
              )
              stats.plantedIntervals++
              stats.worstPlantedSlipMm = Math.max(stats.worstPlantedSlipMm, d * 1000)
              assert.ok(d < 1e-6, `${label} planted ${role} ${side} shoe slipped ${d * 1000} mm`)
            }
          }
        }
      }

      // Exit restoration check.
      draw(null)
      assert.equal(base.visible, true)
      assert.equal(ball.geometry, originalBallGeo)
    }
  }

  // Non-empty behavior coverage assertions (AGENTS.md rule 9).
  assert.ok(stats.races > 0, 'no physical races found')
  assert.ok(stats.catches > 0, 'no catches found')
  assert.ok(stats.missesOrDeflections > 0, 'no misses or deflections found')
  assert.ok(stats.receiverTouches > 0, 'no receiver bag touches found')
  assert.ok(stats.runnerTouches > 0, 'no runner bag touches found')
  assert.ok(stats.tags > 0, 'no held tag plays found')
  assert.equal(stats.handsSeen.receiver.size, 2, 'expected both Left and Right throwing first basemen')
  assert.equal(stats.handsSeen.runner.size, 2, 'expected both Left and Right throwing runners')
  assert.equal(stats.handsSeen.batSide.size, 2, 'expected both LHB and RHB batters independent of throws')
  assert.ok(stats.heightsSeen.size >= 10, 'expected varied player heights')
  assert.ok(stats.massesSeen.size >= 10, 'expected varied player masses')
  assert.ok(stats.reverseChecks > 0 && stats.blindChecks > 0 && stats.oldReplayChecks > 0)
  assert.ok(testedWireframeIsolation && testedDiagnosticToggle && testedUnavailableBlend)

  // Shared GLB geometries never mutated by per-player baking.
  const face = asset.scene.getObjectByName('Face')
  assert.deepEqual(face.geometry.attributes.position.array, sharedFaceAfterInit, 'shared GLB Face mutated')
  assert.deepEqual(asset.baseBody().attributes.position.array, neutralBase, 'shared baseBody mutated')

  t.diagnostic(JSON.stringify({
    ...stats,
    handsSeen: {
      receiver: [...stats.handsSeen.receiver],
      runner: [...stats.handsSeen.runner],
      batSide: [...stats.handsSeen.batSide],
    },
    distinctHeights: stats.heightsSeen.size,
    distinctMasses: stats.massesSeen.size,
    heightsSeen: undefined,
    massesSeen: undefined,
  }))
})

test('createPhysicalPlayer and measurePhysicalPlayer support #1136 outfielder sequence (glove absent -> present -> absent forward and reverse) and independent batting ear-flap sides', () => {
  // Find a real physical race by behavior (any play with physicalFirst).
  let sampleRace = null
  let sampleActor = null
  for (let seed = 0; seed < 6 && !sampleRace; seed++) {
    const data = loadGame(seed)
    for (const play of data.plays) {
      const r = evidence(play)
      if (r && r.frames.length >= 6) {
        sampleRace = r
        sampleActor = play.actors?.find((a) => (a.playerId ?? a.id) === (r.receiver.playerId ?? r.receiver.id))
        break
      }
    }
  }
  assert.ok(sampleRace, 'expected a real physical race for #1136 outfielder sequence check')

  const frames = sampleRace.frames.slice(0, 6)
  const parent = new Group()
  const groupInv = new Matrix4()

  // Test both Left and Right throwers on the #1136 outfielder sequence:
  // gloveState = [null, null, present, present, null, null] in both forward and reverse order.
  for (const throwsHand of ['Left', 'Right']) {
    const profile = { ...sampleRace.receiver, throws: throwsHand }
    const outfielder = createPhysicalPlayer(parent, asset, sampleActor, profile, sampleRace.geometry, {
      mittCut: 'outfield',
      headgear: 'cap',
    })

    const seq = frames.map((f, idx) => ({
      t: f.t,
      sample: f.receiver,
      ball: new Vector3(...f.ball),
      glove: idx === 2 || idx === 3
        ? { pocket: f.pocket, normal: f.normal, inPocket: f.inPocket, held: f.held, close: idx === 3 ? 0.8 : 0.1 }
        : null,
    }))

    const forwardSnapshots = []
    for (let idx = 0; idx < seq.length; idx++) {
      const step = seq[idx]
      outfielder.move(step.sample, step.glove, step.t, 240, { lookAt: step.ball.toArray() })
      outfielder.group.updateMatrixWorld(true)
      assert.equal(outfielder.rigidViolations().length, 0)
      // Job 2 (Finding B): the fielder always wears the glove (never an open sleeve stump),
      // while mitt.measured distinguishes Rust-measured frames from resting wrist frames.
      assert.equal(outfielder.mitt.group.visible, true, `outfielder mitt stayed visible (${throwsHand})`)
      assert.equal(outfielder.mitt.measured, Boolean(step.glove), `outfielder mitt.measured (${throwsHand})`)
      const unpacked = unpackPhysicalJoints(step.sample, throwsHand)
      assert.equal(unpacked.gloveArm, throwsHand === 'Left' ? 1 : 0)

      if (step.glove) {
        const expectedPocket = new Vector3(...step.glove.pocket)
        assert.ok(
          outfielder.mitt.group.position.distanceTo(expectedPocket) < 1e-6,
          `measured mitt should sit at Rust pocket (${throwsHand})`,
        )
      } else {
        // Resting mitt sits at wristToPocket along the solved glove forearm (never stuck at prior pocket).
        const gloveSide = unpacked.sides[unpacked.gloveArm]
        const foreDir = gloveSide.wrist.clone().sub(gloveSide.elbow).normalize()
        const expectedRest = gloveSide.wrist.clone().addScaledVector(foreDir, outfielder.bodySpec.wristToPocket)
        assert.ok(
          outfielder.mitt.group.position.distanceTo(expectedRest) < 1e-5,
          `resting mitt should sit on glove wrist at wristToPocket (${throwsHand}, step ${idx})`,
        )
      }

      // Exercise reusable per-player audit (no bag, no runner, optional refs).
      // Unmeasured frames (gloveState == null) must be omitted from all glove measurements.
      const audit = measurePhysicalPlayer(
        outfielder,
        step.sample,
        step.glove,
        step.ball,
        sampleRace.geometry.ballRadius,
        groupInv,
        { role: 'outfielder', t: step.t, refs: null },
      )
      assert.equal(audit.rigidViolations.length, 0)
      assert.ok(audit.jointError.maxM < 1e-4)
      if (step.glove) {
        assert.ok(Number.isFinite(audit.mittFaceDepth) && Number.isFinite(audit.mittPocketOffset))
        assert.ok(audit.mittLeatherBall && Number.isFinite(audit.mittLeatherBall.signedGap))
        assert.ok(Number.isFinite(audit.mittMinZ))
        assert.ok(audit.rows.some((row) => row.surfaces.includes('mitt')))
      } else {
        assert.equal(audit.mittFaceDepth, null)
        assert.equal(audit.mittPocketOffset, null)
        assert.equal(audit.mittLeatherBall, null)
        assert.equal(audit.mittMinZ, null)
        assert.equal(audit.rows.some((row) => row.surfaces.includes('mitt')), false)
      }
      forwardSnapshots.push(snapshotPlayerPose(outfielder))
    }

    // Reverse pass: absent -> present -> absent must reproduce every pose and mitt matrix identically.
    for (let i = seq.length - 1; i >= 0; i--) {
      const step = seq[i]
      outfielder.move(step.sample, step.glove, step.t, 240, { lookAt: step.ball.toArray() })
      assertPoseEqual(snapshotPlayerPose(outfielder), forwardSnapshots[i], `outfielder reverse ${throwsHand} step ${i}`)
    }
    outfielder.dispose()
  }

  // Verify batting-helmet ear flap side is independent of throwsHand (LHB vs RHB).
  for (const throwsHand of ['Left', 'Right']) {
    for (const flapSide of [-1, 1]) {
      const batter = createPhysicalPlayer(parent, asset, null, { ...sampleRace.runner, throws: throwsHand }, sampleRace.geometry, {
        headgear: 'helmet',
        mittCut: null,
        flapSide,
      })
      batter.move(frames[0].runner, null, frames[0].t, 240)
      assert.equal(batter.rigidViolations().length, 0)
      assert.equal(batter.mitt, null)
      // Helmet group has a non-empty mesh; confirm ear-flap asymmetry matches flapSide.
      const helmet = batter.group.children.find((c) => c.scale && Math.abs(c.scale.x - 0.87) < 1e-4)
      assert.ok(helmet, 'expected helmet group on batter')
      let negY = 0, posY = 0
      helmet.traverse((obj) => {
        if (!obj.isMesh) return
        const pos = obj.geometry.attributes.position
        for (let i = 0; i < pos.count; i++) {
          if (pos.getZ(i) < -0.02) {
            if (pos.getY(i) < -0.08) negY++
            if (pos.getY(i) > 0.08) posY++
          }
        }
      })
      // flapSide = +1 puts ear flap on right ear (+Y in helmet local space); -1 on left ear (-Y).
      if (flapSide > 0) assert.ok(posY > negY, `LHB flapSide=+1 expected flap on +Y (posY=${posY}, negY=${negY})`)
      else assert.ok(negY > posY, `RHB flapSide=-1 expected flap on -Y (posY=${posY}, negY=${negY})`)
      batter.dispose()
    }
  }
})
