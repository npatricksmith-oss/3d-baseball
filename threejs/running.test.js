import test from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { Group, Line3, Matrix3, Matrix4, Quaternion, Vector3 as V } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { solveArm, shoulderCap } from './arms.js'
import { playerPose } from './defense.js'
import { gait } from './gait.js'
import { soleHeight } from './legs.js'
import { across, course, fitToBase, forward } from './motion.js'
import { profile } from './profiles.js'
import { review } from './review.js'
import { playerRig } from './rig.js'
import { setupStart, swingPose, swingTiming } from './swing.js'

const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
  '',
)
const { park, plays } = JSON.parse(readFileSync('public/replay.json'))
const deg = 180 / Math.PI

function rotation(m) {
  const a = new Matrix3().setFromMatrix4(m)
  const inverse = new Matrix3()
  for (let i = 0; i < 4; i++) {
    inverse.copy(a).invert().transpose()
    for (let j = 0; j < 9; j++) a.elements[j] = (a.elements[j] + inverse.elements[j]) / 2
  }
  return new Quaternion().setFromRotationMatrix(new Matrix4().setFromMatrix3(a)).normalize()
}

const jointLimits = {
  thigh: [130, 30],
  calf: [151, 39],
  foot: [60, 32],
  ball: [1, 32],
}

function assertSkeletonLimits(actor, poseAtTime, startT, endT, mirror = 1, gloveArm) {
  const world = new Group()
  const move = playerRig(world, { scene, maps: {} }, actor, mirror, gloveArm)
  const { bones } = world.getObjectByName('Face').skeleton
  const flip = new Matrix4().makeScale(mirror, 1, 1)
  const { stature } = profile(actor)
  const axis = (q, x, y, z) => new V(x, y, z).applyQuaternion(q)
  const angle = (u, v) => u.angleTo(v) * deg
  const lateral = (v, side) => Math.abs(angle(v, side) - 90)
  const hz = 60
  let previous
  for (let j = Math.round(startT * hz); j <= Math.ceil(endT * hz); j++) {
    const t = Math.min(j / hz, endT)
    const p = poseAtTime(t)
    for (const leg of p.legs) fitToBase(leg, park.base)
    move(p, t)
    world.updateMatrixWorld()
    const check = (name, value, min, max) => {
      assert.ok(
        value >= min && value <= max,
        `at ${t.toFixed(4)} s, ${name} = ${value.toFixed(3)} outside [${min}, ${max}]`,
      )
    }
    const frame = {}
    for (const b of bones) {
      const key = b.name.replace(/_[lr]$/, '')
      if (!jointLimits[key] && b.name !== 'pelvis') continue
      const m = new Matrix4().multiplyMatrices(flip, b.matrixWorld)
      check(b.name + ' det', m.determinant(), 0.001, 5)
      frame[b.name] = { at: new V().setFromMatrixPosition(m), world: rotation(m) }
    }
    for (const b of bones) {
      const limit = jointLimits[b.name.replace(/_[lr]$/, '')]
      if (!limit) continue
      const joint = frame[b.name]
      joint.local = frame[b.parent.name].world.clone().invert().multiply(joint.world)
      check(b.name + ' range', joint.local.angleTo(new Quaternion()) * deg, 0, limit[0])
      if (!previous) continue
      for (const space of ['local', 'world']) {
        check(
          b.name + ' ' + space + ' delta',
          previous[b.name][space].angleTo(joint[space]) * deg,
          0,
          limit[1],
        )
      }
    }
    for (const s of ['_l', '_r']) {
      const thigh = frame['thigh' + s].at
      const knee = frame['calf' + s].at
      const ankle = frame['foot' + s].at
      const upper = knee.clone().sub(thigh)
      const shin = ankle.clone().sub(knee)
      const foot = frame['foot' + s].world
      const hinge = axis(foot, 1, 0, 0)
      const toe = axis(foot, 0, 0, 1)
      const up = axis(foot, 0, 1, 0)
      const belt = axis(frame.pelvis.world, 1, 0, 0)
      const plane = upper.clone().cross(shin)
      check('knee bend' + s, angle(upper, shin), 3, 146)
      check('knee dir' + s, angle(plane, hinge), 0, 50)
      check('hip spread' + s, lateral(upper, belt), 0, 60)
      check('ankle tilt' + s, lateral(shin, hinge), 0, 34)
      check('ankle flex' + s, Math.atan2(-shin.dot(toe), -shin.dot(up)) * deg, -60, 43)
      check('knee height' + s, knee.z, 0.075, 1.65)
      check('thigh len' + s, upper.length() / stature, 0.4, 0.516)
      check('shin len' + s, shin.length() / stature, 0.4, 0.516)
    }
    previous = frame
  }
}

