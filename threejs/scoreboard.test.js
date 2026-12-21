import test from 'node:test'
import assert from 'node:assert/strict'
import { baseOccupancy, pitchReadout, runnerDots, scoreboard, worldToDiamond } from './scoreboard.js'
import { exportReplay } from './replay-fixtures.js'
import { review } from './review.js'

test('baseOccupancy reports occupied bases and label in 1st-2nd-3rd order', () => {
  assert.deepEqual(baseOccupancy([]), {
    occupied: [false, false, false],
    names: [],
    label: 'Bases empty',
  })
  assert.deepEqual(baseOccupancy([null, null, null]), {
    occupied: [false, false, false],
    names: [],
    label: 'Bases empty',
  })
  assert.deepEqual(baseOccupancy([12, null, 7]), {
    occupied: [true, false, true],
    names: ['1st', '3rd'],
    label: '1st, 3rd',
  })
  assert.deepEqual(baseOccupancy([1, 2, 3]), {
    occupied: [true, true, true],
    names: ['1st', '2nd', '3rd'],
    label: '1st, 2nd, 3rd',
  })
})

function mockBaseRect(index) {
  const classes = new Set()
  return {
    dataset: { base: String(index) },
    classList: {
      toggle(name, on) {
        if (on) classes.add(name)
        else classes.delete(name)
      },
      contains(name) {
        return classes.has(name)
      },
    },
  }
}

test('scoreboard updates the bases diamond classes and aria-label without overwriting the SVG', () => {
  const rects = [mockBaseRect(1), mockBaseRect(0), mockBaseRect(2)]
  const attrs = {}
  const diamond = {
    querySelectorAll: () => rects,
    setAttribute: (k, v) => { attrs[k] = v },
  }
  const countText = {}
  const countContainer = {
    querySelector: (sel) => (sel === '.score-count' ? countText : null),
  }
  const board = {
    children: [{}, countContainer, {}, {}],
    querySelector: (sel) => (sel === '.bases-diamond' ? diamond : null),
  }
  const before = { top: true, inning: 1, outs: 1, balls: 1, strikes: 2, bases: [42, null, 19], score: [0, 0] }
  const after = { ...before, outs: 2, bases: [null, null, null] }
  const play = { pitch: { before, after, batter: 'Batter', pitcher: 'Pitcher' }, summary: 'Fly out' }

  const show = scoreboard([play], board)
  show(0, false)
  assert.equal(rects[0].classList.contains('occupied'), false) // 2nd
  assert.equal(rects[1].classList.contains('occupied'), true)  // 1st
  assert.equal(rects[2].classList.contains('occupied'), true)  // 3rd
  assert.equal(attrs['aria-label'], 'Runners on 1st, 3rd')
  assert.equal(countText.textContent, '1–2   ·   1 out   ·   1st, 3rd')
  assert.equal(countContainer.textContent, undefined)

  show(0, true)
  assert.equal(rects.some((r) => r.classList.contains('occupied')), false)
  assert.equal(attrs['aria-label'], 'Bases empty')
  assert.equal(countText.textContent, '1–2   ·   2 out   ·   Bases empty')
})

test('worldToDiamond maps home and all three bases cleanly', () => {
  const base = 27.432
  const d = base / Math.SQRT2
  assert.deepEqual(worldToDiamond(0, 0, base), { x: 19, y: 25 })
  assert.deepEqual(worldToDiamond(d, d, base), { x: 28, y: 16 })
  assert.deepEqual(worldToDiamond(0, 2 * d, base), { x: 19, y: 7 })
  assert.deepEqual(worldToDiamond(-d, d, base), { x: 10, y: 16 })
})

