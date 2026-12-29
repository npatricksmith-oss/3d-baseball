import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { crowdLead } from './fan-reactions.js'
import { fieldBank } from './sound-bank.js'
import { musicBank, musicCue, musicCues, stadiumMusic } from './music.js'
import { stagedPlay } from './moment.js'
import { breakAfter, isNextHitter, isPitchingChange } from './pitching-change.js'
import { isSideChange } from './side-change.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { listenTo } from './stands-sound.js'

const genreTracks = ['garage', 'pop', 'hipHop', 'reggaeton', 'country']

test('the music file has one bounded slot per cut and a quiet gap between them', () => {
  const audio = readFileSync(new URL('./audio/music.mp3', import.meta.url))
  assert.ok(audio.length > 100000)
  let at = 0
  for (const [offset, length] of Object.values(musicBank)) {
    assert.equal(offset, at)
    assert.ok(length > 0)
    at += length + 100
  }
  assert.ok(at > 0)
})

test('whole games leave the PA and live action clear at normal and double speed', () => {
  const counts = { change: 0, walkUp: 0, rally: 0, organ: 0, quiet: 0, pa: 0, shortened: 0 }
  const tracks = new Set()
  let handoffs = 0, choruses = 0
  for (const seed of [1, 2]) {
    const { plays, park } = wholeGame(seed)
    for (const [i, raw] of plays.entries()) {
      const next = plays[i + 1]
      assert.equal(musicCue(raw, next, null, seed), null)
      if (!next || !(isSideChange(raw, next) || isNextHitter(raw, next) || isPitchingChange(raw, next))) continue
      const play = stagedPlay(raw, park, next)
      const change = breakAfter(plays, i, play, park, { hitters: true })
      if (!change) continue
      const pa = listenTo(play, review(play), park).reactions.find(cue => cue.kind === 'pa')
      if (pa) counts.pa++
      assert.equal(musicCue(play, next, { ...change, duration: 1 }, seed), null)
      assert.equal(musicCue(play, next, change, seed, 4), null)
      const full = musicCue(play, next, change, seed)
      if (!full) counts.quiet++
      for (const rate of [1, 2]) {
        const cues = musicCues(play, next, change, seed, rate)
        assert.deepEqual(cues, musicCues(play, next, change, seed, rate))
        const main = musicCue(play, next, change, seed, rate)
        if (full && main?.track !== full.track) counts.shortened++
        if (isSideChange(raw, next)) {
          assert.equal(main?.kind, 'change')
          const before = play.pitch.before
          assert.equal(main.track === 'stretch', before.top && before.inning === 7)
          if (main.track === 'stretch' && rate === 1) {
            choruses++
            assert.equal(main.offset, musicBank.stretch[0] / 1000)
            assert.equal(main.seconds, musicBank.stretch[1] / 1000)
            assert.equal(cues[1]?.kind, 'walkUp')
            assert.ok(cues[1].at >= main.at + main.length + .44)
          }
        }
        if (cues.length > 1) handoffs++
        let last = play.duration
        for (const cue of cues) {
          assert.ok(cue.at > last)
          last = cue.at + cue.length
          assert.ok(last <= play.duration + change.duration - .54 * rate)
          assert.equal(cue.seconds * rate, cue.length)
          const [start, duration] = musicBank[cue.track]
          if (cue.kind === 'walkUp') {
            const hitter = change.movers.find(m => m.kind === 'enter-batter')
            assert.ok(cue.at >= play.duration + hitter.depart - 1e-6)
            assert.ok(Math.abs(last - (play.duration + hitter.arrive)) < 1e-6)
          } else {
            assert.ok(cue.offset >= start / 1000)
            assert.ok(Math.abs(cue.offset + cue.seconds - (start + duration) / 1000) < 1e-6)
          }
          if (pa) assert.ok(cue.at >= pa.at + (fieldBank.pa[1] / 1000 + .4) * rate)
          if (cue.kind === 'walkUp' || cue.kind === 'rally') assert.equal(next.pitch.before.top, false)
          if (cue.kind === 'pitcher') assert.equal(play.pitch.before.top, true)
          if (genreTracks.includes(cue.track)) assert.equal(cue.kind, 'change')
          tracks.add(cue.track)
          counts[cue.kind] = (counts[cue.kind] ?? 0) + 1
        }
      }
    }
  }
  for (const [kind, n] of Object.entries(counts)) assert.ok(n > 0, kind)
  assert.ok(handoffs > 0)
  assert.ok(choruses > 0)
  assert.ok(tracks.size > 1)
  assert.ok(genreTracks.some(track => tracks.has(track)))
})

