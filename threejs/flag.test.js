import test from 'node:test'
import assert from 'node:assert/strict'
import { flagLink, flagPayload, isFlagSubmitShortcut, parseFlagLink, playRecording } from './flag.js'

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
