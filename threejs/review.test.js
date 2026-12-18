import { ballAt, poseAt } from './tracks.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { PerspectiveCamera, Vector3 } from 'three'
import { chaseAt, framing, shotAt } from './camera.js'
import { playerPose } from './defense.js'
import { inning } from './inning-fixture.js'
import { fieldingAt } from './tags.js'
import { review } from './review.js'
import { recordedPlay, relayPlay, scoringDouble } from './replay-fixtures.js'
import { setupStart, swingBat, swingPose } from './swing.js'
import { runningPlays } from './running-fixtures.js'
import { fitToBase } from './motion.js'

const { plays, park } = JSON.parse(readFileSync('public/replay.json'))
const withRelay = [...plays, relayPlay()]

test('seeking in either direction returns to the same shot and receiver', () => {
  for (const play of withRelay) {
    const { cues, timing, events } = review(play)
    const evaluate = (t) => {
      const shot = shotAt('broadcast', t, timing, events)
      return { shot, ...framing(play, t, shot, 16 / 9, events) }
    }
    assert.equal(evaluate(timing.contact).shot.mode, 'duel')
    assert.equal(evaluate(timing.finish + 0.13).shot.mode, 'side')
    const forward = cues.map(({ t }) => evaluate(t))
    assert.deepEqual(
      cues
        .slice()
        .reverse()
        .map(({ t }) => evaluate(t))
        .reverse(),
      forward,
    )
    events.forEach((e, i) => {
      assert.deepEqual(evaluate(e.at).shot, { mode: 'fielder', index: i })
      if (i) assert.equal(shotAt('receiver', e.at, timing, events).index, i)
      assert.equal(shotAt('fielder', e.at, timing, events).index, 0)
    })
  }
})

test('close views keep the barrel, pitch release and catches in frame', () => {
  const camera = new PerspectiveCamera(39, 16 / 9, 0.1, 500)
  camera.up.set(0, 0, 1)
  for (const play of withRelay) {
    const { timing, events } = review(play)
    const hitter = play.actors.find((a) => a.id === play.batter)
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    function visible(mode, t, point) {
      const shot = shotAt(mode, t, timing, events)
      const { position, target, fov } = framing(play, t, shot, camera.aspect, events)
      camera.fov = fov
      camera.position.copy(position)
      camera.lookAt(target)
      camera.updateProjectionMatrix()
      camera.updateMatrixWorld()
      const { x, y, z } = point.clone().project(camera)
      assert.ok(
        Math.max(Math.abs(x), Math.abs(y), Math.abs(z)) < 1,
        mode + ' on ' + play.index + ' at ' + t,
      )
    }
    for (let t = setupStart; t < timing.finish; t += 1 / 60) {
      const bat = swingBat(play, hitter, t)
      const tip = new Vector3(0.8636, 0, 0).applyQuaternion(bat.rotation).add(bat.position)
      visible('side', t, tip)
      if (Math.abs(t) < 0.45) {
        const pose = playerPose(play, pitcher, t, timing.contact, events)
        visible('pitcher', t, pose.arms[1 - pose.gloveArm].hand)
      }
    }
    for (const e of events) {
      if (!e.reachOnly) visible('broadcast', e.at, e.point)
    }
  }
})

test('a stop or relay does not flip a player through a half-turn', () => {
  for (const play of withRelay) {
    const { timing, events } = review(play)
    for (const actor of play.actors) {
      if (actor.id === play.batter) continue
      let previous
      for (let i = 0; i <= play.duration * 100; i++) {
        const current = playerPose(play, actor, i / 100, timing.contact, events)
        if (previous) {
          for (const key of ['hips', 'chest', 'head']) {
            const change = Math.cos(current[key] - previous[key])
            assert.ok(change > 0.78, key + ' on play ' + play.index + ' at ' + i / 100)
          }
        }
        previous = current
      }
    }
  }
})

test('the infield overview includes the catcher, the corners and outfielders', () => {
  const play = plays[2]
  for (const aspect of [16 / 9, 4 / 3, 390 / 662]) {
    const { position, target, fov } = framing(play, 0, { mode: 'field' }, aspect, [])
    const camera = new PerspectiveCamera(fov, aspect, 0.1, 500)
    camera.up.set(0, 0, 1)
    camera.position.copy(position)
    camera.lookAt(target)
    camera.updateMatrixWorld()
    for (const actor of play.actors) {
      const root = new Vector3(...actor.track[0][1])
      for (const height of [0, 2.2]) {
        const p = root.clone().setZ(height).project(camera)
        assert.ok(Math.max(Math.abs(p.x), Math.abs(p.y)) < 0.97)
      }
    }
  }
})