const state = { inning: 3, top: true, score: [0, 1], outs: 2, bases: [null, 9, null] }
const play = { duration: 7, pitch: { before: state } }
const next = { batter: 259, pitch: { before: { ...state, top: false, outs: 0 } } }
const change = { duration: 32, walkUpAt: 14 }

test('inning breaks rotate ten tracks, reserve the stretch and replay the same music after a seek', () => {
  const starts = new Set()
  for (let seed = 0; seed < 10; seed++) {
    const rotation = []
    for (let inning = 1; inning <= 12; inning++) {
      for (const top of [true, false]) {
        const before = { ...state, inning, top, score: [0, 6], bases: [null, null, null] }
        const after = { ...before, top: !top, inning: inning + Number(!top), outs: 0 }
        const last = { ...play, pitch: { before, lineScore: {} } }
        const first = { pitch: { before: after } }
        const pick = () => musicCue(last, first, change, seed)
        const cue = pick()
        if (inning === 7 && top) {
          assert.equal(cue.track, 'stretch')
        } else {
          assert.equal(cue.kind, 'change')
          assert.notEqual(cue.track, 'stretch')
          rotation.push({ cue, pick })
        }
      }
    }
    const firstRound = new Set(rotation.slice(0, 10).map(({ cue }) => cue.track))
    assert.equal(firstRound.size, 10)
    for (const [i, { cue }] of rotation.slice(10).entries()) assert.equal(cue.track, rotation[i].cue.track)
    for (const track of genreTracks) assert.ok(firstRound.has(track), track)
    starts.add(rotation[0].cue.track)
    for (const { cue, pick } of rotation.reverse()) assert.deepEqual(pick(), cue)
  }
  assert.ok(starts.size > 1)
})

test('a shorter country break keeps the ending and makes room for the home walk-up', () => {
  const long = { ...change, duration: 40 }
  const seed = Array.from({ length: 10 }, (_, i) => i)
    .find(i => musicCue(play, next, long, i)?.track === 'country')
  assert.notEqual(seed, undefined)
  const full = musicCue(play, next, long, seed)
  const [offset, ms] = musicBank.country
  assert.equal(full.offset, offset / 1000)
  assert.equal(full.seconds, ms / 1000)
  const cuts = new Set()
  for (const rate of [1, 2]) {
    for (const seconds of [25, 27, 29, 31, 33, 35]) {
      const shorter = { ...change, duration: seconds * rate }
      const [cut, entrance] = musicCues(play, next, shorter, seed, rate)
      assert.equal(cut.track, 'country')
      assert.ok(cut.offset > full.offset)
      assert.ok(Math.abs(cut.offset + cut.seconds - full.offset - full.seconds) < 1e-6)
      assert.equal(entrance.kind, 'walkUp')
      assert.ok(cut.at + cut.length < entrance.at)
      cuts.add(cut.offset)
    }
  }
  assert.equal(cuts.size, 6)
})

test('save the cheers for home, and leave room for the crowd after a tight escape', () => {
  const late = { ...play, pitch: { before: { ...state, inning: 9 } } }
  const song = musicCue(late, next, change, 1)
  assert.equal(song.kind, 'change')
  assert.ok(song.at >= late.duration + 4.5)
  const pitching = { ...change, pitchers: { relief: { depart: 5.8 } } }
  const home = musicCue(play, next, pitching, 1)
  assert.equal(home.kind, 'pitcher')
  assert.equal(home.at, play.duration + pitching.pitchers.relief.depart)
  const score = { ...next, pitch: { before: { ...state, score: [2, 1] } } }
  assert.equal(musicCue(play, score, pitching, 1), null)
  assert.equal(musicCue(next, play, pitching, 1), null)
  const stretch = { ...play, pitch: { before: { ...state, inning: 7 } } }
  assert.equal(musicCue(stretch, next, change, 1).track, 'stretch')
  assert.equal(musicCue(play, null, change, 1), null)
})

