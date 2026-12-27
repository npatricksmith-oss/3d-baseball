import test from 'node:test'
import assert from 'node:assert/strict'
import { reel } from './pool-games.js'
import { readFileSync } from 'node:fs'
import { Group, Line3, Matrix3, Matrix4, Quaternion, Vector3 as V } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { solveArm, shoulderCap } from './arms.js'
import { playerPose } from './defense.js'
import { gait } from './gait.js'
import { soleHeight, studShift } from './legs.js'
import { across, course, fitToBase, forward, turn } from './motion.js'
import { profile } from './profiles.js'
import { runningReel } from './running-fixtures.js'
import { review } from './review.js'
import { playerRig } from './rig.js'
import { swingPose, swingTiming } from './swing.js'
import { poseAt } from './tracks.js'

const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
  '',
)
const { park, plays: live } = reel()
const plays = [...live, ...runningReel]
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

const avg = (a) => a.reduce((sum, x) => sum + x, 0) / a.length

test('sprint lean is deepest while gaining speed, stays forward at top speed and leans back when braking', (ctx) => {
  let batters = 0, fielders = 0, braking = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    // A fielder reaching for the ball has a separate upper-body motion.
    const sprinters = play.actors.filter((a) =>
      a.id === play.batter || (a.fielding && (a.id & 127) >= 7 && !events.some((e) => e.actor === a)),
    )
    for (const actor of sprinters) {
      const batter = actor.id === play.batter
      const route = batter ? null : course(actor.track, 0)
      if (!batter && !route) continue
      const first = batter ? timing.finish + 0.13 : route.start + 0.088
      const start = batter ? timing.finish + 0.15 : route.start + 0.2
      const mirror = batter ? Math.sign(actor.track[0][1][0]) || 1 : 1
      const stature = profile(actor).stature
      const accel = [], top = [], decel = []
      const who = `play ${play.index}, actor ${actor.id}`
      for (let t = start; t < play.duration - (batter ? 0.05 : 0.1); t += 1 / 60) {
        const r = gait(actor, t, first, { mirror, base: batter ? park.base : undefined, stature })
        if (r.speed <= 2) continue
        const p = batter
          ? swingPose(play, actor, t, timing, park.base)
          : playerPose(play, actor, t, timing.contact, events, park.base)
        const spine = p.neck.clone().sub(p.pelvis)
        if (!batter && r.speed > 4.5) {
          assert.ok(Math.abs(spine.length() / stature - 0.52) < 0.015, `${who} spine stretched`)
        }
        const lean = Math.atan2(spine.dot(forward(r.heading)), spine.z) * deg
        if (r.speed < (batter ? 6.2 : 6) && r.drive > 0.4) accel.push(lean)
        if (r.speed > (batter ? 7.2 : 7) && Math.abs(r.drive) < 0.2) top.push(lean)
        if (r.speed > 2.2 && r.drive < -0.45) decel.push(lean)
      }
      // A few frames at the end of a short run are not a man at top speed.
      if (top.length < 12) continue
      // The owner found runners at 11° "quite upright" next to real ones.
      // A runner at full speed keeps his chest well ahead of his hips.
      assert.ok(avg(top) > 17 && avg(top) < 26, `${who}: top lean ${avg(top)}`)
      if (batter && decel.length) {
        assert.ok(avg(decel) < 0, `${who}: braking lean ${avg(decel)}`)
        braking++
      }
      if (!accel.length) continue
      assert.ok(avg(accel) > avg(top) + (batter ? 10 : 6), `${who}: accel ${avg(accel)} vs top ${avg(top)}`)
      if (batter) batters++
      else fielders++
    }
  }
  assert.ok(batters && fielders && braking, 'need batter and outfielder sprints and batter braking')
  ctx.diagnostic(`${batters} batters, ${fielders} outfielders, ${braking} braking runs`)
})