test('runnerDots tracks leads, turns, fouls, outs, scores, and clears on the third out', () => {
  const base = 27.432
  const d = base / Math.SQRT2

  // Runner on 1st advances and scores while batter leaves the box and stops at 1st.
  const scorePlay = {
    pitch: {
      call: 'InPlay',
      before: { outs: 1, bases: [10, null, null] },
      after: { outs: 1, bases: [20, null, null] },
    },
    actors: [
      { id: 10, fielding: false, track: [[0, [d, d, 0], 0], [1, [0, 2 * d, 0], 0], [2, [-d, d, 0], 0], [3, [0, 0, 0], 0]] },
      { id: 20, fielding: false, track: [[0, [0.5, 0.5, 0], 0], [1, [d * 0.5, d * 0.5, 0], 0], [3, [d, d, 0], 0]] },
      { id: 0x80, fielding: true, track: [[0, [d, d, 0], 0]] },
    ],
  }
  const atStart = runnerDots(scorePlay, 0, false, base)
  assert.equal(atStart.length, 1) // batter hidden at home
  assert.equal(atStart[0].id, 10)
  assert.equal(atStart[0].status, 'active')

  const mid = runnerDots(scorePlay, 1, false, base)
  assert.equal(mid.length, 2) // both runner and batter visible
  const scored = runnerDots(scorePlay, 3, false, base).find((dot) => dot.id === 10)
  assert.equal(scored.status, 'scored')

  // Uncaught foul never marks runners out or scored and restores starting bases when done.
  const foulPlay = {
    pitch: {
      call: 'Foul',
      before: { outs: 1, bases: [10, null, null] },
      after: { outs: 1, bases: [10, null, null] },
    },
    actors: [
      { id: 10, fielding: false, track: [[0, [d, d, 0], 0], [1, [d * 0.6, d * 1.4, 0], 0]] },
    ],
  }
  assert.equal(runnerDots(foulPlay, 1, false, base)[0].status, 'active')
  assert.deepEqual(runnerDots(foulPlay, 2, true, base), [{ id: 10, x: 28, y: 16, status: 'active' }])

  // Runner thrown out gets status 'out' near the end, and third out clears the diamond when done.
  const outPlay = {
    pitch: {
      call: 'InPlay',
      before: { outs: 2, bases: [10, null, null] },
      after: { outs: 0, bases: [null, null, null] },
    },
    actors: [
      { id: 10, fielding: false, track: [[0, [d, d, 0], 0], [1, [d * 0.2, d * 1.8, 0], 0]] },
    ],
  }
  assert.equal(runnerDots(outPlay, 1, false, base)[0].status, 'out')
  assert.deepEqual(runnerDots(outPlay, 1, true, base), [])
})

test('scoreboard populates MLB scorebug team rows, inning, out dots, and short count', () => {
  const makeDot = () => {
    const classes = new Set()
    return {
      classList: {
        toggle: (name, on) => (on ? classes.add(name) : classes.delete(name)),
        contains: (name) => classes.has(name),
      },
    }
  }
  const srScore = {}
  const awayCode = {}
  const awayScore = {}
  const homeCode = {}
  const homeScore = {}
  const inningEl = {}
  const dots = [makeDot(), makeDot()]
  const outsAttrs = {}
  const outsEl = {
    querySelectorAll: () => dots,
    setAttribute: (k, v) => { outsAttrs[k] = v },
  }
  const countText = {}
  const scoreEl = {
    querySelector: (sel) => ({
      '.bug-sr-score': srScore,
      '.bug-team.away .team-code': awayCode,
      '.bug-team.away .team-score': awayScore,
      '.bug-team.home .team-code': homeCode,
      '.bug-team.home .team-score': homeScore,
    }[sel] ?? null),
  }
  const stateEl = {
    querySelector: (sel) => ({
      '.bug-inning': inningEl,
      '.bug-outs': outsEl,
      '.score-count': countText,
    }[sel] ?? null),
  }
  const matchup = {}
  const lastPlay = {}
  const board = { children: [scoreEl, stateEl, matchup, lastPlay] }

  const before = { top: false, inning: 4, outs: 1, balls: 3, strikes: 2, bases: [11, null, null], score: [2, 5] }
  const after = { ...before, outs: 2, balls: 0, strikes: 0, score: [2, 5] }
  const play = { pitch: { before, after, batter: 'A. Batter', pitcher: 'B. Pitcher' }, summary: 'Strikeout looking' }

  const show = scoreboard([play], board, ['BOS', 'NYY'])
  show(0, false)
  assert.equal(awayCode.textContent, 'BOS')
  assert.equal(awayScore.textContent, '2')
  assert.equal(homeCode.textContent, 'NYY')
  assert.equal(homeScore.textContent, '5')
  assert.equal(inningEl.textContent, '▼ 4')
  assert.equal(dots[0].classList.contains('active'), true)
  assert.equal(dots[1].classList.contains('active'), false)
  assert.equal(outsAttrs['aria-label'], '1 out')
  assert.equal(countText.textContent, '3–2')
  assert.equal(matchup.textContent, 'A. Batter vs B. Pitcher')

  show(0, true)
  assert.equal(dots[0].classList.contains('active'), true)
  assert.equal(dots[1].classList.contains('active'), true)
  assert.equal(outsAttrs['aria-label'], '2 outs')
  assert.equal(countText.textContent, '0–0')
})

