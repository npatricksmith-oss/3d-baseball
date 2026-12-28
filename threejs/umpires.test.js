import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Group, Matrix3, Matrix4, Quaternion, Vector3 as V } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { across, forward, fitToBase } from './motion.js'
import { between } from './crew-look.js'
import { inning } from './inning-fixture.js'
import { stagedPlay } from './moment.js'
import { profile } from './profiles.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { playerRig } from './rig.js'
import { finishRunners } from './runner-finish.js'
import {
  COUNT_DURATION,
  FAIR_NEAR_LINE_DEG,
  SIGNAL_DURATION,
  activeCall,
  activeSignal,
  countSignal,
  umpirePose,
  umpireSignals,
  umpireSpot,
  umpires,
} from './umpires.js'

const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
  '',
)

const BASE = 27.432
const D = BASE / Math.SQRT2
const DEG = 180 / Math.PI

function rotation(m) {
  const a = new Matrix3().setFromMatrix4(m)
  const inverse = new Matrix3()
  for (let i = 0; i < 4; i++) {
    inverse.copy(a).invert().transpose()
    for (let j = 0; j < 9; j++) a.elements[j] = (a.elements[j] + inverse.elements[j]) / 2
  }
  return new Quaternion().setFromRotationMatrix(new Matrix4().setFromMatrix3(a)).normalize()
}

const axis = (q, x, y, z) => new V(x, y, z).applyQuaternion(q)
const degBetween = (u, v) => u.angleTo(v) * DEG
const lateral = (v, side) => Math.abs(degBetween(v, side) - 90)

function assertLegJoints(world, bones, stature, label) {
  world.updateMatrixWorld(true)
  const byName = new Map(bones.map((b) => [b.name, b]))
  const boneAt = (name) => new V().setFromMatrixPosition(byName.get(name).matrixWorld)
  const boneRot = (name) => rotation(byName.get(name).matrixWorld)
  const belt = axis(boneRot('pelvis'), 1, 0, 0)

  for (const s of ['_l', '_r']) {
    const thigh = boneAt('thigh' + s)
    const knee = boneAt('calf' + s)
    const ankle = boneAt('foot' + s)
    const upper = knee.clone().sub(thigh)
    const shin = ankle.clone().sub(knee)
    const foot = boneRot('foot' + s)
    const hinge = axis(foot, 1, 0, 0)
    const toe = axis(foot, 0, 0, 1)
    const up = axis(foot, 0, 1, 0)
    const plane = upper.clone().cross(shin)

    const check = (name, value, lo, hi) =>
      assert.ok(
        value >= lo && value <= hi,
        `${label} ${name}${s} = ${value.toFixed(2)} outside [${lo}, ${hi}]`,
      )
    check('knee bend', degBetween(upper, shin), 3, 146)
    check('knee direction', degBetween(plane, hinge), 0, 50)
    check('hip spread', lateral(upper, belt), 0, 60)
    check('ankle tilt', lateral(shin, hinge), 0, 34)
    check('ankle flex', Math.atan2(-shin.dot(toe), -shin.dot(up)) * DEG, -60, 43)
    check('knee height', knee.z, 0.075, 1.65)
    check('thigh length', upper.length() / stature, 0.4, 0.516)
    check('shin length', shin.length() / stature, 0.4, 0.516)
    assert.ok(ankle.z >= 0.08, `${label} ankle${s} dipped below ground (${ankle.z})`)
  }
  const footGap = boneAt('foot_l').clone().setZ(0).distanceTo(boneAt('foot_r').clone().setZ(0))
  assert.ok(footGap >= 0.14, `${label} feet too close (${footGap.toFixed(3)} m)`)
}

function makeBasePlay(overrides = {}) {
  return {
    duration: 6,
    batter: 1,
    actors: [
      { id: 1, fielding: false, track: [[0, [-0.8, 0, 0], 0]] },
      { id: 0x82, fielding: true, track: [[0, [0, -1.2, 0], Math.PI / 2]] },
    ],
    ball: [
      [0, [0, 18.4, 1.8], [0, -38, -2]],
      [0.45, [0, -0.5, 0.8], [0, -38, -2]],
    ],
    bat: [[0, [0, 0, 1], [0, 0, 0, 1]]],
    catches: [],
    pitch: {
      call: 'InPlay',
      fair: true,
      contact: 0.45,
      before: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, bases: [null, null, null], score: [0, 0] },
      after: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, bases: [1, null, null], score: [0, 0] },
    },
    summary: 'Single',
    ...overrides,
  }
}

test('four umpires have non-roster IDs, distinct umpire profiles, and build both near and far rigs', () => {
  const crew = umpires()
  assert.equal(crew.length, 4)
  const faces = new Set()
  for (const [role, actor] of crew.entries()) {
    assert.equal(actor.umpire, true)
    assert.equal(actor.fielding, false)
    assert.equal(actor.umpireRole, role)
    assert.ok(actor.id >= 0x200, 'umpire id must stay clear of roster slots')
    const p = profile(actor)
    assert.equal(p.umpire, true)
    assert.equal(p.plateUmpire, role === 0)
    assert.equal(p.number, null)
    assert.equal(p.socks, false)
    assert.equal(p.sleeves, 0)
    assert.equal(p.guard, false)
    faces.add(p.face)

    for (const far of [false, true]) {
      const world = new Group()
      const move = playerRig(world, { scene, maps: {} }, actor, 1, null, far)
      const pose = umpirePose(makeBasePlay(), actor, -0.5, [], BASE)
      move(pose, -0.5)
      assert.equal(world.getObjectByName('mitt'), undefined, 'umpires must not wear a fielding mitt')
      move.dispose()
    }
  }
  assert.equal(faces.size, 4, 'each umpire should have a distinct face')
})

test('pre-pitch positions follow four-umpire mechanics for batter handedness and base occupancy', () => {
  // Right-handed batter (-X box) vs left-handed batter (+X box): plate umpire shifts into the slot.
  const rhb = makeBasePlay({
    actors: [
      { id: 1, fielding: false, track: [[0, [-0.85, 0, 0], 0]] },
      { id: 0x82, fielding: true, track: [[0, [0, -1.2, 0], Math.PI / 2]] },
    ],
  })
  const lhb = makeBasePlay({
    actors: [
      { id: 1, fielding: false, track: [[0, [0.85, 0, 0], 0]] },
      { id: 0x82, fielding: true, track: [[0, [0, -1.2, 0], Math.PI / 2]] },
    ],
  })
  const plateR = umpireSpot(0, rhb, -0.5, [], [], BASE).position
  const plateL = umpireSpot(0, lhb, -0.5, [], [], BASE).position
  assert.ok(plateR.y < -2.0, 'plate umpire stands behind the catcher')
  assert.ok(plateR.x < 0, 'plate umpire shifts to the RHB slot')
  assert.ok(plateL.x > 0, 'plate umpire shifts to the LHB slot')

  // First and third base umpires stand past their bags in foul territory.
  const u1 = umpireSpot(1, rhb, -0.5, [], [], BASE).position
  const u3 = umpireSpot(3, rhb, -0.5, [], [], BASE).position
  assert.ok(u1.x > D && u1.y > D && u1.x > u1.y, '1B umpire is past 1st in foul territory')
  assert.ok(u3.x < -D && u3.y > D && -u3.x > u3.y, '3B umpire is past 3rd in foul territory')

  // Second base umpire: deep behind 2B with bases empty, inside working area on 1B/2B occupancy.
  const u2Empty = umpireSpot(2, rhb, -0.5, [], [], BASE).position
  assert.ok(u2Empty.y > 2 * D + 2, '2B umpire starts deep behind 2nd with bases empty')

  const runnerOn1 = makeBasePlay({
    pitch: {
      ...rhb.pitch,
      before: { ...rhb.pitch.before, bases: [2, null, null] },
    },
  })
  const u2On1 = umpireSpot(2, runnerOn1, -0.5, [], [], BASE).position
  assert.ok(u2On1.y < 2 * D && u2On1.x > 0, '2B umpire moves inside on 1B side with runner on 1st')

  const runnerOn2 = makeBasePlay({
    pitch: {
      ...rhb.pitch,
      before: { ...rhb.pitch.before, bases: [null, 2, null] },
    },
  })
  const u2On2 = umpireSpot(2, runnerOn2, -0.5, [], [], BASE).position
  assert.ok(u2On2.y < 2 * D && u2On2.x < 0, '2B umpire moves inside on SS side with runner on 2nd')
  // Keep Position B/C well inside the 1B-2B / 2B-3B basepaths (>= 3 m) and outside the CF pitch frustum.
  assert.ok((2 * D - (u2On1.x + u2On1.y)) / Math.SQRT2 >= 3.0, '2B umpire Position B clears 1B-2B baseline')
  assert.ok((2 * D - (-u2On2.x + u2On2.y)) / Math.SQRT2 >= 3.0, '2B umpire Position C clears 2B-3B baseline')
  assert.ok(Math.abs(u2On1.x) >= 4.5 && u2On1.y >= 28, '2B umpire Position B clears broadcast pitch foreground')
  assert.ok(Math.abs(u2On2.x) >= 4.5 && u2On2.y >= 28, '2B umpire Position C clears broadcast pitch foreground')
})