test('sprint lean drops from acceleration toward upright at top speed and leans back when braking', () => {
  for (const index of [13, 33, 38]) {
    const play = plays.find((p) => p.index === index)
    const actor = play.actors.find((a) => a.id === play.batter)
    const timing = swingTiming(play)
    const first = timing.finish + 0.13
    const mirror = Math.sign(actor.track[0][1][0])
    const style = profile(actor)
    const accel = []
    const top = []
    const decel = []
    for (let t = timing.finish + 0.15; t < play.duration - 0.05; t += 1 / 60) {
      const p = swingPose(play, actor, t, timing, park.base)
      const r = gait(actor, t, first, { mirror, base: park.base, stature: style.stature })
      const spine = p.neck.clone().sub(p.pelvis)
      const lean = Math.atan2(spine.dot(forward(r.heading)), spine.z) * deg
      if (r.speed > 2 && r.speed < 6.2 && r.drive > 0.4) accel.push(lean)
      if (r.speed > 7.2 && Math.abs(r.drive) < 0.2) top.push(lean)
      if (r.speed > 2.2 && r.drive < -0.45) decel.push(lean)
    }
    const avg = (a) => a.reduce((s, x) => s + x, 0) / a.length
    assert.ok(avg(accel) > avg(top) + 10, `play ${index}: accel ${avg(accel)} vs top ${avg(top)}`)
    assert.ok(avg(top) > 7 && avg(top) < 15, `play ${index}: top lean ${avg(top)}`)
    assert.ok(avg(decel) < 0, `play ${index}: decel lean ${avg(decel)} should lean back`)
  }

  // Sprinting outfielders also rise from acceleration to upright and keep rigid spine length.
  const play38 = plays.find((p) => p.index === 38)
  const { timing, events } = review(play38)
  for (const role of [7, 9]) {
    const actor = play38.actors.find((a) => a.fielding && (a.id & 127) === role)
    const route = course(actor.track, 0)
    const style = profile(actor)
    const accel = []
    const top = []
    for (let t = route.start + 0.2; t < play38.duration - 0.1; t += 1 / 60) {
      const p = playerPose(play38, actor, t, timing.contact, events, park.base)
      const r = gait(actor, t, route.start + 0.088, { stature: style.stature })
      const spine = p.neck.clone().sub(p.pelvis)
      if (r.speed > 4.5) {
        assert.ok(
          Math.abs(spine.length() / style.stature - 0.52) < 0.015,
          `F${role} spine stretched to ${(spine.length() / style.stature).toFixed(3)}`,
        )
      }
      const lean = Math.atan2(spine.dot(forward(r.heading)), spine.z) * deg
      if (r.speed > 2 && r.speed < 6 && r.drive > 0.4) accel.push(lean)
      if (r.speed > 7 && Math.abs(r.drive) < 0.2) top.push(lean)
    }
    const avg = (a) => a.reduce((s, x) => s + x, 0) / a.length
    assert.ok(avg(accel) > avg(top) + 6, `F${role}: accel ${avg(accel)} vs top ${avg(top)}`)
    assert.ok(avg(top) > 7 && avg(top) < 15, `F${role}: top lean ${avg(top)}`)
  }
})

