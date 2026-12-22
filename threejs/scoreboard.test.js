import test from 'node:test'
import assert from 'node:assert/strict'
import { fakeBoard } from './board-fixture.js'
import { baseOccupancy, dotsOffBase, nameFit, pitchCounts, pitchReadout, pitchesThrown, runnerDots, scoreboard, worldToDiamond } from './scoreboard.js'
import { exportReplay, wholeGame } from './replay-fixtures.js'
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

test('the bases light up for the runners on and clear when the play is over', () => {
  const box = fakeBoard()
  const before = { top: true, inning: 1, outs: 1, balls: 1, strikes: 2, bases: [42, null, 19], score: [0, 0] }
  const after = { ...before, outs: 2, bases: [null, null, null] }
  const play = { pitch: { before, after, batter: 'Batter', pitcher: 'Pitcher' }, summary: 'Fly out' }
  const show = scoreboard([play], box.board)
  show(0, false)
  assert.deepEqual(box.bases(), [true, false, true])
  assert.equal(box.cells['.bases-diamond'].attrs['aria-label'], 'Runners on 1st, 3rd')
  assert.equal(box.text('.score-count'), '1-2')
  show(0, true)
  assert.deepEqual(box.bases(), [false, false, false])
  assert.equal(box.cells['.bases-diamond'].attrs['aria-label'], 'Bases empty')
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

test('the score box shows clubs, runs, half inning, count and outs, with the matchup in the strip below', () => {
  const box = fakeBoard()
  const before = { top: false, inning: 4, outs: 1, balls: 3, strikes: 2, bases: [11, null, null], score: [2, 15] }
  const after = { ...before, outs: 2, balls: 0, strikes: 0 }
  const play = { pitch: { before, after, batter: 'A. Batter', pitcher: 'B. Pitcher' }, summary: 'Strikeout looking' }
  const next = { pitch: { ...play.pitch, before: after, after }, summary: 'Ball' }
  const show = scoreboard([play, next], box.board, ['BOS', 'NYY'], undefined, {
    strip: box.strip, title: 'League game', colors: ['#f2c14e', '#0c2340'],
  })
  assert.equal(box.text('.bug-title'), 'League game')
  // Dark letters on the pale club, white on the dark one.
  assert.deepEqual(box.cells['.bug-team.away'].vars, { '--club': '#f2c14e', '--club-text': '#111111' })
  assert.deepEqual(box.cells['.bug-team.home'].vars, { '--club': '#0c2340', '--club-text': '#ffffff' })
  show(0, false)
  assert.equal(box.text('.bug-team.away .team-code'), 'BOS')
  assert.equal(box.text('.bug-team.away .team-score'), '2')
  assert.equal(box.text('.bug-team.home .team-code'), 'NYY')
  assert.equal(box.text('.bug-team.home .team-score'), '15')
  assert.ok(box.cells['.bug-team.home .team-score'].classList.contains('wide'))
  assert.equal(box.text('.inning-number'), '4')
  assert.equal(box.cells['.half-top'].classList.contains('active'), false)
  assert.equal(box.cells['.half-bottom'].classList.contains('active'), true)
  assert.equal(box.cells['.bug-inning'].attrs['aria-label'], 'Bottom of inning 4')
  assert.equal(box.outs(), 1)
  assert.equal(box.cells['.bug-outs'].attrs['aria-label'], '1 out')
  assert.equal(box.text('.score-count'), '3-2')
  assert.equal(box.matchup(), 'A. Batter vs B. Pitcher')
  show(0, true)
  assert.equal(box.outs(), 2)
  assert.equal(box.text('.score-count'), '0-0')
  assert.equal(box.last(), 'Last  ·  Strikeout looking')
  show(1, true)
  assert.equal(box.text('.inning-number'), 'F')
  assert.equal(box.cells['.half-bottom'].classList.contains('active'), false)
})

test("the pitch count is the pitcher's own, goes up at release and ignores pickoff throws", () => {
  const plays = wholeGame(1).plays
  const counts = pitchCounts(plays)
  const box = fakeBoard()
  const show = scoreboard(plays, box.board)
  const thrown = new Map()
  let relievers = 0, pickoffs = 0
  plays.forEach((play, i) => {
    const key = play.pitch.before.top + play.pitch.pitcher
    if (!thrown.has(key)) { thrown.set(key, 0); relievers++ }
    const earlier = thrown.get(key)
    const release = play.ball[0][0]
    show(i, false, release - 0.01)
    assert.equal(box.text('.bug-pitches'), 'P: ' + earlier)
    if (play.pitch.call === 'Pickoff') pickoffs++
    else thrown.set(key, earlier + 1)
    show(i, false, release)
    assert.equal(box.text('.bug-pitches'), 'P: ' + thrown.get(key))
    // Rewinding takes the pitch off again.
    assert.equal(pitchesThrown(plays, counts, i, release - 0.01), earlier)
  })
  assert.ok(relievers > 2, 'need a pitching change')
  // Pickoff throws are rare, so check one for certain.
  const first = plays[0]
  const throwOver = { ...first, pitch: { ...first.pitch, call: 'Pickoff' } }
  assert.deepEqual(pitchCounts([first, throwOver, first]), [0, 1, 1])
  assert.equal(pitchesThrown([first, throwOver, first], [0, 1, 1], 1, 9), 1)
  // A recording from the middle of a game cannot know the count.
  const later = plays.findIndex((p) => p.pitch.before.inning > 1)
  assert.equal(pitchCounts(plays.slice(later)), null)
  scoreboard(plays.slice(later), box.board)(0, false, 1)
  assert.equal(box.text('.bug-pitches'), 'P: –')
})

test('a runner holding or leading off his base is the lit base alone, and a dot once he goes', () => {
  const bag = { x: 28, y: 16 }
  const on = [10, null, null]
  assert.deepEqual(dotsOffBase([{ id: 10, ...bag, status: 'active' }], on), [])
  assert.deepEqual(dotsOffBase([{ id: 10, x: 26.6, y: 14.6, status: 'active' }], on), [])
  for (const dot of [
    { id: 10, x: 23, y: 11, status: 'active' },
    { id: 10, ...bag, status: 'out' },
    { id: 20, ...bag, status: 'active' },
  ]) assert.deepEqual(dotsOffBase([dot], on), [dot])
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

test('pitchReadout names the pitch type from a string or an enum code', () => {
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
})

test('a home run hitter is not marked as scored until he has run the bases', () => {
  let homers = 0, green = 0
  for (const { play } of [1, 2, 3].flatMap((seed) => wholeGame(seed).plays.map((play) => ({ play })))) {
    if (play.pitch.call !== 'InPlay' || !/home run/i.test(play.summary)) continue
    homers++
    const { track } = play.actors.find((a) => a.id === play.batter)
    const farthest = track.reduce((a, b) => (b[1][1] > a[1][1] ? b : a))[0]
    for (let t = 0; t <= play.duration; t += 0.05) {
      const dot = runnerDots(play, t).find((d) => d.id === play.batter)
      if (dot?.status !== 'scored') continue
      green++
      assert.ok(t > farthest, `scored at ${t.toFixed(2)} s, at second base only at ${farthest.toFixed(2)} s`)
    }
  }
  assert.ok(homers && green, `${homers} home runs, ${green} scoring moments`)
})

test('long club names shrink together to fit, and short ones stay full size', () => {
  assert.equal(nameFit(100, [60, 90]), 1)
  assert.equal(nameFit(100, [60, 125]), 0.8)
  assert.equal(nameFit(100, [0, 0]), 1)
})