test('fair near the line signals only within 4 degrees and picks the right umpire and infield arm', () => {
  // 1. Fair ball passing just inside 1st base (~1.8° inside line) -> 1B umpire points toward fair ground.
  const nearFirst = makeBasePlay({
    ball: [
      [0.45, [0, 0, 0.8], [20, 20, -2]],
      [0.65, [6, 6.2, 0.05], [20, 20.8, 0]],
      [1.45, [D - 0.3, D + 0.6, 0.05], [18, 19, 0]],
      [2.2, [D + 9, D + 10, 0.05], [10, 11, 0]],
    ],
  })
  const sig1 = umpireSignals(nearFirst, [], BASE).find((s) => s.kind === 'fair')
  assert.ok(sig1, 'near-line grounder past 1st must produce a fair signal')
  assert.equal(sig1.umpire, 1)

  // Verify the 1B umpire extends the infield-side arm toward fair ground.
  const crew = umpires()
  const poseFair = umpirePose(nearFirst, crew[1], sig1.at + 0.4, [], BASE)
  const toFair = new V(-1, 1, 0).normalize()
  const reach0 = poseFair.arms[0].hand.clone().sub(poseFair.arms[0].shoulder)
  const reach1 = poseFair.arms[1].hand.clone().sub(poseFair.arms[1].shoulder)
  const bestDot = Math.max(reach0.clone().normalize().dot(toFair), reach1.clone().normalize().dot(toFair))
  assert.ok(bestDot > 0.75, `fair signal arm should point toward fair ground (dot=${bestDot.toFixed(2)})`)

  // 2. Fair ball stopping near the 3B line in front of the bag -> plate umpire signals fair.
  const nearPlate = makeBasePlay({
    ball: [
      [0.45, [0, 0, 0.8], [-9, 9.5, -2]],
      [0.7, [-4, 4.3, 0.05], [-5, 5.2, 0]],
      [1.2, [-6.5, 6.9, 0.05], [-0.2, 0.2, 0]],
      [1.6, [-6.55, 6.95, 0.05], [0, 0, 0]],
    ],
  })
  const sig0 = umpireSignals(nearPlate, [], BASE).find((s) => s.kind === 'fair')
  assert.ok(sig0, 'ball settling near the line in front of 3rd must produce a plate-umpire fair signal')
  assert.equal(sig0.umpire, 0)

  // 3. Routine grounder up the middle -> NO fair signal.
  const upMiddle = makeBasePlay({
    ball: [
      [0.45, [0, 0, 0.8], [0, 30, -2]],
      [0.7, [0, 9, 0.05], [0, 28, 0]],
      [1.5, [0, 31, 0.05], [0, 20, 0]],
    ],
  })
  assert.equal(
    umpireSignals(upMiddle, [], BASE).find((s) => s.kind === 'fair'),
    undefined,
    'routine ball up the middle must not trigger a fair signal',
  )

  // 4. Fly ball caught in the air near the line -> Out only, NO fair signal.
  const caughtNearLine = makeBasePlay({
    ball: [
      [0.45, [0, 0, 0.8], [15, 16, 12]],
      [1.8, [D + 1, D + 2, 1.5], [15, 16, -8]],
    ],
    pitch: {
      ...nearFirst.pitch,
      after: { ...nearFirst.pitch.before, outs: 1, bases: [null, null, null] },
    },
    summary: 'Fly out',
  })
  const catchEvents = [{ actor: { id: 0x89 }, at: 1.8, point: new V(D + 1, D + 2, 1.5), caughtInAir: true, tags: [], touches: [] }]
  const caughtSigs = umpireSignals(caughtNearLine, catchEvents, BASE)
  assert.equal(caughtSigs.find((s) => s.kind === 'fair'), undefined, 'caught fly has no fair signal')
  assert.ok(caughtSigs.find((s) => s.kind === 'out'), 'caught fly produces an out signal')
})

test('plate umpire signals safe at the exact instant a runner touches home on a close throw', () => {
  const runnerTouchAt = 4.2
  const play = makeBasePlay({
    duration: 5.5,
    actors: [
      { id: 1, fielding: false, track: [[0, [-0.8, 0, 0], 0], [3.5, [D, D, 0], 0]] },
      {
        id: 2,
        fielding: false,
        track: [
          [0, [-D, D, 0], 0],
          [1.0, [-D, D, 0], 0],
          [runnerTouchAt, [0, 0, 0], 0],
          [5.5, [0, 0, 0], 0],
        ],
      },
      { id: 0x82, fielding: true, track: [[0, [0, -1.2, 0], Math.PI / 2], [4.35, [0, 0.2, 0], Math.PI / 2]] },
    ],
    pitch: {
      call: 'InPlay',
      fair: true,
      contact: 0.45,
      before: { inning: 1, top: true, balls: 0, strikes: 0, outs: 1, bases: [null, null, 2], score: [0, 0] },
      after: { inning: 1, top: true, balls: 0, strikes: 0, outs: 1, bases: [1, null, null], score: [1, 0] },
    },
    summary: 'Single, runner scores',
  })
  const events = [
    { actor: { id: 0x87 }, at: 2.1, point: new V(-20, 45, 0.1), caughtInAir: false, tags: [], touches: [] },
    { actor: { id: 0x82 }, at: 4.35, point: new V(0, 0.2, 0.8), base: 4, caughtInAir: false, tags: [{ at: 4.35, runner: 2 }], touches: [] },
  ]
  const sigs = umpireSignals(play, events, BASE)
  const safeHome = sigs.find((s) => s.kind === 'safe' && s.umpire === 0 && s.base === 4)
  assert.ok(safeHome, 'plate umpire must signal safe on a close play at home')
  assert.ok(
    Math.abs(safeHome.at - runnerTouchAt) < 0.08,
    `safe signal at home (${safeHome.at.toFixed(3)}s) should start on runner touch (${runnerTouchAt.toFixed(3)}s)`,
  )
  assert.equal(activeCall(sigs, safeHome.at + 0.2)?.kind, 'safe')

  // Verify the safe gesture sweeps both arms wide horizontally and is seek-deterministic.
  const crew = umpires()
  const pCross = umpirePose(play, crew[0], safeHome.at + 0.08, events, BASE)
  const pSweep = umpirePose(play, crew[0], safeHome.at + 0.45, events, BASE)
  const crossGap = pCross.arms[0].hand.distanceTo(pCross.arms[1].hand)
  const sweepGap = pSweep.arms[0].hand.distanceTo(pSweep.arms[1].hand)
  assert.ok(sweepGap > 0.9 && sweepGap > crossGap + 0.4, `safe sweep should open arms wide (${crossGap.toFixed(2)} -> ${sweepGap.toFixed(2)})`)
  assert.deepEqual(umpirePose(play, crew[0], safeHome.at + 0.45, events, BASE), pSweep, 'pose must be seek-deterministic')
})

