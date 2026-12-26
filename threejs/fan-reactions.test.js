import assert from 'node:assert/strict'
import test from 'node:test'
import { crowdLead, crowdResponse, lastCallEnd } from './fan-reactions.js'
import { standBank } from './sound-bank.js'
import { playStart } from './swing.js'
import { reaction } from './crowd.js'
import { listenTo } from './stands-sound.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { umpireSignals } from './umpires.js'

const tight = { inning: 9, top: true, balls: 3, strikes: 2, outs: 2, score: [3, 3], bases: [null, 0, null] }
const strike = { kind: 'strike', at: .52, strikeThree: true }
const plan = (before, calls = [], details = {}, events = []) =>
  crowdResponse({ pitch: { before }, ...details }, { events }, calls)

test('fans call for the right side, leave new hitters alone and finish the claps before release', () => {
  const phrases = new Set()
  let rhythms = 0
  for (let index = 0; index < 100; index++) {
    for (const top of [true, false]) {
      for (const runner of [null, 0]) {
        const before = { ...tight, top, bases: [null, runner, null], inning: 8, outs: 1 }
        const lead = state => crowdLead({ index, pitch: { before: state } })
        assert.equal(lead({ ...before, balls: 0, strikes: 0 }), null)
        assert.equal(lead({ ...before, score: [0, 7] }), null)
        if (top) assert.equal(lead({ ...before, strikes: 1 }), null)
        const section = lead(before)
        if (!section) continue
        const current = plan(before, [], { index })
        assert.deepEqual(current.lead, section)
        const cues = current.reactions.filter(c => c.coordinated)
        for (const cue of cues) {
          const duration = standBank[cue.kind][1] / 1000
          assert.ok(cue.at + duration < -.3)
        }
        assert.ok(cues.some(c => c.kind === 'rallyClap'))
        if (section.kind === 'chant') {
          assert.equal(section.phrase, top ? 'Strike him out!' : runner == null ? "Let's go!" : 'Bring him home!')
          assert.equal(cues.filter(c => c.kind === 'chant').length, runner == null ? 1 : 2)
          phrases.add(section.phrase)
        } else {
          assert.ok(cues.length >= 4)
          assert.ok(cues.at(-1).level > cues[0].level)
          rhythms++
        }
      }
    }
    assert.equal(crowdLead({ index, pitch: { before: tight } }).phrase, 'One more!')
  }
  assert.equal(phrases.size, 3)
  assert.ok(rhythms > 0)
})

test('two-strike fouls extend the battle, and a lost game stays quiet through the final card', () => {
  const foul = { kind: 'foul', at: .7 }
  const hitting = { ...tight, top: false }
  assert.ok(plan(hitting, [foul]).at(1.5).cheer > plan({ ...hitting, strikes: 1 }, [foul]).at(1.5).cheer)
  assert.ok(plan(tight, [foul]).at(1.5).hush > 0)
  const before = { ...hitting, score: [4, 3] }
  const ending = plan(before, [strike], { pitch: { before, lineScore: { final: true } } })
  assert.equal(ending.at(.5).hush, 0)
  assert.ok(ending.at(7).hush > .7)
  assert.equal(ending.at(7).cheer, 0)
  assert.ok(ending.reactions.some(c => c.kind === 'whoop' && c.at > strike.at))
})

test('a full count in a close game builds to the pitch, leaves room for the mitt and releases after the call', () => {
  const close = plan(tight, [strike])
  const early = plan({ ...tight, inning: 2, outs: 0, bases: [] }, [strike])
  const wide = plan({ ...tight, score: [2, 10] }, [strike])
  const opening = plan({ ...tight, balls: 0, strikes: 0 })
  for (const quiet of [opening, early, wide]) assert.ok(close.tension > quiet.tension)
  assert.ok(close.at(-.5).anticipation > close.at(-4).anticipation)
  assert.ok(close.at(.3).anticipation < .15)
  assert.equal(close.at(.5).cheer, 0)
  assert.ok(close.at(1.7).cheer > 2 * early.at(1.7).cheer)
  assert.ok(close.at(1.7).cheer > 2 * wide.at(1.7).cheer)
  assert.ok(close.at(1.7).cheer > close.at(6).cheer)
  assert.equal(close.at(15).cheer, 0)
  assert.ok(close.reactions.some(r => r.kind === 'surge' && r.at > strike.at + .5))
})

test('the home side favors strikes on visitors, a diving catch and the second out of a double play', () => {
  for (const strikeThree of [false, true]) {
    const call = { ...strike, strikeThree }
    const homePitching = plan(tight, [call]).at(1.6)
    const visitingPitching = plan({ ...tight, top: false }, [call]).at(1.6)
    assert.ok(homePitching.cheer > visitingPitching.cheer)
    assert.ok(visitingPitching.hush > homePitching.hush)
  }
  const first = { kind: 'out', at: 2 }
  const second = { kind: 'out', at: 4 }
  const before = { ...tight, outs: 1 }
  const routine = plan(before, [first])
  const double = plan(before, [first, second])
  const diving = plan(before, [first], {}, [{ at: 1.9, diving: true }])
  assert.ok(diving.at(3).cheer > routine.at(3).cheer)
  assert.deepEqual(double.at(3), routine.at(3), 'the first call cannot reveal the second')
  assert.ok(double.at(5).cheer > double.at(3).cheer)
})

