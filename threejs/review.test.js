import { approachTrack, ballAt, poseAt } from './tracks.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { PerspectiveCamera, Vector3 } from 'three'
import { chaseAt, framing, shotAt } from './camera.js'
import { playerPose } from './defense.js'
import { inning } from './inning-fixture.js'
import { fieldingAt } from './tags.js'
import { review } from './review.js'
import { exportReplay } from './replay-fixtures.js'
import { setupStart, swingBat, swingPose } from './swing.js'
import { savedRunningPlays } from './running-fixtures.js'
import { fitToBase } from './motion.js'

const { plays, park } = JSON.parse(readFileSync('public/replay.json'))
const sample = [...plays, ...[4, 11, 28, 97].flatMap((seed) => exportReplay(seed).plays)]
const relays = sample.filter((p) => p.catches.some((c, i) => i > 0 && c.throwAt != null))
assert.ok(plays.length && relays.length, 'need a live reel and a relay throw')
const withRelay = [...new Set([...plays, ...relays])]

test('seeking in either direction returns to the same shot and receiver', () => {
  for (const play of withRelay) {
    const { cues, timing, events } = review(play)
    const evaluate = (t) => {
      const shot = shotAt('broadcast', t, timing, events)
      return { shot, ...framing(play, t, shot, 16 / 9, events) }
    }
    assert.equal(evaluate(timing.contact).shot.mode, 'duel')
    assert.equal(evaluate(timing.finish + 0.13).shot.mode, 'field')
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
  for (const play of withRelay) {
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
    const hitter = { id: 1, track: [[0, [-0.92, 0, 0]]] }
    return chaseAt({ batter: hitter.id, actors: [hitter], bat: [], ball }, { contact: 0, finish: 0.2 })
  }
  assert.ok(cut(0, 30) < cut(30, 0))
})

test('Game view keeps high flies and pop-ups in frame at 60 Hz', () => {
  const innings = [[1, 1], [1, 3], [6, 1], [18, 1], [22, 1], [23, 1]]
  const flies = innings.flatMap(([seed, number]) => inning(seed, number))
    .filter((p) => p.ball.some(([, point]) => point[2] > 10))
  assert.ok(flies.length, 'need a ball above 10 m')
  for (const play of flies) checkGameView(play)
})

test('Game view follows a receiver departing second after the throw', () => {
  let departures = 0
  const second = new Vector3(0, park.base * Math.SQRT2, 0)
  for (const play of sample) {
    const last = play.catches.at(-1)
    if (last?.base !== 2 || play.catches.at(-2)?.throwAt == null) continue
    const actor = play.actors.find((a) => a.id === last.id)
    if (poseAt(actor.track, play.duration).position.distanceTo(second) <= 2) continue
    departures++
    const { timing, events } = review(play)
    assert.equal(events.at(-1).base, 2)
    const shot = (t) => shotAt('game', t, timing, events).mode
    assert.equal(shot(last.at), 'base')
    checkGameView(play)
    assert.equal(shot(play.duration), 'chase')
    assert.equal(shot(last.at), 'base')
  }
  assert.ok(departures, 'need a receiver who leaves second with the ball')
})

test('Lead runner keeps both feet and second in view on corrected doubles', () => {
  const second = new Vector3(0, park.base * Math.SQRT2, 0.09)
  const distance = ([x, y]) => Math.hypot(x - second.x, y - second.y)
  let corrected = 0
  for (const play of savedRunningPlays) {
    if (play.pitch?.after?.bases[1] !== play.batter) continue
    if (play.actors.some((a) => !a.fielding && a.id !== play.batter)) continue
    const actor = play.actors.find((a) => a.id === play.batter)
    if (actor.track.some(([, point]) => distance(point) <= 0.28)) continue
    corrected++
    const route = approachTrack(actor, park.base, play.pitch)
    const arrival = route.find(([, point]) => distance(point) <= 0.6)
    assert.ok(arrival, 'the corrected approach must reach second')
    const { timing, events } = review(play)
    const aspect = 16 / 9
    const times = route.filter(([t]) => t >= arrival[0]).map(([t]) => t)
    for (const t of [...times, arrival[0]]) {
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
  }
  assert.ok(corrected, 'need a batter credited with second whose raw path missed the bag')
})

test('the runner lens stays on the same player through turns and falls back to the batter', () => {
  const camera = new PerspectiveCamera(34, 1, 0.1, 500)
  camera.up.set(0, 0, 1)
  const d = park.base / Math.SQRT2
  const bags = [new Vector3(-d, d), new Vector3(0, 2 * d), new Vector3(d, d)]
  let fallback = 0
  let scoredFromFirst = 0
  for (const play of sample) {
    const runners = play.actors.filter((a) => !a.fielding && a.id !== play.batter)
    // Find the most advanced occupied bag before the pitch, even when
    // another runner crosses the diamond during the play.
    const start = (a) => new Vector3(...a.track[0][1])
    const lead = bags.map((bag) => runners.find((a) => start(a).distanceTo(bag) < 1)).find(Boolean)
    if (runners.length) assert.ok(lead)
    else fallback++
    const runner = lead ?? play.actors.find((a) => a.id === play.batter)
    if (lead && start(lead).distanceTo(bags.at(-1)) < 1 &&
        poseAt(lead.track, play.duration).position.length() < 1) scoredFromFirst++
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
  assert.ok(fallback, 'need a play with empty bases')
  assert.ok(scoredFromFirst, 'need a runner rounding second and third to score')
})