test('real simulated games produce strikes, fouls, outs, safe calls, and no false ball signals', () => {
  const counts = { strike: 0, ballNoSignal: 0, foul: 0, flyOut: 0, baseOut: 0, safe: 0, fair: 0, moved: 0 }
  const crew = umpires()

  for (let seed = 1; seed <= 12; seed++) {
    for (const raw of inning(seed, 1)) {
      const play = finishRunners(raw, BASE)
      const info = review(play)
      const sigs = umpireSignals(play, info.events, BASE)
      const call = play.pitch?.call

      if (call === 'CalledStrike' || call === 'SwingingStrike') {
        const s = sigs.find((x) => x.kind === 'strike')
        assert.ok(s, `seed ${seed} strike pitch must produce a strike signal`)
        assert.equal(s.umpire, 0)
        assert.ok(s.at >= 0 && s.at <= play.duration)
        // Plate umpire extends right arm out to his right while facing mound.
        const p = umpirePose(play, crew[0], Math.min(s.at + 0.4, s.at + SIGNAL_DURATION - 0.5), info.events, BASE, info.timing)
        const rightReach = p.arms[1].hand.clone().sub(p.arms[1].shoulder).dot(across(p.chest))
        assert.ok(rightReach > 0.28, `strike signal right arm must extend right (${rightReach.toFixed(2)})`)
        counts.strike++
      } else if (call === 'Ball' && !info.events.some((e) => !e.receive)) {
        assert.equal(sigs.length, 0, 'ordinary ball without a steal must have no umpire signal')
        counts.ballNoSignal++
      } else if (call === 'Foul') {
        const s = sigs.find((x) => x.kind === 'foul')
        assert.ok(s, `seed ${seed} uncaught foul must produce a foul signal`)
        assert.notEqual(s.umpire, 2, '2B umpire does not call foul lines')
        const p = umpirePose(play, crew[s.umpire], s.at + 0.4, info.events, BASE, info.timing)
        assert.ok(
          p.arms.every((a) => a.hand.z > p.neck.z + 0.25),
          'foul signal must raise both hands above head/neck height',
        )
        counts.foul++
      }

      // Every recorded fielding out must have a matching umpire out signal (no missed or extra outs).
      if (play.pitch?.before && play.pitch?.after) {
        const before = play.pitch.before
        const after = play.pitch.after
        const outsAdded = before.outs === 2 && after.outs === 0 ? 1 : Math.max(0, after.outs - before.outs)
        const strikeout = sigs.some((s) => s.kind === 'strike' && s.strikeThree) ? 1 : 0
        const expectedFieldOuts = Math.max(0, outsAdded - strikeout)
        const actualFieldOuts = sigs.filter((s) => s.kind === 'out').length
        assert.equal(
          actualFieldOuts,
          expectedFieldOuts,
          `seed ${seed} "${play.summary}": expected ${expectedFieldOuts} out signal(s), got ${actualFieldOuts}`,
        )
      }

      for (const s of sigs) {
        assert.ok(s.umpire >= 0 && s.umpire <= 3)
        assert.ok(s.at >= 0 && s.at <= play.duration + 1e-4)
        assert.ok(activeSignal(sigs, s.umpire, s.at + 0.05), 'activeSignal must find signal right after start')
        assert.equal(activeSignal(sigs, s.umpire, s.at - 0.05), null, 'activeSignal must be null before start')
        if (s.kind === 'out') {
          if (s.base) counts.baseOut++
          else counts.flyOut++
        } else if (s.kind === 'safe') {
          counts.safe++
        } else if (s.kind === 'fair') {
          counts.fair++
        }
      }

      if (call === 'InPlay') {
        // Verify umpires actually move with the play.
        for (let r = 0; r < 4; r++) {
          const p0 = umpireSpot(r, play, -0.2, info.events, sigs, BASE).position
          const p1 = umpireSpot(r, play, play.duration, info.events, sigs, BASE).position
          if (p0.distanceTo(p1) > 0.5) counts.moved++
        }
      }
    }
    if (
      counts.strike >= 10 &&
      counts.ballNoSignal >= 10 &&
      counts.foul >= 5 &&
      counts.flyOut >= 5 &&
      counts.baseOut >= 5 &&
      counts.safe >= 2
    ) {
      break
    }
  }

  assert.ok(counts.strike > 0, 'found no strike pitches')
  assert.ok(counts.ballNoSignal > 0, 'found no ordinary balls')
  assert.ok(counts.foul > 0, 'found no foul balls')
  assert.ok(counts.flyOut > 0, 'found no caught fly outs')
  assert.ok(counts.baseOut > 0, 'found no base outs')
  assert.ok(counts.safe > 0, 'found no close safe plays')
  assert.ok(counts.moved > 0, 'umpires did not move during balls in play')
})

test('time signal fires on hit-by-pitch and explicit dead balls, never on live plays', () => {
  const crew = umpires()
  const hbp = makeBasePlay({
    duration: 2.2,
    ball: [
      [0, [0, 18.4, 1.8], [0, -38, -2]],
      [0.44, [-0.65, 0, 1.1], [0, -38, -2]],
    ],
    pitch: {
      call: 'HitByPitch',
      hitBatter: true,
      before: { inning: 1, top: true, balls: 1, strikes: 1, outs: 0, bases: [null, null, null], score: [0, 0] },
      after: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, bases: [1, null, null], score: [0, 0] },
    },
    summary: 'Hit by pitch',
  })
  const hbpSigs = umpireSignals(hbp, [], BASE)
  assert.equal(hbpSigs.length, 1)
  assert.equal(hbpSigs[0].kind, 'time')
  assert.equal(hbpSigs[0].umpire, 0)
  assert.equal(hbpSigs[0].label, 'Time')

  // Swung pitch that also hit the batter is still an immediate dead ball (no strike call).
  const swungHbp = makeBasePlay({
    duration: 2.2,
    ball: hbp.ball,
    pitch: { ...hbp.pitch, call: 'SwingingStrike', hitBatter: true },
    summary: 'Hit by pitch',
  })
  const swungSigs = umpireSignals(swungHbp, [], BASE)
  assert.deepEqual(swungSigs.map((s) => s.kind), ['time'])

  // Pose raises both hands overhead with open palms and stays seek-deterministic.
  const pose = umpirePose(hbp, crew[0], hbpSigs[0].at + 0.4, [], BASE)
  assert.ok(pose.arms.every((a) => a.hand.z > pose.neck.z + 0.3 && a.open > 0.7), 'time pose raises both open hands high')
  assert.deepEqual(umpirePose(hbp, crew[0], hbpSigs[0].at + 0.4, [], BASE), pose)

  // Explicit timeout, ground-rule double, and throw out of play emit time.
  const timeout = makeBasePlay({ duration: 1.5, pitch: { call: 'Time' }, summary: 'Time called' })
  assert.deepEqual(umpireSignals(timeout, [], BASE).map((s) => s.kind), ['time'])

  const grd = makeBasePlay({
    duration: 4.5,
    ball: [
      [0.45, [0, 0, 0.8], [20, 40, 12]],
      [3.0, [48, 92, 0.2], [12, 24, 3]],
      [3.5, [55, 105, 1.5], [10, 20, -2]],
    ],
    pitch: {
      call: 'InPlay',
      fair: true,
      contact: 0.45,
      before: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, bases: [null, null, null], score: [0, 0] },
      after: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, bases: [null, 1, null], score: [0, 0] },
    },
    summary: 'Ground-rule double to right center',
  })
  assert.ok(umpireSignals(grd, [], BASE).some((s) => s.kind === 'time'))

  const throwOut = makeBasePlay({
    duration: 4.5,
    ball: [
      [0.45, [0, 0, 0.8], [-10, 30, -1]],
      [3.2, [30, 18, 1.5], [15, -5, -1]],
    ],
    summary: 'Reached on a throw out of play, bases awarded (ball hit to short)',
  })
  assert.ok(umpireSignals(throwOut, [], BASE).some((s) => s.kind === 'time'))

  // Ordinary live ball never emits time.
  const single = makeBasePlay()
  assert.equal(umpireSignals(single, [], BASE).some((s) => s.kind === 'time'), false)
})

