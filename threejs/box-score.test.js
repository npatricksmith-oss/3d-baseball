import assert from 'node:assert/strict'
import test from 'node:test'
import {
  computeBoxScore,
  formatBoxTitle,
  formatExtras,
  formatInnings,
  renderBoxScore,
} from './box-score.js'
import { wholeGame } from './replay-fixtures.js'
import { scoreHistory } from './park-board.js'
import { pitchCounts } from './scoreboard.js'

function state(top, inning, outs, score, bases = [null, null, null]) {
  return { top, inning, outs, balls: 0, strikes: 0, bases, score }
}

function makeEl(tag) {
  const classes = new Set()
  const children = []
  const attrs = {}
  const vars = {}
  return {
    tagName: tag.toUpperCase(),
    textContent: '',
    hidden: false,
    children,
    attrs,
    vars,
    classList: {
      toggle: (name, on) => (on ? classes.add(name) : classes.delete(name)),
      contains: (name) => classes.has(name),
    },
    style: { setProperty: (k, v) => { vars[k] = v } },
    setAttribute: (k, v) => { attrs[k] = v },
    append(...items) {
      children.push(...items)
    },
    replaceChildren(...items) {
      children.length = 0
      children.push(...items)
    },
    createTHead() {
      const head = makeEl('thead')
      children.push(head)
      return head
    },
    createTBody() {
      const body = makeEl('tbody')
      children.push(body)
      return body
    },
    insertRow() {
      const row = makeEl('tr')
      children.push(row)
      return row
    },
    get className() {
      return [...classes].join(' ')
    },
    set className(value) {
      classes.clear()
      for (const part of String(value || '').split(/\s+/).filter(Boolean)) classes.add(part)
    },
  }
}

function collectText(node) {
  if (!node) return ''
  return [node.textContent ?? '', ...(node.children ?? []).map(collectText)].filter(Boolean).join(' ')
}

function withFakeDom(fn) {
  const previous = globalThis.document
  globalThis.document = { createElement: makeEl }
  try {
    return fn()
  } finally {
    globalThis.document = previous
  }
}

test('formatInnings, formatBoxTitle, and formatExtras format broadcast strings cleanly', () => {
  assert.equal(formatInnings(0), '0.0')
  assert.equal(formatInnings(2), '0.2')
  assert.equal(formatInnings(17), '5.2')
  assert.equal(formatInnings(null), '—')

  assert.equal(
    formatBoxTitle({ final: true, innings: 9, score: [0, 3], codes: ['COLLIERS', 'LARKS'] }),
    'LARKS 3, COLLIERS 0 · FINAL',
  )
  assert.equal(
    formatBoxTitle({ final: true, innings: 11, score: [5, 4], codes: ['COLLIERS', 'LARKS'] }),
    'COLLIERS 5, LARKS 4 · FINAL - 11 INNINGS',
  )
  assert.equal(
    formatBoxTitle({ final: false, top: false, inning: 6, score: [2, 2], codes: ['BOS', 'NYY'] }),
    'BOTTOM 6 · BOS 2, NYY 2',
  )
  assert.deepEqual(
    formatExtras({
      batters: [
        { name: 'Smith', doubles: 2, triples: 0, hr: 1, sf: 0, hbp: 0 },
        { name: 'Lee', doubles: 1, triples: 1, hr: 0, sf: 1, hbp: 1 },
      ],
    }),
    [
      { label: '2B', text: 'Smith (2), Lee' },
      { label: '3B', text: 'Lee' },
      { label: 'HR', text: 'Smith' },
      { label: 'SF', text: 'Lee' },
      { label: 'HBP', text: 'Lee' },
    ],
  )
})

// A recording made before each play carried the simulator's box score.
function older(plays) {
  return plays.map((play) => {
    const { box, ...pitch } = play.pitch
    assert.ok(box, 'an exported play has no box score')
    return { ...play, pitch }
  })
}

