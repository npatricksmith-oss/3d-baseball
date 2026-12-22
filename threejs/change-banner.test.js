import assert from 'node:assert/strict'
import test from 'node:test'
import { bannerFor, dueUp } from './change-banner.js'
import { wholeGame } from './replay-fixtures.js'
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

test('due up names the next three hitters in the order they come to the plate', () => {
  for (const i of breaks) {
    const { side, names } = dueUp(plays, i)
    const order = plays.slice(i + 1).filter((p) => (p.pitch.before.top ? 0 : 1) === side)
    assert.equal(names[0], plays[i + 1].pitch.batter)
    const ids = [...new Set(order.map((p) => p.batter))].slice(0, 3)
    assert.deepEqual(names, ids.map((id) => order.find((p) => p.batter === id).pitch.batter))
  }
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
