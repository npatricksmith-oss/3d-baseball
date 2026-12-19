import test from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { PerspectiveCamera } from 'three'
import { framing, shotAt } from './camera.js'
import { solveArm, shoulderCap } from './arms.js'
import { profile } from './profiles.js'
import { playerPose } from './defense.js'
import { fitToBase, forward } from './motion.js'
import { review } from './review.js'
import { swingPose } from './swing.js'
import { ballAt, poseAt } from './tracks.js'

// Exercise the exporter too, without replacing the seed 1 reel used by other tests.
function replay(seed, select) {
  const cwd = mkdtempSync(join(tmpdir(), 'three-replay-'))
  try {
    execFileSync('cargo', [
      'run', '--quiet', '--locked', '--release', '--manifest-path', resolve('../sim/Cargo.toml'),
      '-p', 'bb_game', '--example', 'three_replay', '--', String(seed),
    ], { cwd })
    const { plays, park } = JSON.parse(readFileSync(join(cwd, 'public/replay.json')))
    const play = plays.find(typeof select === 'function' ? select : (p) => p.index === select)
    assert.ok(play, `missing regression play in game ${seed}`)
    const { events, timing, cues } = review(play)
    const pose = (e, t) => playerPose(play, e.actor, t, timing.contact, events, park.base)
    return { play, park, events, timing, cues, pose }
  } finally {
    rmSync(cwd, { recursive: true, force: true })
  }
}

function onFirst(pose, park) {
  const d = park.base / Math.SQRT2
  return pose.legs.some((leg) => {
    fitToBase(leg, park.base)
    return Math.hypot(leg.ankle.x - d, leg.ankle.y - d) < 0.16 &&
      Math.abs(leg.ankle.z - 0.182) < 1e-6
  })
}

function glove(pose) {
  return pose.arms[pose.gloveArm]
}

test('58 / 3 keeps a foot on first for a short force', () => {
  const { events, pose, park } = replay(58, 3)
  const e = events[1]
  assert.equal(e.base, 1)
  assert.ok(e.stretchDistance < 1.1)
  const receiver = pose(e, e.at)
  assert.ok(onFirst(receiver, park))
  let prev
  for (let i = -42; i <= 90; i++) {
    const p = pose(e, e.at + i / 120)
    const [a, b] = p.legs
    assert.ok(a.ankle.distanceTo(b.ankle) > 0.2)
    for (const [j, leg] of p.legs.entries()) {
      const other = prev?.legs[j]
      if (other && leg.print.z === 0.092 && other.print.z === 0.092)
        assert.ok(other.print.distanceTo(leg.print) < 1e-8)
    }
    prev = p
  }
  assert.ok(glove(receiver).hand.distanceTo(e.point) < 1e-6)
})

test('13 / 47 shows Wright’s out on the recorded touch after the pickup', () => {
  const game = replay(13, 47)
  const { events, cues, pose, park, play } = game
  assert.equal(events.length, 1)
  const [pickup] = events
  const [touch] = play.catches[0].touches
  assert.equal(touch.base, 1)
  assert.equal(touch.at.toFixed(3), '3.463')
  assert.deepEqual(cues.at(-1), { t: touch.at, name: 'Touch' })
  assert.ok(!onFirst(pose(pickup, pickup.at), park))
  for (let i = 0; i <= 17; i++)
    assert.ok(onFirst(pose(pickup, touch.at + i / 120), park))
  assert.ok(!onFirst(pose(pickup, touch.at + 0.48), park))
  visible(game, 0, touch.at)
})

test('110 / 45 keeps Morales’s liner in the closed glove through the last frame', () => {
  const { events, play, pose } = replay(110, 45)
  const [e] = events
  assert.ok(e.terminal && e.caughtInAir && e.diving)
  const root = (t) => poseAt(e.actor.track, t).position
  assert.ok(root(e.at).distanceTo(root(play.duration)) > 0.75)
  for (let i = 0; i <= 90; i++) {
    const t = e.at + (play.duration - e.at) * i / 90
    const fielder = pose(e, t)
    assert.ok(glove(fielder).hand.distanceTo(ballAt(play.ball, t)) < 0.035)
    if (t > e.at + 0.08) assert.ok(fielder.glove.close > 0.8)
  }
})

