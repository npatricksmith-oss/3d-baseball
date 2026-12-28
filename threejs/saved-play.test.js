import assert from 'node:assert/strict'
import fs from 'node:fs'
import test from 'node:test'
import { shotAt } from './camera.js'
import { scoreFrame, scoreHistory } from './park-board.js'
import { review } from './review.js'
import { caption } from './scoreboard.js'
import { hitNumbers } from './tracking.js'
import { umpireSignals } from './umpires.js'
import { parseToml, readTimeline, savedPlayRecording } from './saved-play.js'
import { dateText, listPlays, matches, openedPlay, readPlayFiles } from './saved-plays.js'
import { md5Hex, sha256Hex, validateReplay } from './validate.js'

const FOLDER = new URL('../saved-plays/', import.meta.url)
const saves = fs.readdirSync(FOLDER).filter((name) => name.endsWith('.toml')).sort().map((file) => {
  const name = file.slice(0, -5)
  const timeline = new URL(name + '.timeline', FOLDER)
  return {
    name, toml: fs.readFileSync(new URL(file, FOLDER), 'utf8'),
    bytes: fs.existsSync(timeline) ? new Uint8Array(fs.readFileSync(timeline)) : null,
  }
})
const recorded = saves.filter((save) => save.bytes)
const opened = recorded.map((save) => ({ ...save, words: parseToml(save.toml), data: savedPlayRecording(save.toml, save.bytes) }))
const distance = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1])

// Replace, add or (with null) take out one line of a .toml file.
function edit(toml, changes) {
  const lines = toml.split('\n').filter((line) => !Object.keys(changes).some((key) => line.startsWith(key + ' =')))
  for (const [key, value] of Object.entries(changes)) if (value != null) lines.push(`${key} = "${value}"`)
  return lines.join('\n')
}

test('every saved play with a recording opens and passes the check of the viewer', async () => {
  assert.ok(opened.length, 'there are saved plays')
  for (const { name, words, data } of opened) {
    const check = await validateReplay(JSON.parse(JSON.stringify(data)))
    assert.deepEqual([check.ok, check.errors, check.warnings], [true, [], []], name)
    assert.equal(data.plays.length, 1, name)
    assert.equal(data.seed, words.seed, name)
    assert.equal(data.saved.note, words.comment.trim(), name)
    assert.equal(data.saved.warning, undefined, name)
  }
})

test('the board, the bases and the teams are the ones in the save', () => {
  for (const { name, words, data: { plays: [play] } } of opened) {
    const { before, after, boards } = play.pitch
    assert.deepEqual([before.inning, before.top, before.outs, `${before.balls}-${before.strikes}`],
      [Number(words.inning), words.half === 'top', Number(words.outs), words.count], name)
    assert.equal(`away ${before.score[0]}, home ${before.score[1]}`, words.score, name)
    before.bases.forEach((id, i) => {
      assert.equal(id != null, !!(Number(words.bases) & (1 << i)), `${name}: base ${i + 1}`)
      assert.ok(id == null || play.actors.some((a) => a.id === id), `${name}: the runner is on the field`)
    })
    // The park's board has the same runs as the score box, before the pitch and after the play.
    assert.ok(boards, name)
    for (const [board, { score }] of [[boards[0], before], [boards[1], after]])
      assert.deepEqual(board.runs.map((row) => row.reduce((a, b) => a + (b ?? 0), 0)), score, name)
    assert.deepEqual(scoreHistory([play]), boards, name)
    assert.ok(after.outs >= before.outs && after.outs <= 3, name)
    assert.ok(play.pitch.batter && play.pitch.pitcher, name)
    assert.ok(play.actors.every((a) => a.playerId != null && a.throwingSide != null), name)
    for (const actor of play.actors) {
      const roster = Object.values(words).find((row) => row.startsWith(`id=${actor.playerId};`))
      assert.equal(actor.family, /;family=([^;]+)/.exec(roster)?.[1], name)
    }
  }
})

