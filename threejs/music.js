import { crowdLead } from './fan-reactions.js'
import { fieldBank, noticeDelay, noticeIndex } from './sound-bank.js'

// One mono recording, decoded once at 24 kHz. Start and length in ms, with
// 100 ms of silence between pieces. The PA reflections are in each recording.
export const musicBank = {
  hop: [0, 3050],
  run: [3150, 3140],
  jab: [6390, 3100],
  swell: [9590, 3090],
  skip: [12780, 2740],
  answer: [15620, 2860],
  flutter: [18580, 2740],
  slide: [21420, 2600],
  sweep: [24120, 2820],
  bounce: [27040, 4200],
  climb: [31340, 5270],
  marimba: [36710, 6850],
  twang: [43660, 5890],
  trap: [49650, 7310],
  steps: [57060, 6770],
  stomp: [63930, 5190],
  brass: [69220, 4450],
  guitar: [73770, 6770],
  funk: [80640, 6920],
  dance: [87660, 4370],
  relay: [92130, 23340],
  rock: [115570, 22080],
  latin: [137750, 23370],
  bullpen: [161220, 14870],
  roll: [176190, 25280],
  pedal: [201570, 22690],
  shuffle: [224360, 9420],
  stretch: [233880, 31970],
  garage: [265950, 22470],
  pop: [288520, 23440],
  hipHop: [312060, 25820],
  reggaeton: [337980, 25350],
  boardwalk: [363430, 20470],
  galop: [384000, 3500],
  country: [387600, 24540],
  countryPop: [412240, 7460],
}

const organ = ['skip', 'answer', 'flutter', 'slide', 'sweep', 'hop', 'run', 'jab', 'swell']
const entrances = ['steps', 'stomp', 'brass', 'guitar', 'funk', 'dance', 'marimba', 'twang', 'trap']
const intermissions = [
  'reggaeton', 'roll', 'garage', 'relay', 'latin', 'hipHop', 'rock', 'pop', 'pedal', 'country',
]

// Alternative starts on the beat, in seconds. For a shorter break the DJ
// can come in on a later phrase and still play through the recorded ending.
const starts = {
  relay: [1.89, 3.8, 5.7, 7.61, 9.5, 11.42], rock: [1.74, 3.58, 5.39, 7.21, 9.03, 10.84],
  latin: [1.88, 3.82, 5.74, 7.69, 9.62, 11.56],
  roll: [3.29, 6.63, 9.96, 13.29], pedal: [3.56, 7.18, 10.8], boardwalk: [1.62, 3.28, 6.56, 9.85],
  // Chorus bars 9, 17 (with grace notes) and 25, always to ending 2.
  stretch: [8.028, 15.639, 23.626],
  garage: [1.79, 3.62, 5.43, 7.26, 9.06, 10.89], pop: [1.97, 3.9, 5.83, 7.78, 9.71, 11.65],
  hipHop: [2.5, 5.05, 7.6, 10.15, 12.7],
  reggaeton: [2.36, 4.79, 7.21, 9.64, 12.06],
  country: [2, 4, 6, 8, 10, 12], countryPop: [1.82, 3.64],
  marimba: [2.05], twang: [1.87], trap: [1.27, 2.58], steps: [1.72, 3.5], stomp: [1.42],
  guitar: [1.88, 3.8], funk: [1.9, 3.85], dance: [1.8], brass: [1.35],
}

const shortest = track => musicBank[track][1] / 1000 - (starts[track]?.at(-1) ?? 0)