function checkGameView(play) {
  const camera = new PerspectiveCamera(39, 1, 0.1, 500)
  camera.up.set(0, 0, 1)
  const { timing, events } = review(play)
  const hitter = play.actors.find((a) => a.id === play.batter)
  assert.equal(shotAt('game', timing.contact, timing, events).mode, 'box')
  assert.equal(shotAt('game', timing.contact + 0.15, timing, events).mode, 'chase')
  for (const aspect of [16 / 9, 4 / 3, 390 / 662]) {
    for (let i = -144; i <= Math.ceil(play.duration * 60); i++) {
      const t = Math.min(i / 60, play.duration)
      const shot = shotAt('game', t, timing, events)
      const ball = fieldingAt(play, events, t, timing.contact)?.ball ?? ballAt(play.ball, t)
      const { position, target, fov } = framing(play, t, shot, aspect, events, { ball })
      camera.aspect = aspect
      camera.fov = fov
      camera.updateProjectionMatrix()
      camera.position.copy(position)
      camera.lookAt(target)
      camera.updateMatrixWorld()
      const check = (point) => {
        const v = point.project(camera)
        assert.ok(
          Math.max(Math.abs(v.x), Math.abs(v.y)) < 0.96 && Math.abs(v.z) < 1,
          `play ${play.index} at ${t} in ${shot.mode} (aspect ${aspect}): ${v.toArray()}`,
        )
      }
      check(ball)
      if (shot.mode === 'box') {
        const bat = swingBat(play, hitter, t)
        if (bat) check(new Vector3(0.8636, 0, 0).applyQuaternion(bat.rotation).add(bat.position))
      }
      if (shot.mode === 'base') check(events[shot.index].bag.clone())
    }
  }
}

test('Game view keeps the bat, live ball and receiving bag in the shot', () => {
  for (const play of plays) checkGameView(play)
})

test('Game view cuts sooner for a steep pop-up than a level hit at the same speed', () => {
  const cut = (vy, vz) => {
    const ball = [
      [0, [0, 0.5, 1], [0, vy, vz]],
      [0.2, [0, 0.5 + vy * 0.2, 1 + vz * 0.2], [0, vy, vz]],
    ]
    return chaseAt({ ...plays[0], ball }, { contact: 0, finish: 0.2 })
  }
  assert.ok(cut(0, 30) < cut(30, 0))
})

for (const [seed, number] of [[1, 1], [1, 3], [6, 1], [18, 1], [22, 1], [23, 1]]) {
  test(`Game view keeps high flies and pop-ups in frame at 60 Hz (seed ${seed}, inning ${number})`, () => {
    const flies = inning(seed, number).filter((p) => p.ball.some(([, point]) => point[2] > 10))
    assert.ok(flies.length > 0)
    for (const play of flies) checkGameView(play)
  })
}

test('seed 4 play 22 follows the receiver away from second in Game view', () => {
  const play = recordedPlay(4, 22)
  const { timing, events } = review(play)
  const receiver = events.at(-1)
  assert.equal(receiver.base, 2)
  const shot = (t) => shotAt('game', t, timing, events).mode
  assert.equal(shot(receiver.at), 'base')
  checkGameView(play)
  assert.equal(shot(play.duration), 'chase')
  assert.equal(shot(receiver.at), 'base')
})

test('23 / 254 Lead runner keeps both feet and second in view on the corrected double', () => {
  const play = runningPlays(23).find((p) => p.index === 254)
  const actor = play.actors.find((a) => a.id === play.batter)
  const { timing, events } = review(play)
  const aspect = 16 / 9
  const second = new Vector3(0, park.base * Math.SQRT2, 0.09)
  for (const t of [10.37, 10.5, 11, 10.37]) {
    const shot = shotAt('runner', t, timing, events)
    const { position, target, fov } = framing(play, t, shot, aspect, events, park)
    const camera = new PerspectiveCamera(fov, aspect, 0.1, 500)
    camera.up.set(0, 0, 1)
    camera.position.copy(position)
    camera.lookAt(target)
    camera.updateMatrixWorld()
    const pose = swingPose(play, actor, t, timing, park.base)
    const points = [second.clone()]
    for (const leg of pose.legs) {
      fitToBase(leg, park.base)
      const foot = leg.ankle.clone()
      foot.x *= pose.mirror
      points.push(foot)
    }
    for (const point of points) {
      const { x, y, z } = point.project(camera)
      assert.ok(Math.max(Math.abs(x), Math.abs(y)) < 0.92 && Math.abs(z) < 1, `clipped at ${t} s`)
    }
  }
})

test('the runner lens stays on the same player through turns and falls back to the batter', () => {
  const camera = new PerspectiveCamera(34, 1, 0.1, 500)
  camera.up.set(0, 0, 1)
  for (const [play, id] of [
    [plays.find((p) => p.index === 7), 1],
    [scoringDouble(), 259],
    [plays.find((p) => p.index === 33), 5],
  ]) {
    const runner = play.actors.find((a) => a.id === id)
    for (const aspect of [16 / 9, 4 / 3, 390 / 662]) {
      for (let t = -1.5; t <= play.duration; t += 1 / 30) {
        const { position, target, fov } = framing(play, t, { mode: 'runner' }, aspect, [])
        camera.position.copy(position)
        camera.fov = fov
        camera.aspect = aspect
        camera.lookAt(target)
        camera.updateProjectionMatrix()
        camera.updateMatrixWorld()
        for (const height of [0, 2.05]) {
          const point = poseAt(runner.track, t).position.setZ(height).project(camera)
          assert.ok(Math.max(Math.abs(point.x), Math.abs(point.y)) < 0.92 && Math.abs(point.z) < 1)
        }
      }
    }
  }
})