// What the four recordings of the first demo have to show (#214), checked on every saved play like them.
test('Broadcast, the calls and the hits fit what happened in the play', () => {
  const seen = { hit: 0, hitBatter: 0, caught: 0, taken: 0 }
  for (const { name, data: { park, plays: [play] } } of opened) {
    const { before, after, boards, call, hitBatter } = play.pitch
    const { timing, events } = review(play)
    const signals = umpireSignals(play, events, park.base)
    const camera = (t) => shotAt('broadcast', t, timing, events, play).mode
    const hits = [0, 1].map((side) => boards[1].hits[side] - boards[0].hits[side])
    const hit = /: (single|(double|triple)(?! play)|home run|inside-the-park)/i.test(play.summary)
    assert.deepEqual(hits, [hit && before.top ? 1 : 0, hit && !before.top ? 1 : 0], `${name}: ${play.summary}`)
    assert.equal(scoreFrame(play, false, 0, signals), before, `${name}: no result before the pitch`)
    assert.equal(scoreFrame(play, true, play.duration, signals), after, name)
    // A home run's caption adds his first name and the distance.
    assert.ok(caption(play, { signals, baseDist: park.base }).includes(play.summary.replace(/^[^:]+: /, '')), name)
    if (timing) {
      assert.equal(camera(timing.contact - 0.05), 'broadcast-pitch', name)
      assert.notEqual(camera(timing.contact + 0.3), 'broadcast-pitch', name)
    }
    if (hit) seen.hit++
    if (hitBatter) {
      seen.hitBatter++
      assert.equal(after.bases[0], play.batter, `${name}: he gets first base`)
      for (let t = -2; t <= play.duration; t += 0.1) assert.equal(camera(t), 'broadcast-pitch', name)
    } else if (!timing && call === 'Ball' && !events.some((e) => e.throwAt != null)) {
      seen.taken++
      assert.equal(camera(play.duration), 'broadcast-pitch', name)
    }
    const [first] = events
    if (timing && call === 'InPlay' && first?.caughtInAir) {
      seen.caught++
      const out = signals.find((s) => s.kind === 'out')
      assert.ok(out.at >= first.at, `${name}: the out comes after the catch`)
      assert.equal(scoreFrame(play, false, out.at - 0.01, signals).outs, before.outs, name)
      assert.equal(scoreFrame(play, false, out.at, signals).outs, before.outs + 1, name)
    }
  }
  assert.ok(Object.values(seen).every(Boolean), JSON.stringify(seen))
})

test('Tracking distinguishes a recorded catch in the air from a pickup without flight spin', () => {
  let caught = 0, pickedUp = 0
  for (const { name, data: { plays: [play] } } of opened) {
    const first = play.catches[0]
    if (!first || play.pitch.contact == null || play.pitch.call === 'FoulTip') continue
    const hit = hitNumbers({ ...play, ballSpin: undefined })
    assert.equal(hit.caught, first.caughtInAir, name)
    if (first.caughtInAir) {
      assert.equal(hit.landed, first.at, name)
      caught++
    } else {
      assert.ok(hit.landed <= first.at, name)
      pickedUp++
    }
  }
  assert.ok(caught && pickedUp, `${caught} caught, ${pickedUp} picked up`)
})

test('the ballpark has a wall all the way round', () => {
  for (const { name, data: { park } } of opened) {
    assert.equal(park.fence.length, park.heights.length, name)
    assert.deepEqual(park.foulWalls[0].from, park.fence.at(-1), name)
    assert.deepEqual(park.foulWalls.at(-1).to, park.fence[0], name)
    park.foulWalls.forEach((wall, i) => i && assert.deepEqual(wall.from, park.foulWalls[i - 1].to, name))
    // The left pole is on the third-base side and the right pole on the first-base side.
    assert.ok(park.fence[0][0] < 0 && park.fence.at(-1)[0] > 0, name)
  }
})

test('the men who have the ball are where the ball is', () => {
  let held = 0, forced = 0
  for (const { name, data: { park, plays: [play] } } of opened) {
    const at = (track, t) => (track.find(([time]) => time >= t) ?? track.at(-1))[1]
    for (const c of play.catches) {
      const man = play.actors.find((a) => a.id === c.id)
      assert.ok(man?.fielding, name)
      assert.ok(distance(at(play.ball, c.at), at(man.track, c.at)) < 3, `${name}: a catch at ${c.at}`)
      held++
      for (const base of [c.base, ...(c.touches ?? []).map((touch) => touch.base)].filter(Boolean)) {
        const side = park.base / Math.SQRT2
        const bag = [null, [side, side], [0, 2 * side], [-side, side], [0, 0]][base]
        const when = c.base === base ? c.at : c.touches.find((touch) => touch.base === base).at
        assert.ok(distance(at(man.track, when), bag) < 1.5, `${name}: on base ${base}`)
        forced++
      }
    }
  }
  assert.ok(held && forced, 'the saves have catches and outs at a base')
})