test('sprint form pushes off a straight leg far behind, kicks the heel up, strikes close under the body and swings the arms from hip to chin', (ctx) => {
  let checked = 0, strikes = 0
  for (const play of plays) {
    const actor = play.actors.find((a) => a.id === play.batter)
    const timing = swingTiming(play)
    const first = timing.finish + 0.13
    const mirror = Math.sign(actor.track[0][1][0]) || 1
    const style = profile(actor)
    let maxThigh = 0
    let minThigh = 0
    let reach = 0
    let trail = 0
    let maxHeelZ = 0
    let pushKnee = 0, bendKnee = 0
    let minElbow = Infinity
    let maxElbow = -Infinity
    let minUpper = Infinity
    let maxUpper = -Infinity
    const prevClear = [false, false]
    const driving = [], steady = []
    let strikesChecked = 0
    // Measure straight running out of the box, before the turn or check at first.
    const d = park.base / Math.SQRT2
    const bag = new V(mirror * d, d, 0)
    let sprintFrames = 0
    for (let t = timing.finish + 0.2; t < actor.track.at(-1)[0]; t += 1 / 120) {
      const p = swingPose(play, actor, t, timing, park.base)
      const r = gait(actor, t, first, { mirror, base: park.base, stature: style.stature })
      if (r.root.distanceTo(bag) < 2 || r.drive < -0.1) break
      const fwd = forward(r.heading)
      if (r.speed > 6.5) {
        sprintFrames++
        for (const leg of p.legs) {
          const thigh = leg.knee.clone().sub(leg.hip)
          const swing = Math.atan2(thigh.dot(fwd), -thigh.z) * deg
          maxThigh = Math.max(maxThigh, swing)
          minThigh = Math.min(minThigh, swing)
          const ahead = leg.ankle.clone().sub(p.pelvis).dot(fwd) / style.stature
          reach = Math.max(reach, ahead)
          trail = Math.min(trail, ahead)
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
        // Use stud contact. A 5 mm margin can count the last airborne frame as a landing.
        const clear = leg.ankle.z - soleHeight(leg.heel) > 1e-6
        // How bent the knee still is as the foot leaves the ground.
        if (!prevClear[i] && clear && r.speed > 6.5) {
          const bend = leg.hip.clone().sub(leg.knee).angleTo(leg.ankle.clone().sub(leg.knee)) * deg
          // As he bears out to go round first he is not on a straight line (#397).
          const was = gait(actor, t - 0.25, first, { mirror, base: park.base, stature: style.stature }).heading
          if (Math.abs(turn(was, r.heading, 1) - was) < 0.02) pushKnee = Math.max(pushKnee, 180 - bend)
          else bendKnee = Math.max(bendKnee, 180 - bend)
        }
        if (prevClear[i] && !clear && r.speed > 3.5 && r.drive >= 0) {
          const ahead = leg.ankle.clone().sub(p.pelvis).dot(fwd)
          // At a steady sprint the foot lands a little ahead of the hips.
          // A runner still gaining speed pushes from behind them, so his
          // foot lands under or just behind the hips, never far ahead.
          // The last stride before he starts to slow reaches a little.
          const gaining = r.drive > 0.2
          assert.ok(ahead > (gaining ? -0.25 : 0.1) && ahead < 0.39,
            `strike ahead=${ahead.toFixed(3)}m at t=${t.toFixed(3)}`)
          ;(gaining ? driving : steady).push(ahead)
          strikesChecked++
        }
        prevClear[i] = clear
      }
    }
    // At least a second at sprint speed gives several complete strides.
    if (sprintFrames < 120) continue
    // The legs open front to back like scissors. The knee drives forward
    // without pumping up to a march. The pushing leg stays on the ground
    // until it is nearly straight and its thigh is well behind the hips,
    // the foot trails far behind them, and the heel kicks up toward the
    // seat before the knee comes through. The other foot reaches out
    // ahead before it comes back to land. The ranges come from big-league
    // runners filmed side-on (MOTION-REFERENCES.md, Running at full speed).
    assert.ok(maxThigh > 60 && maxThigh < 78, `knee drive thigh angle ${maxThigh.toFixed(1)} deg`)
    assert.ok(minThigh < -29, `thigh behind the hips ${minThigh.toFixed(1)} deg`)
    // The first picture off the ground, up to 0.01 s after the push.
    assert.ok(pushKnee > 0 && pushKnee < 29, `knee still bent ${pushKnee.toFixed(1)} deg as the foot leaves`)
    assert.ok(bendKnee < 32, `knee still bent ${bendKnee.toFixed(1)} deg as the foot leaves on the way out`)
    assert.ok(trail < -0.6, `foot trails ${trail.toFixed(3)} statures behind the hips`)
    assert.ok(reach > 0.44, `foot reaches ${reach.toFixed(3)} statures ahead of the hips`)
    assert.ok(maxHeelZ > 0.59, `heel recovery height ${maxHeelZ.toFixed(3)} m`)
    // The arm folds as the hand comes up to the chin and opens as it
    // goes back past the hip. An elbow held at one angle reads as stiff.
    // Beside the hip it is far open: 20 to 30 deg of bend in two films.
    assert.ok(minElbow > 28 && minElbow < 82, `elbow opens to ${minElbow.toFixed(1)} deg beside the hip`)
    assert.ok(maxElbow > 110 && maxElbow < 128, `elbow closes to ${maxElbow.toFixed(1)} deg in front`)
    assert.ok(maxUpper - minUpper > 90, `shoulder arm swing span ${(maxUpper - minUpper).toFixed(1)} deg`)
    assert.ok(strikesChecked >= 6, `play ${play.index}: only ${strikesChecked} strikes`)
    assert.ok(driving.length && steady.length, `play ${play.index}: need driving and steady strikes`)
    assert.ok(avg(driving) < avg(steady) - 0.04,
      `play ${play.index}: driving strikes ${avg(driving).toFixed(3)} m, steady ${avg(steady).toFixed(3)} m`)
    strikes += strikesChecked
    checked++
  }
  assert.ok(checked, 'no sustained batter sprints')
  ctx.diagnostic(`${checked} sustained batter sprints, ${strikes} strikes`)
})

test('a runner\'s legs stay their own length through the lead and the run', (ctx) => {
  let leads = 0, runs = 0, longest = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const actor of play.actors) {
      if (actor.fielding || actor.track.length < 3) continue
      const batter = actor.id === play.batter
      const begin = batter ? timing.finish + 0.2 : actor.track[0][0]
      let led = false, ran = false
      for (let t = begin; t <= play.duration; t += 1 / 120) {
        const p = batter
          ? swingPose(play, actor, t, timing, park.base)
          : playerPose(play, actor, t, timing.contact, events, park.base)
        // Sliding and diving legs are posed whole, not stepped.
        if (p.slide || p.dive) continue
        const lead = !batter && t < 0
        for (const leg of p.legs) {
          const drawn = (leg.hip.distanceTo(leg.knee) + leg.knee.distanceTo(leg.ankle)) / (2 * leg.length)
          longest = Math.max(longest, drawn)
          // A walking leg lands straight a little ahead of its reach.
          assert.ok(drawn < (lead ? 1.02 : 1.06),
            `play ${play.index}, actor ${actor.id}, t=${t.toFixed(3)}: leg drawn at ${(100 * drawn).toFixed(1)}% of its length`)
        }
        if (lead) led = true
        else ran = true
      }
      if (led) leads++
      if (ran) runs++
    }
  }
  assert.ok(leads && runs, 'need runners leading off and runners running')
  ctx.diagnostic(`${leads} leads, ${runs} runs, longest leg drawn at ${(100 * longest).toFixed(1)}%`)
})

