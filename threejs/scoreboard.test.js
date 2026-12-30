import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { fakeBoard } from './board-fixture.js'
import {
  baseOccupancy,
  batterDay,
  battingSlot,
  caption,
  dotsOffBase,
  dueUp,
  lastAtBat,
  lastName,
  isReplay,
  lastPitch,
  formatBatterDay,
  formatLastAtBat,
  formatMatchup,
  matchupDetails,
  nameFit,
  pendingHitter,
  pitchCounts,
  pitchReadout,
  pitchesThrown,
  runnerDots,
  scoreboard,
  worldToDiamond,
} from './scoreboard.js'
import { exportReplay, wholeGame } from './pool-games.js'
import { review } from './review.js'
import { finishRunners } from './runner-finish.js'
import { poseAt } from './tracks.js'
import { umpireSignals } from './umpires.js'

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

test('a live board counts only a released pitch and waits for the launcher to call the game', async t => {
  const { control } = await import('./launcher-link.js')
  const before = { top: true, inning: 1, outs: 0, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] }
  const play = { ball: [[0, [0, 0, 0]]], pitch: { before, after: { ...before, strikes: 1 },
    call: 'Strike', batter: 'Batter', pitcher: 'Pitcher' } }
  const box = fakeBoard()
  const show = scoreboard([play], box.board, ['A', 'B'], undefined, { live: true })
  const pitch = { at: 0, takenBack: true, shown: false, over: false }
  control.live = () => ({ pitch, shown() {} })
  t.after(() => { delete control.live })
  show(0, false, 0)
  assert.equal(box.text('.bug-pitches'), 'P: 0')
  Object.assign(pitch, { at: 1, takenBack: false, shown: true })
  show(0, true)
  assert.equal(box.text('.bug-pitches'), 'P: 1')
  assert.equal(box.text('.inning-number'), '1')
  pitch.over = true
  show(0, true)
  assert.equal(box.text('.inning-number'), 'F')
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

// Speed (m/s) and angle (rad) of the last recorded point at contact, which is the ball going out.
function leavingBat(play, contact) {
  const [vx, vy, vz] = play.ball.findLast(([t]) => t <= contact + 1e-5)[2]
  return { speed: Math.hypot(vx, vy, vz), angle: Math.atan2(vz, Math.hypot(vx, vy)) }
}
const exitLine = (speed, angle) =>
  `Exit ${Math.round(speed * 2.23694)} mph · ${Math.round((angle * 180) / Math.PI) || 0}°`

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
    assert.match(atPlate.text, /^\d+ mph [A-Z][a-z-]+$/)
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
    assert.match(atContact.pitchText, /^\d+ mph [A-Z][a-z-]+$/)
    assert.match(atContact.exitText, /^Exit \d+ mph · -?\d+°$/)
    assert.equal(atContact.text, `${atContact.pitchText} · ${atContact.exitText}`)
    assert.ok(!atContact.exitText.includes('-0°'), 'should never format -0°')

    const { exitSpeed, launchAngle, ...older } = play.pitch
    assert.equal(atContact.exitText, exitLine(exitSpeed, launchAngle))
    // The ball's own flight agrees, unless the ground met it before its next recorded point.
    const flown = leavingBat(play, contact)
    if (launchAngle > 0) {
      assert.ok(Math.abs(exitSpeed - flown.speed) * 2.23694 < 1.5, `${exitSpeed} and ${flown.speed} m/s`)
      assert.ok(Math.abs(launchAngle - flown.angle) < 0.01, `${launchAngle} and ${flown.angle} rad`)
    }
    // An older recording has only the flight.
    assert.equal(pitchReadout({ ...play, pitch: older }, contact, info).exitText, exitLine(flown.speed, flown.angle))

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

test('home run captions reveal hitter, distance, and exit speed at the call and scrub back cleanly', () => {
  let checked = 0
  for (let seed = 1; seed <= 6; seed++) {
    const game = wholeGame(seed)
    const plays = game.plays
    const box = fakeBoard()
    const show = scoreboard(plays, box.board, undefined, game.park.base, { strip: box.strip })
    for (let i = 0; i < plays.length; i++) {
      const play = plays[i]
      if (play.pitch.call !== 'InPlay' || !/\bhome run\b/i.test(play.summary) || /inside-the-park/i.test(play.summary)) continue
      checked++
      const prevCaption = caption(plays[i - 1])
      const info = review(play)
      const signals = umpireSignals(play, info.events, game.park.base)
      const contact = play.pitch.contact
      const last = play.ball.at(-1)
      // The projected distance, which a ball that stops in the seats does not reach.
      const expectedDist = Math.round(play.pitch.projectedDistanceM * 3.28084)
      assert.ok(expectedDist >= Math.floor(Math.hypot(last[1][0], last[1][1]) * 3.28084))
      const expectedMph = Math.round(play.pitch.exitSpeed * 2.23694)

      // Before the ball clears/lands, do not spoil the home run.
      assert.equal(show(i, false, Math.max(0, last[0] - 0.1), info, signals).result, prevCaption)

      // Once called (during the trot) and once complete, show full hitter, distance, and exit speed.
      const atCall = show(i, false, last[0], info, signals).result
      const atEnd = show(i, true, play.duration, info, signals).result
      assert.equal(atCall, atEnd)
      assert.ok(atCall.startsWith(`${play.pitch.batter}: `), `expected full hitter name in "${atCall}"`)
      assert.ok(atCall.includes(`${expectedDist} ft`), `expected ${expectedDist} ft in "${atCall}"`)
      assert.ok(atCall.includes(`${expectedMph} mph exit`), `expected ${expectedMph} mph exit in "${atCall}"`)
      assert.equal(box.last(), 'Last  ·  ' + atCall)

      // Seeking backward hides the call again identically.
      assert.equal(show(i, false, contact, info, signals).result, prevCaption)
      assert.equal(show(i, false, last[0] + 1, info, signals).result, atCall)
    }
  }
  assert.ok(checked > 0, 'expected over-the-fence home runs across exported games')

  // Do not duplicate distance or exit speed already present in a summary, or invent fence distance on inside-the-park HRs.
  const baseHr = {
    summary: 'Cole Johnson: Home run, 1 run scores · 412 ft · 108 mph',
    pitch: { call: 'InPlay', contact: 0.4, batter: 'Cole Johnson' },
    ball: [[0.4, [0, 0, 1], [20, 40, 20]], [4.8, [20, 120, 0.04], [10, 15, -15]]],
  }
  assert.equal(caption(baseHr), baseHr.summary)
  const itp = {
    summary: 'Smith: Inside-the-park home run to right, 1 run scores',
    pitch: { call: 'InPlay', contact: 0.4, batter: 'Alex Smith' },
    ball: [[0.4, [0, 0, 1], [20, 40, 10]], [5.2, [60, 70, 0.5], [1, 1, 0]]],
  }
  assert.equal(caption(itp), itp.summary)
})

test('the pitch after an intentional walk tells of it', () => {
  const next = { summary: 'Alex Smith: Ball', pitch: { call: 'Ball', batter: 'Alex Smith' } }
  const walked = { ...next, pitch: { ...next.pitch, walked: 'Cole Johnson' } }
  assert.equal(caption(walked), caption(next) + ' · Before this, an intentional walk to Cole Johnson')
})

test('close outs appear at the umpire call without marking routine outs', () => {
  const BASE_NAMES = ['home', '1st', '2nd', '3rd', 'home']
  let closeChecked = 0
  let routineChecked = 0
  for (let seed = 1; seed <= 8; seed++) {
    const game = wholeGame(seed)
    const plays = game.plays
    const base = game.park.base
    const d = base / Math.SQRT2
    const bags = [{ x: 0, y: 0 }, { x: d, y: d }, { x: 0, y: 2 * d }, { x: -d, y: d }, { x: 0, y: 0 }]
    const box = fakeBoard()
    const show = scoreboard(plays, box.board, undefined, base, { strip: box.strip })
    for (let i = 0; i < plays.length; i++) {
      const raw = plays[i]
      if (!raw.pitch || raw.pitch.call === 'Foul' || raw.pitch.hitBatter || raw.pitch.call === 'HitByPitch') continue
      const finished = finishRunners(raw, base)
      const info = review(finished)
      const signals = umpireSignals(finished, info.events, base)
      const afterSet = new Set((raw.pitch.after?.bases ?? []).filter((id) => id != null))
      let close = null
      let clearlyRoutine = false
      for (const s of signals) {
        if (s.kind !== 'out' || !(s.base >= 1 && s.base <= 4)) continue
        const bag = bags[s.base]
        let minMargin = Infinity
        for (const r of raw.actors.filter((a) => !a.fielding && a.track?.length >= 2 && !afterSet.has(a.id))) {
          const sampleT = Math.min(s.at, r.track.at(-1)[0])
          const prevT = Math.max(r.track[0][0], sampleT - 0.1)
          const dt = sampleT - prevT
          if (dt < 0.02) continue
          const pos = poseAt(r.track, sampleT).position
          const prev = poseAt(r.track, prevT).position
          const dist = Math.hypot(pos.x - bag.x, pos.y - bag.y)
          const prevDist = Math.hypot(prev.x - bag.x, prev.y - bag.y)
          const closing = (prevDist - dist) / dt
          if (closing < 2 || dist > 2.5) {
            minMargin = Math.min(minMargin, dist / Math.max(closing, 2))
            continue
          }
          const extrap = Math.max(0, Math.min(0.25, s.at - sampleT))
          const margin = Math.max(0, dist - closing * extrap) / closing
          minMargin = Math.min(minMargin, margin)
          if (margin <= 0.15 && (!close || s.at < close.at)) close = { at: s.at, baseName: BASE_NAMES[s.base] }
        }
        if (minMargin > 0.5) clearlyRoutine = true
      }

      if (close) {
        closeChecked++
        const prevCaption = caption(plays[i - 1])
        assert.equal(show(i, false, Math.max(0, close.at - 0.05), info, signals).result, prevCaption)
        const live = show(i, false, close.at, info, signals).result
        assert.equal(live, `Close out at ${close.baseName}`)
        assert.equal(box.last(), 'Last  ·  ' + live)
        // Scrubbing backward reverts to the previous caption.
        assert.equal(show(i, false, Math.max(0, close.at - 0.05), info, signals).result, prevCaption)
        const doneText = show(i, true, raw.duration, info, signals).result
        assert.ok(doneText.startsWith(raw.summary), `expected summary prefix in "${doneText}"`)
        assert.ok(doneText.includes(`Close out at ${close.baseName}`), `expected close base in "${doneText}"`)
      } else if (clearlyRoutine && !signals.some((s) => s.kind === 'out' && s.base >= 1 && s.base <= 4 && s.at !== signals[0]?.at)) {
        routineChecked++
        assert.equal(caption(raw, { signals, baseDist: base }), raw.summary)
      }
    }
  }
  assert.ok(closeChecked > 0, 'expected close outs across exported games')
  assert.ok(routineChecked > 0, 'expected routine base outs across exported games')
})

test('caption preserves scorer-backed fielder choice, passing, error, and dead-ball conflict text verbatim', () => {
  let fcChecked = 0
  // About one game in twenty has one, so it goes on past the first games
  // until it finds one.
  for (let seed = 1; seed <= 8 || (!fcChecked && seed <= 100); seed++) {
    for (const play of wholeGame(seed).plays) {
      if (!/fielder.?s choice/i.test(play.summary ?? '')) continue
      fcChecked++
      assert.equal(caption(play), play.summary)
    }
  }
  assert.ok(fcChecked > 0, 'expected fielder’s choice plays across exported games')

  for (const summary of [
    'Miller: Batter out for passing another runner',
    'Clark: Reached on an error (ball hit to short)',
    'Clark: Reached on a throwing error by shortstop Diaz (ball hit to short), batter takes second',
    'Miller: Batter out for passing Jones',
    'Lopez: Reached on a throw out of play, bases awarded (ball hit to third)',
  ]) {
    assert.equal(caption({ summary, pitch: { call: 'InPlay' } }), summary)
  }

  // Contradictory HBP-steal protection runs before any close-out or HR enrichment.
  const conflict = {
    summary: 'Swinging strike, caught stealing second',
    pitch: { call: 'SwingingStrike', hitBatter: true },
    catches: [{ at: 0.4, throwAt: 0.8 }],
  }
  assert.equal(
    caption(conflict, { signals: [{ at: 1.5, kind: 'out', base: 2 }] }),
    'Swinging strike · Dead ball · Recorded runner result conflicts with call',
  )
})

test('the line names the man who made an error and the runner a play on the bases got', () => {
  const family = (name) => name.replace(/^[A-Z]\. /, '')
  const found = { errors: 0, forces: 0 }
  for (let seed = 1; seed <= 6 || (Math.min(...Object.values(found)) < 1 && seed <= 40); seed++) {
    const data = wholeGame(seed)
    const names = data.plays.map(({ pitch }) => pitch.box.teams.map((team) =>
      [...team.batters, ...team.pitchers].map((man) => man.name)))
    data.plays.forEach((play, i) => {
      const { before } = play.pitch
      const [bats, fields] = before.top ? names[i] : [names[i][1], names[i][0]]
      const known = (club, name) => club.some((full) => full.endsWith(' ' + family(name)))
      const text = play.summary ?? ''
      const error = text.match(/\berror( by (?:[a-z]+ )+((?:[A-Z]\. )?[A-Z][^,(]*?))?(?= \(|,|$| on pickoff)/)
      if (error) {
        assert.ok(error[2] && known(fields, error[2]), `seed ${seed}: ${text}`)
        found.errors++
      }
      if (/Force out at/.test(text)) {
        const [, runner, men] = text.match(/, ([^,]+) out, ([^,]+)/) ?? []
        assert.ok(runner && known(bats, runner), `seed ${seed}: ${text}`)
        for (const man of men.replace(/ unassisted$/, '').split(' to ')) assert.ok(known(fields, man), `seed ${seed}: ${text}`)
        found.forces++
      }
    })
  }
  assert.ok(found.errors && found.forces, JSON.stringify(found))
})

test('a batter who reaches on an error has an at-bat and no hit, whoever made it', () => {
  const state = { top: true, inning: 1, outs: 0, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] }
  const play = (summary) => ({
    batter: 1, actors: [{ id: 1, fielding: false }], ball: [], duration: 5, summary,
    pitch: { before: state, after: state, call: 'InPlay', batter: 'Sam Clark', pitcher: 'P. One' },
  })
  for (const how of ['an error', 'a throwing error by shortstop Diaz', 'a fielding error by pitcher Lee',
    'a missed catch error by first baseman Ford', 'a throw out of play, bases awarded']) {
    const plays = [play(`Clark: Reached on ${how} (ball hit to short)`), play('Ball')]
    assert.match(batterDay(plays, 1, false).text, /^0-1/, how)
  }
})

test('pitchCounts and pitchesThrown ignore intentional walks and timeouts alongside pickoffs', () => {
  const base = { top: true, inning: 1, outs: 0, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] }
  const make = (call) => ({
    ball: [[0.1, [0, 18, 1.8], [0, -35, -1]]],
    actors: [{ id: 0x181, fielding: true, playerId: 10 }],
    pitch: { before: base, after: base, call, pitcher: 'P. One', batter: 'B. One' },
    summary: call,
  })
  const plays = [make('Ball'), make('IntentionalWalk'), make('Time'), make('Timeout'), make('Pickoff'), make('CalledStrike')]
  const counts = pitchCounts(plays)
  assert.deepEqual(counts, [0, 1, 1, 1, 1, 1])
  assert.equal(pitchesThrown(plays, counts, 0, 0.09, false), 0)
  assert.equal(pitchesThrown(plays, counts, 0, 0.1, false), 1)
  assert.equal(pitchesThrown(plays, counts, 1, 1, true), 1)
  assert.equal(pitchesThrown(plays, counts, 2, 1, true), 1)
  assert.equal(pitchesThrown(plays, counts, 4, 1, true), 1)
  assert.equal(pitchesThrown(plays, counts, 5, 0.1, false), 2)
})

test('batterDay tracks real and edge-case game lines without spoiling the current play before done', () => {
  const state = (top, inning, outs, score, bases = [null, null, null]) => ({
    top, inning, outs, balls: 0, strikes: 0, bases, score,
  })
  const play = (batter, name, call, summary, before, after, extra = {}) => ({
    batter,
    actors: [{ id: batter, fielding: false, ...extra.actor }],
    pitch: { before, after, call, batter: name, pitcher: 'P. One', ...extra.pitch },
    summary,
  })
  const plays = [
    play(1, 'Slugger', 'InPlay', 'Slugger: Home run, 1 run scores', state(true, 1, 0, [0, 0]), state(true, 1, 0, [1, 0])),
    play(1, 'Slugger', 'InPlay', 'Slugger: Ground-rule double to left', state(true, 2, 0, [1, 0]), state(true, 2, 0, [1, 0])),
    play(1, 'Slugger', 'Ball', 'Walk, 1 run scores', state(true, 3, 1, [1, 0]), state(true, 3, 1, [2, 0])),
    play(1, 'Slugger', 'CalledStrike', 'Slugger: Strikeout looking', state(true, 4, 2, [2, 0]), state(false, 4, 0, [2, 0])),
    play(1, 'Slugger', 'InPlay', 'Slugger: Triple to right, 1 run scores', state(true, 5, 0, [2, 0]), state(true, 5, 0, [3, 0])),
    play(1, 'Slugger', 'SwingingStrike', 'Hit by pitch', state(true, 6, 0, [3, 0]), state(true, 6, 0, [3, 0]), { pitch: { hitBatter: true } }),
    play(1, 'Slugger', 'InPlay', 'Slugger: Double play: ground out to short, 1 run scores', state(true, 7, 0, [3, 0]), state(true, 7, 2, [4, 0])),
    play(1, 'Slugger', 'InPlay', 'Slugger: Reached on an error (ball hit to short)', state(true, 8, 1, [4, 0]), state(true, 8, 1, [4, 0])),
    play(1, 'Slugger', 'InPlay', 'Slugger: Sacrifice fly to center, 1 run scores', state(true, 9, 0, [4, 0]), state(true, 9, 1, [5, 0])),
    play(1, 'Slugger', 'InPlay', 'Slugger: Sacrifice bunt to third, 1 run scores', state(true, 9, 1, [5, 0]), state(true, 9, 2, [6, 0])),
    play(2, 'Rookie', 'Ball', 'Ball, stole second', state(true, 9, 1, [5, 0]), state(true, 9, 1, [5, 0])),
  ]

  assert.equal(formatBatterDay(null), 'first time up')
  assert.equal(batterDay(plays, 0, false).text, 'first time up')
  assert.equal(batterDay(plays, 0, true).text, '1-1, HR, 1 RBI')
  assert.equal(batterDay(plays, 1, false).text, '1-1, HR, 1 RBI')
  assert.equal(batterDay(plays, 1, true).text, '2-2, HR, 2B, 1 RBI')
  assert.equal(batterDay(plays, 2, true).text, '2-2, HR, 2B, 2 RBI, BB')
  assert.equal(batterDay(plays, 3, true).text, '2-3, HR, 2B, 2 RBI, BB, K')
  assert.equal(batterDay(plays, 4, true).text, '3-4, HR, 3B, 2B, 3 RBI, BB, K')
  assert.equal(batterDay(plays, 5, true).text, '3-4, HR, 3B, 2B, 3 RBI, BB, HBP, K')
  assert.equal(batterDay(plays, 6, true).text, '3-5, HR, 3B, 2B, 3 RBI, BB, HBP, K')
  assert.equal(batterDay(plays, 7, true).text, '3-6, HR, 3B, 2B, 3 RBI, BB, HBP, K')
  assert.equal(batterDay(plays, 8, true).text, '3-6, HR, 3B, 2B, 4 RBI, BB, HBP, K')
  assert.equal(batterDay(plays, 9, true).text, '3-6, HR, 3B, 2B, 5 RBI, BB, HBP, K')
  assert.equal(batterDay(plays, 10, true).text, 'first time up')
  assert.equal(batterDay(plays.slice(1), 0, false), null)

  // Real whole-game scan confirms batterDay stays non-null, monotonic in PA, and never spoils before done.
  const game = wholeGame(1).plays
  let completedPas = 0
  let repeatHitters = 0
  for (let i = 0; i < game.length; i++) {
    const before = batterDay(game, i, false)
    const after = batterDay(game, i, true)
    assert.ok(before && after)
    assert.ok(after.pa >= before.pa)
    if (after.pa > before.pa) completedPas++
    if (before.pa > 0) repeatHitters++
  }
  assert.ok(completedPas > 0 && repeatHitters > 0, `expected real PAs and repeat hitters (${completedPas}, ${repeatHitters})`)
})

test('matchupDetails, formatMatchup, and dueUp include optional numbers/positions and wrap safely', () => {
  const plain = {
    batter: 1,
    actors: [
      { id: 1, fielding: false },
      { id: 0x181, fielding: true },
    ],
    pitch: { batter: 'Smith', pitcher: 'Jones', before: { top: true, inning: 1, outs: 0, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] } },
  }
  assert.equal(formatMatchup(plain), 'Smith vs Jones')
  assert.deepEqual(matchupDetails(plain), {
    batter: { name: 'Smith', number: null, position: null },
    pitcher: { name: 'Jones', number: null, position: null },
  })

  const detailed = {
    batter: 3,
    actors: [
      { id: 3, fielding: false, number: 24, position: 'SS' },
      { id: 0x181, fielding: true, number: 31, position: 'P' },
    ],
    pitch: { batter: 'Smith', pitcher: 'Jones', before: plain.pitch.before },
  }
  assert.equal(formatMatchup(detailed), '#24 SS Smith vs #31 P Jones')

  // Explicit empty string number never formats "#0".
  assert.equal(formatMatchup({ ...plain, pitch: { ...plain.pitch, batterNumber: '' } }), 'Smith vs Jones')

  const make = (batter, name, top, outsAfter = 0, extra = {}) => ({
    batter,
    actors: [{ id: batter, fielding: false, ...extra.actor }],
    pitch: {
      batter: name,
      before: { top, inning: 1, outs: 0, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] },
      after: { top: outsAfter === 0 && extra.flip ? !top : top, inning: 1, outs: outsAfter, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] },
      ...extra.pitch,
    },
  })
  const lineup = [
    make(1, 'Alpha', true),
    make(2, 'Beta', true, 0, { actor: { number: 7, position: 'CF' } }),
    make(3, 'Gamma', true),
    make(4, 'Delta', true, 0, { flip: true }),
    make(0x101, 'Home One', false),
    make(0x102, 'Home Two', false),
  ]
  const mid = dueUp(lineup, 0, 3, false)
  assert.equal(mid.side, 0)
  assert.equal(mid.text, 'Due up: Beta, Gamma, Delta')
  assert.deepEqual(dueUp(lineup, 5, 3, true), { side: 1, hitters: [], text: '' })
  assert.deepEqual(dueUp(lineup, 99, 3, true), { side: null, hitters: [], text: '' })

  // When a half ends, dueUp looks at the upcoming half's batting side.
  const nextHalf = dueUp(lineup, 3, 2, true)
  assert.equal(nextHalf.side, 1)
  assert.equal(nextHalf.text, 'Due up: One, Two')

  // Kept highlights leave plays out, so the next hitter in them is not the next man up.
  const gaps = lineup.map((play, i) => ({ ...play, index: i * 5 }))
  assert.deepEqual(dueUp(gaps, 0, 3, false).hitters, [])
})

