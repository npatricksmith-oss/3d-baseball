import { calls } from './batter-bank.js'
import { musicCues } from './music.js'

const hitter = play => play?.actors?.find(a => !a.fielding && a.id === play.batter)

// A manager can send in a different player without changing the lineup
// slot, the count or even the pitch index. Older recordings only have names.
export function batterChanged(prev, next) {
  if (!prev || !next) return false
  const a = hitter(prev)?.playerId, b = hitter(next)?.playerId
  if (a != null && b != null) return a !== b
  return prev.batter !== next.batter || prev.pitch?.batter !== next.pitch?.batter
}

// A new face in a familiar batting slot is only a pinch hitter if he
// hasn't already been in the game on defense or as a runner.
export function entersToHit(plays, index) {
  const next = plays[index]
  const id = hitter(next)?.playerId
  if (id == null || !batterChanged(plays[index - 1], next)) return false
  for (let i = index - 1; i >= 0; i--) {
    const play = plays[i]
    if (play.actors.some(a => a.playerId === id)) return false
    if (play.batter === next.batter && play.pitch?.before?.top === next.pitch?.before?.top) return true
  }
  return false
}

function introduction(play, tag, entrance, at, until, rate) {
  const before = play.pitch?.before
  if (!before || !(rate > 0 && rate <= 2)) return null
  const number = hitter(play)?.number
  const name = play.pitch.batter
  // Never guess the name of a player from his slot or from another roster.
  const known = typeof name === 'string' && name.includes(' ') && Object.hasOwn(calls, name)
  const jersey = Number.isInteger(number) && number >= 0 && number <= 99
  if (!known && !jersey) return null
  const who = known ? name : String(number)
  const options = [[tag, who], [who]]
  if (known && jersey) options.unshift([tag, String(number), who])
  const close = before.inning >= 7 && Math.abs(before.score?.[0] - before.score?.[1]) <= 2
  const pressure = (close ? .25 : 0) + (before.bases?.slice(1).some(id => id != null) ? .18 : 0)
  for (const keys of options) {
    let end = at
    const parts = keys.map(key => {
      const [from, ms] = calls[key]
      const start = end
      end += ms / 1000 * rate
      const part = { key, at: start, end, offset: from / 1000 }
      end += .12 * rate
      return part
    })
    end = parts.at(-1).end
    if (end <= until) return { parts, at, end, entrance, support: before.top ? 0 : 1 + pressure }
  }
  return null
}

export function batterIntro(play, next, change, seed, rate = 1, substitute = false) {
  if (!(change?.walkUp || change?.walkUpAt != null) || !batterChanged(play, next) || play.pitch?.lineScore?.final) return null
  const cues = musicCues(play, next, change, seed, rate)
  const song = cues.find(c => c.kind === 'walkUp')
  const organ = cues.find(c => c.kind === 'organ')
  const leadoff = !change.walkUp
  const pinch = substitute || !leadoff && play.batter === next.batter
  const key = ((Number(seed) || 0) + (next.index ?? 0)) >>> 0
  const tags = ['up', 'batting', 'plate', 'batting2', 'next', 'sub', 'up2', 'batting3']
  const tag = pinch ? 'pinch' : leadoff ? ['leadoff', 'inning'][key % 2] : tags[key % tags.length]
  const finish = play.duration + change.duration
  const depart = play.duration + (change.walkUp?.depart ?? change.walkUpAt ?? 0)
  // At the turn of an inning allow the score and public notices to finish.
  // On defense give the organ a reply before naming the visiting hitter.
  const entrance = song?.at ?? Math.max(depart, play.duration + 1.45 * rate,
    leadoff ? finish - 6.5 * rate : 0, organ ? organ.at + organ.length : 0)
  const until = finish - .55 * rate
  const regular = introduction(next, tag, entrance, entrance + (song ? .94 : .27) * rate, until, rate)
  if (regular || leadoff) return regular
  // If a short walk leaves no space after the organ, say the name over
  // its last phrase. Shorten the words, never speed up the recording.
  const brief = Math.max(depart, play.duration + .9 * rate, organ?.at ?? 0)
  return introduction(next, tag, brief, brief + .14 * rate, until, rate)
}

// The first batter, old recordings without walk-ups and a last-second
// pinch hitter can all be at the plate already when playback starts.
export function openingIntro(play, opening, rate) {
  if (!opening) return null
  return introduction(play, opening.substitute ? 'pinch' : 'up', opening.at,
    opening.at + .14 * rate, -.65 * rate, rate)
}

async function loadCalls() {
  if (!window.OfflineAudioContext) return null
  try {
    const response = await fetch(new URL('./audio/introductions.mp3', import.meta.url))
    if (response.ok) return await new window.OfflineAudioContext(1, 1, 16000).decodeAudioData(await response.arrayBuffer())
  } catch { /* The field, crowd and music still work without the PA. */ }
  return null
}

export function stadiumIntroductions() {
  let recording, plan, speed, intro, active
  const ready = loadCalls().then(buffer => { recording = buffer })
  function stop() {
    if (!active) return
    const { context, source, gain } = active
    active = null
    if (context.state === 'closed') return
    gain.setTargetAtTime(0, context.currentTime, .005)
    source.stop(context.currentTime + .03)
  }
  function select(play, next, change, seed, substitute, opening) {
    stop()
    speed = null
    plan = rate => [openingIntro(play, opening, rate), batterIntro(play, next, change, seed, rate, substitute)].filter(Boolean)
  }
  function update(context, master, skip, elapsed, rate, levels, attendance) {
    if (skip || !plan) {
      stop()
      return 1
    }
    if (speed !== rate) {
      speed = rate
      intro = plan(rate)
    }
    const call = intro.find(c => elapsed >= c.entrance && elapsed < c.end + 2.4 * rate)
    const part = call?.parts.find(p => elapsed >= p.at && elapsed < p.end)
    if (active && (active.part !== part || active.context !== context)) stop()
    if (!call) return 1
    if (levels && call.support) {
      // Hands as the music starts, voices as the announcer lands the name.
      const swell = (at, span) => {
        const phase = (elapsed - at) / (span * rate)
        return phase <= 0 || phase >= 1 ? 0 : Math.sin(Math.PI * phase)
      }
      const walk = swell(call.entrance, 1.65), response = swell(call.end - .38 * rate, 2.72)
      // A replacement already at the plate may only have the windup.
      // Let the seats settle again before the pitch reaches the catcher.
      const settle = call.end < 0 ? Math.min(1, Math.max(0, -elapsed / (.55 * rate))) : 1
      const size = attendance * call.support * settle
      levels.applause = Math.max(levels.applause, size * (.24 * walk + .27 * response))
      levels.cheer = Math.max(levels.cheer, size * (.14 * walk + .31 * response))
    }
    if (!recording) return 1
    if (part && !active) {
      const source = context.createBufferSource()
      source.buffer = recording
      const level = context.createGain()
      level.gain.value = .34
      source.connect(level).connect(master)
      const echo = context.createDelay(), far = context.createGain()
      echo.delayTime.value = .108
      far.gain.value = .32
      level.connect(echo).connect(far).connect(master)
      source.start(0, part.offset + (elapsed - part.at) / rate, (part.end - elapsed) / rate)
      active = { part, context, source, gain: level.gain }
    }
    // Ease the song back up through the echo.
    return .52 + .48 * Math.min(1, Math.max(0, (call.at - elapsed) / (.24 * rate), (elapsed - call.end) / (.45 * rate)))
  }
  return { ready, select, update, stop }
}