test('sprint form drives high knees, recovers heels under hips, strikes close under body, and keeps elbows near 90 deg', () => {
  const play = plays.find((p) => p.index === 13)
  const actor = play.actors.find((a) => a.id === play.batter)
  const timing = swingTiming(play)
  const first = timing.finish + 0.13
  const mirror = Math.sign(actor.track[0][1][0])
  const style = profile(actor)
  let maxThigh = 0
  let maxHeelZ = 0
  let minElbow = Infinity
  let maxElbow = -Infinity
  let minUpper = Infinity
  let maxUpper = -Infinity
  let prevClear = [false, false]
  let strikesChecked = 0
  for (let t = timing.finish + 0.2; t < 3.4; t += 1 / 120) {
    const p = swingPose(play, actor, t, timing, park.base)
    const r = gait(actor, t, first, { mirror, base: park.base, stature: style.stature })
    const fwd = forward(r.heading)
    if (r.speed > 6.5) {
      for (const leg of p.legs) {
        const thigh = leg.knee.clone().sub(leg.hip)
        maxThigh = Math.max(maxThigh, Math.atan2(thigh.dot(fwd), -thigh.z) * deg)
        maxHeelZ = Math.max(maxHeelZ, leg.ankle.z)
      }
      for (const [j, arm] of p.arms.entries()) {
        const cap = shoulderCap(p, arm)
        const copy = { ...arm }
        solveArm(copy, cap, j ? 1 : -1, style.stature)
        const upper = copy.elbow.clone().sub(cap)
        const fore = copy.wrist.clone().sub(copy.elbow)
        const bend = upper.angleTo(fore) * deg
        minElbow = Math.min(minElbow, bend)
        maxElbow = Math.max(maxElbow, bend)
        const swing = Math.atan2(upper.dot(fwd), -upper.z) * deg
        minUpper = Math.min(minUpper, swing)
        maxUpper = Math.max(maxUpper, swing)
      }
    }
    for (let i = 0; i < 2; i++) {
      const leg = p.legs[i]
      const clear = leg.ankle.z - soleHeight(leg.heel) > 0.005
      if (prevClear[i] && !clear && r.speed > 3.5 && r.drive >= 0) {
        const ahead = leg.ankle.clone().sub(p.pelvis).dot(fwd)
        assert.ok(ahead > 0.1 && ahead < 0.32, `strike ahead=${ahead.toFixed(3)}m at t=${t.toFixed(3)}`)
        strikesChecked++
      }
      prevClear[i] = clear
    }
  }
  assert.ok(maxThigh > 74, `high knee drive thigh angle ${maxThigh.toFixed(1)} deg`)
  assert.ok(maxHeelZ > 0.52, `heel recovery height ${maxHeelZ.toFixed(3)} m`)
  assert.ok(minElbow > 68 && maxElbow < 115, `elbow bend [${minElbow.toFixed(1)}, ${maxElbow.toFixed(1)}]`)
  assert.ok(maxUpper - minUpper > 90, `shoulder arm swing span ${(maxUpper - minUpper).toFixed(1)} deg`)
  assert.ok(strikesChecked >= 6)
})

test('per-frame arm-leg opposition holds across sprinting batters, baserunners and outfielders', () => {
  for (const play of plays) {
    const { timing, events } = review(play)
    const targets = play.actors.filter(
      (a) => !a.fielding || ((a.id & 127) >= 7 && !events.some((e) => e.actor === a)),
    )
    for (const actor of targets) {
      const isBatter = actor.id === play.batter
      const mirror = isBatter ? Math.sign(actor.track[0][1][0]) || 1 : 1
      const route = actor.fielding ? course(actor.track, 0) : null
      if (actor.fielding && !route) continue
      const first = isBatter ? timing.finish + 0.13 : actor.fielding ? route.start + 0.088 : actor.track[0][0] - 0.37
      const start = isBatter ? timing.finish + 0.4 : actor.fielding ? route.start + 0.3 : timing.contact + 0.3
      const samples = []
      for (let t = start; t < play.duration - 0.1; t += 1 / 60) {
        const r = gait(actor, t, first, {
          mirror,
          base: actor.fielding ? undefined : park.base,
          leadUntil: actor.fielding || isBatter ? undefined : timing.contact,
          stature: profile(actor).stature,
        })
        if (r.speed < 4.5 || r.shuffle > 0.05) continue
        const p = isBatter
          ? swingPose(play, actor, t, timing, park.base)
          : playerPose(play, actor, t, timing.contact, events, park.base)
        const along = forward(r.heading)
        const footLead = p.legs[0].ankle.clone().sub(p.legs[1].ankle).dot(along)
        const handOpp = p.arms[1].hand.clone().sub(p.arms[0].hand).dot(along)
        const elbowOpp = p.arms[1].elbow.clone().sub(p.arms[0].elbow).dot(along)
        samples.push([footLead, handOpp, elbowOpp])
        if (Math.abs(footLead) < 0.48) continue
        assert.ok(
          footLead * handOpp > 0,
          `play ${play.index} actor ${actor.id} t=${t.toFixed(2)}: hands not opposing feet`,
        )
        assert.ok(
          footLead * elbowOpp > 0,
          `play ${play.index} actor ${actor.id} t=${t.toFixed(2)}: elbows not opposing feet`,
        )
      }
      if (samples.length >= 20) {
        const dot = samples.reduce((s, [f, h]) => s + f * h, 0)
        const normF = Math.hypot(...samples.map(([f]) => f))
        const normH = Math.hypot(...samples.map(([, h]) => h))
        assert.ok(
          dot / (normF * normH) > 0.8,
          `play ${play.index} actor ${actor.id}: weak arm-leg opposition correlation ${(dot / (normF * normH)).toFixed(2)}`,
        )
      }
    }
  }
})