test('nine different home songs follow the hitters through an entrance, rally and change of sides', () => {
  const songs = new Set()
  const walk = { duration: 12, walkUp: { depart: .4 } }
  const home = { ...state, top: false, outs: 1, bases: [null, null, null] }
  const last = { ...play, pitch: { before: home } }
  const first = { ...play, pitch: { before: { ...state, inning: 1 }, lineScore: {} } }
  for (let slot = 1; slot <= 9; slot++) {
    const batter = 256 + slot
    const arriving = { batter, pitch: { before: home } }
    const [music] = musicCues(last, arriving, walk, 1)
    assert.equal(music.kind, 'walkUp')
    songs.add(music.track)
    const lead = musicCues(first, arriving, change, 1).find(c => c.kind === 'walkUp')
    assert.equal(lead.track, music.track)
    assert.ok(lead.at >= play.duration + change.walkUpAt)
    assert.ok(lead.at + 4.6 < play.duration + change.duration)
    const on = { batter, pitch: { before: { ...home, bases: [3, null, null] } } }
    const [rally, song] = musicCues(last, on, walk, 1)
    assert.equal(rally.kind, 'rally')
    assert.equal(song.track, music.track)
    assert.ok(song.at > rally.at + rally.length)
    assert.deepEqual(musicCues(last, arriving, { ...walk, duration: 2 }, 1), [])
  }
  assert.equal(songs.size, 9)
})

test('opening music follows the notice, then hands off to the home hitter', () => {
  const before = { ...state, inning: 1, top: true }
  const last = { ...play, pitch: { before, lineScore: {} } }
  const home = { ...next, pitch: { before: { ...before, top: false, outs: 0 } } }
  for (const rate of [.5, 1, 2]) {
    const plan = { ...change, duration: 4.5 + 26 * rate, walkUpAt: 8 }
    const [song, lead] = musicCues(last, home, plan, 5, rate)
    assert.equal(song.kind, 'change')
    assert.ok(song.at >= last.duration + 4.5 + (fieldBank.pa[1] / 1000 + .4) * rate)
    assert.equal(lead.kind, 'walkUp')
    assert.ok(song.at + song.length < lead.at)
    const brief = { ...plan, walkUpAt: null }
    assert.deepEqual(musicCues(last, home, brief, 5, rate).map(c => c.kind), ['change'])
    assert.deepEqual(musicCues(last, home, { ...plan, duration: 4.5 + 3 * rate }, 5, rate), [])
  }
})

test('every change of sides gets music even with a scoring play, a close finish or a skipped hitter', () => {
  for (let inning = 1; inning <= 12; inning++) {
    for (const top of [true, false]) {
      const before = { ...state, inning, top, score: [2, 2] }
      const after = { ...before, inning: inning + Number(!top), top: !top, outs: 0, score: top ? [3, 2] : [2, 3] }
      const last = { ...play, pitch: { before, lineScore: {} } }
      const first = { ...next, pitch: { before: after } }
      for (const rate of [.5, 1, 1.5, 2]) {
        for (const walkUpAt of [null, 10]) {
          const plan = { duration: 27, walkUpAt }
          const [song, walk] = musicCues(last, first, plan, 3, rate)
          assert.equal(song?.kind, 'change', 'inning ' + inning + ', top ' + top + ', speed ' + rate)
          assert.equal(song.track === 'stretch', inning === 7 && top)
          if (inning === 1 && top || inning === 4 && !top)
            assert.ok(song.at >= last.duration + 4.5 + (fieldBank.pa[1] / 1000 + .4) * rate)
          if (!top || walkUpAt == null) assert.equal(walk, undefined)
          if (walk) assert.ok(song.at + song.length < walk.at)
          const end = walk ?? song
          assert.ok(end.at + end.length <= last.duration + plan.duration - .54 * rate)
        }
      }
      last.pitch.lineScore.final = true
      assert.deepEqual(musicCues(last, first, change, 3), [])
    }
  }
})

test('a short stretch gives the refrain priority over the home song and still ends before play', () => {
  const before = { ...state, inning: 7, score: [2, 2] }
  const last = { ...play, pitch: { before, lineScore: {} } }
  const home = { ...next, pitch: { before: { ...before, top: false, score: [3, 2] } } }
  for (const rate of [1, 2]) {
    const plan = { duration: 12 * rate, walkUpAt: 4 }
    const [song, walk] = musicCues(last, home, plan, 1, rate)
    assert.equal(song.track, 'stretch')
    assert.equal(walk, undefined)
    assert.ok(song.at > last.duration)
    assert.ok(song.at + song.length <= last.duration + plan.duration - .54 * rate)
    const [from, ms] = musicBank.stretch
    assert.ok(Math.abs(song.offset + song.seconds - (from + ms) / 1000) < 1e-6)
  }
})