test('pitchReadout hides speed until plate/contact, reveals exit speed and launch angle on contact, and scrubs deterministically', () => {
  const { plays } = exportReplay(1, 1)
  const taken = plays.filter((p) => p.pitch && (p.pitch.call === 'Ball' || p.pitch.call === 'CalledStrike'))
  const misses = plays.filter((p) => p.pitch && p.pitch.call === 'SwingingStrike')
  const batted = plays.filter((p) => p.pitch && p.pitch.contact != null)
  assert.ok(taken.length > 0, 'expected taken pitches in exported inning')
  assert.ok(misses.length > 0, 'expected swinging strikes in exported inning')
  assert.ok(batted.length > 0, 'expected batted balls in exported inning')

  for (const play of [...taken, ...misses]) {
    const info = review(play)
    const before = pitchReadout(play, 0, info)
    assert.equal(before.visible, false)
    assert.equal(before.text, '')
    assert.ok(before.revealAt != null && before.revealAt > 0.2 && before.revealAt < 0.8)

    const justBefore = pitchReadout(play, before.revealAt - 0.01, info)
    assert.equal(justBefore.visible, false)
    assert.equal(justBefore.text, '')

    const atPlate = pitchReadout(play, before.revealAt, info)
    assert.equal(atPlate.visible, true)
    assert.match(atPlate.text, /^\d+ mph$/)
    assert.equal(atPlate.exitText, '')

    // Scrubbing backward hides speed again identically.
    assert.deepEqual(pitchReadout(play, 0.1, info), pitchReadout(play, 0.1, info))
    assert.equal(pitchReadout(play, 0.1, info).visible, false)
  }

  for (const play of batted) {
    const info = review(play)
    const contact = play.pitch.contact
    const before = pitchReadout(play, contact - 0.01, info)
    assert.equal(before.visible, false)
    assert.equal(before.text, '')

    const atContact = pitchReadout(play, contact, info)
    assert.equal(atContact.visible, true)
    assert.match(atContact.pitchText, /^\d+ mph$/)
    assert.match(atContact.exitText, /^Exit \d+ mph · -?\d+°$/)
    assert.equal(atContact.text, `${atContact.pitchText} · ${atContact.exitText}`)
    assert.ok(!atContact.exitText.includes('-0°'), 'should never format -0°')

    // Compare against the outgoing ball velocity knot (last knot at contact).
    let outIdx = -1
    for (let i = 0; i < play.ball.length; i++) {
      if (play.ball[i][0] <= contact + 1e-5) outIdx = i
      else break
    }
    const [vx, vy, vz] = play.ball[outIdx][2]
    const expectedMph = Math.round(Math.hypot(vx, vy, vz) * 2.23694)
    const expectedDeg = Math.round((Math.atan2(vz, Math.hypot(vx, vy)) * 180) / Math.PI)
    assert.equal(
      atContact.exitText,
      `Exit ${expectedMph} mph · ${Object.is(expectedDeg, -0) ? 0 : expectedDeg}°`,
    )

    // Rewinding before contact hides both pitch speed and exit metrics.
    const rewound = pitchReadout(play, 0, info)
    assert.equal(rewound.visible, false)
    assert.equal(rewound.text, '')
    // Returning to contact reproduces the identical readout.
    assert.deepEqual(pitchReadout(play, contact + 0.5, info), atContact)
  }
})

test('pitchReadout renders pitchType (string or enum code) and updates .bug-pitch across scrubs', () => {
  const before = { top: true, inning: 2, outs: 0, balls: 0, strikes: 1, bases: [null, null, null], score: [0, 0] }
  const after = { ...before, strikes: 2 }
  const ball = [
    [0, [0, 16.5, 1.8], [0, -39, -2]],
    [0.42, [0, 0, 0.7], [0, -37, -3]],
    [0.46, [0, -1.2, 0.6], [0, -36, -3]],
  ]
  const sliderPlay = {
    speed: 38.9,
    ball,
    pitch: { before, after, batter: 'Batter', pitcher: 'Pitcher', call: 'CalledStrike', contact: null, pitchType: 'Slider' },
    summary: 'Called strike',
  }
  const fourSeamPlay = {
    speed: 42.5,
    ball,
    pitchType: 1,
    pitch: { before, after, batter: 'Batter', pitcher: 'Pitcher', call: 'Ball', contact: null },
    summary: 'Ball',
  }

  assert.equal(pitchReadout(sliderPlay, 0.2).visible, false)
  assert.equal(pitchReadout(sliderPlay, 0.42).text, '87 mph Slider')
  assert.equal(pitchReadout(fourSeamPlay, 0.42).text, '95 mph Four-seam')

  const pitchEl = { hidden: true, textContent: '' }
  const board = {
    children: [{}, {}, {}, {}],
    querySelector: (sel) => (sel === '.bug-pitch' ? pitchEl : null),
  }
  const show = scoreboard([sliderPlay], board)
  show(0, false, 0.1)
  assert.equal(pitchEl.hidden, true)
  assert.equal(pitchEl.textContent, '')
  // Same pre-pitch state object, crossing plate updates .bug-pitch without waiting for state change.
  show(0, false, 0.43)
  assert.equal(pitchEl.hidden, false)
  assert.equal(pitchEl.textContent, '87 mph Slider')
  // Scrubbing backward hides .bug-pitch immediately.
  show(0, false, 0.2)
  assert.equal(pitchEl.hidden, true)
  assert.equal(pitchEl.textContent, '')
})

