import assert from 'node:assert/strict'
import test from 'node:test'
import { FIRST_PITCH_MIN, HALF_GAP_S, PITCH_GAP_S, bannerFor, dueUp, elapsedGameTime, timeOfDay } from './change-banner.js'
import { wholeGame } from './pool-games.js'
import { average } from './scoreboard.js'
import { isSideChange } from './side-change.js'

const { plays } = wholeGame(7)
const breaks = plays.flatMap((p, i) => (isSideChange(p, plays[i + 1]) ? [i] : []))

test('every change of sides in a game has a banner with the score the game recorded', () => {
  assert.ok(breaks.length >= 16, `${breaks.length} breaks`)
  for (const i of breaks) {
    const banner = bannerFor(plays, i)
    const { before, lineScore } = plays[i].pitch
    assert.match(banner.title, new RegExp(`^${before.top ? 'Middle' : 'End'} of the ${before.inning}`))
    assert.deepEqual(banner.rows.map((r) => r.r), lineScore.total.map(String))
    assert.deepEqual(banner.rows.map((r) => r.h), lineScore.hits.map(String))
    assert.equal(banner.side, before.top ? 1 : 0, 'the club that was in the field bats next')
    assert.equal(banner.pitcher, plays[i + 1].pitch.pitcher)
  }
})

test('due up lists the next three hitters by their places in the batting order', () => {
  const starts = new Set()
  for (const i of breaks) {
    const { side, hitters } = dueUp(plays, i)
    const order = plays.slice(i + 1).filter((p) => (p.pitch.before.top ? 0 : 1) === side)
    assert.equal(hitters[0].name, plays[i + 1].pitch.batter)
    const ids = [...new Set(order.map((p) => p.batter))].slice(0, 3)
    assert.deepEqual(hitters.map((h) => h.name), ids.map((id) => order.find((p) => p.batter === id).pitch.batter))
    // Places follow one another and go from 9 back to 1.
    hitters.forEach((h, k) => assert.equal(h.order, ((hitters[0].order - 1 + k) % 9) + 1))
    // The first hitter follows the last man of his club to finish a turn, or repeats an unfinished one.
    const before = plays.slice(0, i + 1).filter((p) => (p.pitch.before.top ? 0 : 1) === side).at(-1)
    const last = before ? before.batter & 127 : 0
    assert.ok([last, (last % 9) + 1].includes(hitters[0].order), `${hitters[0].order} after ${last}`)
    starts.add(hitters[0].order)
  }
  assert.ok(starts.size > 1, 'every half began with the same place in the order')
})

test('a live game, which has only the next pitch, still lists three hitters', () => {
  for (const i of breaks) {
    const { hitters } = dueUp(plays.slice(0, i + 2), i)
    assert.equal(hitters.length, 3)
    assert.equal(hitters[0].name, plays[i + 1].pitch.batter)
    hitters.forEach((h, k) => assert.equal(h.order, ((hitters[0].order - 1 + k) % 9) + 1))
    assert.deepEqual(hitters.slice(1).map((h) => h.name), plays[i].pitch.dueUp.slice(1).map((h) => h.name))
    // The hitter who is up may be a pinch hitter. His own name goes in place of the scheduled one.
    const pinch = { ...plays[i + 1], pitch: { ...plays[i + 1].pitch, batter: 'Pinch Hitter' } }
    const names = dueUp([...plays.slice(0, i + 1), pinch], i).hitters.map((h) => h.name)
    assert.deepEqual(names, ['Pinch Hitter', ...hitters.slice(1).map((h) => h.name)])
  }
})

test('a recording from before the batting order was kept lists the hitters it knows', () => {
  const [i] = breaks
  const old = plays.slice(0, i + 2)
  old[i] = { ...old[i], pitch: { ...old[i].pitch, dueUp: undefined } }
  assert.deepEqual(dueUp(old, i).hitters.map((h) => h.name), [plays[i + 1].pitch.batter])
})