test('the next hitters are the game\'s own, for each club in its turn, and none after the last out', () => {
  const { plays } = wholeGame(7)
  let during = 0, switches = 0
  plays.forEach((play, i) => {
    const { onDeck, before, after, dueUp: next, lineScore } = play.pitch
    const batting = before.top ? 0 : 1
    assert.deepEqual(dueUp(plays, i), {
      side: batting, hitters: onDeck, text: 'Due up: ' + onDeck.map(lastName).join(', '),
    })
    during++
    const end = dueUp(plays, i, 3, true)
    if (lineScore?.final) assert.equal(end.text, '')
    else if (after.outs === 3) {
      assert.equal(end.side, 1 - batting)
      assert.deepEqual(end.hitters, next.map(({ name }) => name))
      // A live game has no later play yet.
      assert.deepEqual(dueUp(plays.slice(0, i + 1), i, 3, true), end)
      switches++
    } else assert.deepEqual(end.hitters, onDeck)
  })
  assert.ok(during > 100 && switches > 10, `${during} plays, ${switches} changes of sides`)
})

test('Replay shows on a moment that has been seen before, and not on the way through a recording', () => {
  const watching = { live: true, index: 9, newest: 9, t: 2, seen: 2, end: 5 }
  assert.equal(isReplay(watching), false)
  assert.equal(isReplay({ ...watching, seen: -Infinity }), false)
  assert.equal(isReplay({ ...watching, t: 1 }), true, 'he went back in the newest play')
  assert.equal(isReplay({ ...watching, index: 8 }), true, 'an earlier play')
  assert.equal(isReplay({ ...watching, index: 8, t: 5 }), false, 'its end, from which a new pitcher comes in')
  assert.equal(isReplay({ ...watching, live: null, index: 3 }), false)
  assert.equal(isReplay({ ...watching, live: null, again: {} }), true)
  assert.equal(isReplay({ ...watching, live: null, reel: {} }), true)
})

