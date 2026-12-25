import assert from 'node:assert/strict'
import test from 'node:test'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { playerPose } from './defense.js'
import { swingPose } from './swing.js'
import { NECK } from './eyes.js'
import { angle, forward } from './axes.js'
import { ballAt, poseAt } from './tracks.js'
import { soleHeight, studShift } from './legs.js'

// Heads, idle fielders and the pace of a steady run (#227). Every play and
// man here is found by what he does in two whole games, not by its number.
const deg = 180 / Math.PI
const games = [1, 2].map((seed) => ({ seed, ...wholeGame(seed) }))

function* men() {
  for (const { seed, park, plays } of games)
    for (const play of plays) {
      const { timing, events, batting } = review(play)
      if (!timing || play.pitch?.contact == null) continue
      for (const actor of play.actors) {
        const batter = actor.id === play.batter
        const pose = (t) => batter
          ? swingPose(play, actor, t, batting, park.base)
          : playerPose(play, actor, t, timing.contact, events, park.base)
        yield { play, actor, batter, pose, contact: timing.contact, own: events.filter((e) => e.actor === actor),
          end: Math.min(play.duration, play.recordedEnd ?? Infinity),
          who: `game ${seed}, play ${play.index}, ${batter ? 'the hitter' : actor.fielding ? 'fielder ' + (actor.id & 127) : 'a runner'}` }
      }
    }
}

const speedAt = (track, t) => poseAt(track, t - 0.1).position.distanceTo(poseAt(track, t + 0.1).position) / 0.2
const busy = (own, t) => own.some((e) => t > e.at - 0.6 && t < (e.throwAt ?? e.at + 1) + 0.8)

test('a fielder standing still looks at the ball', (ctx) => {
  let looks = 0, away = 0
  for (const { play, actor, pose, contact, own, end } of men()) {
    if (!actor.fielding || (actor.id & 127) <= 2) continue
    for (let t = contact + 1; t < end; t += 0.2) {
      // He has stood for a second, and a ball at his feet has no direction.
      if (busy(own, t) || [0, 0.25, 0.5, 0.75, 1].some((s) => speedAt(actor.track, t - s) > 0.3)) continue
      const { neck, head } = pose(t)
      const ball = ballAt(play.ball, t).sub(neck).setZ(0)
      if (ball.length() < 3) continue
      looks++
      if (forward(head).angleTo(ball) * deg > 60) away++
    }
  }
  ctx.diagnostic(`${away} of ${looks} looks more than 60 degrees off the ball`)
  assert.ok(looks > 1000)
  // It was more than one look in four.
  assert.ok(away < 0.08 * looks, `${away} of ${looks}`)
})

test('no head turns farther than a neck goes, or jumps', (ctx) => {
  let checked = 0, most = 0, quickest = 0
  const jumps = []
  for (const { play, actor, batter, pose, contact, own, end, who } of men()) {
    if (batter ? play.pitch.swing == null : (actor.id & 127) <= 2 && actor.fielding) continue
    let last = null
    for (let t = contact + 1; t < end; t += 1 / 30) {
      if (busy(own, t)) { last = null; continue }
      const { head, chest, hips } = pose(t)
      const turned = forward(head).angleTo(forward(chest ?? hips)) * deg
      most = Math.max(most, turned)
      assert.ok(turned < NECK * deg + 8, `${who} at ${t.toFixed(2)}: head ${turned.toFixed(0)} degrees from the chest`)
      if (last != null) {
        const moved = forward(head).angleTo(forward(last)) * deg
        quickest = Math.max(quickest, moved)
        if (moved > 45) jumps.push(`${who} at ${t.toFixed(2)}: head jumps ${moved.toFixed(0)} degrees in a frame`)
      }
      last = head
      checked++
    }
  }
  ctx.diagnostic(`${checked} looks, at most ${most.toFixed(0)} degrees from the chest, ${quickest.toFixed(0)} in 1/30 s`)
  assert.ok(checked > 10000)
  // One man whose whole body snaps round into a catch, and one runner who
  // spins off his base, still do. It was sixty before the neck kept its side.
  assert.ok(jumps.length <= 0.00002 * checked, jumps.join('\n'))
})

