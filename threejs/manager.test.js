import test from 'node:test'
import assert from 'node:assert/strict'
import { liveGame, newPitcher, nextWait, penLine, pitcherLine, playerLine } from './manager.js'

const state = (at, name, over = false) => ({ at, over, pitcher: { name } })

test('each order names the pitch it was made for', async () => {
  const sent = []
  const answers = [
    { play: { n: 2 }, state: state(2, 'Starter') },
    { state: state(2, 'Reliever') },
    { play: { n: 3 }, state: state(3, 'Reliever', true) },
  ]
  const game = liveGame(async (action, fields) => {
    sent.push([action, fields])
    return answers.shift()
  }, 'key', state(1, 'Starter'))
  assert.deepEqual(await game.next(), { n: 2 })
  await game.order('pitcher', { player: 7 })
  assert.equal(game.state.pitcher.name, 'Reliever')
  assert.equal(game.over, false)
  await game.next()
  assert.equal(game.over, true)
  assert.deepEqual(sent, [
    ['next', { token: 'key', at: 1 }],
    ['pitcher', { token: 'key', at: 2, player: 7 }],
    ['next', { token: 'key', at: 2 }],
  ])
  assert.equal(game.before(0).pitcher.pitches, 0)
  // During play 2 the manager still sees what he knew before it.
  assert.deepEqual([0, 1, 2].map((i) => game.before(i).pitcher.name), ['Starter', 'Starter', 'Reliever'])
})

test('a refused order changes nothing and the game can go on', async () => {
  const game = liveGame(async () => { throw new Error('Your pitcher must stay in.') }, 'key', state(1, 'Starter'))
  await assert.rejects(game.order('pitcher', { player: 7 }), /must stay in/)
  assert.equal(game.state.pitcher.name, 'Starter')
  assert.equal(game.busy, false)
})

test('leaving ends the game once', () => {
  const sent = []
  const game = liveGame(async (action) => { sent.push(action) }, 'key', state(1, 'Starter'))
  game.end()
  game.end()
  assert.deepEqual(sent, ['end'])
})

test('a new pitcher is compared with the last one on his own side', () => {
  const play = (top, pitcher) => ({ pitch: { pitcher, before: { top } } })
  const plays = [play(true, 'Home A'), play(false, 'Away A')]
  assert.equal(newPitcher(plays), null)
  assert.equal(newPitcher([...plays, play(true, 'Home A')]), null)
  assert.equal(newPitcher([...plays, play(true, 'Home B')]), 'Home B')
})

test('there is more time before a new batter, and the words fit one or many', () => {
  const play = (balls, strikes, lineScore) => ({ pitch: { after: { balls, strikes }, lineScore } })
  assert.ok(nextWait(play(0, 0)) > nextWait(play(1, 0)))
  assert.equal(nextWait(play(1, 2, {})), nextWait(play(0, 0)))
  assert.equal(pitcherLine({ name: 'A', pitches: 1, condition: 'Fresh' }), 'A · 1 pitch · Fresh')
  assert.equal(penLine({ role: 'Long', throws: 'L', condition: 'Working', yesterday: 12 }),
    'Long · Left-handed · Working · threw 12 pitches yesterday')
  assert.equal(playerLine({ position: 'CF', bats: 'S', bat: 'Quick bat', speed: 'Fast' }),
    'CF · Switch hitter · Quick bat · Fast')
})
