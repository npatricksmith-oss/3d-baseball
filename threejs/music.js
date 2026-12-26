// One mono recording, decoded once at 24 kHz. Start and length in ms, with
// 100 ms of silence between pieces. The PA reflections are in each recording.
export const musicBank = {
  skip: [0, 2740],
  answer: [2840, 2860],
  flutter: [5800, 2740],
  slide: [8640, 2600],
  sweep: [11340, 2820],
  bounce: [14260, 4200],
  climb: [18560, 5270],
  steps: [23930, 6770],
  stomp: [30800, 5190],
  brass: [36090, 4450],
  guitar: [40640, 6770],
  funk: [47510, 6920],
  dance: [54530, 4370],
  relay: [59000, 15720],
  rock: [74820, 14800],
  latin: [89720, 15620],
  bullpen: [105440, 14870],
  roll: [120410, 9420],
  stretch: [129930, 13880],
  garage: [143910, 15190],
  pop: [159200, 15700],
  hipHop: [175000, 15600],
  reggaeton: [190700, 15650],
}

const organ = ['skip', 'answer', 'flutter', 'slide', 'sweep']
const entrances = ['steps', 'stomp', 'brass', 'guitar', 'funk', 'dance', 'slide', 'skip', 'flutter']
const intermissions = [
  'reggaeton', 'roll', 'garage', 'relay', 'latin', 'hipHop', 'rock', 'pop', 'bullpen',
]

// The same batter gets his own walk-up, even after a jump. The organist
// varies responses by the half and the batter's position in the order.
export function musicCue(play, nextPlay, change, gameSeed, rate = 1) {
  const before = play.pitch?.before
  const next = nextPlay?.pitch?.before
  if (!before?.score || !next?.score || !change || play.pitch.lineScore?.final || !(rate > 0 && rate <= 2)) return null
  const half = before.inning * 2 - Number(before.top)
  const close = before.inning >= 7 && Math.abs(before.score[0] - before.score[1]) <= 2
  const runners = state => state.bases?.filter(id => id != null).length ?? 0
  const scored = next.score.some((runs, i) => runs > before.score[i])
  const slot = (nextPlay.batter & 127) || 1
  const game = Number(gameSeed) >>> 0
  const key = game + half * 3 + slot
  const answer = organ[(key + (play.index ?? 0)) % organ.length]
  // The cue must fit in real time at this speed. Leave room at both ends
  // for the call, the settling crowd and the next pitcher getting set.
  function fit(kind, delay, ...choices) {
    const at = play.duration + delay
    for (const track of choices) {
      const [offset, ms] = musicBank[track]
      const length = rate * ms / 1000
      if (delay + length + .55 * rate <= change.duration)
        return { kind, track, at, length, offset: offset / 1000, seconds: ms / 1000 }
    }
    return null
  }
  if (change.pitchers) {
    const entrance = change.pitchers.relief?.depart ?? 6
    if (before.top) {
      // Give a visiting rally some air before the new home pitcher comes in.
      if (scored || close && runners(before)) return null
      return fit('pitcher', entrance, 'bullpen', 'stomp')
    }
    // No entrance theme for a visiting pitcher. The organ picks up again
    // when the home batter heads for the plate.
    if (!change.walkUp || close || scored) return null
    return fit('organ', change.walkUp.depart, answer)
  }
  if (change.walkUp) {
    if (scored || play.pitch.hitBatter || play.pitch.call === 'HitByPitch') return null
    const delay = Math.max(1.35 * rate, change.walkUp.depart ?? 0)
    // At visiting at-bats the response is to a home out, never a
    // visiting hit. Let the crowd carry the late, high-pressure outs.
    if (before.top) {
      if (before.outs !== 0 || next.outs !== 1 || close) return null
      return fit('organ', delay, organ[(game + before.inning) % organ.length])
    }
    const occupied = runners(next)
    if (occupied === 3 || (close && occupied >= 2)) return null
    if (occupied && next.outs === before.outs)
      return fit('rally', Math.max(delay, 2.4 * rate), ['bounce', 'climb', answer][key % 3], answer)
    if (key % 4 === 0) return null
    return fit('walkUp', delay, entrances[(slot - 1) % entrances.length], answer)
  }
  // Leave the announcer the whole break. Favor the sounds of the crowd
  // after a late escape, and leave some ordinary innings to the fans.
  if (play.pitch.lineScore && (half === 1 || half === 8)) return null
  if (scored && before.top) return null
  if (half === 13) return fit('change', (close ? 8 : 3.5) * rate, 'stretch', 'roll', 'climb')
  if (close && runners(before)) return null
  if (half % 4 === 0) return null
  // Count past the fixed quiet breaks and seventh-inning stretch without
  // using up a song. Derive the slot from the inning so seeking, skipping
  // or replaying a break always gets the same music.
  const slotNumber = half - Math.floor(half / 4) - Number(half > 13)
  const pick = (game + slotNumber) % intermissions.length
  const delay = (close || runners(before) ? 5 : 2.8) * rate
  return fit('change', delay, intermissions[pick], 'roll', answer)
}

// Decode to a single mono buffer at its native rate (about 20 MB). The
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
  let recording, plan, speed, cue, playing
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
  function select(play, nextPlay, change, seed) {
    stop()
    plan = change && (rate => musicCue(play, nextPlay, change, seed, rate))
    speed = cue = null
  }
  function update(context, master, skip, elapsed, rate) {
    if (!plan) return false
    if (playing && playing.context !== context) stop()
    if (rate !== speed) {
      stop()
      speed = rate
      cue = plan(rate)
    }
    if (skip || !cue || !recording || elapsed < cue.at || elapsed >= cue.at + cue.length) {
      stop()
      return false
    }
    // Joining halfway through a break (resume, seek, late download) starts
    // at the corresponding note. Never catch up over the next pitch.
    if (!playing) {
      const age = (elapsed - cue.at) / rate
      if (cue.seconds - age < .2) return false
      const source = context.createBufferSource()
      source.buffer = recording
      const gain = context.createGain()
      gain.gain.value = 0
      source.connect(gain).connect(master)
      source.start(0, cue.offset + age, cue.seconds - age)
      playing = { context, source, level: gain.gain }
    }
    playing.level.setTargetAtTime(Number(volume.value) * .42, context.currentTime, .016)
    // Hold the vendor during this slot even when only the music is muted.
    return true
  }
  return { ready, select, update, stop }
}
