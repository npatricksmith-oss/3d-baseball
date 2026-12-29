import test from 'node:test'
import assert from 'node:assert/strict'
import { createFlagGameLoader, flagLink, flagPayload, isFlagSubmitShortcut, parseFlagLink, playRecording, reportSender, waitingWords } from './flag.js'
import { post } from './launcher-link.js'

test('a flag link opens the same play, moment and camera', () => {
  const link = flagLink({ play: 40, t: 2.3456, camera: 'game' })
  assert.equal(link, '#play=41&t=2.346&view=game')
  assert.deepEqual(parseFlagLink(link), { play: 40, t: 2.346, camera: 'game' })
  assert.deepEqual(parseFlagLink('#play=3'), { play: 2, t: null, camera: null })
})

test('an address without a play is ignored', () => {
  for (const hash of ['', '#', '#t=2', '#play=0', '#play=abc']) assert.equal(parseFlagLink(hash), null)
})

test('Ctrl+Enter and Cmd+Enter submit the flag dialog', () => {
  assert.equal(isFlagSubmitShortcut({ key: 'Enter', ctrlKey: true }), true)
  assert.equal(isFlagSubmitShortcut({ key: 'Enter', metaKey: true }), true)
  assert.equal(isFlagSubmitShortcut({ key: 'Enter' }), false)
  assert.equal(isFlagSubmitShortcut({ key: 'Enter', ctrlKey: true, shiftKey: true }), false)
  assert.equal(isFlagSubmitShortcut({ key: 'Enter', ctrlKey: true, altKey: true }), false)
  assert.equal(isFlagSubmitShortcut({ key: 'Enter', ctrlKey: true, repeat: true }), false)
  assert.equal(isFlagSubmitShortcut({ key: 'f', ctrlKey: true }), false)
})

test('flagPayload keeps legacy callers compatible and forwards optional single-play fields (#210)', () => {
  const legacy = flagPayload(
    { play: 3, label: 'Inning 1 · Pitch 4', t: 1.25, camera: 'broadcast', speed: '1' },
    'Check the throw',
    undefined,
  )
  assert.deepEqual(legacy, {
    play: 3,
    label: 'Inning 1 · Pitch 4',
    t: 1.25,
    time: 1.25,
    camera: 'broadcast',
    speed: '1',
    note: 'Check the throw',
  })
  assert.equal('walkBack' in legacy, false)
  assert.equal('picture' in legacy, false)

  const playData = { index: 12, duration: 4.5, actors: [{ id: 1, track: [[0, [0, 0, 0]]] }], ball: [[0, [0, 0, 1]]] }
  const full = flagPayload(
    {
      play: 11,
      label: 'Inning 3 · Pitch 12',
      t: 6.125,
      camera: 'action',
      speed: '.5',
      league: { day: 14, teams: 'BOS @ NYC' },
      seed: '999',
      gameCommit: 'deadbeef01',
      matchup: 'BOS @ NYC',
      day: 14,
      players: [{ id: 1, name: 'Diaz' }],
      substitutions: [{ play: 8, out: 10, in: 22 }],
      park: { base: 27.432 },
      kits: [{ cap: '#112233' }],
      playData,
    },
    'Walk-back pause check',
    'data:image/jpeg;base64,AAAA',
  )
  assert.equal(full.time, 6.125)
  assert.equal(full.walkBack, true)
  assert.equal(full.seed, '999')
  assert.equal(full.gameCommit, 'deadbeef01')
  assert.equal(full.matchup, 'BOS @ NYC')
  assert.equal(full.day, 14)
  assert.deepEqual(full.substitutions, [{ play: 8, out: 10, in: 22 }])
  assert.deepEqual(full.playData, playData)
  assert.deepEqual(full.kits, [{ cap: '#112233' }])
  assert.equal(full.picture, 'data:image/jpeg;base64,AAAA')

  const prePitch = flagPayload(
    { play: 11, label: 'Inning 3', t: -0.75, camera: 'broadcast', speed: '1', playData },
    'Delivery start',
    undefined,
  )
  assert.equal(prePitch.time, -0.75)
  assert.equal('walkBack' in prePitch, false)
})

test('a league play is flagged with its own recording (#202)', () => {
  const data = {
    seed: 77, day: 3, park: { base: 27.432 }, kits: [{ primary: 1 }, { primary: 2 }],
    plays: [{ index: 0 }, { index: 1, duration: 4 }],
  }
  const sent = flagPayload({ play: 0, t: 2, ...playRecording(data, 0, ['BOS', 'NYE']) }, 'Look here')
  assert.deepEqual([sent.playData, sent.nextPlay], data.plays)
  assert.equal(playRecording(data, 1, ['BOS', 'NYE']).nextPlay, undefined)
  assert.deepEqual([sent.seed, sent.day, sent.matchup], ['77', 3, 'BOS @ NYE'])
  assert.deepEqual([sent.park, sent.kits], [data.park, data.kits])
})

