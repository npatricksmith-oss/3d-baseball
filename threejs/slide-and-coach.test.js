import assert from 'node:assert/strict'
import test from 'node:test'
import { PerspectiveCamera, Vector3 as V } from 'three'
import { framing } from './camera.js'
import { playerPose } from './defense.js'
import { fitToBase } from './motion.js'
import { coachBox, coachPose, signAt, thirdCoach } from './third-coach.js'
import { review } from './review.js'
import { inning } from './inning-fixture.js'
import { poseAt } from './tracks.js'

const base = 27.432
const d = base / Math.SQRT2

test('both signs are visible, independent of the response and safe to seek', () => {
  let checked = 0
  for (const team of [0, 256]) {
    const runner = { id: team + 1, fielding: false, track: [
      [0, [0, 2 * d, 0], 0], [4, [-d, d, 0], 0], [8, [0, 0, 0], 0],
    ] }
    const play = { actors: [runner], batter: runner.id, bat: [] }
    const actor = thirdCoach(play)
    assert.equal(actor.id & 256, team)
    const pose = (t) => coachPose(play, actor, t, base)
    const neutral = pose(3.75)
    assert.equal(signAt(play, 3.75), null)
    const signs = [false, true].map((go, i) =>
      ({ at: 3.5 + i, runner: runner.id, go, runnerGo: !go }))
    play.homeDecisions = signs
    const cues = review({ ...play, duration: 6, pitch: { call: 'Take', decision: 0.2 },
      bat: [[0]], catches: [] }).cues.filter((c) => c.name === 'Coach')
    assert.equal(cues.length, signs.length)
    for (const [i, sign] of signs.entries()) {
      assert.equal(signAt(play, cues[i].t), sign)
      assert.ok(cues[i].t >= sign.at + 0.17)
      const t = sign.at + 0.25
      assert.deepEqual(signAt(play, t), sign)
      const p = pose(t)
      assert.deepEqual(p.pelvis.clone().setZ(0), coachBox(base))
      if (!sign.go) assert.ok(p.arms.every((a) => a.hand.z > p.neck.z + 0.3))
      else assert.ok(p.arms[1].hand.distanceTo(pose(t + 0.35).arms[1].hand) > 0.85)
      sign.runnerGo = sign.go
      assert.deepEqual(pose(t), p, 'the runner cannot redirect the signal')
      for (const aspect of [0.65, 1.78]) {
        const shot = { mode: 'broadcast-coach', runner: sign.runner }
        const { position, target, fov } = framing(play, t, shot, aspect, [])
        const camera = new PerspectiveCamera(fov, aspect)
        camera.up.set(0, 0, 1)
        camera.position.copy(position)
        camera.lookAt(target)
        camera.updateMatrixWorld()
        for (const v of [poseAt(runner.track, t).position, ...p.arms.map((a) => a.hand)]) {
          const q = v.clone().project(camera)
          assert.ok(Math.max(Math.abs(q.x), Math.abs(q.y)) < 1)
        }
      }
      checked++
    }
    const raised = pose(3.75)
    signs.splice(1, 0, { ...signs[0], at: 3.75 })
    assert.deepEqual(pose(3.75), raised)
    assert.deepEqual(pose(3.49), neutral)
    assert.deepEqual(pose(6), neutral)
  }
  assert.ok(checked)
})

test('close force follow-through stays low, plants the leading heel and recovers', () => {
  let checked = 0
  for (const delay of [0.12, 0.48]) {
    const bag = new V(0, 2 * d, 0)
    const at = 3.2
    const end = at + delay
    const runner = { id: 3, fielding: false, track: [
      [0, [d, d, 0], 0], [at, [4.25 * delay, 2 * d - 4.25 * delay, 0], 0],
      [end, bag.toArray(), 0],
    ] }
    const play = { ball: [[0, [0, 0, 0], [0, 0, 0]]], duration: end + 2, actors: [runner] }
    const pose = (t) => playerPose(play, runner, t, 0.3, [], base)
    const before = pose(1)
    const standing = pose(end + 1.3)
    play.pivotSlide = { at, end, runner: runner.id }
    const slide = pose(end)
    assert.ok(slide.pelvis.z < 0.25)
    assert.ok(slide.pelvis.distanceTo(bag) > 0.7)
    assert.deepEqual(pose(end + 1.3), standing)
    assert.deepEqual(pose(1), before)
    assert.deepEqual(pose(end), slide)
    for (const leg of slide.legs) fitToBase(leg, base)
    assert.ok(slide.legs.some(({ ankle }) =>
      ankle.z > 0.15 && ankle.z < 0.23 && ankle.clone().setZ(0).distanceTo(bag) < 0.12))
    checked++
  }
  assert.ok(checked)
})

test('every exported sign identifies the runner and keeps his choice separate', () => {
  const signs = new Set()
  let overrides = 0
  for (let seed = 0; seed < 16; seed++) {
    for (const play of inning(seed)) {
      for (const sign of play.homeDecisions) {
        assert.deepEqual(Object.keys(sign).sort(), ['at', 'go', 'runner', 'runnerGo'])
        assert.ok(play.actors.some((a) => !a.fielding && a.id === sign.runner))
        assert.equal(typeof sign.runnerGo, 'boolean')
        assert.equal(typeof sign.go, 'boolean')
        assert.ok(sign.at >= 0 && sign.at <= play.duration)
        assert.equal(signAt(play, sign.at), sign)
        signs.add(sign.go)
        if (sign.go !== sign.runnerGo) overrides++
      }
    }
    if (seed >= 4 && signs.size === 2 && overrides > 0) break
  }
  assert.equal(signs.size, 2)
  assert.ok(overrides > 0)
})
