import test from 'node:test'
import assert from 'node:assert/strict'
import { BufferAttribute, Vector3 } from 'three'
import {
  BALL_RADIUS,
  TRAIL_SPAN,
  ballFlight,
  ballGlint,
  ballPixels,
  ballReferenceHeight,
  trailRibbon,
  trailShape,
  trailShown,
} from './ball-trail.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'

const pitchViews = ['action', 'action-pitch', 'broadcast-pitch', 'broadcast-high', 'broadcast-base']
const otherViews = ['stands-lf', 'stands-home', 'stands-rf', 'birds-eye']

test('the ball is regulation size (OBR 3.01: 9 to 9 1/4 in around)', () => {
  const around = 2 * Math.PI * BALL_RADIUS / 0.0254
  assert.ok(around >= 9 && around <= 9.25, around.toFixed(3) + ' in')
})

test('the glint never draws a ball of 2 px or more larger than it is', () => {
  for (const birdsEye of [false, true]) {
    for (let px = 2; px <= 60; px += 0.25) assert.equal(ballGlint(px, birdsEye).opacity, 0, px + ' px')
    // A far ball keeps a small dot, no more than 3 px across.
    for (let px = 0.05; px < 1; px += 0.05) {
      const glint = ballGlint(px, birdsEye)
      assert.equal(glint.opacity, 1)
      assert.ok(glint.core >= 2.5 && glint.core <= 3, glint.core + ' px')
    }
    let last = 1
    for (let px = 0; px <= 3; px += 0.01) {
      const { opacity } = ballGlint(px, birdsEye)
      assert.ok(opacity <= last + 1e-12, 'the glint fades as the ball grows')
      last = opacity
    }
  }
})

test('the far ball scales with the field in both phone orientations', () => {
  const desktop = [1440, 657]
  const upright = [390, 652]
  const sideways = [844, 238]
  for (const above of [false, true]) {
    // These are the camera's width limits when a portrait layout widens the lens.
    const aspect = above ? 1.66 : 1.28
    for (const height of [0, 20]) {
      for (const [width, h] of [desktop, upright, sideways]) {
        const reference = ballReferenceHeight(width, h, 2, above)
        const fovScale = 0.6 * Math.max(1, aspect * h / width)
        const diameter = ballPixels(90, fovScale, reference)
        const { opacity, core } = ballGlint(diameter, above, height)
        const glow = core / diameter
        const desktopPx = ballPixels(90, 0.6, desktop[1])
        const expected = ballGlint(desktopPx, above, height).core / desktopPx
        assert.equal(opacity, 1)
        assert.ok(Math.abs(glow / expected - 1) < 0.1, [width, h, above, glow, expected])
      }
    }
  }
})

test('lower drawing resolution still leaves a visible ball as the glint fades', () => {
  for (const ratio of [0.65, 1, 1.5, 2]) {
    const scale = 238 / ballReferenceHeight(844, 238, ratio, false)
    assert.ok(scale <= 1, 'never exceed desktop size')
    assert.ok(ballGlint(0.1).core * scale * ratio >= 1.5, 'far core')
    assert.ok(ballGlint(0.1, false, 15).core * scale * ratio >= 2.75, 'high fly')
    assert.ok(2 * scale * ratio >= Math.min(1.5, 2 * ratio), 'fade-out point')
  }
})

test('a ball on the rubber covers its true width in pixels', () => {
  // 18.44 m away through a 7.25 degree lens on a 720 px tall view.
  const fovScale = 2 * Math.tan((7.25 * Math.PI) / 360)
  const px = ballPixels(18.44, fovScale, 720)
  assert.ok(Math.abs(px - (0.074 * 720) / (18.44 * fovScale)) < 1e-9)
  assert.ok(px > 2, 'the pitch camera never needs the glint')
})

test('the trail narrows and fades from the ball to nothing', () => {
  assert.deepEqual(trailShape(0), { width: 0, alpha: 0 })
  assert.equal(trailShape(1).width, 1)
  for (let u = 0.05; u <= 1; u += 0.05) {
    assert.ok(trailShape(u).width > trailShape(u - 0.05).width)
    assert.ok(trailShape(u).alpha > trailShape(u - 0.05).alpha)
  }
})