test('a flagged league play keeps the club names and the season figures (#210)', () => {
  const play = { index: 5, duration: 4 }
  const league = { seed: 77, day: 3, park: {}, kits: [{}, {}], batting: { 8: { avg: [3, 9] } }, inSeason: true, plays: [play] }
  const sent = playRecording(league, 0, ['BOS', 'NYE'], ['Harbors', 'Empires'])
  assert.deepEqual([sent.names, sent.batting, sent.inSeason], [['Harbors', 'Empires'], league.batting, true])
  // A practice game is on no day of the league (#734).
  assert.equal(playRecording({ ...league, practice: true }, 0, ['BOS', 'NYE']).day, undefined)
  // The walk back after the play belongs to the play that has just ended.
  assert.equal(flagPayload({ play: 0, t: 5, ...sent }, 'On the way back').walkBack, true)
})

test('a flagged play keeps how many pitches the pitcher had thrown (#735)', () => {
  const before = { inning: 1, top: true, outs: 0, balls: 0, strikes: 0, score: [0, 0], bases: [null, null, null] }
  const plays = [0, 1, 2].map((index) => ({ index, duration: 4, pitch: { before, pitcher: 'Reed', call: 'Ball' } }))
  const thrown = (data, index) => playRecording(data, index, ['BOS', 'NYE']).thrown
  assert.deepEqual([thrown({ plays }, 1), thrown({ plays }, 2)], [[1, 2], [2]])
  // A game from its middle cannot say. A saved play still holds what its whole game said.
  assert.equal(thrown({ plays: plays.slice(1).map((p) => ({ ...p, pitch: { ...p.pitch, before: { ...before, inning: 4 } } })) }, 0), undefined)
  assert.deepEqual(thrown({ plays: plays.slice(1), thrown: [16, 17] }, 0), [16, 17])
})

const reply = (status, body) => ({
  ok: status < 400, status, headers: new Headers({ 'content-type': 'application/json' }), json: async () => body,
})

// A sender with a browser store in memory, a launcher that can be closed, and a clock moved by hand.
function desk({ broken = false } = {}) {
  const kept = new Map()
  const fail = async () => { throw new Error('no store') }
  const outbox = broken ? { keep: fail, drop: fail, all: fail } : {
    keep: async (report) => void kept.set(report.id, report),
    drop: async (id) => void kept.delete(id),
    all: async () => [...kept.values()],
  }
  const now = { launcher: async () => reply(200, { issue: 'https://github.com/o/r/issues/7' }), told: [], timers: [], arrived: [] }
  const page = () => reportSender({
    outbox,
    tell: (news) => now.told.push(news),
    timer: (work) => now.timers.push(work),
    send: async (path, report) => {
      const answer = await now.launcher(report)
      now.arrived.push(report.id)
      return answer
    },
  })
  return { now, kept, page }
}
const closed = async () => { throw Object.assign(new Error('closed'), { unreachable: true }) }

test('a report waits while the launcher is closed and goes out when it is open again', async () => {
  for (const broken of [false, true]) {
    const { now, kept, page } = desk({ broken })
    const open = now.launcher
    now.launcher = closed
    const sender = page()
    await sender.add({ id: 'b', at: 2, note: 'second' })
    await sender.add({ id: 'a', at: 1, note: 'first' })
    assert.deepEqual(now.told.map((news) => [!!news.waiting, news.kept]), [[true, !broken], [true, !broken]])
    assert.equal(kept.size, broken ? 0 : 2)
    await now.timers.at(-1)()
    assert.equal(now.told.length, 2, 'a silent new try does not write over the game again')
    now.launcher = open
    await now.timers.at(-1)()
    assert.deepEqual(now.arrived, ['a', 'b'])
    assert.equal(now.told.at(-1).sent.length, 2)
    assert.equal(kept.size, 0)
    await sender.flush()
    assert.equal(now.arrived.length, 2, 'a report is sent once')
  }
})

test('the page of a later game sends what an earlier page had to keep', async () => {
  const { now, kept, page } = desk()
  const open = now.launcher
  now.launcher = closed
  await page().add({ id: 'a', at: 1, note: 'first' })
  now.launcher = open
  await page().flush()
  assert.deepEqual([now.arrived, kept.size], [['a'], 0])
})

