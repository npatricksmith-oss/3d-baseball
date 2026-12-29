import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import test from 'node:test'
import { MAX_HIGHLIGHTS, highlightRecording, homeChance, pickHighlights, wholeGame as isWhole } from './highlights.js'
import { wholeGame, wholeGames } from './replay-fixtures.js'
import { pitchCounts } from './scoreboard.js'
import { computeBoxScore } from './box-score.js'
import { validateReplay } from './validate.js'

const state = (inning, top, outs, on, away, home) =>
  ({ inning, top, outs, bases: [1, 2, 3].map((base) => (on.includes(base) ? base : null)), score: [away, home] })

test('the chance to win follows the score, the runners and the innings left', () => {
  const even = homeChance(state(1, true, 0, [], 0, 0))
  assert.ok(Math.abs(even - 0.5) < 0.02, 'a new game is even: ' + even)
  // More runs for the home club, or its rival's runners off the bases, always help it.
  for (let inning = 1; inning <= 11; inning++)
    for (const top of [true, false])
      for (let outs = 0; outs < 3; outs++) {
        let last = -1
        for (let lead = -5; lead <= (top || inning < 9 ? 5 : 0); lead++) {
          const chance = homeChance(state(inning, top, outs, [], 5, 5 + lead))
          assert.ok(chance > last && chance >= 0 && chance <= 1, `inning ${inning}, lead ${lead}: ${chance}`)
          last = chance
        }
        const empty = homeChance(state(inning, top, outs, [], 3, 3))
        const loaded = homeChance(state(inning, top, outs, [1, 2, 3], 3, 3))
        assert.ok(top ? loaded < empty : loaded > empty, 'runners help the club at bat')
      }
  // The same lead is worth more late.
  assert.ok(homeChance(state(8, true, 0, [], 2, 3)) > homeChance(state(2, true, 0, [], 2, 3)) + 0.05)
  // A finished game is certain.
  assert.equal(homeChance(state(9, true, 3, [], 2, 3)), 1)
  assert.equal(homeChance(state(9, false, 1, [], 2, 3)), 1)
  assert.equal(homeChance(state(9, false, 3, [], 3, 2)), 0)
  assert.equal(homeChance(state(12, false, 3, [], 3, 2)), 0)
  assert.ok(homeChance(state(9, false, 3, [], 2, 2)) < 0.55, 'a tie after nine goes on')
})

for (const seed of [1, 2, 3]) {
  test('a whole game gives a short list of its key plays, game ' + seed, async () => {
    const data = wholeGame(seed)
    const { plays } = data
    const picks = pickHighlights(plays)
    assert.ok(picks.length >= 5 && picks.length <= MAX_HIGHLIGHTS, picks.length + ' highlights')
    assert.ok(picks.every((p, i) => !i || p.at > picks[i - 1].at), 'in the order they happened')
    assert.equal(picks.at(-1).at, plays.length - 1, 'the end of the game is one of them')
    assert.ok(picks.at(-1).tag)
    // No play left out changed the game more than one that is shown for its effect alone.
    const change = ({ pitch }) => Math.abs(homeChance(pitch.after) - homeChance(pitch.before))
    const shown = new Set(picks.map((p) => p.at))
    const greatest = plays.reduce((a, p, i) => (change(p) > change(plays[a]) ? i : a), 0)
    assert.ok(shown.has(greatest), 'the greatest change is shown')
    for (const pick of picks) {
      const { before, after } = plays[pick.at].pitch
      assert.deepEqual([pick.inning, pick.top, pick.score], [before.inning, before.top, after.score])
    }

    // The kept recording holds those plays with their neighbours and passes the viewer's own check.
    const kept = JSON.parse(JSON.stringify(highlightRecording(data, picks, { title: 'Exhibition game' })))
    const check = await validateReplay(kept)
    assert.ok(check.ok, check.errors.join(' '))
    assert.equal(kept.highlights.length, picks.length)
    kept.highlights.forEach((pick, n) => {
      const { at } = picks[n]
      assert.deepEqual(kept.plays[pick.at], JSON.parse(JSON.stringify(plays[at])))
      assert.equal(kept.plays[pick.at - 1]?.index, plays[at - 1]?.index)
      assert.equal(kept.plays[pick.at + 1]?.index, plays[at + 1]?.index)
      // The box score at that moment is the game's own, not a count of the kept plays.
      const box = (list, i) => computeBoxScore(list, i, true).teams
      if (at < plays.length - 1) assert.deepEqual(box(kept.plays, pick.at), box(JSON.parse(JSON.stringify(plays)), at))
    })
    // Plays are missing, so nothing is counted from them, even when the first pitch is there.
    assert.equal(pitchCounts(kept.plays), null)
    assert.equal(pitchCounts([plays[0], plays[5]]), null)
    assert.ok(pitchCounts(plays))
  })
}

