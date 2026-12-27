import assert from 'node:assert/strict'
import test from 'node:test'
import { bigMoment, halfAfter, landing, nextShown, pressure, reached, skipChoices, worthWatching } from './pacing.js'
import { isPitchingChange } from './pitching-change.js'
import { wholeGame } from './replay-fixtures.js'

const state = (inning, top, outs, on, away, home) =>
  ({ inning, top, outs, balls: 0, strikes: 0, bases: [1, 2, 3].map((base) => (on.includes(base) ? base : null)), score: [away, home] })
const games = [1, 2, 3, 4].map((seed) => wholeGame(seed).plays)

test('a late close game with runners on is a big moment, and a lost one is not', () => {
  assert.ok(bigMoment(state(9, false, 2, [1, 2, 3], 4, 3)))
  assert.ok(bigMoment(state(8, true, 1, [2, 3], 3, 3)))
  assert.ok(!bigMoment(state(1, true, 0, [], 0, 0)))
  assert.ok(!bigMoment(state(9, true, 2, [1, 2, 3], 1, 9)))
  assert.ok(pressure(state(7, false, 1, [1], 3, 3)) > pressure(state(2, false, 1, [1], 3, 3)))
})

test('an average plate appearance is about 1, and about one in ten is a big moment', () => {
  const all = games.flat().filter(({ pitch: { before, call } }) => call !== 'Pickoff' && !before.balls && !before.strikes)
  const mean = all.reduce((sum, p) => sum + pressure(p.pitch.before), 0) / all.length
  // One game alone goes from 0.7 to 2, so four close games together come to more than 1.5.
  assert.ok(mean > 0.6 && mean < 1.9, 'mean ' + mean)
  const big = all.filter((p) => bigMoment(p.pitch.before)).length / all.length
  assert.ok(big > 0.02 && big < 0.3, 'share ' + big)
})

test('balls in play and big moments leave out most pitches, and nothing that changes the game', () => {
  for (const plays of games) {
    const shown = new Set()
    for (let i = nextShown(plays, -1, false); i != null; i = nextShown(plays, i, false)) shown.add(i)
    assert.ok(shown.size < plays.length * 0.6, `${shown.size} of ${plays.length}`)
    assert.ok(shown.has(plays.length - 1), 'the last out')
    plays.forEach(({ pitch, summary }, i) => {
      if (shown.has(i)) return
      const { call, before, after, lineScore } = pitch
      assert.ok(call !== 'InPlay' && !pitch.hitBatter && !lineScore, summary)
      assert.deepEqual(after.score, before.score, summary)
      assert.ok(!/home run|stole|caught stealing|picked off/i.test(summary) || /strikeout|walk/i.test(summary), summary)
      // Only a walk moves a runner.
      const on = (s) => s.bases.map((b) => b != null).join()
      assert.ok(on(before) === on(after) || /walk/i.test(summary), summary)
    })
    assert.deepEqual(plays.map((_, i) => nextShown(plays, i, true)), plays.map((_, i) => plays[i + 1] && i + 1))
  }
})

test('the pitch before a new pitcher is always shown, so that he is seen to come in', () => {
  const change = ([a, b]) => isPitchingChange(a, b)
  const real = games.flatMap((plays) => plays.slice(1).map((next, i) => [plays[i], next])).find(change)
  assert.ok(real, 'no new pitcher in any game')
  // Two ordinary balls to the first batter, with a new pitcher for the second one.
  const ball = (play) => {
    const now = state(2, real[0].pitch.before.top, 0, [], 0, 0)
    return { ...play, pitch: { ...play.pitch, call: 'Ball', hitBatter: false, lineScore: null, before: now, after: { ...now, balls: 1 } } }
  }
  const plays = [ball(real[0]), ball(real[0]), ball(real[1]), ball(real[1])]
  assert.ok(plays.every((p) => !worthWatching(p)))
  assert.ok(change(plays.slice(1, 3)))
  assert.equal(nextShown(plays, -1, false), 1)
  assert.equal(nextShown(plays, 1, false), undefined)
})

test('the half after each pitch is the half of the next one', () => {
  for (const plays of games)
    plays.slice(1).forEach(({ pitch: { before } }, i) =>
      assert.deepEqual(halfAfter(plays[i]), { inning: before.inning, top: before.top }))
})

test('the list goes to the next half, the innings after it and the end', () => {
  const text = (inning, top) => skipChoices({ inning, top }).map((c) => c.text)
  assert.deepEqual(text(6, true), ['Bottom 6', 'Inning 7', 'Inning 8', 'Inning 9', 'End of the game'])
  assert.deepEqual(text(6, false), ['Top 7', 'Inning 8', 'Inning 9', 'End of the game'])
  assert.deepEqual(text(8, false), ['Top 9', 'End of the game'])
  // These halves are played only if the game needs them.
  assert.deepEqual(text(9, true), ['Bottom 9, if needed', 'End of the game'])
  assert.deepEqual(text(9, false), ['Top 10, if needed', 'End of the game'])
})

test('a skip lands on the first pitch of its half, or on the last play when the game ends first', () => {
  for (const plays of games) {
    const starts = plays.flatMap(({ pitch: { before } }, i) =>
      i && before.top !== plays[i - 1].pitch.before.top ? i : [])
    assert.ok(starts.length > 15)
    for (const at of [0, ...starts]) {
      const [next, ...others] = skipChoices(plays[at].pitch.before)
      assert.equal(landing(plays, at, next.to), starts.find((i) => i > at) ?? plays.length - 1)
      for (const { to } of others) {
        const i = landing(plays, at, to)
        if (i === plays.length - 1) continue
        assert.deepEqual([plays[i].pitch.before.inning, plays[i].pitch.before.top], [to.inning, true])
        assert.ok(starts.includes(i))
      }
      assert.equal(landing(plays, at, null), plays.length - 1)
    }
    // A live game that has not come that far has nowhere to land yet.
    const part = plays.slice(0, starts[2])
    assert.equal(landing(part, 0, { inning: 5, top: true }), -1)
    assert.equal(landing(part, 0, null), -1)
  }
  assert.ok(reached({ inning: 5, top: false }, { inning: 5, top: true }))
  assert.ok(!reached({ inning: 5, top: true }, { inning: 5, top: false }))
  assert.ok(!reached({ inning: 20, top: true }, null))
  assert.ok(worthWatching(games[0].at(-1)))
})
