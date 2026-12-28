import test from 'node:test'
import assert from 'node:assert/strict'
import { Scene, Vector3 } from 'three'
import { BALL_RADIUS } from './ball-trail.js'
import { homeRunFor } from './home-run-card.js'
import { pitchLocation } from './pitch-marker.js'
import { wholeGame } from './replay-fixtures.js'
import { STRIKE_ZONE } from './strike-zone.js'
import {
  INCHES, MPH, clockText, firstTouch, hitNumbers, pitchBefore, pitchNumbers, pitchPath, pitchesSoFar, routeNumbers,
  runnerSpeeds, spinOf, swingNumbers, swingRibbon, throwNumbers, tunnel,
} from './tracking.js'
import { ballAt } from './tracks.js'
import { linesShown, pitchLine, trackingLines } from './tracking-lines.js'
import { movementText, nameOf, trackingAt } from './tracking-panel.js'

const games = [1, 7].map((seed) => wholeGame(seed).plays)
const plays = games.flat()
const pitches = plays.filter((p) => p.pitch.call !== 'Pickoff')
// Check each play and fail if there was none.
const each = (list, check) => {
  assert.ok(list.length, 'no play to check')
  list.forEach(check)
}

test('the spin axis reads as on Savant', () => {
  // A pitch straight at the plate, with 209 rad/s of spin around the given axis.
  const thrown = (x, y, z) => spinOf({
    pitch: { call: 'Ball' }, speed: 40, ball: [[0, [0, 17, 2], [0, -40, 0]], [0.1, [0, 13, 2], [0, -40, 0]]],
    ballSpin: [[0, 0.1, new Vector3(x, y, z).setLength(209).toArray()]],
  })
  const near = (a, b) => assert.ok(Math.abs(a - b) < 0.01, `${a} is not ${b}`)
  const backspin = thrown(-1, 0, 0)
  near(backspin.axis, 180)
  near(backspin.active, 1)
  assert.equal(clockText(backspin.tilt), '12:00')
  assert.equal(Math.round(backspin.rpm), 1996)
  near(thrown(1, 0, 0).axis % 360, 0)
  assert.equal(clockText(thrown(1, 0, 0).tilt), '6:00')
  // Pushed toward third as well, like a right-hander's fastball.
  const { axis, tilt } = thrown(-Math.cos(Math.PI / 6), 0, -Math.sin(Math.PI / 6))
  near(axis, 210)
  assert.equal(clockText(tilt), '1:00')
  // Spin like a football's does nothing.
  near(thrown(-1, Math.sqrt(3), 0).active, 0.5)
  assert.equal(clockText(11.95), '12:00')
})

test('every pitch has its numbers, and it moves the way its spin pushes it', () => {
  each(pitches, (play) => {
    const { mph, plateMph, spin, move, at } = pitchNumbers(play)
    assert.ok(plateMph < mph && plateMph > 0.85 * mph, `${mph} mph is ${plateMph} at the plate`)
    assert.ok(at > 0.25 && at < 0.8)
    assert.ok(Math.hypot(move.across, move.up) * INCHES < 30)
    // The clock is as the pitcher sees it and the movement as the catcher does.
    if (spin.active < 0.4) return
    const push = new Vector3(-Math.sin((spin.tilt * Math.PI) / 6), Math.cos((spin.tilt * Math.PI) / 6), 0)
    const off = (push.angleTo(new Vector3(move.across, move.up, 0)) * 180) / Math.PI
    assert.ok(off < 15, `moves ${off}° away from the push of its spin`)
  })
})

test('two pitches to one hitter are compared as far as they go', () => {
  const pairs = games.flatMap((game) => game.map((play, i) => [play, pitchBefore(game, i)])).filter(([, b]) => b)
  each(pairs, ([play, previous]) => {
    assert.equal(play.batter, previous.batter)
    const seen = tunnel(play, previous)
    const [a, b] = [play, previous].map(pitchLocation)
    assert.ok(Math.abs(seen.plate - Math.hypot(a.x - b.x, a.z - b.z)) < 1e-9)
    assert.ok(seen.alike >= 0 && seen.alike <= Math.max(a.at, b.at))
    assert.ok(seen.decide >= 0 && seen.decide < 2)
  })
  // A pitch looks like itself all the way.
  each(pitches, (play) => {
    const same = tunnel(play, { ...play })
    assert.ok(same.plate === 0 && same.decide < 1e-6 && same.alike >= pitchLocation(play).at - 0.01)
  })
})