// A change of sides can have two songs: the longer intermission and the
// first home hitter's own entrance. During a rally a short organ cue can
// pass the baton to a walk-up. All times are on the viewer's play clock.
export function musicCues(play, nextPlay, change, gameSeed, rate = 1) {
  const before = play.pitch?.before
  const next = nextPlay?.pitch?.before
  if (!before?.score || !next?.score || !change || play.pitch.lineScore?.final || !(rate > 0 && rate <= 2)) return []
  const half = before.inning * 2 - Number(before.top)
  const tight = Math.abs(before.score[0] - before.score[1]) <= 2
  const close = before.inning >= 7 && tight
  const runners = state => state.bases?.filter(id => id != null).length ?? 0
  const scored = next.score.some((runs, i) => runs > before.score[i])
  const slot = (nextPlay.batter & 127) || 1
  const game = Number(gameSeed) >>> 0
  const key = game + half * 3 + slot + (play.index ?? 0)
  const answer = organ[key % organ.length]
  // Feature the country-pop track in one home slot per game. Everyone
  // keeps the same entrance when the order comes around again.
  const signature = slot - 1 === game % entrances.length ? 'countryPop' : entrances[(slot - 1) % entrances.length]
  const cues = []
  const end = change.duration - .55 * rate
  function add(kind, delay, until, ...choices) {
    const at = play.duration + delay
    for (const track of choices) {
      const [offset, ms] = musicBank[track]
      for (const start of [0, ...(starts[track] ?? [])]) {
        const seconds = ms / 1000 - start
        const length = rate * seconds
        if (delay + length <= until + 1e-9) {
          cues.push({ kind, track, at, length, offset: offset / 1000 + start, seconds })
          return delay + length
        }
      }
    }
  }

  if (change.pitchers && before.top) {
    // Give a visiting rally some air before the new home pitcher comes in.
    if (!scored && !(close && runners(before)))
      add('pitcher', change.pitchers.relief?.depart ?? 6, end, 'bullpen', 'stomp')
  } else if (change.walkUp) {
    if (play.pitch.hitBatter || play.pitch.call === 'HitByPitch') return []
    let delay = Math.max(1.35 * rate, change.walkUp.depart ?? 0)
    if (next.top) {
      // A strikeout with the tying run stranded is a big home moment.
      // Stay quiet on a visiting score, advance or new runner, even
      // if the play also recorded an out.
      const advanced = next.bases?.some((id, base) => id != null && before.bases?.[base] !== id)
      const bigOut = next.outs === 2 || (tight && (runners(before) || play.pitch.call?.endsWith('Strike')))
      if (!scored && !advanced && next.outs > before.outs &&
          (bigOut || (game + before.inning) % 3 !== 0)) {
        // Save the Can-Can for one two-out opportunity per game.
        const out = next.outs === 2 ? ['hop', 'jab', 'run', 'swell'][key % 4] : answer
        const galop = next.outs === 2 && before.inning === 2 + game % 4
        add('organ', Math.max(delay, (close ? 3.4 : 1.8) * rate), end, galop ? 'galop' : out, answer)
      }
    } else {
      if (scored) delay = Math.max(3.7 * rate, delay)
      const homeScored = next.score[1] > before.score[1] && Math.abs(next.score[0] - next.score[1]) <= 2
      if (!change.pitchers && (homeScored || (!scored && runners(next) && next.outs === before.outs))) {
        // Reserve the transition and the shortest cut of this hitter's
        // song, with at least five seconds for the introduction.
        const finish = add('rally', delay, end - Math.max(5, shortest(signature) + .28) * rate,
          key % 2 ? 'climb' : 'bounce', answer, 'slide')
        if (finish) delay = finish + .28 * rate
      }
      add('walkUp', delay, end, signature)
    }
  } else if (!change.pitchers) {
    // Every change of sides has music. Give the crowd a little longer
    // after a run or a close escape. Both park notices play at real speed.
    const stretch = half === 13
    const pause = stretch ? (close ? 2.5 : 1.8) : (scored || close || runners(before) ? 4.55 : 2.7)
    const afterNotice = noticeIndex(play.pitch) < 0 ? 0 : noticeDelay + (fieldBank.pa[1] / 1000 + .45) * rate
    // Reserve at least the closing phrase at double speed.
    // In a tight window shorten the pause, then the home entrance.
    const minimum = shortest(stretch ? 'stretch' : 'skip') * rate
    const delay = Math.max(afterNotice, 1.35 * rate, Math.min(pause * rate, end - minimum))
    const gap = .45 * rate
    const room = Math.max(6.1, musicBank[signature][1] / 1000 + .59) * rate
    const entrance = Math.max(change.walkUpAt ?? 0, change.duration - room, delay + minimum + gap)
    const leadoff = !next.top && change.walkUpAt != null &&
      entrance + Math.max(4.6, shortest(signature)) * rate <= end
    const until = leadoff ? entrance - gap : end
    if (stretch) {
      add('change', delay, until, 'stretch')
    } else {
      // The stretch is the only break outside the rotation.
      const pick = (game + half - Number(half > 13)) % intermissions.length
      const song = intermissions[pick] === 'roll' && game % 2 === 0 ? 'boardwalk' : intermissions[pick]
      add('change', delay, until, song, 'shuffle', answer, 'skip')
    }
    if (leadoff) add('walkUp', entrance, end, signature)
  }
  return cues
}

// The main song remains individually accessible for playback checks. On
// a side change it is the intermission, independent of a leadoff entrance.
export function musicCue(play, nextPlay, change, gameSeed, rate = 1) {
  const [first] = musicCues(play, nextPlay, change, gameSeed, rate)
  if (!change?.walkUp && first?.kind === 'walkUp') return null
  return first ?? null
}

