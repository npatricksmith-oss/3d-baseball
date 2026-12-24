import test from 'node:test'
import assert from 'node:assert/strict'
import { PerspectiveCamera, Vector3 } from 'three'
import { framing, resolveView, shotAt } from './camera.js'
import { AFTER_S, BEFORE_S, closeAngles, closePlay, closeShot, seenFrom } from './close-play.js'
import { nearest, walls } from './ease-down.js'
import { closePlayShows } from './keys.js'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

const games = await wholeGames([3, 7, 11, 21, 34])
const plays = games.flatMap(({ park, plays }) => plays.map((raw, i) => ({ raw, park, next: plays[i + 1] })))
  .filter(({ raw }) => raw.catches?.length)
  .map(({ raw, park, next }) => {
    const play = stagedPlay(raw, park, next)
    const info = review(play)
    return { play, park, info, close: closePlay(play, info.events, park.base) }
  })
const closeOnes = plays.filter((p) => p.close)
const heading = (eye, middle) => Math.atan2(eye.y - middle.y, eye.x - middle.x)

test('a close play is a tag, or a ball and a runner that reach a base together', (t) => {
  for (const { close, info } of closeOnes) {
    if (close.kind === 'tag') {
      assert.ok(info.events.some((e) => e.tags.some((tag) => tag.at === close.at && tag.runner === close.runner.id)))
      continue
    }
    assert.ok(close.margin <= 0.5)
    // He is a few strides from the bag at most, so he can still be seen coming.
    const { position } = poseAt(close.runner.recorded ?? close.runner.track, close.at)
    assert.ok(position.setZ(0).distanceTo(close.bag) < 5.5)
    assert.match(close.title, /at (?:first|second|third|the plate)$/)
  }
  for (const { play, info } of plays.filter((p) => !p.close)) assert.ok(info.events.every((e) => !e.tags.length), play.summary)
  const tags = closeOnes.filter((p) => p.close.kind === 'tag').length
  assert.ok(tags > 0 && closeOnes.length - tags > 10)
  assert.ok(closeOnes.length < plays.length / 2, 'most plays are not close')
  t.diagnostic(`${closeOnes.length} close plays (${tags} tags) in ${games.length} games`)
})

test('the best angle shows the play with nobody in the way, and more of it than the live camera', (t) => {
  let best = 0, live = 0, hidden = 0, two = 0
  for (const { play, park, info, close } of closeOnes) {
    const angles = closeAngles(play, info, park)
    assert.ok(angles.length >= 1, play.summary)
    const clear = seenFrom(angles[0].eye, play, info, park)
    assert.equal(clear, angles[0].clear)
    assert.ok(clear > 0.75, `${play.summary}: ${clear}`)
    const shot = shotAt('broadcast', close.at, info.timing, info.events, play)
    const { position } = framing(play, close.at, shot, 16 / 9, info.events, { base: park.base, park })
    const usual = seenFrom(position, play, info, park)
    if (usual < 0.75) hidden++
    best += clear
    live += usual
    if (angles[1]) {
      two++
      const middle = close.bag ?? close.event.point
      const turned = heading(angles[1].eye, middle) - heading(angles[0].eye, middle)
      assert.ok(Math.abs(Math.atan2(Math.sin(turned), Math.cos(turned))) > 0.7, 'the second angle is from another side')
    }
  }
  assert.ok(best > live)
  assert.ok(two > closeOnes.length / 2)
  t.diagnostic(`best angle shows ${(100 * best / closeOnes.length).toFixed(0)}% of what matters, Broadcast ` +
    `${(100 * live / closeOnes.length).toFixed(0)}%; Broadcast hides a quarter or more in ${hidden} of ${closeOnes.length}`)
})

test('the ball, the bag and both men are in the picture from every angle and window shape', () => {
  for (const { play, park, info, close } of closeOnes) for (const view of ['close-1', 'close-2']) for (const aspect of [16 / 9, 0.6]) {
    const shot = closeShot(view, play, info, park)
    const { position, target, fov } = framing(play, close.at, shot, aspect, info.events, { base: park.base, park })
    const camera = new PerspectiveCamera(fov, aspect)
    camera.up.set(0, 0, 1)
    camera.position.copy(position)
    camera.lookAt(target)
    camera.updateMatrixWorld()
    const { ball, poseOf } = momentAt(play, close.at, info, park)
    const points = [ball, close.bag, ...[close.runner, close.event.actor].flatMap((a) => {
      const pose = poseOf(a)
      return [pose.pelvis, pose.neck, ...pose.legs.map((leg) => leg.ankle)]
        .map((p) => new Vector3(p.x * (pose.mirror ?? 1), p.y, p.z))
    })].filter(Boolean)
    for (const p of points) {
      const at = p.clone().project(camera)
      assert.ok(Math.abs(at.x) < 1 && Math.abs(at.y) < 1 && at.z < 1, `${play.summary} ${view} ${aspect}`)
    }
  }
})

test('the lens stays in one place, on the field, clear of the walls and the men', () => {
  for (const { play, park, info, close } of closeOnes) for (const { eye } of closeAngles(play, info, park)) {
    for (const w of walls(park)) assert.ok(nearest(w.from, w.to, eye.x, eye.y) > 0.5)
    assert.ok(eye.z > 1)
    for (let t = close.at - BEFORE_S; t <= close.at + AFTER_S; t += 0.1) for (const a of play.actors) {
      const p = poseAt(a.recorded ?? a.track, t).position
      assert.ok(eye.z > 3 || Math.hypot(p.x - eye.x, p.y - eye.y) > 1.5)
    }
  }
})

test('the view names of the angles are links, and a play without a close play keeps Broadcast', () => {
  assert.equal(resolveView('close-1'), 'close-1')
  assert.equal(resolveView('close-3'), null)
  const { play, park, info } = plays.find((p) => !p.close)
  assert.equal(closeShot('close-1', play, info, park), null)
  assert.equal(closeShot('broadcast', closeOnes[0].play, closeOnes[0].info, park), null)
  assert.match(shotAt('close-1', 0, info.timing, info.events, play).mode, /^broadcast/)
})

test('A shows the close play again, but not in a text box or with another key held', () => {
  const key = (more = {}) => ({ code: 'KeyA', altKey: false, metaKey: false, ctrlKey: false, shiftKey: false, target: { tagName: 'BODY' }, ...more })
  assert.ok(closePlayShows(key()))
  assert.ok(!closePlayShows(key({ ctrlKey: true })))
  assert.ok(!closePlayShows(key({ target: { tagName: 'TEXTAREA' } })))
})