for (const [kind, recording] of [['new', (plays) => plays], ['older', older]])
test(`whole-game scan of ${kind} recordings matches scoreHistory runs and hits, balances outs, and never spoils before done`, () => {
  const plays = recording(wholeGame(1).plays)
  const history = scoreHistory(plays)
  const counts = pitchCounts(plays)
  let prevPitches = [0, 0]

  // Before the first pitch finishes, no completed stats appear.
  const opening = computeBoxScore(plays, 0, false, ['VIS', 'HOM'])
  assert.equal(opening.partial, false)
  assert.equal(opening.teams[0].batters.length, 0)
  assert.equal(opening.teams[0].pitchers.length, 0)

  for (let i = 0; i < plays.length; i++) {
    const before = computeBoxScore(plays, i, false, ['VIS', 'HOM'])
    const after = computeBoxScore(plays, i, true, ['VIS', 'HOM'])
    const snap = history[i + 1]
    assert.deepEqual(
      before.teams.map((t) => t.totals.ab),
      i === 0 ? [0, 0] : computeBoxScore(plays, i - 1, true, ['VIS', 'HOM']).teams.map((t) => t.totals.ab),
    )
    assert.equal(after.teams[0].totals.r, after.score[0])
    assert.equal(after.teams[1].totals.r, after.score[1])
    assert.equal(after.teams[0].totals.h, snap.hits[0])
    assert.equal(after.teams[1].totals.h, snap.hits[1])

    for (const side of [0, 1]) {
      const pitcherPitches = after.teams[side].pitchers.reduce((sum, p) => sum + p.pitches, 0)
      const pitcherRuns = after.teams[side].pitchers.reduce((sum, p) => sum + p.r, 0)
      assert.ok(pitcherPitches >= prevPitches[side])
      prevPitches[side] = pitcherPitches
      assert.equal(pitcherRuns, after.score[1 - side])
    }
  }

  const finalBox = computeBoxScore(plays, plays.length - 1, true, ['VIS', 'HOM'])
  assert.equal(finalBox.final, true)
  const totalPitches = finalBox.teams.reduce(
    (sum, t) => sum + t.pitchers.reduce((s, p) => s + p.pitches, 0),
    0,
  )
  const expectedPitches = plays.filter((p) => p.pitch.call !== 'Pickoff').length
  assert.equal(totalPitches, expectedPitches)
  assert.ok(counts != null)
  assert.ok(finalBox.teams[0].batters.length >= 9 && finalBox.teams[1].batters.length >= 9)
  assert.ok(finalBox.teams[0].pitchers.length >= 1 && finalBox.teams[1].pitchers.length >= 1)
  // Pitcher outs against the away side always equal 3 per completed away half.
  const awayOuts = finalBox.teams[1].pitchers.reduce((s, p) => s + p.outs, 0)
  assert.equal(awayOuts % 3, 0)
})

test('substitutes (PH, PR, DH, same-name distinct players) and pitching changes stay separate in order', () => {
  const plays = [
    {
      batter: 1,
      actors: [
        { id: 1, fielding: false, playerId: 101, position: 'DH' },
        { id: 0x181, fielding: true, playerId: 201 },
      ],
      pitch: { call: 'InPlay', batter: 'Smith', pitcher: 'Ace', before: state(true, 1, 0, [0, 0]), after: state(true, 1, 0, [0, 0], [1, null, null]) },
      summary: 'Smith: Single to left',
    },
    {
      batter: 2,
      actors: [
        { id: 2, fielding: false, playerId: 102, position: 'CF' },
        { id: 1, fielding: false, playerId: 103 }, // pinch runner replacing 101 on 1st
        { id: 0x181, fielding: true, playerId: 201 },
      ],
      pitch: { call: 'InPlay', batter: 'Smith', pitcher: 'Ace', before: state(true, 1, 0, [0, 0], [1, null, null]), after: state(true, 1, 1, [0, 0], [1, null, null]) },
      summary: 'Smith: Fly out to center',
    },
    {
      batter: 1,
      actors: [
        { id: 1, fielding: false, playerId: 104 }, // pinch hitter in slot 1
        { id: 0x181, fielding: true, playerId: 202 }, // reliever
      ],
      pitch: { call: 'Pickoff', batter: 'Pinch', pitcher: 'Reliever', before: state(true, 1, 1, [0, 0], [1, null, null]), after: state(true, 1, 1, [0, 0], [1, null, null]) },
      summary: 'Pickoff attempt',
    },
    {
      batter: 1,
      actors: [
        { id: 1, fielding: false, playerId: 104 },
        { id: 0x181, fielding: true, playerId: 202 },
      ],
      pitch: { call: 'InPlay', batter: 'Pinch', pitcher: 'Reliever', before: state(true, 1, 1, [0, 0], [1, null, null]), after: state(false, 1, 0, [0, 0]) },
      summary: 'Pinch: Double play: ground out to short',
    },
  ]
  const box = computeBoxScore(plays, 3, true, ['AWAY', 'HOME'])
  const awayBatters = box.teams[0].batters
  assert.deepEqual(
    awayBatters.map((b) => [b.slot, b.name, b.position, b.ab, b.h]),
    [
      [1, 'Smith', 'DH', 1, 1],
      [1, 'Runner', 'PR', 0, 0],
      [1, 'Pinch', 'PH', 1, 0],
      [2, 'Smith', 'CF', 1, 0],
    ],
  )
  assert.equal(box.teams[0].lob, 0)
  const homePitchers = box.teams[1].pitchers
  assert.deepEqual(
    homePitchers.map((p) => [p.name, p.starter, p.ip, p.h, p.pitches]),
    [
      ['Ace', true, '0.1', 1, 2],
      ['Reliever', false, '0.2', 0, 1], // pickoff excluded
    ],
  )
})