test('the launcher accepts whole-game highlights with unnumbered pickoffs in place', async () => {
  let affected = 0
  for (let seed = 1; seed <= 32 && affected < 2; seed += 4) {
    for (const game of await wholeGames([seed, seed + 1, seed + 2, seed + 3])) {
      const original = JSON.stringify(game)
      const picks = pickHighlights(game.plays)
      const expected = game.plays.filter((_, i) => picks.some(({ at }) => Math.abs(at - i) <= 1))
      if (!expected.some((play) => play.pitch.call === 'Pickoff' && play.index == null)) continue
      affected++
      const reel = highlightRecording(game, picks)
      assert.ok(JSON.stringify(game) === original, 'the whole game is unchanged')
      assert.deepEqual(reel.plays, expected)
      assert.equal(reel.highlights.length, picks.length)
      reel.highlights.forEach(({ at }, i) => assert.deepEqual(reel.plays[at], game.plays[picks[i].at]))
      const check = await validateReplay(reel)
      assert.ok(check.ok, check.errors.join(' '))
      // The viewer and the launcher must agree on the same recording.
      execFileSync('python3', ['-B', '-c', `
import json, sys
from threejs_highlights import clean
recording = json.load(sys.stdin)
cleaned = clean(recording)
assert cleaned == recording
`], { cwd: '../bin', input: JSON.stringify(reel) })
    }
  }
  assert.ok(affected, 'no highlight or neighbouring play was an unnumbered pickoff')
})

test('a part of a game has no highlights', () => {
  const { plays } = wholeGame(1)
  assert.deepEqual(pickHighlights(plays.slice(0, -1)), [], 'not finished')
  assert.deepEqual(pickHighlights(plays.slice(1)), [], 'without its start')
  assert.deepEqual(pickHighlights([{ index: 0 }]), [], 'a play reel')
})

test('the reasons given match what happened', () => {
  let named = 0
  for (const seed of [1, 2, 3]) {
    const { plays } = wholeGame(seed)
    for (const { at, tag, text } of pickHighlights(plays)) {
      const { before, after } = plays[at].pitch
      const side = before.top ? 0 : 1
      const [was, is] = [before, after].map(({ score }) => score[side] - score[1 - side])
      if (tag === 'Lead change') assert.ok(was < 0 && is > 0, text)
      if (tag === 'Takes the lead') assert.ok(was === 0 && is > 0, text)
      if (tag === 'Ties the game') assert.ok(was < 0 && is === 0, text)
      if (tag === 'Home run') assert.match(text, /home run/i)
      if (tag === 'Final out') assert.ok(after.outs === 3 || is > 0, text)
      if (tag === 'Diving catch') assert.ok(after.outs > before.outs, text)
      named += Boolean(tag)
    }
  }
  assert.ok(named >= 6)
})

test('a game with a throw to a base is still whole, and one with a pitch left out is not', () => {
  const { plays } = wholeGame(1)
  assert.ok(isWhole(plays))
  // A throw to a base has no number of its own.
  const at = Math.floor(plays.length / 2)
  const { before } = plays[at].pitch
  const pickoff = { ...plays[at], index: null, pitch: { before, after: before, call: 'Pickoff' } }
  const withThrow = plays.toSpliced(at, 0, pickoff)
  assert.ok(isWhole(withThrow))
  assert.ok(pickHighlights(withThrow).length)
  assert.ok(!isWhole(plays.toSpliced(at, 1)))
  assert.ok(!isWhole(withThrow.toSpliced(at + 1, 1)))
})