test('108 / 12 reaches the diving pickup with the body and keeps both arms in proportion', () => {
  const { events, pose } = replay(108, 12)
  const [e] = events
  assert.ok(e.diving)
  assert.ok(glove(pose(e, e.at)).hand.distanceTo(e.point) < 0.1)
  const { stature } = profile(e.actor)
  const previous = []
  for (let i = -24; i <= 36; i++) {
    const p = pose(e, e.at + i / 60)
    assert.ok(p.neck.distanceTo(p.pelvis) < 0.68)
    for (const [j, arm] of p.arms.entries()) {
      const cap = shoulderCap(p, arm)
      assert.ok(arm.shoulder.distanceTo(arm.hand) < 0.8)
      solveArm(arm, cap, j ? 1 : -1, stature, j === p.gloveArm ? p.glove : null)
      const upper = arm.elbow.clone().sub(cap)
      const lower = arm.wrist.clone().sub(arm.elbow)
      const bend = upper.angleTo(lower)
      if (previous[j]) {
        assert.ok(upper.angleTo(previous[j].upper) < 0.45)
        assert.ok(Math.abs(bend - previous[j].bend) < 0.46)
      }
      previous[j] = { upper, bend }
      if (i >= 0 && i < 12) {
        assert.ok(p.legs[j].knee.z > 0.075 && p.legs[j].knee.z < 0.125)
        assert.ok(p.legs[j].ankle.z > 0.2)
      }
    }
  }
  const stand = pose(e, e.riseAt + 0.115)
  const plant = stand.legs[stand.gloveArm].ankle
  assert.ok(plant.z < 0.095)
  assert.ok(plant.distanceTo(pose(e, e.riseAt + 0.16).legs[stand.gloveArm].ankle) < 0.001)
})

function visible({ play, events, timing }, index, t) {
  const shot = shotAt('broadcast', t, timing, events)
  assert.deepEqual(shot, { mode: 'fielder', index })
  const { position, target, fov } = framing(play, t, shot, 16 / 9, events)
  const camera = new PerspectiveCamera(fov, 16 / 9, 0.1, 500)
  camera.up.set(0, 0, 1)
  camera.position.copy(position)
  camera.lookAt(target)
  camera.updateMatrixWorld()
  const { x, y, z } = ballAt(play.ball, t).project(camera)
  assert.ok(Math.abs(x) < 0.93 && Math.abs(y) < 0.93 && Math.abs(z) < 1)
}

test('17 / 29 Broadcast leaves room above Collins’s high fly at 16:9', () => {
  const game = replay(17, 29)
  const [e] = game.events
  assert.ok(e.height > 2.79)
  visible(game, 0, e.at)
})

test('17 / 29 lifts the lead knee, folds the web in front and bends into the landing', () => {
  const { pose, events: [e] } = replay(17, 29)
  const caught = pose(e, e.at)
  assert.ok(glove(caught).hand.distanceTo(e.point) < 1e-6)
  const lead = (p) => p.legs[p.gloveArm]
  const kneeBend = ({ hip, knee, ankle }) => knee.clone().sub(hip).angleTo(ankle.clone().sub(knee))
  assert.ok(kneeBend(lead(caught)) > 1.1)
  assert.ok(lead(caught).ankle.z > caught.legs[1 - caught.gloveArm].ankle.z + 0.08)
  const landing = lead(pose(e, e.at + 0.36))
  assert.ok(landing.ankle.z < 0.1 && kneeBend(landing) > 0.76)
  let previous
  for (let i = -21; i <= 23; i++) {
    const p = pose(e, e.at + i / 60)
    const arm = glove(p)
    const cap = shoulderCap(p, arm)
    solveArm(arm, cap, p.gloveArm ? 1 : -1, profile(e.actor).stature, p.glove)
    const forearm = arm.wrist.clone().sub(arm.elbow)
    if (previous) assert.ok(forearm.angleTo(previous) < 0.46)
    previous = forearm
  }
})