test('a refused report gives the note back, and only a fault of the launcher keeps it', async () => {
  for (const [status, final, left] of [[400, true, 0], [500, false, 1]]) {
    const { now, kept, page } = desk()
    now.launcher = async () => reply(status, { error: 'In plain words.' })
    await page().add({ id: 'a', at: 1, note: 'first' })
    const [news] = now.told
    assert.deepEqual([news.refused.note, news.error.message, news.final, kept.size], ['first', 'In plain words.', final, left])
  }
})

test('no message about a closed launcher uses the words of the browser', async () => {
  const before = globalThis.fetch
  globalThis.fetch = async () => { throw new TypeError('Failed to fetch') }
  try {
    await assert.rejects(post('/flag', {}), (error) => error.unreachable && /launcher/.test(error.message) && !/fetch/.test(error.message))
  } finally {
    globalThis.fetch = before
  }
  for (const again of ['window', 'terminal', 'saved']) assert.match(waitingWords(again), /safe.*goes out by itself/)
  assert.match(waitingWords('window', false), /Keep this page open/)
  assert.match(waitingWords(null, true, 'Bad throw'), /Copy your note.*Bad throw/)
})

test('createFlagGameLoader refreshes /flag, awaits in-flight refresh, and keeps prior state on error', async () => {
  const answers = [
    { game: { id: 'one', seed: '42', mode: 'whole' }, again: 'window' },
    { game: { id: 'two', seed: '777', mode: 'whole', away: 0, home: 27, codes: ['BOS', 'DEN'] }, again: 'window' },
  ]
  let releaseSecond
  const secondPromise = new Promise((resolve) => {
    releaseSecond = () => resolve({
      headers: new Headers({ 'content-type': 'application/json' }),
      json: async () => answers[1],
    })
  })
  let call = 0
  const loader = createFlagGameLoader((path) => {
    assert.equal(path, '/flag')
    const index = call++
    if (index === 0) {
      return Promise.resolve({ headers: new Headers({ 'content-type': 'application/json' }), json: async () => answers[0] })
    }
    if (index === 1) {
      return secondPromise
    }
    return Promise.reject(new TypeError('offline'))
  })

  await loader.refresh()
  assert.deepEqual(await loader.current(), answers[0])
  assert.equal(loader.again, 'window')

  // current() waits for the in-flight refresh to complete.
  const refreshing = loader.refresh()
  const pendingCurrent = loader.current()
  releaseSecond()
  await refreshing
  assert.deepEqual(await pendingCurrent, answers[1])

  // Failed refresh preserves last known game and again.
  await loader.refresh()
  assert.deepEqual(await loader.current(), answers[1])
  assert.equal(loader.again, 'window')
})

test('createFlagGameLoader ignores reversed responses, sends expectedId, and lets setGame win', async () => {
  const urls = []
  const resolvers = []
  const loader = createFlagGameLoader((url) => {
    urls.push(url)
    return new Promise((resolve) => resolvers.push(resolve))
  })
  const first = loader.refresh('old-id')
  const second = loader.refresh('new-id')
  await new Promise((resolve) => setTimeout(resolve, 0))
  assert.deepEqual(urls, ['/flag?id=old-id', '/flag?id=new-id'])

  // Newer response arrives first.
  resolvers[1]({
    ok: true,
    headers: new Headers({ 'content-type': 'application/json' }),
    json: async () => ({ game: { id: 'new-id', seed: '777' }, again: 'window' }),
  })
  await second
  // Older response arrives later and must not overwrite newer game.
  resolvers[0]({
    ok: true,
    headers: new Headers({ 'content-type': 'application/json' }),
    json: async () => ({ game: { id: 'old-id', seed: '42' }, again: 'saved' }),
  })
  await first
  assert.deepEqual(await loader.current(), { game: { id: 'new-id', seed: '777' }, again: 'window' })

  // Non-ok response keeps the last known game.
  const third = loader.refresh('missing-id')
  await new Promise((resolve) => setTimeout(resolve, 0))
  resolvers[2]({ ok: false, headers: new Headers({ 'content-type': 'text/plain' }) })
  await third
  assert.deepEqual(await loader.current(), { game: { id: 'new-id', seed: '777' }, again: 'window' })

  // setGame invalidates any older in-flight refresh.
  const fourth = loader.refresh('stale-id')
  await new Promise((resolve) => setTimeout(resolve, 0))
  loader.setGame({ id: 'committed-id', seed: '888' }, 'window')
  resolvers[3]({
    ok: true,
    headers: new Headers({ 'content-type': 'application/json' }),
    json: async () => ({ game: { id: 'stale-id', seed: '111' }, again: 'saved' }),
  })
  await fourth
  assert.deepEqual(await loader.current(), { game: { id: 'committed-id', seed: '888' }, again: 'window' })
})
