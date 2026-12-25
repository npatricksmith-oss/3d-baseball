import test from 'node:test'
import assert from 'node:assert/strict'
import { wholeGame } from './replay-fixtures.js'
import { playerPose } from './defense.js'
import { profile } from './profiles.js'
import { review } from './review.js'
import { playStart } from './swing.js'

// Every pitch of whole games, found by what the bases hold (#229).
const games = [1, 2, 3].map(wholeGame)
const RUBBER_HALF_M = 0.0762
const pitches = games.flatMap(({ plays, park }) =>
  plays.filter((p) => p.pitch.call !== 'Pickoff').map((play) => {
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    const { timing, events } = review(play)
    const front = pitcher.throwingSide > 0 ? 0 : 1
    return {
      play, front, back: 1 - front, pitcher: pitcher.playerId, form: profile(pitcher).delivery, edge: park.rubber - RUBBER_HALF_M,
      menOn: play.pitch.before.bases.some((id) => id != null),
      pose: (t) => playerPose(play, pitcher, t, timing?.contact ?? 0.45, events, park.base),
    }
  }),
)
const stretch = pitches.filter((p) => p.menOn)
const windup = pitches.filter((p) => !p.menOn)
const where = ({ play }, t) => ` at ${t.toFixed(2)} s, pitch ${play.index} (${play.summary})`
const step = 1 / 60

// When his front shoe has come 1 cm off the dirt, after `from`.
function footUp(p, from) {
  const rest = p.pose(from).legs[p.front].ankle.z
  let t = from
  while (t < -0.3 && p.pose(t).legs[p.front].ankle.z < rest + 0.01) t += step
  return t
}

test('with men on his hands and front foot start up when the game says he starts', () => {
  assert.ok(stretch.length)
  for (const p of stretch) {
    const start = p.play.deliveryCommit
    assert.ok(start > p.play.deliveryStart && start < -0.5, 'no start of the delivery' + where(p, start))
    const still = p.pose(start - 0.3)
    const hand = (t) => p.pose(t).arms[p.front].hand.distanceTo(still.arms[p.front].hand)
    assert.ok(hand(start) < 0.002, 'he moves before he starts' + where(p, start))
    assert.ok(hand(start + 0.1) > 0.005, 'his hands wait' + where(p, start + 0.1))
    const up = footUp(p, start) - start
    assert.ok(up > 0.09 && up < 0.2, `his foot leaves the dirt ${up.toFixed(2)} s after he starts` + where(p, start))
  }
})

test('the less time he has, the lower he lifts his front foot', () => {
  const lifts = stretch.map((p) => {
    const start = p.play.deliveryCommit
    let top = 0
    for (let t = start; t < -0.5; t += step) top = Math.max(top, p.pose(t).legs[p.front].ankle.z)
    return { start, top }
  }).sort((a, b) => a.start - b.start)
  const mean = (rows) => rows.reduce((sum, { top }) => sum + top, 0) / rows.length
  const n = Math.ceil(lifts.length / 10)
  const [slow, quick] = [mean(lifts.slice(0, n)), mean(lifts.slice(-n))]
  assert.ok(quick < slow - 0.05, `slowest ${slow.toFixed(2)} m, quickest ${quick.toFixed(2)} m`)
})

test('he pitches from the stretch with men on even when the pitch ends the inning', () => {
  const last = stretch.filter(({ play }) => play.pitch.after.outs === 3)
  assert.ok(last.length, 'no pitch with men on ends an inning')
  for (const p of last) {
    // Side-on in the set, not facing the plate.
    const { hips } = p.pose(p.play.deliveryCommit - 0.2)
    assert.ok(Math.abs(Math.cos(hips)) > 0.9, 'he faces the plate' + where(p, p.play.deliveryCommit))
  }
})

test('with empty bases the picture starts before his first step', () => {
  const [rockers, others] = ['rocker', 'side'].map((kind) => windup.filter((p) => p.form.windup === kind))
  assert.ok(rockers.length && others.length)
  for (const p of rockers) {
    const start = playStart(p.play)
    const first = p.pose(start)
    assert.ok(Math.abs(Math.sin(first.hips)) > 0.95, 'he does not face the plate' + where(p, start))
    let back = 0
    for (let t = start; t < -1.3; t += step)
      back = Math.max(back, p.pose(t).legs[p.front].ankle.y - first.legs[p.front].ankle.y)
    assert.ok(back > 0.2, 'his step back is not in the picture' + where(p, start))
  }
  // The others stand side-on with their hands together until the leg lift.
  for (const p of others) {
    const start = playStart(p.play)
    const first = p.pose(start)
    assert.ok(Math.abs(Math.cos(first.hips)) > 0.95, 'he faces the plate' + where(p, start))
    const [a, b] = first.arms
    assert.ok(a.hand.distanceTo(b.hand) < 0.15, 'his hands are apart' + where(p, start))
    const still = p.pose(p.form.lift - 0.15).legs[p.front].ankle
    assert.ok(still.distanceTo(first.legs[p.front].ankle) < 0.001, 'he moves his front foot' + where(p, start))
  }
})

test('with empty bases his front foot is off the dirt when it is on MLB video', () => {
  // 53 pitchers: 0.7 to 1.45 s before release, about 1.1 in the middle.
  const times = [...new Map(windup.map((p) => [p.pitcher, p])).values()].map((p) => -footUp(p, p.form.lift - 0.05))
  for (const t of times) assert.ok(t > 0.7 && t < 1.45, t.toFixed(2))
  const middle = times.sort((a, b) => a - b)[times.length >> 1]
  assert.ok(middle > 0.95 && middle < 1.25, `middle ${middle.toFixed(2)}`)
  assert.ok(times.at(-1) - times[0] > 0.15, 'they all lift at the same time')
})

test('a recording made before the game knew how long a windup takes starts in time', () => {
  // A recording made before the game knew how long a windup takes.
  const { play } = windup[0]
  assert.equal(playStart({ ...play, deliveryStart: -1.65 }), playStart(play))
})

test('his back shoe is along the front edge of the rubber until he strides', () => {
  for (const p of pitches) {
    const from = p.menOn ? p.play.deliveryStart : p.form.lift - 0.02
    for (let t = from; t < -0.32; t += 0.1) {
      const { ankle, bank } = p.pose(t).legs[p.back]
      const gap = p.edge - ankle.y
      assert.ok(gap > 0.035 && gap < 0.055, `his ankle is ${(gap * 100).toFixed(1)} cm from the rubber` + where(p, t))
      assert.ok(Math.abs(bank) < 0.1, 'he stands on the side of his shoe' + where(p, t))
    }
  }
})