test('the trail ribbon is ball wide at the ball and faces the camera', () => {
  const points = Array.from({ length: 12 }, (_, i) => new Vector3(i * 0.3, 10 + i * 0.1, 2 + i * 0.05))
  const eye = new Vector3(0, -20, 15)
  const out = new BufferAttribute(new Float32Array(points.length * 6), 3)
  trailRibbon(points, eye, BALL_RADIUS, out)
  const v = (i) => new Vector3().fromBufferAttribute(out, i)
  const n = points.length
  assert.ok(Math.abs(v(2 * n - 2).distanceTo(v(2 * n - 1)) - 2 * BALL_RADIUS) < 1e-6)
  assert.ok(v(0).distanceTo(v(1)) < 1e-6, 'the tail ends in a point')
  for (let i = 0; i < n; i++) {
    const side = v(2 * i).sub(v(2 * i + 1))
    assert.ok(Math.abs(side.dot(points[i].clone().sub(eye).normalize())) < 1e-6)
  }
  // A ball at rest leaves no ribbon.
  const still = Array.from({ length: 5 }, () => new Vector3(1, 2, 0))
  trailRibbon(still, eye, BALL_RADIUS, out)
  for (let i = 0; i < 10; i++) assert.ok(v(i).distanceTo(still[0]) < 1e-6)
})

// Plays are found by what happens on them: every pitch, every batted ball
// and every throw in two whole games.
for (const seed of [1, 2]) {
  test('the trail skips the pitch in Action and Broadcast and shows every other flight, game ' + seed, () => {
    const { plays } = wholeGame(seed)
    const found = { pitch: 0, batted: 0, thrown: 0, held: 0 }
    for (const play of plays) {
      const info = review(play)
      const { timing, events } = info
      const at = (t) => ' at ' + t.toFixed(3) + ' s of play ' + play.index + ' (' + play.summary + ')'
      const release = play.ball[0][0]
      if (play.pitch && play.pitch.call !== 'Pickoff') {
        const end = Math.min(timing?.contact ?? Infinity, events[0]?.at ?? Infinity, play.ball.at(-1)[0])
        for (let t = release + 0.02; t < end - 0.02; t += 0.05) {
          const flight = ballFlight(play, t, info)
          assert.deepEqual(flight, { start: release, pitch: true }, 'pitch' + at(t))
          for (const mode of pitchViews) assert.equal(trailShown(flight, mode), false, mode + at(t))
          for (const mode of otherViews) assert.equal(trailShown(flight, mode), true, mode + at(t))
          found.pitch++
        }
      }
      if (timing?.contact != null) {
        const end = Math.min(events[0]?.at ?? Infinity, play.ball.at(-1)[0])
        for (let t = timing.contact + 0.02; t < end - 0.02; t += 0.1) {
          const flight = ballFlight(play, t, info)
          assert.deepEqual(flight, { start: timing.contact, pitch: false }, 'batted ball' + at(t))
          for (const mode of [...pitchViews, ...otherViews]) assert.ok(trailShown(flight, mode), mode + at(t))
          found.batted++
        }
      }
      for (const [i, e] of events.entries()) {
        if (e.reachOnly) continue
        const until = e.throwAt ?? Math.min(e.at + 0.5, play.duration)
        for (let t = e.at + 0.01; t < until - 0.01; t += 0.1) {
          assert.equal(ballFlight(play, t, info), null, 'held' + at(t))
          found.held++
        }
        const next = events[i + 1]
        if (e.throwAt == null || !next) continue
        const t = (e.throwAt + next.at) / 2
        const flight = ballFlight(play, t, info)
        assert.deepEqual(flight, { start: e.throwAt, pitch: false }, 'throw' + at(t))
        for (const mode of [...pitchViews, ...otherViews]) assert.ok(trailShown(flight, mode), mode + at(t))
        found.thrown++
      }
      // The pitcher still holds the ball before the release.
      assert.equal(ballFlight(play, release - 0.01, info), null, 'before the release' + at(release))
    }
    for (const [kind, count] of Object.entries(found)) assert.ok(count > 0, 'no ' + kind + ' ball found')
  })
}

test('the trail covers 60 to 120 ms of flight', () => {
  assert.ok(TRAIL_SPAN >= 0.06 && TRAIL_SPAN <= 0.12)
})

test('a distant fly keeps a bright core against clouds, fading as it approaches', () => {
  for (const height of [15, 25, 50]) {
    assert.ok(ballGlint(.5, false, height).core >= 4)
    assert.equal(ballGlint(2, false, height).opacity, 1)
    assert.equal(ballGlint(5, false, height).opacity, 0)
  }
})