test('infield fly fires only on explicit rulings, points straight up, and leaves ordinary pop outs alone', () => {
  const crew = umpires()
  let popOuts = 0
  for (let seed = 1; seed <= 12; seed++) {
    for (const raw of inning(seed, 1)) {
      const play = finishRunners(raw, BASE)
      if (/pop out/i.test(play.summary ?? '')) {
        const info = review(play)
        const sigs = umpireSignals(play, info.events, BASE)
        const called = typeof play.pitch.infieldFly === 'number'
        assert.equal(sigs.some((s) => s.kind === 'infieldFly'), called, 'the signal is given only when the game makes the call')
        if (!called) popOuts++
      }
    }
  }
  assert.ok(popOuts > 0, 'expected ordinary pop outs across exported innings')

  const baseFly = makeBasePlay({
    duration: 4.2,
    ball: [
      [0.45, [0, 0, 0.8], [-4, 10, 22]],
      [1.7, [-6, 16, 22], [-4, 10, 0]],
      [3.1, [-10, 25, 1.6], [-3, 8, -15]],
    ],
    pitch: {
      call: 'InPlay',
      fair: true,
      contact: 0.45,
      before: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, bases: [2, 3, null], score: [0, 0] },
      after: { inning: 1, top: true, balls: 0, strikes: 0, outs: 1, bases: [2, 3, null], score: [0, 0] },
    },
    summary: 'Infield fly to short',
  })
  const catchEvents = [{ actor: { id: 0x86 }, at: 3.1, point: new V(-10, 25, 1.6), caughtInAir: true, tags: [], touches: [] }]
  for (const play of [
    baseFly,
    { ...baseFly, summary: 'Pop out to short', pitch: { ...baseFly.pitch, infieldFly: true } },
    { ...baseFly, summary: 'Pop out to short', pitch: { ...baseFly.pitch, call: 'InfieldFly' } },
  ]) {
    const sigs = umpireSignals(play, catchEvents, BASE)
    const iff = sigs.find((s) => s.kind === 'infieldFly')
    const out = sigs.find((s) => s.kind === 'out')
    assert.ok(iff && out, 'explicit infield fly produces infieldFly signal and catch out')
    assert.ok(iff.at < out.at, 'infield fly is called while the ball is still in the air')
    assert.equal(iff.label, 'Infield fly')
    const pose = umpirePose(play, crew[iff.umpire], iff.at + 0.4, catchEvents, BASE)
    assert.ok(pose.arms[1].hand.z > pose.neck.z + 0.35, 'right arm points straight overhead on infield fly')
    assert.ok(pose.arms[0].hand.z < pose.pelvis.z + 0.15, 'left arm stays relaxed down on infield fly')
    assert.deepEqual(umpirePose(play, crew[iff.umpire], iff.at + 0.4, catchEvents, BASE), pose)
  }
})

test('the infield fly signal comes when the game makes the call, while the ball is in the air', () => {
  const crew = umpires()
  let calls = 0
  // About one game in seven has a call.
  for (let seed = 1; seed <= 60 && calls < 2; seed++) {
    for (const raw of wholeGame(seed).plays) {
      const at = raw.pitch?.infieldFly
      if (at == null) continue
      calls++
      const play = finishRunners(raw, BASE)
      const { before } = play.pitch
      assert.ok(before.outs < 2 && before.bases[0] != null && before.bases[1] != null, 'a force at third with fewer than two outs')
      const { events } = review(play)
      const sigs = umpireSignals(play, events, BASE)
      const call = sigs.find((s) => s.kind === 'infieldFly')
      assert.ok(call, 'the umpire gives the signal')
      assert.equal(call.at, at)
      assert.ok(at > play.pitch.contact && at < events[0].at, 'before anybody has the ball')
      const out = sigs.find((s) => s.kind === 'out')
      assert.ok(out && out.at > at, 'the out comes after the call')
      const pose = umpirePose(play, crew[call.umpire], at + 0.4, events, BASE)
      assert.ok(pose.arms[1].hand.z > pose.neck.z + 0.35, 'his right arm points up')
    }
  }
  assert.ok(calls > 0, 'no infield fly in 60 games')
})

test('an infield fly that nobody catches is one out, the batter, and no force', () => {
  const bag = BASE / Math.SQRT2
  const play = makeBasePlay({
    duration: 7,
    actors: [
      { id: 1, fielding: false, track: [[0, [-0.8, 0, 0], 0], [7, [12, 12, 0], 0]] },
      { id: 2, fielding: false, track: [[0, [bag, bag, 0], 0], [7, [bag, bag, 0], 0]] },
      { id: 3, fielding: false, track: [[0, [0, 2 * bag, 0], 0], [7, [0, 2 * bag, 0], 0]] },
      { id: 0x86, fielding: true, track: [[0, [-10, 38, 0], 0]] },
    ],
    ball: [
      [0.45, [0, 0, 0.8], [-1, 9, 22]],
      [4.95, [-4, 34, 0.04], [-1, 6, -20]],
      [5.6, [-4.5, 36, 0.04], [0, 0, 0]],
    ],
    pitch: {
      call: 'InPlay',
      fair: true,
      contact: 0.45,
      infieldFly: 2.4,
      before: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, bases: [2, 3, null], score: [0, 0] },
      after: { inning: 1, top: true, balls: 0, strikes: 0, outs: 1, bases: [2, 3, null], score: [0, 0] },
    },
    summary: 'Infield fly to short, not caught',
  })
  // The shortstop picks the ball up and then steps on second: that is no force.
  const events = [
    { actor: { id: 0x86 }, at: 5.6, point: new V(-4.5, 36, 0.04), caughtInAir: false, tags: [], touches: [{ base: 2, at: 6.4 }] },
  ]
  const sigs = umpireSignals(play, events, BASE)
  assert.equal(sigs.find((s) => s.kind === 'infieldFly').at, 2.4)
  const outs = sigs.filter((s) => s.kind === 'out')
  assert.equal(outs.length, 1)
  assert.equal(outs[0].base, undefined, 'the out is not at a base')
  assert.ok(outs[0].at > 4 && outs[0].at < 5.6, 'called when the ball comes down')
})

