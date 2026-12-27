import assert from 'node:assert/strict'
import test from 'node:test'
import { PerspectiveCamera, Vector3 as V } from 'three'
import { framing } from './camera.js'
import { playerPose } from './defense.js'
import { soleHeight } from './legs.js'
import { fitToBase } from './motion.js'
import { coachBox, coachPose, signAt, thirdCoach } from './third-coach.js'
import { review } from './review.js'
import { inning } from './pool-games.js'
import { wholeGame } from './pool-games.js'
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

// Issue #119: a runner who stays at second or third on a close play slides
// in. The export gives the slide (play.slides); the viewer puts him down.
test('a runner sliding into second or third goes down feet first, facing the bag, and is up on time', () => {
  let checked = 0
  const bags = { 2: new V(0, 2 * d, 0), 3: new V(-d, d, 0) }
  const from = { 2: new V(d, d, 0), 3: new V(0, 2 * d, 0) }
  for (const baseNo of [2, 3]) {
    const bag = bags[baseNo]
    const dir = bag.clone().sub(from[baseNo]).normalize()
    // Running at 8 m/s, off his feet 3.4 m out, body on the bag 0.5 s later.
    const [start, at, end, up] = [3, 3.43, 3.5, 4.1]
    const track = [[0, from[baseNo].toArray(), 0]]
    for (let i = 0; i <= 10; i++) {
      const u = i / 10
      const left = 3.4 * (1 - u) ** 1.5
      track.push([start + (end - start) * u, bag.clone().addScaledVector(dir, -left).toArray(), 0])
    }
    track.push([end + 3, bag.toArray(), 0])
    const runner = { id: 3, fielding: false, track }
    const play = { ball: [[0, [0, 0, 0], [0, 0, 0]]], duration: end + 3, actors: [runner] }
    const pose = (t) => playerPose(play, runner, t, 0.3, [], base)
    // One who runs in on his feet sinks on his knees as he stops, and has come up again
    // after 0.9 s. The one who slid is up at once.
    const [running, standing] = [pose(start - 0.5), pose(up + 0.9)]
    play.slides = [{ runner: runner.id, base: baseNo, start, at, end, up }]
    assert.deepEqual(pose(start - 0.5), running, 'on his feet until he leaves them')
    assert.deepEqual(pose(up + 0.9), standing, 'he stands like any other runner')
    assert.ok(Math.abs(pose(up + 0.4).pelvis.z - standing.pelvis.z) < 0.02, 'up when the simulation has him up')
    // The last running stride gives way to a raised leading heel.
    // Check the whole descent, including the part before he sits down.
    let extended = 0
    for (let t = start; t < at; t += 1 / 120) {
      const p = pose(t)
      const [left, right] = p.legs
      if (p.pelvis.z < 0.35 || right.ankle.clone().sub(left.ankle).dot(dir) < 0.48) continue
      extended++
      assert.ok(right.ankle.z - soleHeight(right.heel) > 0.004, 'the leading heel clears the dirt')
    }
    assert.ok(extended, 'the leading foot comes forward before the runner sits down')
    const touch = pose(at)
    const [left, right] = touch.arms
    // The arm over the leading leg is thrown up in front, the other hand goes
    // down behind him (MOTION-REFERENCES.md, "Runners beside real players").
    for (const joint of ['hand', 'elbow'])
      assert.ok(right[joint].clone().sub(left[joint]).dot(dir) > 0.05, 'right arm out over the right leg')
    assert.ok(right.hand.z > touch.neck.z && left.hand.z < 0.15, 'one arm up and one hand on the dirt')
    assert.ok(touch.pelvis.z < 0.3, `seat ${touch.pelvis.z.toFixed(2)} m up at the touch`)
    // His seat trails on the side he came from, and his leading foot is at the bag.
    assert.ok(touch.pelvis.clone().sub(bag).dot(dir) < -0.6)
    for (const leg of touch.legs) fitToBase(leg, base)
    assert.ok(touch.legs.some(({ ankle }) => ankle.clone().setZ(0).distanceTo(bag) < 0.15),
      'the leading foot is on the bag at the touch')
    const down = pose(end)
    assert.ok(down.pelvis.z < 0.3 && down.pelvis.clone().sub(bag).dot(dir) < -0.6)
    checked++
  }
  assert.ok(checked)
})