test('per-frame arm-leg opposition holds across sprinting batters, baserunners and outfielders', (ctx) => {
  const checked = new Set()
  let extensions = 0
  let weakest = 1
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
        // A man who checks his run has his arms out of step for a moment.
        if (r.speed < 4.5 || r.shuffle > 0.05 || r.drive < -0.1) continue
        const p = isBatter
          ? swingPose(play, actor, t, timing, park.base)
          : playerPose(play, actor, t, timing.contact, events, park.base)
        // Down into a slide he no longer runs.
        if (p.pelvis.z < 0.75 * profile(actor).stature) continue
        const along = forward(r.heading)
        const footLead = p.legs[0].ankle.clone().sub(p.legs[1].ankle).dot(along)
        const handOpp = p.arms[1].hand.clone().sub(p.arms[0].hand).dot(along)
        const elbowOpp = p.arms[1].elbow.clone().sub(p.arms[0].elbow).dot(along)
        samples.push([footLead, handOpp, elbowOpp])
        // His hands pass each other as his hips pass over the planted foot,
        // which is a little before his feet pass each other. On a tight curve they are
        // side by side a moment sooner.
        if (Math.abs(footLead) < 0.75) continue
        extensions++
        assert.ok(
          Math.sign(footLead) * handOpp > -0.03,
          `play ${play.index} actor ${actor.id} t=${t.toFixed(2)}: hands not opposing feet`,
        )
        // The arms can follow the feet by a hundredth of a second or two.
        assert.ok(
          footLead * elbowOpp > -0.03,
          `play ${play.index} actor ${actor.id} t=${t.toFixed(2)}: elbows not opposing feet`,
        )
      }
      if (samples.length >= 20) {
        checked.add(isBatter ? 'batter' : actor.fielding ? 'outfielder' : 'baserunner')
        // In motion capture the hands lead the feet by up to a tenth of a stride (stride.js).
        const together = Math.max(...[0, 1, 2, 3, 4].map((lag) => {
          const pairs = samples.slice(lag).map(([f], i) => [f, samples[i][1]])
          const dot = pairs.reduce((s, [f, h]) => s + f * h, 0)
          return dot / (Math.hypot(...pairs.map(([f]) => f)) * Math.hypot(...pairs.map(([, h]) => h)))
        }))
        weakest = Math.min(weakest, together)
        assert.ok(
          together > 0.8,
          `play ${play.index} actor ${actor.id}: weak arm-leg opposition correlation ${together.toFixed(2)}`,
        )
      }
    }
  }
  assert.equal(checked.size, 3, 'need sprints by batters, baserunners and outfielders')
  assert.ok(extensions, 'no full leg extensions')
  ctx.diagnostic(`${extensions} frames at full leg extension, weakest opposition ${weakest.toFixed(2)}`)
})