test('home run circles the right arm overhead after clearing the fence, never on inside-the-park homers', () => {
  const crew = umpires()
  const overFence = makeBasePlay({
    duration: 12.0,
    ball: [
      [0.45, [0, 0, 0.8], [30, 35, 22]],
      [2.6, [58, 72, 18], [20, 24, -8]],
      [4.2, [74, 92, 0.5], [14, 16, -15]],
    ],
    pitch: {
      call: 'InPlay',
      fair: true,
      contact: 0.45,
      before: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, bases: [null, null, null], score: [0, 0] },
      after: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, bases: [null, null, null], score: [1, 0] },
    },
    summary: 'Home run',
  })
  const sigs = umpireSignals(overFence, [], BASE)
  const hr = sigs.find((s) => s.kind === 'homeRun')
  assert.ok(hr, 'over-the-fence home run emits homeRun signal')
  assert.equal(hr.umpire, 1, 'right-field home run is signaled by the 1B umpire')
  assert.equal(hr.label, 'Home run')
  assert.ok(hr.at >= 4.2, 'home run signal waits until the ball clears/lands')

  const p1 = umpirePose(overFence, crew[hr.umpire], hr.at + 0.35, [], BASE)
  const p2 = umpirePose(overFence, crew[hr.umpire], hr.at + 0.5, [], BASE)
  assert.ok(p1.arms[1].hand.z > p1.neck.z + 0.3 && p2.arms[1].hand.z > p2.neck.z + 0.3)
  assert.ok(p1.arms[1].hand.distanceTo(p2.arms[1].hand) > 0.05, 'home run right hand circles overhead')
  assert.deepEqual(umpirePose(overFence, crew[hr.umpire], hr.at + 0.35, [], BASE), p1)

  const insidePark = { ...overFence, summary: 'Inside-the-park home run to center, 1 run scores' }
  assert.equal(umpireSignals(insidePark, [], BASE).some((s) => s.kind === 'homeRun'), false)

  // Near-pole home run emits fair first, then homeRun after a short beat.
  const poleHr = {
    ...overFence,
    ball: [
      [0.45, [0, 0, 0.8], [30, 31, 20]],
      [3.8, [70, 72, 1.5], [15, 16, -12]],
    ],
  }
  const poleSigs = umpireSignals(poleHr, [], BASE)
  const fair = poleSigs.find((s) => s.kind === 'fair')
  const poleCall = poleSigs.find((s) => s.kind === 'homeRun')
  assert.ok(fair && poleCall && poleCall.at > fair.at, 'foul-pole home run calls fair before homeRun')
})

test('strike three handles wraparound outs and distinguishes called ring-up from swinging punch-out', () => {
  const crew = umpires()
  const makeK = (call, summary) =>
    makeBasePlay({
      duration: 2.4,
      catches: [{ id: 0x82, at: 0.44, caughtInAir: true, receive: true }],
      pitch: {
        call,
        before: { inning: 2, top: true, balls: 1, strikes: 2, outs: 2, bases: [null, null, null], score: [0, 0] },
        after: { inning: 2, top: false, balls: 0, strikes: 0, outs: 0, bases: [null, null, null], score: [0, 0] },
      },
      summary,
    })
  const ev = [{ actor: { id: 0x82 }, at: 0.44, point: new V(0, -1.1, 0.8), receive: true, caughtInAir: true, tags: [], touches: [] }]
  const calledPlay = makeK('CalledStrike', 'Strikeout looking')
  const swingPlay = makeK('SwingingStrike', 'Strikeout swinging')

  const calledSig = umpireSignals(calledPlay, ev, BASE).find((s) => s.kind === 'strike')
  const swingSig = umpireSignals(swingPlay, ev, BASE).find((s) => s.kind === 'strike')
  assert.equal(calledSig.strikeThree, true)
  assert.equal(calledSig.called, true)
  assert.equal(calledSig.label, 'Strike three')
  assert.equal(swingSig.strikeThree, true)
  assert.equal(swingSig.called, false)
  assert.equal(swingSig.label, 'Strike three')

  // Called strike three cocks higher on wind-up and punches higher while still extending right.
  const calledWind = umpirePose(calledPlay, crew[0], calledSig.at + 0.08, ev, BASE)
  const swingWind = umpirePose(swingPlay, crew[0], swingSig.at + 0.08, ev, BASE)
  const calledPunch = umpirePose(calledPlay, crew[0], calledSig.at + 0.4, ev, BASE)
  const swingPunch = umpirePose(swingPlay, crew[0], swingSig.at + 0.4, ev, BASE)
  assert.ok(calledWind.arms[1].hand.z > swingWind.arms[1].hand.z + 0.12, 'called strike three cocks higher')
  assert.ok(calledPunch.arms[1].hand.z > swingPunch.arms[1].hand.z + 0.05, 'called strike three rings up higher')
  const rightReach = calledPunch.arms[1].hand.clone().sub(calledPunch.arms[1].shoulder).dot(across(calledPunch.chest))
  assert.ok(rightReach > 0.28, `called strike three still extends right (${rightReach.toFixed(2)})`)
})

test('caught foul tip signals foulTip then strike or strike three, never on plain misses or uncaught tips', () => {
  const crew = umpires()
  const ev = [{ actor: { id: 0x82 }, at: 0.46, point: new V(0, -1.1, 0.8), receive: true, caughtInAir: true, tags: [], touches: [] }]

  // Plain swinging miss (like 7855/86): zero foulTip gesture!
  const miss = makeBasePlay({
    duration: 2.2,
    pitch: {
      call: 'SwingingStrike',
      contact: null,
      before: { inning: 1, top: true, balls: 0, strikes: 1, outs: 0, bases: [null, null, null], score: [0, 0] },
      after: { inning: 1, top: true, balls: 0, strikes: 2, outs: 0, bases: [null, null, null], score: [0, 0] },
    },
    summary: 'Swinging strike',
  })
  assert.deepEqual(umpireSignals(miss, ev, BASE).map((s) => s.kind), ['strike'])

  // Caught foul tip on strike 2 (both explicit FoulTip and SwingingStrike with bat contact).
  for (const pitch of [
    { call: 'FoulTip', contact: 0.42 },
    { call: 'SwingingStrike', contact: 0.42 },
  ]) {
    const tip2 = makeBasePlay({
      duration: 2.4,
      pitch: {
        ...pitch,
        before: { inning: 1, top: true, balls: 0, strikes: 1, outs: 0, bases: [null, null, null], score: [0, 0] },
        after: { inning: 1, top: true, balls: 0, strikes: 2, outs: 0, bases: [null, null, null], score: [0, 0] },
      },
      summary: 'Swinging strike',
    })
    const sigs = umpireSignals(tip2, ev, BASE)
    assert.deepEqual(sigs.map((s) => s.kind), ['foulTip', 'strike'])
    assert.ok(sigs[0].at < sigs[1].at)
    assert.equal(sigs[0].label, 'Foul tip')
    assert.equal(sigs[1].strikeThree, false)
    assert.equal(sigs[1].foulTip, true)
    const tipPose = umpirePose(tip2, crew[0], sigs[0].at + 0.22, ev, BASE)
    assert.ok(tipPose.arms[0].hand.distanceTo(tipPose.arms[1].hand) < 0.28, 'foul tip brushes right hand across left')
    assert.equal(activeSignal(sigs, 0, sigs[1].at + 0.05)?.kind, 'strike')
    assert.deepEqual(umpirePose(tip2, crew[0], sigs[0].at + 0.22, ev, BASE), tipPose)
  }

  // Caught foul tip on strike 3 (wraparound third out): foulTip followed by strikeThree, NO duplicate out.
  const tip3 = makeBasePlay({
    duration: 2.6,
    pitch: {
      call: 'FoulTip',
      contact: 0.42,
      before: { inning: 3, top: true, balls: 2, strikes: 2, outs: 2, bases: [null, null, null], score: [0, 0] },
      after: { inning: 3, top: false, balls: 0, strikes: 0, outs: 0, bases: [null, null, null], score: [0, 0] },
    },
    summary: 'Strikeout swinging',
  })
  const tip3Sigs = umpireSignals(tip3, ev, BASE)
  assert.deepEqual(tip3Sigs.map((s) => s.kind), ['foulTip', 'strike'])
  assert.equal(tip3Sigs[1].strikeThree, true)
  assert.equal(tip3Sigs[1].label, 'Strike three')
  assert.equal(tip3Sigs.filter((s) => s.kind === 'out').length, 0)

  // Uncaught foul tip is a foul ball (two arms up), NOT foulTip or strike.
  const droppedTip = makeBasePlay({
    duration: 2.4,
    ball: [
      [0.42, [0, 0, 0.9], [0, -6, 2]],
      [1.1, [0.4, -4, 0.05], [0, -2, 0]],
    ],
    pitch: {
      call: 'FoulTip',
      contact: 0.42,
      before: { inning: 1, top: true, balls: 0, strikes: 2, outs: 0, bases: [null, null, null], score: [0, 0] },
      after: { inning: 1, top: true, balls: 0, strikes: 2, outs: 0, bases: [null, null, null], score: [0, 0] },
    },
    summary: 'Foul',
  })
  assert.deepEqual(umpireSignals(droppedTip, [], BASE).map((s) => s.kind), ['foul'])
})