test('planted cleats do not slide across all running batters, baserunners and fielders', () => {
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const actor of play.actors) {
      if (actor.fielding && (actor.id & 127) <= 2) continue
      const isBatter = actor.id === play.batter
      const start = isBatter ? timing.finish + 0.15 : 0
      let prev = [null, null]
      for (let t = start; t < play.duration - 0.02; t += 1 / 120) {
        const p = isBatter
          ? swingPose(play, actor, t, timing, park.base)
          : playerPose(play, actor, t, timing.contact, events, park.base)
        for (let i = 0; i < 2; i++) {
          const leg = p.legs[i]
          const flat = leg.print.z <= 0.092001 && Math.abs(leg.heel) < 0.01
          if (flat && prev[i]) {
            const slide = leg.print.distanceTo(prev[i])
            assert.ok(
              slide < 0.0005,
              `play ${play.index} actor ${actor.id} leg ${i} slid ${(slide * 1000).toFixed(2)} mm at t=${t.toFixed(3)}`,
            )
          }
          prev[i] = flat ? leg.print.clone() : null
        }
      }
    }
  }
})

for (const seed of [1, 16, 23]) {
  test(`ankles and forefeet stay apart on every running frame in game ${seed}`, () => {
    // Keep the seed 1 reel used by other tests intact.
    const game = JSON.parse(execFileSync('cargo', [
      'run', '--quiet', '--locked', '--release', '--manifest-path', '../sim/Cargo.toml',
      '-p', 'bb_game', '--example', 'three_replay', '--', '--stdout', String(seed), '--whole-game',
    ], { maxBuffer: 64 * 1024 * 1024 }))
    const { base } = game.park
    let torresTouchedFirst = false
    for (const play of game.plays) {
      const runners = play.actors.filter((a) => !a.fielding && a.track.length > 1)
      if (!runners.length) continue
      const { batting, timing, events, ballEnd, fieldEnd } = review(play)
      const contact = timing?.contact ?? events[0]?.at ?? Math.min(ballEnd, play.ball.at(-1)[0])
      for (const actor of runners) {
        const batter = actor.id === play.batter
        const mirror = batter ? Math.sign(actor.track[0][1][0]) || 1 : 1
        const world = new Group()
        // The distant rig uses the same bones without dressing the close-up model.
        const move = playerRig(world, { scene, maps: {} }, actor, mirror, undefined, true)
        const bones = ['foot_l', 'foot_r', 'ball_l', 'ball_r'].map((name) => world.getObjectByName(name))
        const positions = bones.map(() => new V())
        for (let frame = Math.round(setupStart * 60); frame <= Math.ceil(play.duration * 60); frame++) {
          const t = Math.min(frame / 60, play.duration)
          const pose = batter
            ? swingPose(play, actor, t, batting, base)
            : playerPose(play, actor, Math.min(t, fieldEnd), contact, events, base)
          for (const leg of pose.legs) fitToBase(leg, base)
          move(pose, t)
          bones.forEach((bone, i) => bone.getWorldPosition(positions[i]))
          const [left, right, leftToe, rightToe] = positions
          const ankles = left.distanceTo(right)
          const forefeet = leftToe.distanceTo(rightToe)
          // The shuffle back to a lead and the gather out of the box are
          // narrower than open running, where the cleats need a full shoe width.
          const running = play.pitch.fair && (!batter || t >= batting.finish + 0.31)
          assert.ok(
            ankles >= (running ? 0.14 : 0.1) && forefeet >= (running ? 0.14 : 0.08),
            `play ${play.index} actor ${actor.id} at ${t}s: ankles ${ankles}m, forefeet ${forefeet}m`,
          )
          if (seed === 23 && play.index === 254 && batter) {
            const d = base / Math.SQRT2
            if (Math.hypot(left.x - d, left.y - d) < 0.15 && Math.abs(left.z - 0.182) < 1e-6)
              torresTouchedFirst = true
          }
        }
      }
    }
    if (seed === 23) assert.ok(torresTouchedFirst, 'Torres must plant his inside foot on first')
  })
}