test('planted cleats do not slide across all running batters, baserunners and fielders', (ctx) => {
  let planted = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const actor of play.actors) {
      if (actor.fielding && (actor.id & 127) <= 2) continue
      const isBatter = actor.id === play.batter
      const start = isBatter ? timing.finish + 0.15 : 0
      const prev = [null, null]
      for (let t = start; t < play.duration - 0.02; t += 1 / 120) {
        const p = isBatter
          ? swingPose(play, actor, t, timing, park.base)
          : playerPose(play, actor, t, timing.contact, events, park.base)
        for (let i = 0; i < 2; i++) {
          const leg = p.legs[i]
          const flat = leg.print.z <= 0.092001 && Math.abs(leg.heel) < 0.01
          if (flat && prev[i]) {
            planted++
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
  assert.ok(planted, 'no consecutive frames with a planted cleat')
  ctx.diagnostic(`${planted} pairs of frames with a planted cleat`)
})

// A flat sole is only one way to be on the ground. A shoe rolled onto
// its toe or heel is touching it too, and one that travels while it
// touches is the sliding the eye picks up: a runner dragging a foot
// through his lead, a fielder skimming both shoes through a scoop.
// Follow the studs under the ball of the foot for as long as they stay
// down. A diving fielder is on the ground until he is back on his feet.
test('no shoe travels along the ground while it touches it', (ctx) => {
  let players = 0
  let longest = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const actor of play.actors) {
      if (actor.fielding && (actor.id & 127) <= 2) continue
      if (actor.track.length < 3) continue
      const isBatter = actor.id === play.batter
      const dives = events.filter((e) => e.actor === actor && e.diving)
      const prev = [null, null]
      const dragged = [0, 0]
      players++
      for (let t = isBatter ? timing.finish + 0.15 : 0; t < play.duration - 0.02; t += 1 / 120) {
        const p = isBatter
          ? swingPose(play, actor, t, timing, park.base)
          : playerPose(play, actor, t, timing.contact, events, park.base)
        const down =
          p.pelvis.z < 0.35 || dives.some((e) => t > e.at - 0.4 && t < (e.riseAt ?? e.at) + 1)
        for (let i = 0; i < 2; i++) {
          const leg = p.legs[i]
          const folded = leg.hip.distanceTo(leg.ankle) < 1.2 * leg.length
          const touching = !down && !folded && leg.ankle.z - soleHeight(leg.heel) < 0.004
          const studs = leg.ankle.clone().addScaledVector(forward(leg.toe), -studShift(leg.heel)).setZ(0)
          const step = touching && prev[i] ? studs.distanceTo(prev[i]) : 0
          dragged[i] = step < 0.0005 ? 0 : dragged[i] + step
          longest = Math.max(longest, dragged[i])
          // A man who turns while he waits rolls his toe round by up to a shoe's width.
          assert.ok(
            dragged[i] < 0.13,
            `play ${play.index} actor ${actor.id} leg ${i} dragged ${(dragged[i] * 100).toFixed(0)} cm by t=${t.toFixed(2)}`,
          )
          prev[i] = touching ? studs : null
        }
      }
    }
  }
  assert.ok(players, 'no moving players')
  ctx.diagnostic(`${players} players, longest drag ${(longest * 100).toFixed(1)} cm`)
})

// Find the time the recorded path passes each bag. Require travel on both
// sides and a turn toward the next base, excluding stops and straight run-throughs.
function roundedBases(track) {
  const d = park.base / Math.SQRT2
  const bags = [new V(d, d, 0), new V(0, 2 * d, 0), new V(-d, d, 0)]
  const turns = []
  for (const [i, bag] of bags.entries()) {
    let at, distance = Infinity
    for (let j = 1; j < track.length; j++) {
      const [start, a] = track[j - 1]
      const [end, b] = track[j]
      const segment = new Line3(new V(...a), new V(...b))
      if (end <= start || !segment.distanceSq()) continue
      const u = segment.closestPointToPointParameter(bag, true)
      const gap = segment.at(u, new V()).distanceTo(bag)
      if (gap < distance) {
        distance = gap
        at = start + (end - start) * u
      }
    }
    if (distance > 0.28) continue
    const here = poseAt(track, at).position
    const arrival = here.clone().sub(poseAt(track, at - 0.45).position)
    const departure = poseAt(track, at + 0.45).position.sub(here)
    if (Math.min(arrival.length(), departure.length()) < 0.7) continue
    const bend = Math.atan2(arrival.clone().cross(departure).z, arrival.dot(departure))
    if (bend > 0.25 && bend < Math.PI * 0.6) turns.push({ base: i + 1, bag, at })
  }
  return turns
}

test('rounding bases banks into the turn and touches every rounded bag with the inside (left) foot', (ctx) => {
  const checked = new Set()
  let turns = 0, mirrored = 0, runners = 0
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const actor of play.actors.filter((a) => !a.fielding)) {
      const corners = roundedBases(actor.track)
      if (!corners.length) continue
      const batter = actor.id === play.batter
      const mirror = batter ? Math.sign(actor.track[0][1][0]) || 1 : 1
      const first = batter ? timing.finish + 0.13 : actor.track[0][0] - 0.37
      const pose = (t) => batter
        ? swingPose(play, actor, t, timing, park.base)
        : playerPose(play, actor, t, timing.contact, events, park.base)
      for (const { base, bag, at } of corners) {
        const label = `play ${play.index}, actor ${actor.id}, base ${base}`
        const p = pose(at)
        if (batter) assert.equal(p.mirror, mirror)
        // The local right leg of a mirrored batter is the world left leg.
        const inside = p.legs[mirror === 1 ? 0 : 1]
        // The 18-inch bag is a square rotated 45 degrees. Check both
        // the ankle over its footprint and the cleat on the raised surface.
        const dx = Math.abs(inside.ankle.x * mirror - bag.x)
        const dy = Math.abs(inside.ankle.y - bag.y)
        assert.ok((dx + dy) / Math.SQRT2 <= 0.229, `${label}: inside foot missed`)
        fitToBase(inside, park.base)
        assert.ok(Math.abs(inside.ankle.z - 0.182) < 1e-6, `${label}: cleat off bag`)
        const r = gait(actor, at, first, {
          mirror, base: park.base, leadUntil: batter ? undefined : timing.contact, stature: profile(actor).stature,
        })
        const spine = p.neck.clone().sub(p.pelvis)
        const bank = -mirror * Math.atan2(spine.dot(across(r.heading)), spine.z) * deg
        assert.ok(bank > (base === 2 ? 22 : 14), `${label}: inward bank ${bank.toFixed(1)} deg`)
        // His belt goes over with him, the inside hip lower.
        const [left, right] = p.legs.map((leg) => leg.hip)
        const belt = mirror * Math.atan2(right.z - left.z, Math.hypot(right.x - left.x, right.y - left.y)) * deg
        assert.ok(belt > 0.25 * bank, `${label}: belt tips ${belt.toFixed(1)} deg, chest ${bank.toFixed(1)} deg`)
        checked.add(base)
        turns++
        if (mirror < 0) mirrored++
      }
      if (batter) continue
      runners++
      // Check arm clearance for the entire trip through successive turns.
      for (let t = corners[0].at - 1.05; t <= corners.at(-1).at + 1.1; t += 1 / 60) {
        const p = pose(t)
        for (const [j, arm] of p.arms.entries()) {
          assert.ok(arm.hand.toArray().every(Number.isFinite))
          assert.ok(arm.elbow.toArray().every(Number.isFinite))
          const { hip, knee } = p.legs[j]
          const closest = new Line3(hip, knee).closestPointToPoint(arm.hand, true, new V())
          assert.ok(arm.hand.distanceTo(closest) > 0.16)
        }
      }
    }
  }
  assert.ok(checked.size === 3 && mirrored && runners, 'need turns at all three bags, a mirrored batter and a baserunner')
  ctx.diagnostic(`${turns} rounded bases`)
})