test('batting order belongs to the offensive slot on that play, even for a replacement or a seek', () => {
  for (const side of [0, 1]) for (let slot = 1; slot <= 9; slot++) {
    const batter = (side << 8) | slot
    const box = fakeBoard()
    box.cells['.bug-batter-about'] = {}
    box.cells['.bug-batter'] = {}
    const before = { top: side === 0, inning: 2, outs: 0, balls: 0, strikes: 0, bases: [], score: [0, 0] }
    const plays = [41, 72].map((number, i) => ({
      batter, actors: [{ id: batter, playerId: number + 100, number, position: 'SS' }],
      pitch: { before, after: before, call: 'Ball', batter: i ? 'Replacement' : 'Starter', pitcher: 'Pitcher' },
    }))
    const show = scoreboard(plays, box.board)
    for (const i of [0, 1, 0]) {
      show(i, false)
      assert.equal(box.text('.bug-batter'), `${slot}. ${plays[i].pitch.batter}`)
      assert.equal(box.text('.bug-batter-about'), 'SS')
    }
  }
  for (const batter of [undefined, null, 0, -1, 2.5, 10, 0x81, 0x100, 0x10a, 0x181, 0x201]) {
    assert.equal(battingSlot({ batter, pitch: { batterNumber: 5 } }), null)
  }
})

