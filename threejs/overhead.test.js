import test from 'node:test'
import assert from 'node:assert/strict'
import { PerspectiveCamera } from 'three'
import { framing, shotAt } from './camera.js'
import { stagedPlay } from './moment.js'
import { routesAt } from './overhead.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

const games = await wholeGames([3, 11])
const plays = games.flatMap(({ park, plays }) => plays.map((raw, i) => {
  const play = stagedPlay(raw, park, plays[i + 1])
  return { play, park, info: review(play) }
}))
const batted = plays.filter(({ info, play }) => info.timing && info.events.length && play.pitch.call === 'InPlay')

function frameAt({ play, park, info }, t, aspect) {
  const shot = shotAt('overhead', t, info.timing, info.events, play)
  return framing(play, t, shot, aspect, info.events, { base: park.base, park })
}

function lens(frame, aspect) {
  const camera = new PerspectiveCamera(frame.fov, aspect, frame.near, frame.far)
  camera.up.copy(frame.up)
  camera.position.copy(frame.position)
  camera.lookAt(frame.target)
  camera.updateMatrixWorld()
  return camera
}
const inside = (p, camera) => {
  const at = p.clone().project(camera)
  return Math.abs(at.x) <= 1 && Math.abs(at.y) <= 1 && Math.abs(at.z) <= 1
}

test('the overhead view looks straight down with center field at the top', () => {
  for (const one of batted) for (const t of [0, one.play.duration]) {
    const { position, target, up } = frameAt(one, t, 16 / 9)
    assert.ok(Math.hypot(position.x - target.x, position.y - target.y) < 1e-9)
    assert.ok(position.z > 100)
    assert.deepEqual(up.toArray(), [0, 1, 0])
  }
})

test('the overhead view gives nothing away before contact and holds still after it opens', () => {
  const first = frameAt(batted[0], 0, 16 / 9)
  for (const one of batted) {
    const { contact } = one.info.timing
    assert.deepEqual(frameAt(one, contact, 16 / 9), first)
    const open = frameAt(one, contact + 1.1, 16 / 9)
    for (let t = contact + 1.1; t <= one.play.duration; t += 0.5) assert.deepEqual(frameAt(one, t, 16 / 9), open)
  }
})

test('the ball, the runners and the men who get the ball stay in the overhead picture', () => {
  let checked = 0
  for (const one of batted) for (const aspect of [16 / 9, 4 / 3, 0.5]) {
    const { play, info } = one
    const end = Math.min(play.recordedEnd ?? play.duration, play.duration)
    const men = play.actors.filter((a) => !a.fielding || info.events.some((e) => e.actor.id === a.id))
    for (let t = info.timing.contact + 1.1; t <= end; t += 0.4) {
      const camera = lens(frameAt(one, t, aspect), aspect)
      for (const man of men) assert.ok(inside(poseAt(man.recorded ?? man.track, t).position.setZ(1), camera))
      const ball = ballAt(play.ball, t)
      const over = Math.max(...one.park.fence.map(([, y]) => y))
      if (Math.abs(ball.x) < 60 && ball.y < over) assert.ok(inside(ball, camera), `${play.summary} at ${t}`)
      checked++
    }
  }
  assert.ok(checked > 1000)
})

test('a route shows where a man has been and never where he goes next', () => {
  let long = 0
  for (const { play, park, info } of batted) {
    const middle = info.events[0].at
    const now = routesAt(play, middle, park.base)
    const later = routesAt(play, play.duration, park.base)
    assert.equal(now.length, play.actors.length + 1)
    now.forEach((route, i) => {
      assert.ok(route.points.every((p) => p.t <= middle))
      // What was drawn stays as it was.
      const kept = route.points.slice(0, -1)
      assert.deepEqual(kept, later[i].points.slice(0, kept.length))
      if (later[i].points.length > 20) long++
    })
    play.actors.forEach((actor, i) => {
      if (!actor.fielding) return
      const { position } = poseAt(actor.track, middle)
      assert.ok(Math.hypot(now[i].now.x - position.x, now[i].now.y - position.y) < 1e-9)
    })
  }
  assert.ok(long > 20)
  // Before the release there is no line at all.
  for (const { play, park } of plays) assert.ok(routesAt(play, -0.5, park.base).every((r) => !r.points.length))
})