test('a pinch hitter never inherits the previous hitter’s pitch comparison', () => {
  each(pitches, (play) => {
    const replace = (playerId) => ({
      ...play,
      actors: play.actors.map((a) => a.id === play.batter ? { ...a, playerId } : a),
    })
    // Same slot and even the same name, but different players.
    const sub = replace(-1)
    assert.ok(!pitchBefore([play, sub], 1))
    assert.ok(!trackingAt([play, sub], 1, sub, sub.duration).some((s) => s.key === 'last'))
    // A pickoff between two pitches to the same hitter does not end the comparison.
    const pickoff = { ...sub, pitch: { ...sub.pitch, call: 'Pickoff' } }
    assert.ok(pitchBefore([sub, pickoff, sub], 2) === sub)
    assert.ok(!pitchBefore([play, pickoff, sub], 2))
    // Older replays only give the hitter's name.
    const old = replace(undefined)
    const other = { ...old, pitch: { ...old.pitch, batter: old.pitch.batter + ' Jr.' } }
    assert.ok(!pitchBefore([old, other], 1))
  })
})

test('swings have the speed and length of real ones, and a take has none', () => {
  each(pitches.filter((p) => !p.pitch.swing), (play) => assert.equal(swingNumbers(play), null))
  const swings = pitches.filter((p) => p.pitch.contact != null || p.pitch.call === 'SwingingStrike').filter(swingNumbers)
  assert.ok(swings.some((p) => p.pitch.contact == null) && swings.some((p) => p.pitch.contact != null))
  each(swings, (play) => {
    const { mph, attack, feet, at, from, missed } = swingNumbers(play)
    assert.ok(mph > 45 && mph < 95, `${mph} mph`)
    assert.ok(Math.abs(attack) < 45, `${attack}°`)
    assert.ok(feet > 5 && feet < 18, `${feet} ft`)
    assert.ok(at > from)
    assert.equal(missed, play.pitch.contact == null)
    // Nothing of the swing is drawn before it is made.
    assert.equal(swingRibbon(play, from).length, 0)
    const middle = (from + at) / 2
    assert.ok(swingRibbon(play, middle).every(([, , t]) => t <= middle))
  })
})

test('a pitch hit in front of the plate is timed to the plate, not to the bat', () => {
  const early = pitches.filter((p) => p.pitch.contact != null && ballAt(p.ball, p.pitch.contact - 1e-6).y > STRIKE_ZONE.plateY + 0.05)
  each(early, (play) => {
    const line = pitchPath(play)
    assert.equal(line.end, play.pitch.contact)
    assert.ok(line.at > line.end)
    assert.ok(Math.abs(line.point(line.at).y - STRIKE_ZONE.plateY) < 1e-6)
  })
})

test('an older recording shows a shallow bounce even if the ball barely slows', () => {
  const ball = [
    [0, [0, 0, 0.09], [0, 30, -1]],
    [0.03, [0, 0.9, 0.06], [0, 30, 0]],
    [0.06, [0, 1.8, 0.07], [0, 30, 0.3]],
  ]
  assert.ok(firstTouch(ball, 0) <= 0.06)
  assert.equal(firstTouch(ball.slice(0, 2), 0), Infinity)
})

test('an older recording, with no spin, still shows where a hit first came down', () => {
  each(pitches.filter(hitNumbers), (play) => {
    const { ballSpin, ...older } = play
    const now = hitNumbers(play), then = hitNumbers(older)
    // Its points are 1/30 s apart, and a hard ground ball can touch the dirt inside the first step.
    assert.ok(Math.abs(now.landed - then.landed) < 0.07, `${play.summary}: ${now.landed} and ${then.landed} s`)
    assert.equal(now.caught, then.caught, play.summary)
  })
})

test('a hit has its speed off the bat, and where it came down or was caught', (t) => {
  const hits = pitches.filter(hitNumbers)
  let gone = 0, caught = 0
  each(hits, (play) => {
    const hit = hitNumbers(play)
    assert.ok(Math.abs(hit.mph - play.pitch.exitSpeed * MPH) < 1e-6)
    // The recorded flight starts at that speed, unless the ball is in the dirt before its next point.
    const off = play.ball.findLast(([at]) => at <= hit.at + 1e-5)
    if (hit.hang > 0.1) assert.ok(Math.abs(Math.hypot(...off[2]) * MPH - hit.mph) < 3)
    assert.ok(hit.landed >= hit.at && hit.up >= 0)
    const card = homeRunFor(play)
    if (card && /home run/i.test(play.summary)) {
      gone++
      assert.equal(Math.round(hit.feet), card.hit.find(([label]) => label === 'Distance')[1])
    }
    if (hit.caught) {
      caught++
      assert.ok(play.catches.some((c) => c.at === hit.landed))
    }
  })
  assert.ok(gone && caught, `${gone} home runs, ${caught} caught`)
  t.diagnostic(`${hits.length} hits, ${gone} home runs, ${caught} caught`)
})