test('a pending pinch hitter changes only the unseen matchup and keeps his place when the user looks back', () => {
  const box = fakeBoard()
  for (const selector of ['.bug-batter', '.bug-batter-average', '.bug-batter-about']) box.cells[selector] = {}
  const before = { top: true, inning: 1, outs: 0, balls: 0, strikes: 0, bases: [], score: [0, 0] }
  const plays = ['Ball', 'Strike'].map(call => ({
    batter: 1, actors: [{ id: 1, playerId: 44, number: 32 }],
    pitch: { before, after: before, call, batter: 'Starter', batterNumber: 32, batterPosition: 'RF', pitcher: 'Pitcher' },
  }))
  const unchanged = structuredClone(plays)
  const preview = pendingHitter(plays, { id: 48, name: 'Replacement' })
  const show = scoreboard(preview, box.board, undefined, undefined, { batting: { 44: [1, 4], 48: [1, 3] } })
  for (const i of [1, 0, 1]) {
    const { matchupText } = show(i, false)
    assert.equal(box.text('.bug-batter'), i ? '1. Replacement' : '1. Starter')
    assert.equal(box.text('.bug-batter-about'), i ? 'PH' : 'RF')
    assert.equal(box.text('.bug-batter-average'), i ? '.333' : '.250')
    assert.equal(matchupText, i ? 'PH Replacement vs Pitcher' : '#32 RF Starter vs Pitcher')
  }
  assert.deepEqual(plays, unchanged)
})