test('whole-game scan confirms over-the-fence home runs and hit-by-pitch dead balls emit homeRun and time', () => {
  const counts = { homeRun: 0, hbpTime: 0, strikeThree: 0 }
  for (let seed = 1; seed <= 40; seed++) {
    const game = wholeGame(seed)
    for (const raw of game.plays ?? []) {
      const play = finishRunners(raw, game.park?.base ?? BASE)
      const info = review(play)
      const sigs = umpireSignals(play, info.events, game.park?.base ?? BASE)
      const summary = play.summary ?? ''
      if (play.pitch?.hitBatter || play.pitch?.call === 'HitByPitch') {
        assert.deepEqual(sigs.map((s) => s.kind), ['time'], `seed ${seed} HBP must signal time only`)
        counts.hbpTime++
      } else if (/\bhome run\b/i.test(summary) && !/inside-the-park/i.test(summary)) {
        const hr = sigs.find((s) => s.kind === 'homeRun')
        assert.ok(hr, `seed ${seed} over-the-fence home run must emit homeRun`)
        assert.notEqual(hr.umpire, 0, 'base/outfield umpire signals over-the-fence home run')
        counts.homeRun++
      } else if (/\bstrikeout\b/i.test(summary)) {
        const k = sigs.find((s) => s.kind === 'strike')
        assert.ok(k?.strikeThree, `seed ${seed} strikeout must mark strikeThree`)
        counts.strikeThree++
      }
      if (play.pitch?.call === 'SwingingStrike' && play.pitch?.contact == null) {
        assert.equal(sigs.some((s) => s.kind === 'foulTip'), false, 'plain miss must not emit foulTip')
      }
    }
    if (counts.homeRun > 0 && counts.hbpTime > 0 && counts.strikeThree > 0) break
  }
  assert.ok(counts.homeRun > 0, 'found no over-the-fence home runs in whole-game scan')
  assert.ok(counts.hbpTime > 0, 'found no hit-by-pitch plays in whole-game scan')
  assert.ok(counts.strikeThree > 0, 'found no strikeouts in whole-game scan')
})

test('all four umpires stay within anatomical joint limits across standing, set crouch, movement, and every signal', () => {
  const crew = umpires()
  // Build scenarios exercising set crouch, movement, and every signal pose.
  const scenarios = [
    {
      name: 'called strike (plate set + strike)',
      play: makeBasePlay({
        duration: 2.0,
        catches: [{ id: 0x82, at: 0.44, caughtInAir: true, receive: true }],
        pitch: {
          call: 'CalledStrike',
          before: { inning: 1, top: true, balls: 0, strikes: 1, outs: 0, bases: [null, null, null], score: [0, 0] },
          after: { inning: 1, top: true, balls: 0, strikes: 2, outs: 0, bases: [null, null, null], score: [0, 0] },
        },
        summary: 'Called strike',
      }),
      events: [{ actor: { id: 0x82 }, at: 0.44, point: new V(0, -1.1, 0.8), receive: true, caughtInAir: true, tags: [], touches: [] }],
      times: [-0.6, -0.05, 0.25, 0.55, 0.85, 1.5],
    },
    {
      name: 'foul down right line',
      play: makeBasePlay({
        duration: 3.0,
        ball: [
          [0.45, [0, 0, 0.8], [26, 20, 6]],
          [1.2, [22, 17, 0.05], [14, 10, 0]],
          [2.0, [28, 22, 0.05], [5, 4, 0]],
        ],
        pitch: {
          call: 'Foul',
          fair: false,
          contact: 0.45,
          before: { inning: 1, top: true, balls: 1, strikes: 1, outs: 0, bases: [null, null, null], score: [0, 0] },
          after: { inning: 1, top: true, balls: 1, strikes: 2, outs: 0, bases: [null, null, null], score: [0, 0] },
        },
        summary: 'Foul',
      }),
      events: [],
      times: [0.2, 0.9, 1.55, 2.0],
    },
    {
      name: 'groundout at first (movement + out)',
      play: makeBasePlay({
        duration: 4.5,
        actors: [
          { id: 1, fielding: false, track: [[0, [-0.8, 0, 0], 0], [3.2, [D - 1, D - 1, 0], 0]] },
          { id: 0x82, fielding: true, track: [[0, [0, -1.2, 0], Math.PI / 2]] },
        ],
        pitch: {
          call: 'InPlay',
          fair: true,
          contact: 0.45,
          before: { inning: 1, top: true, balls: 0, strikes: 0, outs: 0, bases: [null, null, null], score: [0, 0] },
          after: { inning: 1, top: true, balls: 0, strikes: 0, outs: 1, bases: [null, null, null], score: [0, 0] },
        },
        summary: 'Ground out',
      }),
      events: [
        { actor: { id: 0x86 }, at: 1.5, point: new V(-9, 32, 0.1), caughtInAir: false, tags: [], touches: [] },
        { actor: { id: 0x83 }, at: 3.1, point: new V(D, D, 1.0), base: 1, caughtInAir: false, tags: [], touches: [] },
      ],
      times: [-0.2, 1.2, 2.3, 3.3, 3.6],
    },
    {
      name: 'close safe play at home + near-line fair',
      play: makeBasePlay({
        duration: 5.5,
        ball: [
          [0.45, [0, 0, 0.8], [-18, 19, -2]],
          [0.7, [-6, 6.4, 0.05], [-18, 19, 0]],
          [1.6, [-D + 0.3, D + 0.5, 0.05], [-16, 17, 0]],
          [2.5, [-28, 30, 0.05], [-6, 7, 0]],
        ],
        actors: [
          { id: 1, fielding: false, track: [[0, [-0.8, 0, 0], 0], [3.5, [D, D, 0], 0]] },
          { id: 2, fielding: false, track: [[0, [-D, D, 0], 0], [4.0, [0, 0, 0], 0]] },
          { id: 0x82, fielding: true, track: [[0, [0, -1.2, 0], Math.PI / 2]] },
        ],
        pitch: {
          call: 'InPlay',
          fair: true,
          contact: 0.45,
          before: { inning: 1, top: true, balls: 0, strikes: 0, outs: 1, bases: [null, null, 2], score: [0, 0] },
          after: { inning: 1, top: true, balls: 0, strikes: 0, outs: 1, bases: [1, null, null], score: [1, 0] },
        },
        summary: 'Single, runner scores',
      }),
      events: [
        { actor: { id: 0x87 }, at: 2.5, point: new V(-28, 30, 0.1), caughtInAir: false, tags: [], touches: [] },
        { actor: { id: 0x82 }, at: 4.15, point: new V(0, 0.2, 0.8), base: 4, caughtInAir: false, tags: [{ at: 4.15, runner: 2 }], touches: [] },
      ],
      times: [0.1, 1.85, 2.8, 3.6, 4.1, 4.45],
    },
    {
      name: 'called strike three ring-up',
      play: makeBasePlay({
        duration: 2.2,
        catches: [{ id: 0x82, at: 0.44, caughtInAir: true, receive: true }],
        pitch: {
          call: 'CalledStrike',
          before: { inning: 1, top: true, balls: 0, strikes: 2, outs: 0, bases: [null, null, null], score: [0, 0] },
          after: { inning: 1, top: true, balls: 0, strikes: 0, outs: 1, bases: [null, null, null], score: [0, 0] },
        },
        summary: 'Strikeout looking',
      }),
      events: [{ actor: { id: 0x82 }, at: 0.44, point: new V(0, -1.1, 0.8), receive: true, caughtInAir: true, tags: [], touches: [] }],
      times: [0.58, 0.85, 1.4],
    },
    {
      name: 'caught foul tip followed by strike three',
      play: makeBasePlay({
        duration: 2.6,
        pitch: {
          call: 'FoulTip',
          contact: 0.42,
          before: { inning: 1, top: true, balls: 1, strikes: 2, outs: 1, bases: [null, null, null], score: [0, 0] },
          after: { inning: 1, top: true, balls: 0, strikes: 0, outs: 2, bases: [null, null, null], score: [0, 0] },
        },
        summary: 'Strikeout swinging',
      }),
      events: [{ actor: { id: 0x82 }, at: 0.46, point: new V(0, -1.1, 0.8), receive: true, caughtInAir: true, tags: [], touches: [] }],
      times: [0.58, 0.72, 1.15, 1.5],
    },
    {
      name: 'hit-by-pitch dead-ball time',
      play: makeBasePlay({
        duration: 2.2,
        ball: [
          [0, [0, 18.4, 1.8], [0, -38, -2]],
          [0.44, [-0.65, 0, 1.1], [0, -38, -2]],
        ],
        pitch: { call: 'HitByPitch', hitBatter: true },
        summary: 'Hit by pitch',
      }),
      events: [],
      times: [0.6, 0.95, 1.6],
    },
    {
      name: 'infield fly declaration',
      play: makeBasePlay({
        duration: 4.0,
        ball: [
          [0.45, [0, 0, 0.8], [-4, 10, 22]],
          [1.6, [-6, 16, 22], [-4, 10, 0]],
          [3.0, [-10, 25, 1.6], [-3, 8, -15]],
        ],
        pitch: { call: 'InfieldFly', fair: true, contact: 0.45 },
        summary: 'Infield fly',
      }),
      events: [{ actor: { id: 0x86 }, at: 3.0, point: new V(-10, 25, 1.6), caughtInAir: true, tags: [], touches: [] }],
      times: [1.7, 2.0, 2.6],
    },
    {
      name: 'over-the-fence home run signal',
      play: makeBasePlay({
        duration: 8.0,
        ball: [
          [0.45, [0, 0, 0.8], [30, 35, 22]],
          [3.6, [74, 92, 0.5], [14, 16, -15]],
        ],
        pitch: { call: 'InPlay', fair: true, contact: 0.45 },
        summary: 'Home run',
      }),
      events: [],
      times: [3.85, 4.15, 4.35, 4.65],
    },
    {
      name: 'plate umpire count fingers after ball',
      play: makeBasePlay({
        duration: 3.5,
        catches: [{ id: 0x82, at: 0.44, caughtInAir: true, receive: true }],
        pitch: {
          call: 'Ball',
          before: { inning: 1, top: true, balls: 1, strikes: 1, outs: 0, bases: [null, null, null], score: [0, 0] },
          after: { inning: 1, top: true, balls: 2, strikes: 1, outs: 0, bases: [null, null, null], score: [0, 0] },
        },
        summary: 'Ball',
      }),
      events: [{ actor: { id: 0x82 }, at: 0.44, point: new V(0, -1.1, 0.8), receive: true, caughtInAir: true, tags: [], touches: [] }],
      times: [0.95, 1.45, 2.0, 2.6],
    },
  ]

  for (const actor of crew) {
    const world = new Group()
    const move = playerRig(world, { scene, maps: {} }, actor, 1, null, false)
    const { bones } = world.getObjectByName('Face').skeleton
    const { stature } = profile(actor)
    for (const { name, play, events, times } of scenarios) {
      for (const t of times) {
        const pose = umpirePose(play, actor, t, events, BASE)
        for (const leg of pose.legs) fitToBase(leg, BASE)
        move(pose, t)
        assertLegJoints(world, bones, stature, `${actor.umpireName} · ${name} @ ${t}s`)
      }
    }
    move.dispose()
  }
})