test('rounding bases banks into the turn and touches every rounded bag with the inside (left) foot', () => {
  const play = plays.find((p) => p.index === 38)
  const { timing, events } = review(play)
  const d = park.base / Math.SQRT2

  // Left-handed batter (mirror = -1) rounding 1B: local leg[1] is world LEFT (inside).
  {
    const batter = play.actors.find((a) => a.id === play.batter)
    const p = swingPose(play, batter, 5.1, timing, park.base)
    assert.equal(p.mirror, -1)
    const bagLocal = new V(-d, d, 0)
    const support = p.legs.findIndex((l) => l.ankle.distanceTo(bagLocal) < 0.2)
    assert.equal(support, 1, 'mirrored LHB should touch 1B with local leg[1] (world left/inside)')
    const r = gait(batter, 5.1, timing.finish + 0.13, {
      mirror: -1,
      base: park.base,
      stature: profile(batter).stature,
    })
    const spine = p.neck.clone().sub(p.pelvis)
    const bankDeg = Math.atan2(spine.dot(across(r.heading)), spine.z) * deg
    assert.ok(bankDeg > 14, `batter 1B bank ${bankDeg.toFixed(1)} deg should lean inside`)
  }

  // Baserunner (mirror = 1) rounding 2B and 3B: local leg[0] is world LEFT (inside).
  {
    const runner = play.actors.find((a) => !a.fielding && a.id !== play.batter)
    for (const [name, at, bag, minBank] of [
      ['2B', 4.55, new V(0, 2 * d, 0), 22],
      ['3B', 8.41, new V(-d, d, 0), 14],
    ]) {
      const p = playerPose(play, runner, at, timing.contact, events, park.base)
      const support = p.legs.findIndex((l) => l.ankle.distanceTo(bag) < 0.2)
      assert.equal(support, 0, `runner should touch ${name} with leg[0] (world left/inside)`)
      const r = gait(runner, at, runner.track[0][0] - 0.37, {
        base: park.base,
        leadUntil: timing.contact,
        stature: profile(runner).stature,
      })
      const spine = p.neck.clone().sub(p.pelvis)
      const bankDeg = -Math.atan2(spine.dot(across(r.heading)), spine.z) * deg
      assert.ok(bankDeg > minBank, `runner ${name} inward bank ${bankDeg.toFixed(1)} deg`)
    }
    // Inside arm keeps clear of the thigh through both banked turns and never produces NaN.
    for (let t = 3.5; t < 9.5; t += 1 / 60) {
      const p = playerPose(play, runner, t, timing.contact, events, park.base)
      for (let j = 0; j < 2; j++) {
        assert.ok(p.arms[j].hand.toArray().every(Number.isFinite))
        assert.ok(p.arms[j].elbow.toArray().every(Number.isFinite))
        const { hip, knee } = p.legs[j]
        const closest = new Line3(hip, knee).closestPointToPoint(p.arms[j].hand, true, new V())
        assert.ok(p.arms[j].hand.distanceTo(closest) > 0.16)
      }
    }
  }
})