test('scoreboard updates optional matchup, batter-day, due-up and club color slots', () => {
  const box = fakeBoard()
  const makeEl = () => {
    const vars = {}
    return { hidden: false, textContent: '', vars, style: { setProperty: (k, v) => { vars[k] = v } } }
  }
  const extra = {
    '.bug-batter': makeEl(),
    '.bug-pitcher': makeEl(),
    '.bug-batter-day': makeEl(),
    '.bug-batter-about': makeEl(),
  }
  const due = makeEl()
  const boardVars = {}
  const stripVars = {}
  const board = {
    style: { setProperty: (k, v) => { boardVars[k] = v } },
    querySelector: (selector) => extra[selector] ?? box.board.querySelector(selector),
  }
  const strip = {
    style: { setProperty: (k, v) => { stripVars[k] = v } },
    querySelector: (selector) => selector === '.bug-due-up' ? due : box.strip.querySelector(selector),
  }
  const before = { top: true, inning: 1, outs: 0, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] }
  const after = { top: true, inning: 1, outs: 0, balls: 0, strikes: 0, bases: [1, null, null], score: [0, 0] }
  const plays = [
    {
      batter: 1,
      actors: [
        { id: 1, fielding: false, number: 24, position: 'SS' },
        { id: 0x181, fielding: true, number: 31, position: 'P' },
      ],
      pitch: { before, after, call: 'InPlay', batter: 'Smith', pitcher: 'Jones' },
      summary: 'Smith: Single to left',
    },
    {
      batter: 2,
      actors: [{ id: 2, fielding: false, number: 8, position: 'RF' }],
      pitch: { before: after, after, call: 'Ball', batter: 'Lee', pitcher: 'Jones' },
      summary: 'Ball',
    },
  ]
  const show = scoreboard(plays, board, ['BOS', 'NYY'], undefined, {
    strip, colors: ['#f2c14e', '#0c2340'],
  })

  const s0 = show(0, false)
  assert.equal(extra['.bug-batter'].textContent, '1. Smith')
  assert.equal(extra['.bug-pitcher'].textContent, 'Jones')
  assert.equal(extra['.bug-batter'].vars['--club'], '#f2c14e')
  assert.equal(extra['.bug-batter'].vars['--club-text'], '#111111')
  assert.equal(extra['.bug-pitcher'].vars['--club'], '#0c2340')
  assert.equal(extra['.bug-pitcher'].vars['--club-text'], '#ffffff')
  assert.equal(boardVars['--batting-club'], '#f2c14e')
  assert.equal(stripVars['--fielding-club'], '#0c2340')
  assert.equal(extra['.bug-batter-day'].textContent, 'first time up')
  assert.equal(extra['.bug-batter-about'].textContent, 'SS')
  assert.equal(due.textContent, 'Due up: Lee')
  assert.equal(box.matchup(), '#24 SS Smith vs #31 P Jones')
  assert.equal(s0.batterDay.text, 'first time up')

  show(0, true)
  assert.equal(extra['.bug-batter-day'].textContent, '1-1')

  show(1, false)
  assert.equal(extra['.bug-batter'].textContent, '2. Lee')
  assert.equal(extra['.bug-batter-about'].textContent, 'RF')
  assert.equal(due.textContent, '')

  const unknown = { ...plays[1], batter: null, pitch: { ...plays[1].pitch, batterNumber: 8, batterPosition: 'RF' } }
  scoreboard([unknown], board)(0, false)
  assert.equal(extra['.bug-batter'].textContent, 'Lee')
  assert.equal(extra['.bug-batter-about'].textContent, 'RF')
})

