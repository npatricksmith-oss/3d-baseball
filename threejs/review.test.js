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
const sample = [...plays, ...[4, 11, 28, 46, 97, 226].flatMap((seed) => exportReplay(seed).plays)]
const relays = sample.filter((p) => p.catches.some((c, i) => i > 0 && c.throwAt != null))
assert.ok(plays.length && relays.length, 'need a live reel and a relay throw')
const withRelay = [...new Set([...plays, ...relays])]

test('seeking in either direction returns to the same shot and framing across all 4 cameras', () => {
  const views = ['broadcast', 'action', 'stands-lf', 'stands-home', 'stands-rf', 'birds-eye']
  for (const play of withRelay) {
    const { cues, timing, events } = review(play)
    for (const view of views) {
      const evaluate = (t) => {
        const shot = shotAt(view, t, timing, events, play)
        return { shot, ...framing(play, t, shot, 16 / 9, events, { base: park.base, park }) }
      }
      const forward = cues.map(({ t }) => evaluate(t))
      assert.deepEqual(
        cues
          .slice()
          .reverse()
          .map(({ t }) => evaluate(t))
          .reverse(),
        forward,
      )
    }
    assert.equal(shotAt('broadcast', timing.contact, timing, events, play).mode, 'broadcast-pitch')
    assert.equal(shotAt('broadcast', timing.contact + 0.25, timing, events, play).mode, 'broadcast-high')
  }
})