test('one home slot gets the country-pop song per game and visitors get no personal songs', () => {
  const walk = { duration: 12, walkUp: { depart: .4 } }
  const home = { ...state, top: false, bases: [] }
  const visitor = { ...home, top: true }
  const all = new Set()
  for (let seed = 0; seed < 9; seed++) {
    const songs = []
    for (let slot = 1; slot <= 9; slot++) {
      const batter = { batter: 256 + slot, pitch: { before: home } }
      const [song] = musicCues(next, batter, walk, seed)
      assert.equal(song.kind, 'walkUp')
      songs.push(song.track)
      all.add(song.track)
      const away = { batter: slot, pitch: { before: visitor } }
      for (const [prev, plan] of [[play, walk], [next, change]]) {
        assert.ok(!musicCues(prev, away, plan, seed).some(c => c.kind === 'walkUp'))
      }
    }
    assert.equal(new Set(songs).size, 9)
    assert.equal(songs.filter(s => s === 'countryPop').length, 1)
  }
  assert.equal(all.size, 10)
})

test('the organ backs a home out and stays quiet when a visiting hitter reaches', () => {
  const walk = { duration: 11, walkUp: { depart: .4 } }
  const changeHitter = (inning, outs, bases) => {
    const before = { ...state, inning, outs: 1 }
    const after = { ...before, outs, bases }
    return musicCues({ ...play, pitch: { before } }, { pitch: { before: after } }, walk, 5)
  }
  const [cue] = changeHitter(7, 2, [])
  assert.equal(cue.kind, 'organ')
  assert.deepEqual(changeHitter(3, 1, [7]), [])
  assert.deepEqual(changeHitter(9, 2, [7]), [])
})

test('a late home stop earns the organ, an advancing visitor or visiting run does not', () => {
  const walk = { duration: 11, walkUp: { depart: .4 } }
  const before = { ...state, inning: 9, outs: 1, bases: [null, 0, null] }
  const out = { ...play, pitch: { before, call: 'SwingingStrike' } }
  const cues = after => musicCues(out, { pitch: { before: { ...before, outs: 2, ...after } } }, walk, 1)
  const [answer] = cues({})
  assert.equal(answer.kind, 'organ')
  assert.ok(answer.at >= play.duration + 3.4)
  assert.deepEqual(cues({ bases: [null, null, 0] }), [])
  assert.deepEqual(cues({ bases: [1, null, null] }), [])
  assert.deepEqual(cues({ bases: [], score: [1, 1] }), [])
})

test('a tying run leaves the cheer first, then a rally answer only with room for the home entrance', () => {
  const before = { ...state, top: false, score: [2, 1] }
  const last = { ...play, pitch: { before } }
  const hitter = { ...next, pitch: { before: { ...before, score: [2, 2], bases: [] } } }
  for (const rate of [1, 2]) {
    const cues = seconds => musicCues(last, hitter, { duration: seconds * rate, walkUp: { depart: .4 } }, 1, rate)
    const [answer, song] = cues(14)
    assert.equal(answer.kind, 'rally')
    assert.ok(answer.at >= play.duration + 3.7 * rate)
    assert.ok(answer.at + answer.length < song.at)
    assert.equal(song.kind, 'walkUp')
    assert.deepEqual(cues(9).map(c => c.track), [song.track])
  }
})

test('a rally never crowds out a home song that fits by itself', () => {
  const home = { ...state, top: false, outs: 1, bases: [] }
  const last = { ...play, pitch: { before: home } }
  for (let slot = 1; slot <= 9; slot++) {
    const batter = 256 + slot
    const arriving = { batter, pitch: { before: home } }
    const on = { batter, pitch: { before: { ...home, bases: [3] } } }
    for (const rate of [1, 2]) {
      for (let tenths = 40; tenths <= 120; tenths++) {
        const walk = { duration: rate * tenths / 10, walkUp: { depart: .4 } }
        const [alone] = musicCues(last, arriving, walk, 1, rate)
        if (!alone) continue
        const cues = musicCues(last, on, walk, 1, rate)
        const song = cues.at(-1)
        assert.equal(song.track, alone.track, 'slot ' + slot + ' at ' + tenths / 10 + ' seconds')
        if (cues.length === 2) assert.ok(song.at > cues[0].at + cues[0].length)
        assert.ok(song.at + song.length <= play.duration + walk.duration - .54 * rate)
      }
    }
  }
})