test('the last pitch is the one the pitcher on the mound threw last, with its speed and type, shown when the pitch gets there', () => {
  const { plays } = wholeGame(7)
  const side = (p) => p.pitch.before.top + p.pitch.pitcher
  const words = (p) => {
    const text = pitchReadout(p, p.duration, review(p)).pitchText
    assert.match(text, new RegExp(`^${Math.round(p.speed * 2.23694)} mph [A-Z][a-z-]+$`))
    return text
  }
  let first = 0, changed = 0
  plays.forEach((play, i) => {
    const earlier = plays.slice(0, i).filter((p) => side(p) === side(play) && p.pitch.call !== 'Pickoff' && p.speed != null).at(-1)
    const before = earlier ? words(earlier) : null
    const info = review(play)
    assert.equal(lastPitch(plays, i, play.ball[0][0], false, info), before)
    const thrown = play.pitch.call !== 'Pickoff' && play.speed != null
    const after = thrown ? words(play) : before
    assert.equal(lastPitch(plays, i, play.duration, true, info), after)
    first += !earlier
    changed += after !== before
  })
  assert.ok(first >= 2 && changed > 50, `${first} first pitches, ${changed} changes`)
})

test("the footer's hits and at-bats are the simulator's own", () => {
  const { plays } = wholeGame(7)
  let checked = 0
  plays.forEach((play, i) => {
    for (const due of play.pitch.dueUp ?? []) {
      // The last time he was up before this break.
      const j = plays.slice(0, i + 1).findLastIndex((p) => p.batter != null && (p.batter & 127) === due.order &&
        p.pitch.before.top !== play.pitch.before.top && p.pitch.batter === due.name)
      if (j < 0 || !due.today) continue
      const { h, ab } = batterDay(plays, j, true)
      assert.deepEqual([h, ab], due.today)
      checked++
    }
  })
  assert.ok(checked > 10, `${checked} hitters`)
})

test('a saved play shows the pitch count that was kept with it, and no count without one (#735)', () => {
  const { plays } = wholeGame(1)
  const counts = pitchCounts(plays)
  const box = fakeBoard()
  const game = scoreboard(plays, box.board, ['NYS', 'BOS'])
  const alone = (play, thrown) => {
    const { board, text } = fakeBoard()
    scoreboard([play], board, ['NYS', 'BOS'], undefined, { live: true, thrown })(0, true)
    return text('.bug-pitches')
  }
  let later = 0
  plays.forEach((play, i) => {
    game(i, true)
    assert.equal(alone(play, [counts[i]]), box.text('.bug-pitches'), `play ${i}`)
    if (play.pitch.before.inning === 1) return
    later++
    assert.equal(alone(play), 'P: –', `play ${i}`)
  })
  assert.ok(later)
})

test("the footer shows last names, the season average in a league game, and the pitcher's count and speed", () => {
  assert.equal(lastName('Trevor Evans'), 'Evans')
  assert.equal(lastName('Luis De La Cruz'), 'De La Cruz')
  assert.equal(lastName('Evans'), 'Evans')
  assert.equal(lastName(undefined), '')
  const { plays: game } = wholeGame(7)
  // Exhibition hitters have no player id. Give them one, as a league recording does.
  const plays = game.map((p) => ({ ...p, actors: p.actors.map((a) => a.fielding ? a : { ...a, playerId: a.id }) }))
  const names = ['batter', 'batter-average', 'batter-day', 'pitcher', 'pitcher-count', 'velocity', 'pitch-type']
  const read = (options, i) => {
    const box = fakeBoard()
    const cells = Object.fromEntries(names.map((n) => ['.bug-' + n, { hidden: false, textContent: '', style: { setProperty() {} } }]))
    const board = { style: { setProperty() {} }, querySelector: (s) => cells[s] ?? box.board.querySelector(s) }
    scoreboard(plays, board, undefined, undefined, options)(i, true)
    return cells
  }
  const batting = { [plays[0].batter]: [25, 88] }
  const league = read({ batting }, 0)
  assert.equal(league['.bug-batter'].textContent, `${battingSlot(plays[0])}. ${lastName(plays[0].pitch.batter)}`)
  assert.equal(league['.bug-batter-average'].textContent, '.284')
  assert.equal(league['.bug-pitcher'].textContent, lastName(plays[0].pitch.pitcher))
  assert.equal(league['.bug-pitcher-count'].textContent, '1 pitch')
  assert.equal([league['.bug-velocity'].textContent, league['.bug-pitch-type'].textContent].filter(Boolean).join(' '),
    pitchReadout(plays[0], plays[0].duration).pitchText)
  assert.equal(read({}, 0)['.bug-batter-average'].hidden, true)
})