test('a runner stealing from a primary lead pivots cleanly into acceleration without sliding or violating joint limits', (ctx) => {
  let checked = 0
  for (const play of plays) {
    for (const runner of play.actors.filter((a) => !a.fielding && a.id !== play.batter)) {
      checkSteal(play, runner)
      checked++
    }
  }
  assert.ok(checked, 'no baserunners to test on the steal track')
  ctx.diagnostic(`${checked} steal tracks`)
})

function checkSteal(play, baseRunner) {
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
  const stealPlay = { ball: play.ball, duration: 3.0, actors: [stealer] }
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

  // Top speed keeps a forward lean, well short of the start; braking into 2B leans back.
  const cruise = pose(1.6)
  const cruiseRun = runAt(1.6)
  const cruiseLean = Math.atan2(cruise.neck.clone().sub(cruise.pelvis).dot(forward(cruiseRun.heading)), cruise.neck.z - cruise.pelvis.z) * deg
  assert.ok(cruiseLean < driveLean - 10 && cruiseLean > 17 && cruiseLean < 26, `steal top-speed lean ${cruiseLean.toFixed(1)} deg`)

  const brake = pose(2.3)
  const brakeRun = runAt(2.3)
  const brakeLean = Math.atan2(brake.neck.clone().sub(brake.pelvis).dot(forward(brakeRun.heading)), brake.neck.z - brake.pelvis.z) * deg
  assert.ok(brakeLean < -4, `steal braking lean ${brakeLean.toFixed(1)} deg`)

  // Zero flat-foot slide and full 60 Hz skeleton joint-limit compliance.
  const prev = [null, null]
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
}