test('an old save that is only a note is refused, and says why', () => {
  const notes = saves.filter((save) => !save.bytes)
  assert.ok(notes.length)
  for (const { name, toml } of notes)
    assert.throws(() => savedPlayRecording(toml, null), /only a note|is missing/, name)
})

test('files that are damaged or do not belong together are refused in plain words', () => {
  const [{ toml, bytes }] = recorded
  const other = recorded.find((save) => parseToml(save.toml).play !== parseToml(toml).play)
  const refused = (text, data, words) => assert.throws(() => savedPlayRecording(text, data), words)
  refused(toml, null, /Choose both files/)
  refused(toml, other.bytes, /does not belong/)
  refused('not a save', bytes, /not a saved play/)
  refused('', bytes, /does not say which play/)
  refused(edit(toml, { score: null }), bytes, /what the board showed/)
  refused(edit(toml, { park: 'wall=1,2' }), bytes, /ballpark is damaged/)
  const sealed = (data) => edit(toml, { timeline_md5: md5Hex(data) })
  refused(sealed(other.bytes), other.bytes, /another play/)
  refused(sealed(new Uint8Array(3)), new Uint8Array(3), /not a recorded play/)
  // A file that was cut short, or has bad bytes in it, never gives a play that the viewer cannot show.
  for (let size = 8; size < bytes.length; size += Math.ceil(bytes.length / 40)) {
    const cut = bytes.slice(0, size)
    assert.throws(() => savedPlayRecording(sealed(cut), cut), Error)
  }
})

test('a save from before the park and the names were kept opens in a park like it, with a warning', async () => {
  const [{ toml, bytes, data }] = opened
  const players = Object.keys(parseToml(toml)).filter((key) => /^(away|home)_\d$/.test(key))
  const old = edit(toml, Object.fromEntries(['park', 'board_before', 'board_after', ...players].map((key) => [key, null])))
  assert.throws(() => savedPlayRecording(old, bytes), /no ballpark/)
  const recording = savedPlayRecording(old, bytes, { spare: data.park })
  assert.match(recording.saved.warning, /no names and no park/)
  assert.ok(recording.plays.every((play) => play.actors.every((a) => !a.family)))
  assert.equal((await validateReplay(JSON.parse(JSON.stringify(recording)))).ok, true)
  assert.deepEqual(recording.plays[0].ball, data.plays[0].ball)
})

test('a save from a league game has the clubs, their colors and the day', async () => {
  const [{ toml, bytes }] = recorded
  const league = edit(toml, {
    league: 'My league', season: '1', day: '12', away_abbr: 'BOS', home_abbr: 'DEN', away_name: 'Boston', home_name: 'Denver',
    away_uniform: 'place=Boston;name=Reds;primary=aa1122;accent=001122;home=ffffff',
    home_uniform: 'place=Denver;name=Blues;primary=1122aa;accent=ffcc00;home=f0f0f0',
  })
  const recording = savedPlayRecording(league, bytes)
  assert.deepEqual([recording.day, recording.codes, recording.names], [12, ['BOS', 'DEN'], ['Boston', 'Denver']])
  assert.deepEqual(recording.kits.map((kit) => [kit.city, kit.primary]), [['Boston', 0xaa1122], ['Denver', 0x1122aa]])
  assert.match(recording.saved.about, /^Season 1, day 12 · BOS @ DEN · Play \d+$/)
  assert.equal((await validateReplay(JSON.parse(JSON.stringify(recording)))).ok, true)
  assert.throws(() => savedPlayRecording(edit(league, { park: null }), bytes, { spare: recording.park }), /no players or no ballpark/)
})

test('the notes keep their quotes, lines and signs', () => {
  assert.deepEqual(parseToml('# a comment\na = 5 # more\n\nb = "x \\"y\\" # z"\nc = """\none\ntwo = 2\n"""\nd = 2026-12-01T10:00:00\n'),
    { a: '5', b: 'x "y" # z', c: 'one\ntwo = 2\n', d: '2026-12-01T10:00:00' })
  assert.deepEqual(parseToml('a = 1\r\nb = 2'), { a: '1', b: '2' })
  assert.throws(() => parseToml('a = "no end'), /damaged/)
})