test('the same moment shows the same head after a seek', () => {
  let checked = 0
  for (const { pose, contact, end, who } of men()) {
    checked++
    const t = contact + 0.6 * (end - contact)
    const first = pose(t).head
    pose(end)
    pose(contact)
    assert.equal(pose(t).head, first, who)
  }
  assert.ok(checked > 1000)
})

// Dorn, Schache and Pandy 2012: near 3.5 m/s a man takes about 2.6 steps a
// second and near 5 m/s about 2.9. The jog used to run at 3.5 to 4.
test('a man at a steady jog takes long steps, not quick ones', (ctx) => {
  const times = []
  for (const { actor, batter, pose, contact, own, end } of men()) {
    if (batter || (actor.id & 127) <= 2 && actor.fielding) continue
    const lands = []
    const up = [true, true]
    for (let t = contact + 0.8; t < end; t += 1 / 60) {
      pose(t).legs.forEach((leg, k) => {
        const down = leg.ankle.z - soleHeight(leg.heel) < 0.004
        if (down && up[k]) lands.push([t, k])
        up[k] = !down
      })
    }
    for (let i = 1; i < lands.length; i++) {
      const [[t0, k0], [t1, k1]] = [lands[i - 1], lands[i]]
      if (k0 === k1 || busy(own, t0) || busy(own, t1)) continue
      const steady = [-0.4, -0.2, 0, 0.2, 0.4].map((s) => speedAt(actor.track, (t0 + t1) / 2 + s))
      if (Math.min(...steady) < 3 || Math.max(...steady) > 5 || Math.max(...steady) - Math.min(...steady) > 0.3) continue
      times.push(t1 - t0)
    }
  }
  times.sort((a, b) => a - b)
  const middle = times[times.length >> 1]
  ctx.diagnostic(`${times.length} steady steps, middle one ${middle?.toFixed(3)} s`)
  assert.ok(times.length > 40)
  assert.ok(middle > 0.31 && middle < 0.42, `middle step ${middle.toFixed(3)} s`)
})

test('the front shoe of a hitter who takes a pitch does not slide once it is down', (ctx) => {
  let takes = 0
  for (const { seed, park, plays } of games)
    for (const play of plays) {
      const { batting } = review(play)
      if (!batting || play.pitch.swing) continue
      const hitter = play.actors.find((a) => a.id === play.batter)
      const [x, y] = hitter.track[0][1]
      if (hitter.track.some(([, p]) => p[0] !== x || p[1] !== y)) continue
      takes++
      const shoes = (t) => swingPose(play, hitter, t, batting, park.base).legs.map((leg) =>
        leg.ankle.clone().addScaledVector(forward(leg.toe), -studShift(leg.heel)).setZ(0))
      // His back foot never moves. His front foot strides and then stays.
      const up = (t) => swingPose(play, hitter, t, batting, park.base).legs[1].ankle.z > soleHeight(0) + 0.005
      let landed = 0
      for (let t = 0; t <= batting.finish; t += 0.01) if (up(t)) landed = t + 0.01
      assert.ok(landed < batting.finish - 0.05, `game ${seed}, play ${play.index}: he is left with a foot in the air`)
      const first = shoes(landed)
      assert.ok(shoes(0)[0].distanceTo(first[0]) < 0.02, `game ${seed}, play ${play.index}: his back shoe slid`)
      for (let t = landed; t <= batting.finish; t += 0.05)
        shoes(t).forEach((shoe, k) => assert.ok(shoe.distanceTo(first[k]) < 0.02,
          `game ${seed}, play ${play.index} at ${t.toFixed(2)}: a shoe slid ${(100 * shoe.distanceTo(first[k])).toFixed(1)} cm`))
    }
  ctx.diagnostic(`${takes} taken pitches`)
  assert.ok(takes > 20)
})