test('plate umpire shows balls on his left hand and strikes on his right across every live count', () => {
  const plate = umpires()[0]
  const world = new Group()
  const move = playerRig(world, { scene, maps: {} }, plate, 1, null, false)
  const boneAt = (name) => new V().setFromMatrixPosition(world.getObjectByName(name).matrixWorld)
  const fingers = ['index', 'middle', 'ring', 'pinky']
  const counts = [
    [0, 1],
    [0, 2],
    [1, 0],
    [2, 0],
    [3, 0],
    [1, 1],
    [2, 1],
    [2, 2],
    [3, 1],
    [3, 2],
  ]

  for (const [balls, strikes] of counts) {
    const isBall = balls > 0 && strikes === 0
    const play = makeBasePlay({
      duration: 4.5,
      catches: [{ id: 0x82, at: 0.44, caughtInAir: true, receive: true }],
      pitch: {
        call: isBall ? 'Ball' : 'SwingingStrike',
        before: {
          inning: 1,
          top: true,
          balls: isBall ? balls - 1 : balls,
          strikes: isBall ? strikes : Math.max(0, strikes - 1),
          outs: 0,
          bases: [null, null, null],
          score: [0, 0],
        },
        after: {
          inning: 1,
          top: true,
          balls,
          strikes,
          outs: 0,
          bases: [null, null, null],
          score: [0, 0],
        },
      },
      summary: isBall ? 'Ball' : 'Swinging strike',
    })
    const events = [{ actor: { id: 0x82 }, at: 0.44, point: new V(0, -1.1, 0.8), receive: true, caughtInAir: true, tags: [], touches: [] }]
    const sig = countSignal(play, events)
    assert.ok(sig, `count ${balls}-${strikes} must emit a countSignal`)
    assert.equal(sig.umpire, 0)
    assert.equal(sig.balls, balls)
    assert.equal(sig.strikes, strikes)
    assert.equal(sig.duration, COUNT_DURATION)
    assert.equal(sig.label, `Count ${balls}-${strikes}`)

    const mid = sig.at + sig.duration * 0.5
    const pose = umpirePose(play, plate, mid, events, BASE)
    // Seek-deterministic check.
    umpirePose(play, plate, -0.5, events, BASE)
    assert.deepEqual(umpirePose(play, plate, mid, events, BASE), pose, `count ${balls}-${strikes} pose must be seek-deterministic`)

    // Ruling signal remains unchanged (ordinary balls still report no ruling signal).
    if (isBall) {
      assert.equal(umpireSignals(play, events, BASE).length, 0)
      assert.equal(pose.signal, null, `count ${balls}-${strikes} should have no ruling signal on a ball`)
    } else {
      assert.equal(pose.signal?.kind, 'strike', `count ${balls}-${strikes} keeps strike as its ruling signal`)
    }

    // Broadcast pixel density (140 < 190) still shows detailed Hand_l and Hand_r meshes during count indication.
    move(pose, mid, 140)
    world.updateMatrixWorld(true)
    assert.equal(world.getObjectByName('Hand_l').visible, true, `Hand_l must be detailed during ${balls}-${strikes}`)
    assert.equal(world.getObjectByName('Hand_r').visible, true, `Hand_r must be detailed during ${balls}-${strikes}`)
    assert.equal(world.getObjectByName('Hand_lLow').visible, false)
    assert.equal(world.getObjectByName('Hand_rLow').visible, false)

    const facing = forward(pose.chest)
    for (const [side, suffix, expected, label] of [
      [-1, '_l', balls, 'left/balls'],
      [1, '_r', strikes, 'right/strikes'],
    ]) {
      const wrist = boneAt('hand' + suffix)
      const m3 = boneAt('middle_03' + suffix)
      const i1 = boneAt('index_01' + suffix)
      const p1 = boneAt('pinky_01' + suffix)
      const along = m3.clone().sub(wrist).normalize()
      const acrossPalm = i1.clone().sub(p1).normalize()
      const palmN = along.clone().cross(acrossPalm).multiplyScalar(-side).normalize()
      assert.ok(
        palmN.dot(facing) > 0.85,
        `count ${balls}-${strikes} ${label} palm should face mound (dot=${palmN.dot(facing).toFixed(2)})`,
      )

      const raisedTips = []
      let maxRaisedZ = -Infinity
      for (let i = 0; i < fingers.length; i++) {
        const knuckle = boneAt(`${fingers[i]}_01${suffix}`)
        const tip = boneAt(`${fingers[i]}_03${suffix}`)
        const dz = tip.z - knuckle.z
        if (i < expected) {
          assert.ok(dz > 0.045, `count ${balls}-${strikes} ${label} ${fingers[i]} should be raised (dz=${dz.toFixed(3)})`)
          raisedTips.push(tip)
          maxRaisedZ = Math.max(maxRaisedZ, tip.z)
        } else {
          assert.ok(dz < 0.02, `count ${balls}-${strikes} ${label} ${fingers[i]} should be curled (dz=${dz.toFixed(3)})`)
        }
      }

      const thumbTip = boneAt('thumb_03' + suffix)
      if (expected > 0) {
        assert.ok(
          thumbTip.z < maxRaisedZ - 0.03,
          `count ${balls}-${strikes} ${label} thumb should stay tucked below raised fingers`,
        )
      } else {
        assert.ok(
          thumbTip.z <= boneAt('index_01' + suffix).z + 0.01,
          `count ${balls}-${strikes} ${label} thumb should stay folded across knuckles in closed fist`,
        )
      }

      for (let i = 0; i + 1 < raisedTips.length; i++) {
        const gap = raisedTips[i].distanceTo(raisedTips[i + 1])
        assert.ok(
          gap >= 0.022,
          `count ${balls}-${strikes} ${label} adjacent raised fingertips too close (${gap.toFixed(3)} m)`,
        )
      }
    }

    // After the count finishes, Broadcast density reverts to Hand_lLow/Hand_rLow.
    const afterT = sig.at + sig.duration + 0.1
    const afterPose = umpirePose(play, plate, afterT, events, BASE)
    move(afterPose, afterT, 140)
    assert.equal(world.getObjectByName('Hand_l').visible, false, `Hand_l should revert to low LOD after ${balls}-${strikes}`)
    assert.equal(world.getObjectByName('Hand_r').visible, false, `Hand_r should revert to low LOD after ${balls}-${strikes}`)
    assert.equal(world.getObjectByName('Hand_lLow').visible, true)
    assert.equal(world.getObjectByName('Hand_rLow').visible, true)
  }

  move.dispose()
})