test('a single and a possible lead change get separate reactions, with no reward for an uncounted run', () => {
  const before = { ...tight, top: false }
  const hit = score => ({
    pitch: { call: 'InPlay', contact: .4, before, after: { score } },
    ball: [[.4, [0, 0, 1]], [1, [0, 20, .1]], [2, [0, 41, .8]]],
    actors: [{ scoredAt: 5 }],
  })
  const counts = plan(before, [], hit([3, 4]))
  const stranded = plan(before, [], hit([3, 3]))
  assert.equal(counts.at(1.9).cheer, 0)
  assert.ok(counts.at(3).cheer > 0)
  assert.deepEqual(counts.at(4.99), stranded.at(4.99))
  assert.ok(counts.at(6).cheer > stranded.at(6).cheer)
  const safe = plan(before, [{ kind: 'safe', at: 6 }], hit([3, 4]))
  const out = plan(before, [{ kind: 'out', at: 6 }], hit([3, 4]))
  assert.ok(safe.at(6.2).cheer >= counts.at(6.2).cheer, 'a routine safe call preserves the run')
  assert.ok(out.at(6.7).hush > 0 && out.at(6.7).cheer === 0, 'an out changes the mood')
  assert.deepEqual(counts.at(4.99), stranded.at(4.99), 'rewinding removes the run')
  const final = hit([3, 4])
  final.pitch.lineScore = { final: true }
  const walkOff = plan(before, [{ kind: 'safe', at: 6 }], final)
  assert.ok(walkOff.at(19).cheer > .7, 'later safe signals leave the winning roar intact')
})

test('the home crowd holds the walk-off to the last frame, while a visiting homer draws a groan and a few away fans', () => {
  const homeRun = { kind: 'homeRun', at: 4 }
  const before = { ...tight, top: false }
  const win = plan(before, [homeRun], { pitch: { before, lineScore: { final: true } } })
  const regular = plan(before, [homeRun])
  const visitors = plan(tight, [homeRun])
  assert.deepEqual(win.at(3.9), regular.at(3.9))
  assert.ok(win.at(26).cheer > .7)
  assert.equal(regular.at(26).cheer, 0)
  assert.equal(visitors.at(5).cheer, 0)
  for (const kind of ['groan', 'whoop']) assert.ok(visitors.reactions.some(r => r.kind === kind && r.at >= 4))
  assert.ok(!visitors.reactions.some(r => r.kind === 'eruption'))
})

test('whole games keep the umpire signals, crowd and field mix in step across both halves and after seeking', t => {
  const counts = { homeOut: 0, awayOut: 0, finalOut: 0, pressure: 0, ordinary: 0, foul: 0, chant: 0, rallyClap: 0 }
  let pitches = 0
  for (let seed = 1; seed <= 8; seed++) {
    const { plays, park } = wholeGame(seed)
    for (const p of plays) {
      pitches++
      const { before, after, lineScore } = p.pitch
      const info = review(p)
      const calls = umpireSignals(p, info.events, park.base)
      const crowd = crowdResponse(p, info, calls)
      const scene = listenTo(p, info, park)
      if (crowd.lead) {
        counts[crowd.lead.kind]++
        assert.ok(crowd.lead.at > playStart(p))
        assert.ok(!scene.lull(-2))
        assert.ok(scene.reactions.some(c => c.at === crowd.lead.at && c.kind === crowd.lead.kind))
      }
      const hearing = at => scene.levels(at, reaction(p, at, info, calls), .82)
      const start = hearing(-1)
      for (const at of [-1, .3, p.duration, p.duration + 5]) {
        const values = hearing(at)
        for (const value of Object.values(values)) assert.ok(Number.isFinite(value) && value >= 0)
        assert.equal(reaction(p, at, info, calls), crowd.at(at).energy)
      }
      assert.deepEqual(hearing(-1), start)
      if (p.pitch.call === 'Foul') {
        counts.foul++
        assert.ok(!scene.reactions.some(r => r.kind === 'eruption' || r.kind === 'surge'))
      }
      if (before.strikes === 2 && before.inning >= 7 && Math.abs(before.score[0] - before.score[1]) <= 1) {
        counts.pressure++
        assert.ok(!scene.lull(-1))
      }
      if (before.inning < 4 && !before.balls && !before.strikes && before.bases.every(n => n == null)) {
        counts.ordinary++
        assert.ok(crowd.tension < .1)
      }
      const out = calls.findLast(s => s.kind === 'out' || s.strikeThree)
      if (out && calls.at(-1) === out && before.score.every((n, i) => n === after.score[i])) {
        counts[before.top ? 'awayOut' : 'homeOut']++
        const response = crowd.at(out.at + 1)
        assert.ok(before.top ? response.cheer > 0 : response.hush > 0)
      }
      if (lineScore?.final && after.outs === 3 && out) {
        counts.finalOut++
        assert.ok(lastCallEnd(p, calls) >= out.at + 3)
      } else assert.equal(lastCallEnd(p, calls), 0)
    }
    if (seed >= 3 && Object.values(counts).every(n => n > 0)) break
  }
  for (const [kind, count] of Object.entries(counts)) assert.ok(count > 0, kind)
  t.diagnostic(JSON.stringify({ pitches, ...counts }))
})