function audio(t) {
  const sources = []
  const samples = new Float32Array(421000)
  const recording = { sampleRate: 1000, getChannelData: () => samples }
  const context = {
    currentTime: 3,
    createBuffer(_, size, hz) {
      const data = new Float32Array(size)
      return { duration: size / hz, getChannelData: () => data }
    },
    createBufferSource() {
      const source = {
        connect(node) { source.level = node.gain; return node },
        start(...args) { source.startArgs = args; sources.push(source) },
        stop(at) { source.stopAt = at },
      }
      return source
    },
    createGain: () => ({
      gain: {
        setTargetAtTime(value) { this.value = value },
        cancelScheduledValues() {},
        setValueAtTime(value, at) { this.start = [value, at] },
        linearRampToValueAtTime(value, at) { this.end = [value, at] },
      },
      connect(node) { this.gain.next = node.gain; return node },
    }),
  }
  globalThis.window = { OfflineAudioContext: class { decodeAudioData() { return recording } } }
  t.after(() => { delete globalThis.window })
  t.mock.method(globalThis, 'fetch', async () => ({ ok: true, arrayBuffer: async () => null }))
  const volume = { value: '.5' }
  const music = stadiumMusic(volume)
  const cue = musicCue(play, next, change, 1)
  music.select(play, next, change, 1)
  return { recording, sources, context, music, volume, cue }
}

test('walk-ups fade at the box through long waits, short walks, speed changes and seeks', async t => {
  const { music, sources, context, recording } = audio(t)
  await music.ready
  const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-6, a + ' vs ' + b)
  const last = { ...play, pitch: { before: next.pitch.before } }
  const tracks = new Set()
  for (const seed of [1, 2]) for (let slot = 1; slot <= 9; slot++) {
    const home = { ...next, batter: 256 + slot }
    const hitter = { kind: 'enter-batter', depart: 17, arrive: 29 }
    const relief = { duration: 42, pitchers: {}, walkUp: hitter }
    const sides = { duration: 42, walkUpAt: 15, movers: [hitter, { arrive: 41 }] }
    for (const [prev, plan] of [[last, relief], [play, sides]]) {
      const song = musicCues(prev, home, plan, seed).find(c => c.kind === 'walkUp')
      tracks.add(song.track)
      const [start, length] = musicBank[song.track]
      const bank = recording.getChannelData(0)
      bank.fill(0)
      bank.fill(1, start, start + length)
      const end = prev.duration + hitter.arrive
      near(song.at + song.length, end)
      music.select(prev, home, plan, seed)
      const tick = (at, speed = 1, skip = false) => music.update(context, {}, skip, at, speed)
      assert.ok(tick(song.at))
      const source = sources.at(-1)
      assert.ok(source.loop)
      assert.ok(source.buffer.getChannelData(0).every(v => v === 1), 'only his own recording')
      const fade = source.level.next
      near(source.stopAt, context.currentTime + song.length)
      near(fade.start[1], source.stopAt - .65)
      assert.deepEqual(fade.end, [0, source.stopAt])
      context.currentTime += 1
      assert.ok(tick(song.at + 1, 2))
      assert.equal(sources.at(-1), source)
      near(source.stopAt, context.currentTime + (song.length - 1) / 2)
      assert.ok(tick(song.at + 1, .5))
      near(source.stopAt, context.currentTime + (song.length - 1) * 2)
      tick(end - 1, 1, true)
      assert.ok(source.stopAt < context.currentTime + .05)
      assert.ok(tick(end - 1))
      const resumed = sources.at(-1)
      const period = source.loopEnd - source.loopStart
      near(resumed.startArgs[1], source.loopStart + (song.length - 1 - source.loopStart) % period)
      near(resumed.stopAt, context.currentTime + 1)
      assert.equal(tick(end), false)
      assert.equal(tick(end + 1, 2), false)
    }
    const short = arrive => musicCues(last, home, { duration: 5, walkUp: { depart: 1, arrive } }, seed)
    near(short(3)[0].length, 1.65)
    assert.deepEqual(short(1.5), [])
    assert.deepEqual(short(7).map(c => c.at + c.length), [last.duration + 5 - .55])
  }
  assert.equal(tracks.size, 10)
})

