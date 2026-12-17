import test from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { PerspectiveCamera } from 'three'
import { framing, shotAt } from './camera.js'
import { playerPose } from './defense.js'
import { fitToBase, forward } from './motion.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

// Exercise the exporter too, without replacing the seed 1 reel used by other tests.
function replay(seed, index) {
  const cwd = mkdtempSync(join(tmpdir(), 'three-replay-'))
  try {
    execFileSync('cargo', [
      'run', '--quiet', '--locked', '--release', '--manifest-path', resolve('../sim/Cargo.toml'),
      '-p', 'bb_game', '--example', 'three_replay', '--', String(seed),
    ], { cwd })
    const { plays, park } = JSON.parse(readFileSync(join(cwd, 'public/replay.json')))
    const play = plays.find((p) => p.index === index)
    const { events, timing, cues } = review(play)
    const pose = (e, t) => playerPose(play, e.actor, t, timing.contact, events)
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
  assert.ok(onFirst(pose(pickup, touch.at), park))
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
  for (let i = -24; i <= 24; i++) {
    const fielder = pose(e, e.at + i / 60)
    assert.ok(fielder.neck.distanceTo(fielder.pelvis) < 0.68)
    for (const { shoulder, hand } of fielder.arms)
      assert.ok(shoulder.distanceTo(hand) < 0.8)
  }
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