test('real simulated games show count fingers on continuing pitches with smooth motion and omit them otherwise', () => {
  const plate = umpires()[0]
  const park = { base: BASE }
  const seen = { ball: 0, calledStrike: 0, swingingStrike: 0, foul: 0, strikeout: 0, walk: 0, inPlay: 0, stealOrLive: 0 }

  for (let seed = 1; seed <= 25; seed++) {
    const rawPlays = inning(seed, 1)
    for (let i = 0; i < rawPlays.length; i++) {
      const play = stagedPlay(rawPlays[i], park, rawPlays[i + 1] ?? null)
      const info = review(play)
      const sigs = umpireSignals(play, info.events, BASE)
      const cs = countSignal(play, info.events, sigs)
      const pitch = play.pitch
      const before = pitch?.before
      const after = pitch?.after
      const call = pitch?.call
      const continuing =
        before &&
        after &&
        after.inning === before.inning &&
        after.top === before.top &&
        after.outs === before.outs &&
        (after.balls > 0 || after.strikes > 0) &&
        !pitch.hitBatter &&
        pitch.loose == null &&
        !pitch.deadBall &&
        !info.events.some((e) => !e.receive) &&
        !sigs.some((s) => ['out', 'safe', 'time', 'fair', 'homeRun', 'infieldFly'].includes(s.kind) || (s.kind === 'strike' && s.strikeThree))

      if (call === 'InPlay') {
        assert.equal(cs, null, `seed ${seed} ball in play must not show count`)
        seen.inPlay++
      } else if (call === 'Pickoff' || pitch?.hitBatter || (info.events.some((e) => !e.receive) && ['Ball', 'CalledStrike', 'SwingingStrike', 'FoulTip', 'Foul'].includes(call))) {
        assert.equal(cs, null, `seed ${seed} pickoff/HBP/steal play must not show count`)
        seen.stealOrLive++
      } else if (/\bstrikeout\b/i.test(play.summary ?? '') || sigs.some((s) => s.kind === 'strike' && s.strikeThree)) {
        assert.equal(cs, null, `seed ${seed} strikeout must not show count`)
        seen.strikeout++
      } else if (call === 'Ball' && before?.balls === 3 && after?.balls === 0) {
        assert.equal(cs, null, `seed ${seed} walk must not show count`)
        seen.walk++
      } else if (continuing && ['Ball', 'CalledStrike', 'SwingingStrike', 'FoulTip', 'Foul'].includes(call)) {
        if (call === 'Ball') {
          assert.equal(sigs.length, 0, `seed ${seed} ordinary ball still has no ruling signal`)
          if (cs) seen.ball++
        } else if (call === 'CalledStrike') {
          if (cs) seen.calledStrike++
        } else if (call === 'SwingingStrike' || call === 'FoulTip') {
          if (cs) seen.swingingStrike++
        } else if (call === 'Foul') {
          if (cs) seen.foul++
        }
        if (cs) {
          assert.equal(cs.umpire, 0)
          assert.equal(cs.balls, after.balls, `seed ${seed} count balls must match after.balls`)
          assert.equal(cs.strikes, after.strikes, `seed ${seed} count strikes must match after.strikes`)
          assert.ok(cs.at + cs.duration <= play.duration + 1e-6, `seed ${seed} count signal must stay within play.duration`)

          // Sweep plate umpire across the full play at 60 Hz for smooth hand/head transitions.
          const dt = 1 / 60
          let prev = null
          for (let t = Math.max(-0.5, cs.at - 1.2); t <= Math.min(play.duration, cs.at + cs.duration + 0.4); t += dt) {
            const p = umpirePose(play, plate, t, info.events, BASE, info.timing)
            if (prev) {
              const handSpeed = Math.max(...p.arms.map((a, idx) => a.hand.distanceTo(prev.arms[idx].hand))) / dt
              const headSpeed = Math.abs(between(prev.head, p.head)) / dt
              assert.ok(handSpeed < 20, `seed ${seed} "${play.summary}" hand snap (${handSpeed.toFixed(1)} m/s) at ${t.toFixed(2)} s`)
              assert.ok(headSpeed < 17.5, `seed ${seed} "${play.summary}" head snap (${headSpeed.toFixed(1)} rad/s) at ${t.toFixed(2)} s`)
            }
            prev = p
          }
        }
      }
    }
    if (
      seen.ball >= 5 &&
      seen.calledStrike >= 3 &&
      seen.swingingStrike >= 3 &&
      seen.foul >= 3 &&
      seen.strikeout >= 1 &&
      seen.walk >= 1 &&
      seen.inPlay >= 3
    ) {
      break
    }
  }

  for (const [key, n] of Object.entries(seen)) {
    if (key === 'stealOrLive') continue
    assert.ok(n > 0, `real game scan found zero ${key} plays`)
  }
})