test('14 / 54 plants on second without a sudden drop off the edge', () => {
  const { play, timing, park } = replay(14, 54)
  const runner = play.actors.find((a) => a.id === play.batter)
  const step = (t) => {
    const leg = swingPose(play, runner, t, timing, park.base).legs[1]
    fitToBase(leg, park.base)
    return leg
  }
  let prev = step(11.03)
  for (let j = 1; j <= 120; j++) {
    const leg = step(11.03 + j / 1000)
    assert.ok(Math.abs(leg.ankle.z - prev.ankle.z) < 0.006)
    prev = leg
  }
  // Howard used to step over the bag and land on the dirt. He now
  // holds the same flat print on top of second throughout the turn.
  assert.equal(prev.ankle.z, 0.182)
  assert.deepEqual(step(11.07).ankle, prev.ankle)
})

test('159 / 37 Broadcast cuts from first to the covering pitcher before Receive', () => {
  const game = replay(159, 37)
  const { events, timing, cues } = game
  const at = cues.find((c) => c.name === 'Receive').t
  assert.equal(events[1].actor.id & 127, 1)
  assert.equal(shotAt('broadcast', events[0].throwAt, timing, events).index, 0)
  const pitcher = game.pose(events[1], at)
  const pocket = glove(pitcher).hand
  assert.ok(pocket.distanceTo(events[1].point) < 1e-6)
  assert.ok(pocket.clone().sub(pitcher.neck).dot(forward(pitcher.chest)) > 0.25)
  visible(game, 1, at - 1 / 60)
  visible(game, 1, at)
})

test('13 / 26 brings the web up gradually from a fully stretched pickup', () => {
  const { events, pose } = replay(13, 26)
  const [event] = events
  const { stature } = profile(event.actor)
  function bend(t) {
    const p = pose(event, t)
    const arm = glove(p)
    const cap = shoulderCap(p, arm)
    solveArm(arm, cap, p.gloveArm ? 1 : -1, stature, p.glove)
    const upper = arm.elbow.clone().sub(cap)
    const fore = arm.wrist.clone().sub(arm.elbow)
    return (upper.angleTo(fore) * 180) / Math.PI
  }
  assert.ok(bend(event.at) < 18)
  assert.ok(bend(event.at + 0.17) > 105)
  for (let i = 0; i < 54; i++) {
    const t = event.at + i / 240
    assert.ok(Math.abs(bend(t + 1 / 60) - bend(t)) < 29)
  }
})

test('underhand feeds leave a palm facing up, including on the running turn', () => {
  // First baseman to covering pitcher, then second baseman to shortstop.
  for (const [seed, from, to] of [[48, 3, 1], [9, 4, 6]]) {
    const { events, play, pose } = replay(seed, (p) => {
      const [pickup, receiver] = p.catches
      return (
        pickup?.throwAt != null &&
        (pickup.id & 127) === from &&
        (receiver?.id & 127) === to &&
        ballAt(p.ball, pickup.throwAt).z < 1.25
      )
    })
    const [event] = events
    assert.ok(event.throwAt && ballAt(play.ball, event.throwAt).z < 1.25)
    const position = (dt) => poseAt(event.actor.track, event.at + dt).position
    const approach = position(0.05).sub(position(-0.05))
    assert.ok(approach.length() > 0.6 && approach.angleTo(event.target) > 1, 'running turn')
    const { stature } = profile(event.actor)
    function sample(dt) {
      const p = pose(event, event.throwAt + dt)
      const side = p.gloveArm ? -1 : 1
      const arm = p.arms[1 - p.gloveArm]
      const cap = shoulderCap(p, arm)
      solveArm(arm, cap, side, stature)
      return arm
    }
    const release = sample(0)
    assert.ok(release.hand.distanceTo(ballAt(play.ball, event.throwAt)) < 1e-6)
    assert.ok(release.hand.z > release.wrist.z + 0.04)
    assert.ok(release.hand.z > release.elbow.z - 0.04)
    assert.ok(sample(-0.035).hand.z < release.hand.z)
    assert.ok(sample(0.055).hand.z > release.hand.z + 0.1)
    const side = pose(event, event.throwAt).gloveArm ? -1 : 1
    assert.ok(-side * release.palm.elements[10] > 0.83)
  }
})