// Decode to a single mono buffer at its native rate (about 40 MB). The
// original takes keep their pitch and tempo at every replay speed.
async function loadMusic() {
  if (!window.OfflineAudioContext) return null
  try {
    const response = await fetch(new URL('./audio/music.mp3', import.meta.url))
    if (!response.ok) return null
    const decoder = new window.OfflineAudioContext(1, 1, 24000)
    return await decoder.decodeAudioData(await response.arrayBuffer())
  } catch { return null } // Losing music must not silence the field.
}

export function stadiumMusic(volume) {
  let recording, plan, speed, cues, playing, previous, playEnd, finish, prompt
  const ready = loadMusic().then(buffer => { recording = buffer })
  function stop() {
    if (!playing) return
    const { context, source, level } = playing
    playing = null
    if (context.state === 'closed') return
    const now = context.currentTime
    level.setTargetAtTime(0, now, .005)
    source.stop(now + .035)
  }
  function select(play, nextPlay, change, seed, opening) {
    stop()
    // Keep this short answer separate from the post-play queue. A speed
    // change must end it immediately and leave the next entrance intact.
    const lead = !opening && crowdLead(play)
    prompt = null
    if (lead?.kind === 'organ') {
      // Step the selection forward each turn through the section rhythm.
      const key = (Number(seed) >>> 0) + play.index + Math.floor(play.index / 15)
      const track = organ[key % organ.length]
      const [ms, duration] = musicBank[track]
      prompt = { at: lead.at, offset: ms / 1000, length: duration / 1000 }
    }
    plan = (change || prompt) && (rate => musicCues(play, nextPlay, change, seed, rate))
    playEnd = play.duration
    finish = playEnd + (change?.duration ?? 0)
    speed = cues = previous = null
  }
  function update(context, master, skip, elapsed, rate, duck = 1) {
    if (!plan) return false
    const from = previous
    previous = elapsed
    // Seeking picks the original notes at the destination. A pause at
    // the same moment keeps the position in the song we were hearing.
    if (elapsed < from || (skip && elapsed !== from && rate <= 2)) speed = cues = null
    if (skip || !(rate > 0 && rate <= 2)) {
      stop()
      return false
    }
    if (playing && playing.context !== context) stop()
    if (rate !== speed) {
      const started = cues?.findLast(c => c.at <= from)
      cues = plan(rate)
      if (started) {
        // The source plays at natural tempo. Keep its position, including
        // a song that has finished. Only a later walk-up can still follow.
        const walk = started.kind !== 'walkUp' && cues.find(c => c.kind === 'walkUp')
        const scale = rate / speed
        started.at = from + (started.at - from) * scale
        const until = walk ? walk.at : finish - .55 * rate
        started.length *= scale
        if (started.at + started.length > until) {
          // Enforce a shortened break on the audio clock too, even if
          // the next animation frame is late.
          started.length = until - started.at
          if (playing && until > elapsed) {
            const cutoff = context.currentTime + (until - elapsed) / rate
            playing.level.setTargetAtTime(0, Math.max(context.currentTime, cutoff - .035), .005)
            playing.source.stop(cutoff)
          }
        }
        cues = walk ? [started, walk] : [started]
      }
      speed = rate
    }
    // Book the pre-pitch organ and the stretch on the audio clock. A
    // slow frame at the downbeat would otherwise lose the grace notes.
    const cue = rate === 1 && prompt && elapsed < prompt.at + prompt.length
      ? prompt : cues.find(c => elapsed >= (c.track === 'stretch' ? playEnd : c.at) &&
        elapsed < c.at + c.length)
    // The audio clock can lag the frame clock. Let the organ release in
    // the gap, never across a walk-up, a seek or the next pitch.
    if (!cue && playing?.cue.track === 'stretch' && cues.includes(playing.cue) &&
        context.currentTime < playing.endsAt && elapsed < finish - .55 * rate) return true
    if (playing && playing.cue !== cue) stop()
    if (!cue || !recording) {
      stop()
      return false
    }
    // Joining halfway through a break (resume, seek, late download) starts
    // at the corresponding note. Never catch up over the next pitch.
    if (!playing) {
      const age = Math.max(0, elapsed - cue.at) / rate
      const remaining = cue.length / rate - age
      if (remaining < .2) return false
      const source = context.createBufferSource()
      source.buffer = recording
      const gain = context.createGain()
      gain.gain.value = 0
      source.connect(gain).connect(master)
      const when = cue.at > elapsed ? context.currentTime + (cue.at - elapsed) / rate : 0
      source.start(when, cue.offset + age, remaining)
      playing = { context, source, level: gain.gain, cue, endsAt: (when || context.currentTime) + remaining }
    }
    if (elapsed < cue.at + cue.length - .035 * rate)
      playing.level.setTargetAtTime(Number(volume.value) * .42 * duck, context.currentTime, .016)
    // Hold the vendor during this slot even when only the music is muted.
    return true
  }
  return { ready, select, update, stop }
}