test('a runner stealing from a primary lead pivots cleanly into acceleration without sliding or violating joint limits', () => {
  const play38 = plays.find((p) => p.index === 38)
  const baseRunner = play38.actors.find((a) => !a.fielding && a.id !== play38.batter)
  const d = park.base / Math.SQRT2
  const p0 = new V(d - 3.1 / Math.SQRT2, d + 3.1 / Math.SQRT2, 0)
  const dir = new V(-1 / Math.SQRT2, 1 / Math.SQRT2, 0)
  const distTo2B = park.base - 3.1
  const track = []
  let s = 0
  for (let i = -180; i <= 300; i++) {
    const t = i / 100
    let v = 0
    if (t > -1.1) {
      const u = t + 1.1
      const remain = Math.max(0, distTo2B - s)
      v = Math.min(8.4 * (1 - Math.exp(-u / 0.76)), Math.sqrt(2 * 8.0 * remain))
      s += v * 0.01
    }
    const pos = p0.clone().addScaledVector(dir, Math.min(s, distTo2B))
    track.push([t, [pos.x, pos.y, 0], Math.PI / 4])
  }
  const stealer = { ...baseRunner, track }
  const stealPlay = { ...play38, duration: 3.0, actors: [stealer] }
  const pose = (t) => playerPose(stealPlay, stealer, t, 0.45, [], park.base)
  const runAt = (t) =>
    gait(stealer, t, track[0][0] - 0.37, {
      base: park.base,
      leadUntil: 0.45,
      stature: profile(stealer).stature,
    })

  // Before the break: athletic lead facing infield.
  const lead = pose(-1.25)
  assert.ok(forward(lead.chest).dot(forward(-Math.PI / 4)) > 0.95)
  assert.ok(lead.pelvis.z < 0.83 * profile(stealer).stature)

  // Right after break (well before pitch contact at 0.45s): turned up the line with deep lean.
  const drive = pose(-0.7)
  const driveRun = runAt(-0.7)
  assert.ok(forward(drive.chest).dot(forward(Math.PI / 4)) > 0.92)
  const driveLean = Math.atan2(drive.neck.clone().sub(drive.pelvis).dot(forward(driveRun.heading)), drive.neck.z - drive.pelvis.z) * deg
  assert.ok(driveLean > 22, `steal acceleration lean ${driveLean.toFixed(1)} deg`)
  // No upward hip pop when leaving the lead crouch.
  assert.ok(drive.pelvis.z - lead.pelvis.z < 0.1)

  // Top speed rises toward upright; braking into 2B leans back.
  const cruise = pose(1.6)
  const cruiseRun = runAt(1.6)
  const cruiseLean = Math.atan2(cruise.neck.clone().sub(cruise.pelvis).dot(forward(cruiseRun.heading)), cruise.neck.z - cruise.pelvis.z) * deg
  assert.ok(cruiseLean < driveLean - 10 && cruiseLean < 15, `steal top-speed lean ${cruiseLean.toFixed(1)} deg`)

  const brake = pose(2.3)
  const brakeRun = runAt(2.3)
  const brakeLean = Math.atan2(brake.neck.clone().sub(brake.pelvis).dot(forward(brakeRun.heading)), brake.neck.z - brake.pelvis.z) * deg
  assert.ok(brakeLean < -4, `steal braking lean ${brakeLean.toFixed(1)} deg`)

  // Zero flat-foot slide and full 60 Hz skeleton joint-limit compliance.
  let prev = [null, null]
  for (let t = -1.5; t <= 2.8; t += 1 / 120) {
    const p = pose(t)
    for (let i = 0; i < 2; i++) {
      const flat = p.legs[i].print.z <= 0.092001 && Math.abs(p.legs[i].heel) < 0.01
      if (flat && prev[i]) assert.ok(p.legs[i].print.distanceTo(prev[i]) < 0.0005)
      prev[i] = flat ? p.legs[i].print.clone() : null
    }
  }
  assertSkeletonLimits(stealer, pose, -1.5, 2.8, 1, undefined)
  // Repeatable on backward seek.
  assert.deepEqual(pose(-0.7), drive)
})
