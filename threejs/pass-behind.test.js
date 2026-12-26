import assert from 'node:assert/strict'
import test from 'node:test'
import { nearest, walls } from './ease-down.js'
import { stagedPlay } from './moment.js'
import { LEAST_M } from './pass-behind.js'
import { wholeGames } from './replay-fixtures.js'
import { poseAt } from './tracks.js'

// Every ball in play of 24 games (#255). In twelve there are only about 40 meetings,
// so one more or less at second base decides the share that is left.
const played = []
for (const first of [1, 9, 17]) for (const { park, plays } of await wholeGames([0, 1, 2, 3, 4, 5, 6, 7].map((i) => first + i))) {
  plays.forEach((recorded, i) => {
    if (recorded.pitch?.call !== 'InPlay' || !recorded.catches) return
    played.push({ recorded, park, play: stagedPlay(recorded, park, plays[i + 1] ?? null), label: `play ${recorded.index}` })
  })
}
const place = ({ track }, t) => poseAt(track, t).position.setZ(0)
const fielders = ({ actors }) => actors.filter((a) => a.fielding)
const passes = played.flatMap((p) => fielders(p.play).flatMap((actor) => (actor.passes ?? []).map((move) => ({
  ...p, actor, move, label: `${p.label} fielder ${actor.id & 127}`,
}))))

// The pairs of fielders who come nearer to each other than two men can stand.
function meetings(play, { pitch, duration }) {
  const men = fielders(play)
  const near = new Map()
  for (let t = pitch.contact; t < duration; t += 0.05) {
    const at = men.map((a) => place(a, t))
    for (let i = 0; i < men.length; i++) for (let j = i + 1; j < men.length; j++)
      if (at[i].distanceTo(at[j]) < LEAST_M - 0.05) near.set(`${men[i].id & 127} and ${men[j].id & 127}`, t)
  }
  return near
}

test('fielders do not run through each other', (ctx) => {
  let before = 0
  const left = []
  for (const { recorded, play, label } of played) {
    before += meetings(recorded, recorded).size
    for (const [men, t] of meetings(play, recorded)) left.push(`${label}, ${men} at ${t.toFixed(1)}`)
  }
  ctx.diagnostic(`${before} in the recordings, ${left.length} on the screen: ${left.join('; ')}`)
  assert.ok(before > 20, `${before}`)
  // Two men who both have to be there: one has the ball where the other one dived for it.
  assert.ok(left.length <= 0.12 * before, `${left.length} of ${before}: ${left.join('; ')}`)
})

test('a man who goes round another is on his own line for the ball', () => {
  assert.ok(passes.length > 20, `${passes.length}`)
  for (const { recorded, actor, move, label } of passes) {
    const times = recorded.catches.filter((c) => c.id === actor.id).flatMap(({ at, throwAt, tags = [], touches = [] }) =>
      [at, throwAt ?? at, ...[...tags, ...touches].map((e) => e.at)])
    for (const t of times) assert.ok(t <= move.from + 1e-6 || t >= move.home - 1e-6, `${label}: beside his line at ${t}`)
    for (const { id, at } of recorded.missedDives ?? [])
      if (id === actor.id) assert.ok(at <= move.from || at >= move.home, `${label}: beside his line in a dive`)
    assert.ok(move.from > recorded.pitch.contact, `${label}: he goes round before the hit`)
  }
})

test('he goes round without a jump in his speed, and not into a wall', () => {
  for (const { play, park, actor, move, label } of passes) {
    const own = play.source.actors.find((a) => a.id === actor.id)
    const speed = (man, t) => place(man, t).distanceTo(place(man, t - 0.1)) / 0.1
    let most = 9.1
    for (let t = 0; t < own.track.at(-1)[0]; t += 0.1) most = Math.max(most, speed(own, t) + 0.6)
    const stop = Math.min(move.home, play.duration)
    for (let t = move.from + 0.1; t < stop; t += 0.1) {
      assert.ok(speed(actor, t) < most, `${label}: ${speed(actor, t).toFixed(1)} m/s at ${t.toFixed(1)}`)
      const { x, y } = place(actor, t)
      for (const { from, to } of walls(park)) {
        const was = place(own, t)
        assert.ok(nearest(from, to, x, y) > Math.min(0.55, nearest(from, to, was.x, was.y) - 0.1), `${label}: at the wall`)
      }
    }
  }
})

test('a man who catches a fly on the run needs a few steps to stop', () => {
  let count = 0
  for (const { recorded, play, park, label } of played) {
    const last = recorded.catches.at(-1)
    if (!last?.caughtInAir || last.diving || last.throwAt != null) continue
    const man = play.actors.find((a) => a.id === last.id)
    const speed = (t) => place(man, t).distanceTo(place(man, t - 0.1)) / 0.1
    const [before, height] = [speed(last.at - 0.05), play.ball.findLast(([t]) => t <= last.at + 1e-3)[1][2]]
    const [end] = recorded.actors.find((a) => a.id === last.id).track.at(-1)
    if (before < 6 || height < 1 || end > last.at + 0.2) continue
    const { x, y } = place(man, last.at)
    // A wall or a teammate can stop him sooner.
    if (walls(park).some(({ from, to }) => nearest(from, to, x, y) < 6)) continue
    count++
    assert.ok(speed(last.at + 0.5) > 0.4 * before, `${label}: from ${before.toFixed(1)} to ${speed(last.at + 0.5).toFixed(1)} m/s in half a second`)
  }
  assert.ok(count, 'somebody catches a fly on the run')
})