test('Broadcast keeps pitch delivery, swing contact and catches in frame', () => {
  const camera = new PerspectiveCamera(39, 16 / 9, 0.1, 500)
  camera.up.set(0, 0, 1)
  for (const play of withRelay) {
    const { timing, events } = review(play)
    const hitter = play.actors.find((a) => a.id === play.batter)
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    function visible(view, t, point) {
      const shot = shotAt(view, t, timing, events, play)
      const { position, target, fov } = framing(play, t, shot, camera.aspect, events, {
        base: park.base,
        park,
      })
      camera.fov = fov
      camera.position.copy(position)
      camera.lookAt(target)
      camera.updateProjectionMatrix()
      camera.updateMatrixWorld()
      const { x, y, z } = point.clone().project(camera)
      assert.ok(
        Math.max(Math.abs(x), Math.abs(y), Math.abs(z)) < 1,
        view + ' (' + shot.mode + ') on ' + play.index + ' at ' + t,
      )
    }
    for (let t = setupStart; t < timing.contact; t += 1 / 30) {
      const bat = swingBat(play, hitter, t)
      const tip = new Vector3(0.8636, 0, 0).applyQuaternion(bat.rotation).add(bat.position)
      visible('action', t, tip)
      if (Math.abs(t) < 0.35) {
        const pose = playerPose(play, pitcher, t, timing.contact, events)
        visible('broadcast', t, pose.arms[1 - pose.gloveArm].hand)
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

test('Birds-eye view includes the catcher, the corners and outfielders', () => {
  for (const play of withRelay) {
    for (const aspect of [16 / 9, 4 / 3, 390 / 662]) {
      const { position, target, fov } = framing(play, 0, { mode: 'birds-eye' }, aspect, [], {
        base: park.base,
        park,
      })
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

function checkActionCam(play) {
  const camera = new PerspectiveCamera(48, 1, 0.1, 500)
  camera.up.set(0, 0, 1)
  const { timing, events } = review(play)
  const hitter = play.actors.find((a) => a.id === play.batter)
  // The ball stays at its final knot even after the camera has left
  // the stands. Check the new subject once the pan to the trot ends.
  const homer = !events.length && /\bhome run\b/i.test(play.summary) && !/inside-the-park/i.test(play.summary)
  const landing = homer ? play.ball.at(-1)[0] : Infinity
  for (const aspect of [16 / 9, 4 / 3, 390 / 662]) {
    for (let i = -144; i <= Math.ceil(play.duration * 60); i++) {
      const t = Math.min(i / 60, play.duration)
      const shot = shotAt('action', t, timing, events, play)
      const ball = fieldingAt(play, events, t, timing.contact)?.ball ?? ballAt(play.ball, t)
      const { position, target, fov } = framing(play, t, shot, aspect, events, {
        base: park.base,
        ball,
        park,
      })
      camera.aspect = aspect
      camera.fov = fov
      camera.updateProjectionMatrix()
      camera.position.copy(position)
      camera.lookAt(target)
      camera.updateMatrixWorld()
      const check = (point) => {
        const v = point.project(camera)
        assert.ok(
          Math.max(Math.abs(v.x), Math.abs(v.y)) < 0.98 && Math.abs(v.z) < 1,
          `play ${play.index} at ${t} in ${shot.mode} (aspect ${aspect}): ${v.toArray()}`,
        )
      }
      if (t >= play.ball[0][0] && t <= landing + 2.25) check(ball)
      if (t >= landing + 3.6) {
        const runner = poseAt(hitter.track, t).position
        check(runner.clone())
        check(runner.setZ(2))
      }
      if (t <= timing.contact) {
        const bat = swingBat(play, hitter, t)
        if (bat) check(new Vector3(0.8636, 0, 0).applyQuaternion(bat.rotation).add(bat.position))
      }
    }
  }
}

test('Action cam keeps the bat and live ball in frame across all plays', () => {
  for (const play of plays) checkActionCam(play)
})

test('Action cam starts gliding sooner for a steep pop-up than a level hit at the same speed', () => {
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

test('Action cam keeps high flies and pop-ups in frame at 60 Hz', () => {
  const innings = [[1, 1], [1, 3], [6, 1], [18, 1], [22, 1], [23, 1]]
  const flies = innings
    .flatMap(([seed, number]) => inning(seed, number))
    .filter((p) => p.ball.some(([, point]) => point[2] > 10))
  assert.ok(flies.length, 'need a ball above 10 m')
  for (const play of flies) checkActionCam(play)
})

test('Broadcast keeps High Home on an uncontested throw into second and returns when a receiver departs', () => {
  let departures = 0
  const second = new Vector3(0, park.base * Math.SQRT2, 0)
  for (const play of sample) {
    const last = play.catches.at(-1)
    if (last?.base !== 2 || play.catches.at(-2)?.throwAt == null) continue
    const actor = play.actors.find((a) => a.id === last.id)
    if (poseAt(actor.track, play.duration).position.distanceTo(second) <= 2.2) continue
    departures++
    const { timing, events } = review(play)
    assert.equal(events.at(-1).base, 2)
    const contested = (last.tags?.length ?? 0) > 0 ||
      play.actors.some((r) => {
        if (r.fielding) return false
        const p = poseAt(r.track, last.at).position.setZ(0)
        const toBag = second.clone().sub(p)
        const d = toBag.length()
        if (d <= 3.0) return true
        const p0 = poseAt(r.track, last.at - 0.25).position.setZ(0)
        const closing = d > 1e-3 ? p.clone().sub(p0).divideScalar(0.25).dot(toBag) / d : 0
        return d <= 18 && closing >= 2.0
      })
    const shot = (t) => shotAt('broadcast', t, timing, events, play).mode
    assert.equal(shot(last.at), contested ? 'broadcast-base' : 'broadcast-high')
    assert.equal(shot(play.duration), 'broadcast-high')
    assert.equal(shot(last.at), contested ? 'broadcast-base' : 'broadcast-high')
  }
  assert.ok(departures, 'need a receiver who leaves second with the ball')
})

test('Corrected doubles reach second cleanly with both feet in Broadcast High Home', () => {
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
      const pose = swingPose(play, actor, t, timing, park.base)
      for (const leg of pose.legs) {
        fitToBase(leg, park.base)
      }
      const frame = framing(play, t, shotAt('birds-eye', t, timing, events, play), aspect, events, {
        base: park.base,
        park,
      })
      const camera = new PerspectiveCamera(frame.fov, aspect, 0.1, 500)
      camera.up.set(0, 0, 1)
      camera.position.copy(frame.position)
      camera.lookAt(frame.target)
      camera.updateMatrixWorld()
      const { x, y, z } = second.clone().project(camera)
      assert.ok(Math.max(Math.abs(x), Math.abs(y)) < 0.92 && Math.abs(z) < 1, `clipped at ${t} s`)
    }
  }
  assert.ok(corrected, 'need a batter credited with second whose raw path missed the bag')
})