test('the organ takes a turn between pitches, yielding to a pinch hitter, speed or interruption', async t => {
  const { music, sources, context } = audio(t)
  await music.ready
  const before = { ...state, top: false, balls: 1, strikes: 1 }
  const candidates = Array.from({ length: 100 }, (_, index) => ({ ...play, index, pitch: { before } }))
  const cuts = new Set()
  const tick = (at, rate = 1, skip = false) => music.update(context, {}, skip, at, rate)
  for (const p of candidates) {
    const lead = crowdLead(p)
    music.select(p, null, null, 1)
    if (lead?.kind !== 'organ') {
      assert.equal(tick(-3), false)
      continue
    }
    assert.ok(tick(lead.at - .75))
    const [when, offset, length] = sources.at(-1).startArgs
    assert.equal(when, context.currentTime + .75)
    const count = sources.length
    assert.ok(tick(lead.at))
    assert.equal(sources.length, count)
    cuts.add(offset)
    assert.ok(lead.at + length < -1.5)
    assert.equal(tick(lead.at + .2, 2), false)
    assert.equal(sources.at(-1).level.value, 0)
    assert.equal(tick(lead.at + .3, .5), false)
    assert.ok(tick(lead.at + .4))
    assert.ok(Math.abs(sources.at(-1).startArgs[1] - offset - .4) < 1e-6)
    assert.equal(tick(lead.at + .5, 1, true), false)
    assert.equal(sources.at(-1).level.value, 0)
    assert.ok(tick(lead.at))
    assert.equal(sources.at(-1).startArgs[1], offset)
    assert.equal(tick(-1.5), false)
    music.select(p, null, null, 1, { substitute: true })
    assert.equal(tick(lead.at), false)
  }
  assert.ok(cuts.size >= 5)
})

test('a pause, seek, skipped break or game change releases music and the slider only adjusts its own gain', async t => {
  const { recording, sources, context, music, volume, cue } = audio(t)
  const master = { value: .63 }
  const tick = (age, skip = false) => music.update(context, master, skip, cue.at + age, 1)
  await music.ready
  assert.equal(tick(-.12), false)
  assert.ok(tick(0))
  const source = sources.at(-1)
  assert.equal(source.buffer, recording)
  assert.deepEqual(source.startArgs, [0, cue.offset, cue.seconds])
  const first = source.level.value
  volume.value = '1'
  tick(.1)
  assert.equal(source.level.value, 2 * first)
  assert.equal(master.value, .63)
  tick(.1, true)
  assert.equal(source.level.value, 0)
  assert.ok(source.stopAt > context.currentTime)
  assert.ok(tick(.1))
  assert.ok(Math.abs(sources.at(-1).startArgs[1] - cue.offset - .1) < 1e-6)
  tick(2, true)
  assert.equal(sources.at(-1).level.value, 0)
  assert.equal(tick(cue.length + .01), false)
  assert.equal(sources.length, 2)
  tick(1)
  music.select(play, null, null, 2)
  assert.equal(sources.at(-1).level.value, 0)
  assert.equal(tick(1.1), false)
})

test('late decoding and a quieter slider join a break in time, and fast play never spills over it', async t => {
  const { music, sources, context, cue, volume } = audio(t)
  assert.equal(music.update(context, {}, false, cue.at, 1), false)
  await music.ready
  volume.value = '0'
  assert.ok(music.update(context, {}, false, cue.at + .3, 1), 'the vendor still waits when music is at zero')
  assert.equal(sources.at(-1).level.value, 0)
  volume.value = '.65'
  assert.ok(music.update(context, {}, false, cue.at + .5, 1))
  assert.equal(sources.length, 1)
  assert.ok(Math.abs(sources.at(-1).startArgs[1] - cue.offset - .3) < 1e-6)
  assert.equal(music.update(context, {}, false, cue.at + .6, 4), false)
  assert.equal(sources.at(-1).level.value, 0)
  const faster = musicCue(play, next, change, 1, 2)
  music.select(play, next, change, 1)
  assert.ok(music.update(context, {}, false, faster.at + .5, 2))
  assert.ok(Math.abs(sources.at(-1).startArgs[1] - faster.offset - .25) < 1e-6)
  assert.equal(music.update(context, {}, false, play.duration + change.duration, 2), false)
  assert.equal(sources.at(-1).level.value, 0)
})

