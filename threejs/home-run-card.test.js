import assert from 'node:assert/strict'
import test from 'node:test'
import { homeRunFor } from './home-run-card.js'
import { wholeGame } from './replay-fixtures.js'
import { caption } from './scoreboard.js'

const plays = [1, 2, 3, 7].flatMap((seed) => wholeGame(seed).plays)
const homers = plays.filter((p) => /home run/i.test(p.summary))
const overFence = homers.filter((p) => !/inside-the-park/i.test(p.summary))

test('every home run has a graphic, and no other play has one', () => {
  assert.ok(overFence.length >= 3, `${overFence.length} home runs`)
  for (const play of plays) {
    const card = homeRunFor(play)
    assert.equal(card != null, homers.includes(play), play.summary)
    if (!card) continue
    assert.equal(card.name, play.pitch.batter)
    assert.equal(card.side, play.pitch.before.top ? 0 : 1)
    const [hr, rbi] = play.pitch.homeRun.today
    assert.deepEqual(card.figures, [['Today', `${hr} HR · ${rbi} RBI`]], 'an exhibition has no season')
  }
})

test('the graphic waits for the ball to land and shows the hit in believable figures', () => {
  for (const play of overFence) {
    const card = homeRunFor(play)
    assert.ok(card.at > play.ball.at(-1)[0] && card.at < play.duration, 'after the landing, before the end')
    const hit = Object.fromEntries(card.hit.map(([label, value, unit]) => [label, [value, unit]]))
    assert.deepEqual(Object.keys(hit), ['Distance', 'Height', 'Exit speed'])
    assert.ok(hit.Distance[0] > 280 && hit.Distance[0] < 550, `${hit.Distance[0]} ft`)
    assert.ok(hit.Height[0] > 25 && hit.Height[0] < 220, `${hit.Height[0]} ft high`)
    assert.ok(hit['Exit speed'][0] > 80 && hit['Exit speed'][0] < 125, `${hit['Exit speed'][0]} mph`)
    // The line under the score says the same.
    assert.ok(caption(play).includes(`${hit.Distance[0]} ft`) && caption(play).includes(`${hit['Exit speed'][0]} mph`))
  }
})

test('season totals include this game only when it counts toward the season', () => {
  const [play] = homers
  const { playerId, today: [hr, rbi] } = play.pitch.homeRun
  const batting = { [playerId]: [30, 100, 7, 21] }
  const season = (options) => homeRunFor(play, options).figures[0]
  assert.deepEqual(season({ batting, inSeason: true }), ['Season', `${7 + hr} HR · ${21 + rbi} RBI`])
  assert.deepEqual(season({ batting, inSeason: false }), ['Season', '7 HR · 21 RBI'])
  assert.deepEqual(season({ batting: {}, inSeason: true }), ['Season', `${hr} HR · ${rbi} RBI`])
})

test('a home run inside the park waits for the end of the play and gives no height', () => {
  const [play] = overFence
  const card = homeRunFor({ ...play, summary: play.summary.replace(/home run/i, 'Inside-the-park home run') })
  assert.equal(card.at, play.duration)
  assert.ok(!card.hit.some(([label]) => label === 'Height'))
})

test('a recording from before the figures were kept has no graphic', () => {
  const [play] = homers
  assert.equal(homeRunFor({ ...play, pitch: { ...play.pitch, homeRun: undefined } }), null)
})