test('men run and throw at speeds of men', () => {
  const routes = plays.map(routeNumbers).filter(Boolean)
  each(routes, ({ feet, direct, speed }) => {
    assert.ok(feet >= 0 && feet < 200 && speed < 32, `${feet} ft at ${speed} ft/s`)
    if (direct != null) assert.ok(direct > 0 && direct <= 1 + 1e-6)
  })
  each(plays.flatMap((p) => hitNumbers(p) ? throwNumbers(p) : []), ({ mph, feet, at, end }) => {
    assert.ok(mph > 5 && mph < 106, `${mph} mph`)
    if (feet != null) assert.ok(end > at && feet < 330)
  })
  each(plays.filter(hitNumbers).flatMap((p) => runnerSpeeds(p, p.duration)), ({ speed }) =>
    assert.ok(speed >= 18 && speed < 32, `${speed} ft/s`))
})

test('the panel never gives a number before it is known', () => {
  for (const game of games) game.forEach((play, index) => {
    const pitch = pitchNumbers(play)
    if (!pitch) return assert.equal(trackingAt(game, index, play, play.duration), null)
    assert.equal(trackingAt(game, index, play, pitch.at - 0.001), null)
    const keys = (t) => (trackingAt(game, index, play, t) ?? []).map((s) => s.key)
    const swing = swingNumbers(play), hit = hitNumbers(play), route = routeNumbers(play)
    if (swing) {
      // On a miss the bat can be at its nearest just before the ball gets to the plate.
      const known = Math.max(swing.at, pitch.at)
      assert.ok(!keys(known - 0.001).includes('swing') && keys(known).includes('swing'))
    }
    if (hit) {
      assert.ok(!keys(hit.at - 0.001).includes('hit') && keys(hit.at).includes('hit'))
      const rows = (t) => trackingAt(game, index, play, t).find((s) => s.key === 'hit').rows.length
      if (hit.hang >= 0.5) assert.ok(rows(hit.landed - 0.001) === 2 && rows(hit.landed) === 5)
    }
    if (route) assert.ok(!keys(route.at - 0.001).includes('field'))
    assert.ok(!keys(play.duration - 0.05).includes('runners'))
    for (const { rows } of trackingAt(game, index, play, play.duration))
      for (const [, value] of rows) assert.ok(value && !/NaN|undefined|null/.test(value), value)
  })
})

test('the chart has the pitches of the man on the mound so far', () => {
  for (const game of games) {
    const counts = new Map()
    game.forEach((play, index) => {
      if (play.pitch.call === 'Pickoff') return
      const { pitcher } = play.pitch
      counts.set(pitcher, (counts.get(pitcher) ?? 0) + 1)
      assert.equal(pitchesSoFar(game, index).length, counts.get(pitcher))
    })
    assert.ok(counts.size)
  }
  assert.equal(movementText({ up: 0.4, across: -0.2 }), '16 in up · 8 in toward third')
  assert.equal(movementText({ up: -0.3, across: 0 }), '12 in down · straight')
})

test('fielders go by position and name', () => {
  each(plays.filter(routeNumbers), (play) =>
    assert.match(nameOf(play, routeNumbers(play).id), /^(P|C|1B|2B|3B|SS|LF|CF|RF) \S+ \S+/))
})

test('the lines on the field stop at the moment on screen', () => {
  each(pitches, (play) => {
    const { at } = pitchLocation(play)
    assert.equal(pitchLine(play, 0).length, 0)
    const half = pitchLine(play, at / 2).at(-1)
    assert.ok(half.distanceTo(pitchPath(play).point(at / 2)) < 1e-9)
    assert.ok(pitchLine(play, play.duration).at(-1).y > -BALL_RADIUS)
    if (play.pitch.contact != null) assert.ok(!linesShown(play, play.pitch.contact + 2))
  })
  const scene = new Scene()
  const draw = trackingLines(scene)
  const [mesh] = scene.children
  const eye = new Vector3(0, 130, 12)
  let compared = 0
  for (const game of games) game.forEach((play, i) => {
    const previous = pitchBefore(game, i)
    draw(play, 0.3, eye, 0.0002, previous)
    assert.equal(mesh.visible, !!pitchNumbers(play))
    if (!mesh.visible) return
    compared += previous ? 1 : 0
    assert.ok(mesh.geometry.attributes.position.array.every(Number.isFinite))
  })
  assert.ok(compared)
  draw(null)
  assert.equal(mesh.visible, false)
})