test('a replaced audio context resumes music on the new output, without replaying the intro', async t => {
  const { music, sources, context, cue } = audio(t)
  await music.ready
  music.update(context, {}, false, cue.at, 1)
  context.state = 'closed'
  const replacement = { ...context, state: 'running' }
  music.update(replacement, {}, false, cue.at + 1, 1)
  assert.equal(sources.length, 2)
  assert.ok(Math.abs(sources.at(-1).startArgs[1] - cue.offset - 1) < 1e-6)
})

test('changing speed keeps the same walk-up playing, even after a pause, until a deliberate rewind', async t => {
  const { music, sources, context } = audio(t)
  await music.ready
  const song = musicCues(play, next, change, 1, 2).find(c => c.kind === 'walkUp')
  const tick = (at, rate, skip = false) => music.update(context, {}, skip, at, rate)
  const at = song.at + song.length - 1
  assert.ok(tick(at, 2))
  assert.ok(tick(at, 1))
  assert.equal(sources.length, 1)
  assert.equal(sources[0].stopAt, undefined)
  assert.ok(tick(at + .1, 1))
  tick(at + .1, 1, true)
  assert.ok(tick(at + .1, 1))
  assert.ok(Math.abs(sources[1].startArgs[1] - (song.offset + song.seconds - .4)) < 1e-6)
  assert.equal(tick(at + .6, 1), false)
  assert.equal(tick(at + .6, 2), false, 'a finished song stays finished')
  tick(song.at, 2, true)
  assert.ok(tick(song.at, 2))
  assert.equal(sources.at(-1).startArgs[1], song.offset)
})

test('speeding up a long song still leaves room before the pitch', async t => {
  const { music, sources, context } = audio(t)
  await music.ready
  const song = musicCues(play, next, change, 1).find(c => c.kind === 'walkUp')
  assert.ok(music.update(context, {}, false, song.at + .2, 1))
  assert.ok(music.update(context, {}, false, song.at + .2, 2))
  assert.equal(sources.length, 1)
  const remaining = (play.duration + change.duration - song.at - .2) / 2
  assert.ok(Math.abs(sources[0].stopAt - (context.currentTime + remaining - .55)) < 1e-6)
  assert.equal(music.update(context, {}, false, play.duration + change.duration - 1.09, 2), false)
  assert.equal(sources[0].level.value, 0)
})

test('an inning song yields to the walk-up, which dips for the announcer and recovers in place', async t => {
  const { music, sources, context } = audio(t)
  await music.ready
  const [song, entrance] = musicCues(play, next, change, 1)
  assert.equal(song.kind, 'change')
  assert.ok(song.seconds > 16)
  assert.equal(entrance.kind, 'walkUp')
  assert.ok(music.update(context, {}, false, song.at, 1))
  assert.ok(music.update(context, {}, false, entrance.at, 1))
  assert.equal(sources.length, 2)
  assert.equal(sources[0].level.value, 0)
  const level = sources[1].level
  const gain = level.value
  music.update(context, {}, false, entrance.at + .4, 1, .32)
  assert.equal(level.value, gain * .32)
  music.update(context, {}, false, entrance.at + 1.3, 1)
  assert.equal(level.value, gain)
  assert.equal(sources.length, 2)
})

test('the stretch keeps its pickup across a slow frame and cancels a pending start on skip', async t => {
  const { music, sources, context } = audio(t)
  await music.ready
  const before = { ...state, inning: 7 }
  const last = { ...play, pitch: { before } }
  const first = { ...next, pitch: { before: { ...before, top: false } } }
  const plan = { duration: 43, walkUpAt: 26 }
  for (const rate of [1, 2]) {
    const cue = musicCue(last, first, plan, 1, rate)
    music.select(last, first, plan, 1)
    const tick = (age, skip = false) => music.update(context, {}, skip, cue.at + age * rate, rate)
    assert.equal(tick(-2.51), false)
    assert.ok(tick(-2.5))
    const pending = sources.at(-1)
    assert.deepEqual(pending.startArgs, [context.currentTime + 2.5, cue.offset, cue.seconds])
    assert.equal(tick(-2.25, true), false)
    assert.ok(pending.stopAt < pending.startArgs[0])
    assert.ok(tick(-2))
    const source = sources.at(-1)
    assert.notEqual(source, pending)
    assert.deepEqual(source.startArgs, [context.currentTime + 2, cue.offset, cue.seconds])
    context.currentTime += 2.35
    assert.ok(tick(.35))
    assert.equal(sources.at(-1), source)
    assert.equal(source.stopAt, undefined)
  }
})