// Found by what happens in them: every slide in these whole games.
test('every exported slide is drawn low at its touch and names a runner on his way to that base', () => {
  let slides = 0
  let touched = 0
  let stopped = 0
  const bags = { 2: new V(0, 2 * d, 0), 3: new V(-d, d, 0), 4: new V() }
  for (const seed of [1, 2]) {
    for (const play of wholeGame(seed).plays) {
      for (const slide of play.slides ?? []) {
        slides++
        const runner = play.actors.find((a) => !a.fielding && a.id === slide.runner)
        assert.ok(runner, 'the slide names a runner in the play')
        assert.ok(bags[slide.base], `a slide into base ${slide.base}`)
        assert.ok(slide.start < slide.end && Math.abs(slide.up - slide.end - 0.6) < 1e-3)
        if (slide.at == null) continue
        assert.ok(slide.start < slide.at && slide.at <= slide.end + 1e-3)
        // Up to speed only a step or so from the bag, he has no room to get
        // down and is drawn on his feet (slideIn in field-slide.js).
        if (poseAt(runner.track, slide.start).position.distanceTo(bags[slide.base]) >= 1.5) {
          touched++
          const { timing, events } = review(play)
          const pose = playerPose(play, runner, slide.at, timing?.contact ?? 0.3, events, base)
          assert.ok(pose.pelvis.z < 0.35, `seed ${seed} play ${play.index}: seat ${pose.pelvis.z.toFixed(2)} m up`)
        }
        // Home does not stop him (issue #135): he comes to rest past it, on the line from third.
        const rest = slide.base === 4 ? new V(...slide.to) : bags[slide.base]
        if (slide.base === 4) assert.ok(rest.x > 0 && Math.abs(rest.x + rest.y) < 0.01 && rest.length() < 6)
        // The track has a sample every 0.1 s: he is at rest there by the next one,
        // unless the play ended (the third out elsewhere) with his foot on the bag.
        if (runner.track.at(-1)[0] <= slide.end + 1e-3) continue
        stopped++
        const off = (t) => poseAt(runner.track, t).position.distanceTo(rest)
        // Head first he slides on past second or third, no farther than the men on film, and
        // comes back to it (docs/calibration/2026-12-27-past-the-base.md).
        const past = slide.headFirst && slide.base < 4
        assert.ok(off(slide.end + 0.1) < (past ? 1.65 : 0.05), `seed ${seed} play ${play.index}: ${off(slide.end + 0.1)} m from it`)
        if (past && runner.track.at(-1)[0] > slide.end + 1.5) assert.ok(off(slide.end + 1.5) < 0.05, `seed ${seed} play ${play.index}: not back on it`)
      }
    }
  }
  assert.ok(slides >= 5 && touched >= 5 && stopped >= 5,
    `${slides} slides, ${touched} touched the bag, ${stopped} stopped on it`)
})

test('every exported sign identifies the runner and keeps his choice separate', () => {
  const signs = new Set()
  let overrides = 0
  // He goes against the sign about once in two games.
  for (let seed = 0; seed < 16; seed++) {
    for (const play of wholeGame(seed).plays) {
      for (const sign of play.homeDecisions) {
        assert.deepEqual(Object.keys(sign).sort(), ['at', 'go', 'runner', 'runnerGo'])
        assert.ok(play.actors.some((a) => !a.fielding && a.id === sign.runner))
        assert.equal(typeof sign.runnerGo, 'boolean')
        assert.equal(typeof sign.go, 'boolean')
        assert.ok(sign.at >= 0 && sign.at <= play.duration)
        // A runner can look twice at one instant. The sign shown is the last one.
        assert.equal(signAt(play, sign.at), play.homeDecisions.findLast((s) => s.at === sign.at))
        signs.add(sign.go)
        if (sign.go !== sign.runnerGo) overrides++
      }
    }
    if (seed >= 4 && signs.size === 2 && overrides > 0) break
  }
  assert.equal(signs.size, 2)
  assert.ok(overrides > 0)
})