test('a sacrifice bunt is no time at bat', () => {
  const play = (summary, before, after) => ({
    batter: 1,
    actors: [{ id: 1, fielding: false, playerId: 101 }, { id: 0x181, fielding: true, playerId: 201 }],
    pitch: { call: 'InPlay', batter: 'Smith', pitcher: 'Ace', before, after },
    summary: `Smith: ${summary}`,
  })
  const plays = [
    play('Sacrifice bunt to third', state(true, 1, 0, [0, 0], [2, null, null]), state(true, 1, 1, [0, 0], [null, 2, null])),
    play('Ground out to first on a bunt', state(true, 2, 0, [0, 0]), state(true, 2, 1, [0, 0])),
  ]
  const [smith] = computeBoxScore(plays, 1, true, ['AWAY', 'HOME']).teams[0].batters
  assert.deepEqual([smith.ab, smith.h], [1, 0])
})

test('mid-game recordings flag partial state and serverBox passes through without double-counting', () => {
  const mid = [{
    batter: 1,
    actors: [{ id: 1, fielding: false }, { id: 0x181, fielding: true }],
    pitch: {
      call: 'Ball',
      batter: 'Late',
      pitcher: 'Pitcher',
      before: state(true, 5, 1, [2, 1]),
      after: state(true, 5, 1, [2, 1]),
    },
    summary: 'Ball',
  }]
  const partial = computeBoxScore(mid, 0, true, ['A', 'H'])
  assert.equal(partial.partial, true)
  assert.equal(partial.fromServer, false)

  const serverBox = [
    {
      batters: [{ id: 10, name: 'League Hit', slot: 1, position: 'SS', ab: 4, r: 1, h: 2, hr: 1, rbi: 2 }],
      pitchers: [{ id: 20, name: 'League Arm', starter: true, outs: 18, h: 5, r: 2, bb: 1, k: 7 }],
    },
    { batters: [], pitchers: [] },
  ]
  const fromServer = computeBoxScore(mid, 0, true, ['BOS', 'NYY'], { serverBox })
  assert.equal(fromServer.fromServer, true)
  assert.equal(fromServer.partial, false)
  assert.equal(fromServer.teams[0].batters[0].name, 'League Hit')
  assert.equal(fromServer.teams[0].batters[0].bb, null)
  assert.equal(fromServer.teams[0].pitchers[0].ip, '6.0')
  assert.equal(fromServer.teams[0].pitchers[0].pitches, null)
})

test('the line score includes the inning being played and agrees with the score on every play', () => {
  const plays = wholeGame(1).plays
  let midInning = 0
  plays.forEach((play, i) => {
    const { lineScore, score, fromServer } = computeBoxScore(plays, i, true, ['VIS', 'HOM'])
    assert.equal(fromServer, true)
    assert.deepEqual(lineScore.total, score)
    lineScore.rows.forEach((row, side) => {
      assert.equal(row.cells.reduce((sum, runs) => sum + (Number(runs) || 0), 0), score[side])
    })
    if (!play.pitch.lineScore && score.some((runs, side) => runs > play.pitch.before.score[side])) midInning++
  })
  assert.ok(midInning > 0, 'no run scored before the end of a half')
})

test('renderBoxScore shows both clubs, the extras and an empty game', () => {
  withFakeDom(() => {
    const box = computeBoxScore(
      [{
        batter: 1,
        actors: [{ id: 1, fielding: false, position: 'LF' }, { id: 0x181, fielding: true }],
        pitch: { call: 'InPlay', batter: 'Slugger', pitcher: 'Arm', before: state(true, 1, 0, [0, 0]), after: state(true, 1, 0, [1, 0]) },
        summary: 'Slugger: Home run, 1 run scores',
      }],
      0,
      true,
      ['VIS', 'HOM'],
    )
    const rendered = collectText(renderBoxScore(box, { colors: ['#f2c14e', '#0c2340'] }))
    for (const text of ['Slugger · LF', 'HR: Slugger', 'Arm', 'LOB: 0']) assert.ok(rendered.includes(text), text)
    const empty = renderBoxScore(computeBoxScore([], -1, false, ['VIS', 'HOM']))
    assert.ok(collectText(empty).includes('No completed plate appearances yet.'))
  })
})