test('the final chord can release in the gap if the audio clock lags, but stops at the walk-up', async t => {
  const { music, sources, context } = audio(t)
  await music.ready
  const before = { ...state, inning: 7 }
  const last = { ...play, pitch: { before } }
  const first = { batter: 257, pitch: { before: { ...before, top: false } } }
  const plan = { duration: 43, walkUpAt: 26 }
  const [organ, song] = musicCues(last, first, plan, 0)
  music.select(last, first, plan, 0)
  const tick = at => music.update(context, {}, false, at, 1)
  assert.ok(tick(organ.at))
  const source = sources.at(-1)
  context.currentTime += organ.seconds - .75
  assert.ok(tick(organ.at + organ.length + .05))
  assert.equal(source.stopAt, undefined)
  assert.ok(tick(song.at))
  assert.equal(source.level.value, 0)
  assert.equal(sources.length, 2)
  assert.equal(sources.at(-1).startArgs[1], song.offset)
})

test('the stretch starts once through speed changes and a deliberate replay starts it again', async t => {
  const { music, sources, context } = audio(t)
  await music.ready
  const before = { ...state, inning: 7, top: true }
  const last = { ...play, pitch: { before, lineScore: {} } }
  const home = { ...next, pitch: { before: { ...before, top: false, outs: 0 } } }
  const [start, length] = musicBank.stretch
  const selected = () => sources.filter(({ startArgs: [, offset] }) =>
    offset >= start / 1000 && offset < (start + length) / 1000)
  const plan = { ...change, duration: length / 1000 + 18 }
  const [chorus, walk] = musicCues(last, home, plan, 1)
  assert.equal(chorus.track, 'stretch')
  assert.equal(chorus.offset, start / 1000)
  assert.equal(walk.kind, 'walkUp')
  music.select(last, home, plan, 1)
  const tick = (time, rate = 1, skip = false) => music.update(context, {}, skip, time, rate)
  assert.ok(tick(chorus.at))
  assert.ok(tick(chorus.at + .3))
  assert.ok(tick(chorus.at + .4, 2))
  assert.ok(tick(chorus.at + .6))
  assert.equal(selected().length, 1)
  assert.ok(tick(walk.at + .1))
  assert.equal(sources.length, 2)
  assert.equal(selected().length, 1)
  tick(chorus.at, 1, true)
  assert.ok(tick(chorus.at))
  assert.equal(selected().length, 2)
  assert.deepEqual(selected()[1].startArgs, selected()[0].startArgs)
})

test('shorter stretches enter on a phrase and keep the printed ending before the home song', () => {
  const before = { ...state, inning: 7, top: true, score: [1, 1], bases: [] }
  const last = { ...play, pitch: { before, lineScore: {} } }
  const first = { batter: 258, pitch: { before: { ...before, top: false, outs: 0 } } }
  for (const [duration, entry] of [[21, 23.626], [28, 15.639], [35, 8.028], [43, 0]]) {
    const [organ, song] = musicCues(last, first, { duration, walkUpAt: 9 }, 0)
    assert.equal(organ.track, 'stretch')
    const [start, length] = musicBank.stretch
    assert.ok(Math.abs(organ.offset + organ.seconds - (start + length) / 1000) < 1e-6)
    assert.equal(song.kind, 'walkUp')
    assert.ok(organ.at + organ.length < song.at)
    assert.equal(organ.offset, start / 1000 + entry)
  }
})

test('the Can-Can answers a second out at most once during a game', () => {
  for (let seed = 0; seed < 8; seed++) {
    let answers = 0
    for (let inning = 1; inning <= 10; inning++) {
      for (const outs of [1, 2]) {
        const before = { ...state, inning, outs: outs - 1, bases: [] }
        const after = { ...before, outs }
        const cues = musicCues({ ...play, pitch: { before } }, { pitch: { before: after } },
          { duration: 12, walkUp: { depart: .4 } }, seed)
        for (const cue of cues) {
          if (cue.track !== 'galop') continue
          assert.equal(outs, 2)
          assert.equal(cue.kind, 'organ')
          answers++
        }
      }
    }
    assert.equal(answers, 1)
  }
})
