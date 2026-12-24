import test from 'node:test'
import assert from 'node:assert/strict'
import { fielderLine, liveGame, managerMoment, newPitcher, nextWait, penLine, pitcherLine, playerLine, warmLine, warmNames } from './manager.js'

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
  }, 'key', state(0, 'Starter'), state(1, 'Starter'))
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
  assert.equal(game.before(0).at, 0)
  // During play 2 the manager still sees what he knew before it.
  assert.deepEqual([0, 1, 2].map((i) => game.before(i).pitcher.name), ['Starter', 'Starter', 'Reliever'])
})

test('an order before the pitch takes it back once, and a refused one leaves it', async () => {
  const sent = []
  const answers = [
    new Error('Your pitcher must stay in.'),
    { state: state(0, 'Reliever') },
    { state: state(0, 'Closer') },
    { play: { n: 1 }, state: state(1, 'Closer') },
  ]
  const game = liveGame(async (action, { at, takeBack }) => {
    sent.push([action, at, takeBack])
    const answer = answers.shift()
    if (answer instanceof Error) throw answer
    return answer
  }, 'key', state(0, 'Starter'), state(1, 'Starter', true))
  game.early = true
  assert.equal(game.state.at, 0)
  await assert.rejects(game.order('pitcher', { player: 7 }), /must stay in/)
  assert.deepEqual([game.takenBack, game.over, game.state.at], [false, true, 0])
  await game.order('pitcher', { player: 8 })
  assert.deepEqual([game.takenBack, game.over, game.state.pitcher.name], [true, false, 'Reliever'])
  await game.order('pitcher', { player: 9 })
  game.early = false
  assert.deepEqual(await game.next(), { n: 1 })
  assert.equal(game.takenBack, false)
  assert.deepEqual([0, 1].map((i) => game.before(i).pitcher.name), ['Closer', 'Closer'])
  assert.deepEqual(sent, [['pitcher', 0, true], ['pitcher', 0, true], ['pitcher', 0, undefined], ['next', 0, undefined]])
})

test('the manager may act whenever the ball is not in play', () => {
  const play = { ball: [[0, [0, 1, 0]]], duration: 5 }
  assert.deepEqual([-Infinity, -0.01, 0, 4.9, 5].map((t) => managerMoment(play, t)),
    ['before', 'before', null, null, 'after'])
})

test('a refused order changes nothing and the game can go on', async () => {
  const game = liveGame(async () => { throw new Error('Your pitcher must stay in.') }, 'key', state(0, 'Starter'), state(1, 'Starter'))
  await assert.rejects(game.order('pitcher', { player: 7 }), /must stay in/)
  assert.equal(game.state.pitcher.name, 'Starter')
  assert.equal(game.busy, false)
})

test('leaving ends the game once', () => {
  const sent = []
  const game = liveGame(async (action) => { sent.push(action) }, 'key', state(0, 'Starter'), state(1, 'Starter'))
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
  assert.equal(penLine({ role: 'Long', throws: 'L', condition: 'Working', yesterday: 12, throwing: false, wait: 18 }),
    'Not warm · Long · Left-handed · Working · threw 12 pitches yesterday')
  assert.equal(playerLine({ position: 'CF', bats: 'S', bat: 'Quick bat', speed: 'Fast' }),
    'CF · Switch hitter · Quick bat · Fast')
})

test('the bullpen shows who is ready and who is getting ready', () => {
  const pen = [{ name: 'A', wait: 0 }, { name: 'B', wait: 1, throwing: true }, { name: 'C', wait: 9 }]
  assert.deepEqual(pen.map(warmLine), ['Ready', 'Ready in about 1 pitch', 'Not warm'])
  assert.equal(warmNames(pen), ' · Ready: A · Warming up: B')
  assert.equal(warmNames([pen[2]]), '')
})

test('the game stops once for each important moment, and always when the computer hands it back', async () => {
  const at = (n, auto, ...keys) => ({ state: { at: n, over: false, auto, stops: keys.map((key) => ({ key, text: key + '.' })) } })
  const answers = [at(2, 'off', 'half:2:0', 'tired:7'), at(3, 'off', 'half:2:0'), at(3, 'inning'), at(4, 'inning'), at(5, 'off', 'half:3:0')]
  const game = liveGame(async () => answers.shift(), 'key', at(0, 'off').state, at(1, 'off').state)
  assert.equal(game.stop(), null)
  await game.next()
  assert.equal(game.stop(), 'half:2:0. tired:7.')
  assert.equal(game.stop(false), null)
  game.managed()
  assert.equal(game.stop(), null)
  await game.next()
  assert.equal(game.stop(), null, 'the same half-inning')
  await game.order('auto', { until: 'inning' })
  await game.next()
  assert.equal(game.stop(), null)
  await game.next()
  assert.equal(game.stop(false), 'You manage your club again.')
  assert.equal(game.stop(), 'You manage your club again. half:3:0.')
  game.managed()
  assert.equal(game.stop(), null)
})

test('a fielder away from his own position says so', () => {
  const about = { position: 'SS', glove: 'Good range', speed: 'Fast' }
  assert.equal(fielderLine({ at: 6, ...about }), 'Good range · Fast')
  assert.equal(fielderLine({ at: 4, ...about }), 'Usually SS · Good range · Fast')
  assert.equal(fielderLine(about), 'Good range · Fast')
})