test('the list has the newest play first and leaves out the saves that nobody can watch', () => {
  const flagged = [{ name: 'a.json', note: 'Wrong throw', about: 'League (day 3, BOS @ DEN)', when: '2099-01-01T00:00:00-0500' }]
  const { plays, notes } = listPlays({
    pairs: [...saves.map(({ name, toml, bytes }) => ({ name, toml, recorded: !!bytes })), { name: 'odd', toml: '???', recorded: true }],
    flagged,
  })
  assert.equal(plays.length, recorded.length + 1)
  assert.equal(notes, saves.length - recorded.length)
  assert.equal(plays[0].name, 'a.json')
  assert.ok(plays.every((p, i) => !i || Date.parse(plays[i - 1].when) >= Date.parse(p.when)))
  assert.ok(plays.every((p) => p.about && dateText(p.when)))
  assert.ok(matches(plays[0], 'THROW den') && matches(plays[0], '') && !matches(plays[0], 'throw nyc'))
})

test('a play that the launcher sends opens the same as its files', async () => {
  const [{ toml, bytes, data }] = opened
  const answer = { toml, timeline: Buffer.from(bytes).toString('base64') }
  assert.deepEqual(openedPlay({ kind: 'pair' }, answer).recording, data)
  const flagged = openedPlay({ kind: 'flagged', about: 'League', note: 'Look', when: '2026-12-01' },
    { recording: { ...data, matchup: 'BOS @ DEN practice, seed 4' }, at: 1, moment: { t: 2, camera: 'action' }, commit: 'abc' })
  assert.deepEqual([flagged.recording.codes, flagged.recording.practice], [['BOS', 'DEN'], true])
  assert.deepEqual([flagged.recording.saved.note, flagged.at, flagged.moment.t], ['Look', 1, 2])

  const file = (name, content) => new File([content], name)
  const pair = [file('p.timeline', bytes), file('p.TOML', toml)]
  assert.deepEqual((await readPlayFiles(pair)).data, data)
  assert.equal((await readPlayFiles([file('r.json', JSON.stringify(data))])).ok, true)

  // The launcher's own file of a flagged play has the next play too. It is one saved play, and a game is not.
  const [play] = data.plays
  const read = async (more, count) => {
    const plays = Array.from({ length: count }, (_, i) => ({ ...play, index: play.index + i }))
    return (await readPlayFiles([file('replay.json', JSON.stringify({ seed: '7', park: data.park, ...more, plays }))])).data
  }
  const kept = await read({ matchup: 'BOS @ DEN', day: 3 }, 2)
  assert.deepEqual([kept.saved.about, kept.codes, kept.plays.length], [`Day 3 · BOS @ DEN · Play ${play.index}`, ['BOS', 'DEN'], 2])
  assert.equal(kept.practice, undefined)
  assert.equal((await read({ matchup: 'BOS @ DEN', practice: true }, 2)).saved.about, `Practice game · BOS @ DEN · Play ${play.index}`)
  assert.equal((await read({}, 1)).saved.about, `Seed 7 · Play ${play.index}`)
  assert.equal((await read({}, 3)).saved, undefined)
  // A file with its own checksum is checked as it was written, and then opens.
  const plain = { seed: '7', park: data.park, plays: [play] }
  const signed = async (sum) => readPlayFiles([file('replay.json', JSON.stringify({ ...plain, sha256: sum }))])
  const good = await signed(await sha256Hex(JSON.stringify(plain)))
  assert.deepEqual([good.ok, (await validateReplay(good.data)).errors], [true, []])
  assert.equal((await signed('0'.repeat(64))).ok, false)

  for (const [files, words] of [[[pair[0]], /\.toml file/], [[pair[1]], /both files/], [[...pair, pair[1]], /one play/],
    [[file('a.json', '{}'), file('b.json', '{}')], /one recording/]]) {
    const { ok, errors } = await readPlayFiles(files)
    assert.equal(ok, false)
    assert.match(errors[0], words)
  }
})

test('the timeline reader stops at the end of a damaged list', () => {
  const [{ bytes }] = recorded
  // Any one bad byte gives an answer or an error, and never an endless loop.
  for (let at = 8; at < bytes.length; at += Math.ceil(bytes.length / 200)) {
    const bad = bytes.slice()
    bad[at] ^= 0xff
    try { readTimeline(bad) } catch (error) { assert.ok(error instanceof Error) }
  }
})