test('each hitter due up has his own season average and his hits and at-bats today', () => {
  assert.equal(average([0, 4]), '.000')
  assert.equal(average([25, 88]), '.284')
  assert.equal(average([3, 3]), '1.000')
  assert.equal(average([0, 0]), '')
  assert.equal(average(undefined), '')
  let lines = 0, followed = 0
  for (const i of breaks) {
    const scheduled = plays[i].pitch.dueUp
    // Give every man a different season, so that a mix-up shows.
    const batting = Object.fromEntries(scheduled.map((h, k) => [h.playerId, [20 + k, 100]]))
    const { hitters } = dueUp(plays.slice(0, i + 2), i, 3, batting)
    for (const h of hitters) {
      const k = scheduled.findIndex((s) => s.order === h.order && s.name === h.name)
      // This exhibition's plays leave out the id of the man who is up, so he has no season to find.
      assert.equal(h.average, h.playerId == null ? '' : `.${20 + k}0`)
      assert.equal(h.today, scheduled[k]?.today?.join('-') ?? '')
      lines += Boolean(h.today)
    }
    // An exhibition has no season. Read from the pitches that follow, every man who is still in
    // his place in the order has the figures the simulator gave him, and nobody else has any.
    for (const h of dueUp(plays, i).hitters) {
      const same = scheduled.find((s) => s.order === h.order && s.name === h.name)
      assert.equal(h.average, '')
      assert.equal(h.today, same?.today?.join('-') ?? '')
      followed += Boolean(h.today)
    }
    // A pinch hitter does not take over the figures of the man he bats for.
    const actors = plays[i + 1].actors.map((a) => a.id === plays[i + 1].batter && !a.fielding ? { ...a, playerId: -1 } : a)
    const pinch = dueUp([...plays.slice(0, i + 1), { ...plays[i + 1], actors }], i, 3, { ...batting, '-1': [1, 4] }).hitters[0]
    assert.deepEqual([pinch.average, pinch.today], ['.250', ''])
  }
  assert.ok(lines > 0 && followed > lines / 2, `${lines} and ${followed} hitters due up had batted before`)
})

test('the time of day counts the plays and the gaps between them, and only from the first pitch', () => {
  assert.equal(timeOfDay(0, 11 * 60 + 5), '11:05 AM')
  assert.equal(timeOfDay(59, 13 * 60 + 5), '1:05 PM')
  assert.equal(timeOfDay(55 * 60, 11 * 60 + 5), '12:00 PM')
  assert.equal(timeOfDay(5 * 3600, 19 * 60 + 5), '12:05 AM')
  assert.equal(elapsedGameTime(plays, 0), plays[0].duration)
  assert.equal(elapsedGameTime(plays, 0, -5), 0)
  for (const [i, play] of plays.entries()) {
    const start = elapsedGameTime(plays, i, 0)
    assert.equal(elapsedGameTime(plays, i, -1), start)
    assert.equal(elapsedGameTime(plays, i, play.duration / 2), start + play.duration / 2)
    assert.equal(elapsedGameTime(plays, i, play.duration + 1), elapsedGameTime(plays, i))
  }
  for (let i = 1; i < plays.length; i++) {
    const gap = elapsedGameTime(plays, i) - elapsedGameTime(plays, i - 1) - plays[i].duration
    assert.ok(Math.abs(gap - (breaks.includes(i - 1) ? HALF_GAP_S : PITCH_GAP_S)) < 1e-6)
  }
  for (const i of breaks) {
    for (const start of Object.values(FIRST_PITCH_MIN))
      assert.equal(bannerFor(plays, i, undefined, start).time, timeOfDay(elapsedGameTime(plays, i), start))
  }
  // A recording of a later inning cannot know how long the game has run.
  const later = plays.slice(breaks[1] + 1)
  assert.equal(elapsedGameTime(later, 3), null)
  assert.equal(bannerFor(later, breaks[2] - breaks[1] - 1).time, '')
})

test('there is no banner inside a half, at the end of the game or without a line score', () => {
  plays.forEach((_, i) => {
    if (!breaks.includes(i)) assert.equal(bannerFor(plays, i), null)
  })
  const [i] = breaks
  const old = plays.slice()
  old[i] = { ...old[i], pitch: { ...old[i].pitch, lineScore: undefined } }
  assert.equal(bannerFor(old, i), null)
})