test('scoreboard footer CSS avoids trimming or clipping lowercase descenders', () => {
  const css = readFileSync(new URL('./style.css', import.meta.url), 'utf8')
  assert.doesNotMatch(
    css,
    /#scoreboard\s+span\s*\{[^}]*text-box\s*:/,
    'text-box trim must not apply blanket to all #scoreboard spans',
  )
  assert.match(
    css,
    /#scoreboard\s+\.bug-panel\s+span\s*\{[^}]*text-box\s*:\s*trim-both\s+cap\s+alphabetic/,
    'top score panel spans should keep optical cap/alphabetic centering',
  )
  const footerRule = css.match(/#scoreboard\s+\.bug-footer\s+span\s*\{([^}]*)\}/)
  assert.ok(footerRule, '#scoreboard .bug-footer span rule must exist')
  const lineHeight = footerRule[1].match(/line-height\s*:\s*([\d.]+)/)
  assert.ok(lineHeight, '#scoreboard .bug-footer span must declare a unitless line-height')
  assert.ok(
    Number(lineHeight[1]) >= 1.25,
    `footer span line-height (${lineHeight[1]}) must be >= 1.25 so descenders fit inside overflow: hidden`,
  )
})

test('formatLastAtBat formats completed plate appearances concisely and skips non-PA pitches', () => {
  const mk = (summary, pitch = {}) => ({ summary, pitch: { call: 'InPlay', ...pitch } })
  const cases = [
    ['Ramirez: Double to left', {}, 'Double to left'],
    ['Ramirez: Double to left, 1 run scores', {}, 'Double to left'],
    ['Ramirez: Single to center, 2 runs score', {}, 'Single to center'],
    ['Ramirez: Single to third on a bunt', {}, 'Bunt single to third'],
    ['Ramirez: Ground-rule double to center', {}, 'Ground-rule double to center'],
    ['Ramirez: Triple to right', {}, 'Triple to right'],
    ['Ramirez: Home run, 2 runs score', {}, 'Home run'],
    ['Ramirez: Inside-the-park home run', {}, 'Inside-the-park home run'],
    ['Ramirez: Strikeout looking', { call: 'CalledStrike' }, 'Struck out looking'],
    ['Ramirez: Strikeout swinging', { call: 'SwingingStrike' }, 'Struck out swinging'],
    ['Ramirez: Strikeout on a foul bunt', { call: 'Foul' }, 'Struck out on foul bunt'],
    ['Ramirez: Strikeout on a missed bunt', { call: 'SwingingStrike' }, 'Struck out on missed bunt'],
    ['Ramirez: Strikeout swinging, reaches on uncaught third strike', { call: 'SwingingStrike' }, 'Struck out swinging'],
    ['Ramirez: Walk', { call: 'Ball' }, 'Walked'],
    ['Ramirez: Intentional walk', { call: 'Ball' }, 'Intentional walk'],
    ['Ramirez: Hit by pitch', { call: 'HitByPitch', hitBatter: true }, 'Hit by pitch'],
    ['Ramirez: Ground out to short', {}, 'Ground out to short'],
    ['Ramirez: Fly out to center', {}, 'Fly out to center'],
    ['Ramirez: Line out to right', {}, 'Line out to right'],
    ['Ramirez: Pop out to second', {}, 'Pop out to second'],
    ['Ramirez: Infield fly to short, not caught', {}, 'Infield fly to short'],
    ['Ramirez: Sacrifice fly to right, 1 run scores', {}, 'Sacrifice fly to right'],
    ['Ramirez: Sacrifice bunt to third', {}, 'Sacrifice bunt to third'],
    ['Ramirez: Double play: ground out to short', {}, 'Double play to short'],
    ['Ramirez: Double play: sacrifice fly to left', {}, 'Double play (sac fly)'],
    ['Ramirez: Triple play: ground out to third', {}, 'Triple play'],
    ['Ramirez: Reached on a fielding error by shortstop Moore', {}, 'Reached on error'],
    ['Ramirez: Reached on a throwing error by shortstop Diaz (ball hit to short)', {}, 'Reached on error'],
    ['Ramirez: Force out at first on a ball hit to the pitcher', {}, 'Ground out to the pitcher'],
    ['Ramirez: Force out at second on a ball hit to short, Baker out, Diaz to Ellis, batter safe at first', {}, "Fielder's choice to short"],
    ["Ramirez: Ball hit to third, Sanders tries for C. Porter at second, everyone safe (fielder's choice)", {}, "Fielder's choice to third"],
    ['Ball', { call: 'Ball' }, ''],
    ['Called strike', { call: 'CalledStrike' }, ''],
    ['Swinging strike', { call: 'SwingingStrike' }, ''],
    ['Foul', { call: 'Foul' }, ''],
    ['Picked off', { call: 'Pickoff' }, ''],
    ['Ball', { call: 'Pickoff' }, ''],
  ]
  for (const [summary, pitch, expected] of cases) {
    assert.equal(formatLastAtBat(mk(summary, pitch)), expected, summary)
  }
})

test('lastAtBat tracks every batter across full simulated games without spoiling the current PA', () => {
  let secondOrLater = 0
  let hits = 0
  let strikeouts = 0
  let walks = 0
  let outs = 0
  for (const seed of [1, 2, 3, 4, 5]) {
    const { plays } = wholeGame(seed)
    const seen = new Map()
    const keyOf = (play) => {
      const before = play.pitch.before
      const actor = play.actors?.find((a) => !a.fielding && a.id === play.batter)
      const side = before.top ? 'A' : 'H'
      if (actor?.playerId != null) return `${side}/p:${actor.playerId}`
      if (play.pitch.batter) return `${side}/n:${play.pitch.batter}`
      return `${side}/a:${play.batter}`
    }
    for (let i = 0; i < plays.length; i++) {
      const play = plays[i]
      const key = keyOf(play)
      const expected = seen.get(key) ?? null
      assert.equal(lastAtBat(plays, i), expected, `seed ${seed} play ${i}`)
      if (expected !== null) secondOrLater++
      const text = formatLastAtBat(play)
      if (text) {
        assert.doesNotMatch(text, /:\s/, `unexpected name prefix in "${text}"`)
        assert.doesNotMatch(text, /,\s*\d+\s+run/i, `unexpected run tail in "${text}"`)
        assert.doesNotMatch(text, /^Strikeout\b/i, `expected Struck out wording in "${text}"`)
        assert.ok(text.length <= 32, `too long (${text.length}): "${text}"`)
        if (/^(?:Bunt single|Single|Double|Ground-rule double|Triple|Home run|Inside-the-park home run)\b/.test(text)) hits++
        if (/^Struck out\b/.test(text)) strikeouts++
        if (/^(?:Walked|Intentional walk)$/.test(text)) walks++
        if (/^(?:Ground out|Fly out|Line out|Pop out|Infield fly|Double play|Triple play)\b/.test(text)) outs++
        seen.set(key, text)
      }
    }
    // Mid-game slices cannot know earlier plate appearances.
    const later = plays.findIndex((p) => p.pitch.before.inning > 1)
    assert.ok(later > 0)
    assert.equal(lastAtBat(plays.slice(later), 0), null)
    // A pending pinch hitter does not inherit the replaced batter's last AB.
    const withPrior = plays.findIndex((_, idx) => lastAtBat(plays, idx) !== null)
    assert.ok(withPrior > 0)
    const preview = pendingHitter(plays.slice(0, withPrior + 1), { id: 999999, name: 'New Hitter' })
    assert.equal(lastAtBat(preview, withPrior), null)
  }
  assert.ok(hits > 0, 'expected hits across scanned games')
  assert.ok(strikeouts > 0, 'expected strikeouts across scanned games')
  assert.ok(walks > 0, 'expected walks across scanned games')
  assert.ok(outs > 0, 'expected outs across scanned games')
  assert.ok(secondOrLater >= 50, `expected >= 50 repeat-batter pitches, got ${secondOrLater}`)
})

test('scoreboard updates and hides the Last AB row cleanly across plate appearances and rewinds', () => {
  const box = fakeBoard()
  const makeEl = () => ({ hidden: true, textContent: '', style: { setProperty() {} } })
  const cells = {
    '.bug-batter': makeEl(),
    '.bug-pitcher': makeEl(),
    '.bug-batter-day': makeEl(),
    '.bug-batter-last': makeEl(),
    '.bug-last-ab': makeEl(),
  }
  const board = {
    style: { setProperty() {} },
    querySelector: (s) => cells[s] ?? box.board.querySelector(s),
  }
  const state0 = { top: true, inning: 1, outs: 0, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] }
  const state1 = { top: true, inning: 1, outs: 0, balls: 0, strikes: 0, bases: [1, null, null], score: [0, 0] }
  const state2 = { top: true, inning: 2, outs: 1, balls: 0, strikes: 0, bases: [null, null, null], score: [0, 0] }
  const plays = [
    { batter: 1, actors: [{ id: 1, fielding: false }], pitch: { before: state0, after: state1, call: 'InPlay', batter: 'A. Batter', pitcher: 'P. Pitcher' }, summary: 'Batter: Double to left' },
    { batter: 2, actors: [{ id: 2, fielding: false }], pitch: { before: state1, after: state2, call: 'CalledStrike', batter: 'B. Second', pitcher: 'P. Pitcher' }, summary: 'Second: Strikeout looking' },
    { batter: 1, actors: [{ id: 1, fielding: false }], pitch: { before: state2, after: state2, call: 'Ball', batter: 'A. Batter', pitcher: 'P. Pitcher' }, summary: 'Ball' },
    { batter: 2, actors: [{ id: 2, fielding: false }], pitch: { before: state2, after: state2, call: 'Ball', batter: 'B. Second', pitcher: 'P. Pitcher' }, summary: 'Ball' },
  ]
  const show = scoreboard(plays, board)

  const s0 = show(0, false)
  assert.equal(s0.lastAtBat, null)
  assert.equal(cells['.bug-last-ab'].hidden, true)
  assert.equal(cells['.bug-batter-last'].textContent, '')

  // Finishing a batter's first PA does not flicker open their own current result.
  const s0Done = show(0, true)
  assert.equal(s0Done.lastAtBat, null)
  assert.equal(cells['.bug-last-ab'].hidden, true)

  // Different batter's first PA stays hidden.
  show(1, false)
  assert.equal(cells['.bug-last-ab'].hidden, true)

  // Returning to batter 1 and batter 2 shows each batter's previous PA.
  const s2 = show(2, false)
  assert.equal(s2.lastAtBat, 'Double to left')
  assert.equal(cells['.bug-last-ab'].hidden, false)
  assert.equal(cells['.bug-batter-last'].textContent, 'Double to left')

  const s3 = show(3, false)
  assert.equal(s3.lastAtBat, 'Struck out looking')
  assert.equal(cells['.bug-last-ab'].hidden, false)
  assert.equal(cells['.bug-batter-last'].textContent, 'Struck out looking')

  // Rewinding to play 0 hides it again.
  show(0, false)
  assert.equal(cells['.bug-last-ab'].hidden, true)
  assert.equal(cells['.bug-batter-last'].textContent, '')
})
