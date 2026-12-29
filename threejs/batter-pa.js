import { calls } from './batter-bank.js'
import { givenNames, familyNames } from './roster-bank.js'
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

// The scoreboard and the walk-up song use the same 1–9 order within
// each team. Use the replay history so seeking back gives the same call.
export function firstTrip(plays, index) {
  const play = plays[index]
  if (!play) return false
  for (let i = index - 1; i >= 0; i--) {
    if (play.batter === plays[i].batter && play.pitch?.before?.top === plays[i].pitch?.before?.top) return false
  }
  return true
}

// Keep a whole performance when available. Otherwise require an exact
// given name AND surname, in that order, from the announcer's recordings.
function namePair(name) {
  if (typeof name !== 'string' || Object.hasOwn(calls, name)) return null
  const words = name.split(' ')
  if (words.length !== 2 || !Object.hasOwn(givenNames, words[0]) || !Object.hasOwn(familyNames, words[1])) return null
  return [givenNames[words[0]], familyNames[words[1]]]
}

function introduction(play, pinch, first, entrance, preferred, until, rate, earliest = preferred) {
  const before = play.pitch?.before
  if (!before || !(rate > 0 && rate <= 2)) return null
  const slot = play.batter & 127
  const order = slot >= 1 && slot <= 9 ? 'order' + slot : null
  const name = play.pitch.batter
  const pair = namePair(name)
  const known = !!pair || typeof name === 'string' && name.includes(' ') && Object.hasOwn(calls, name)
  const take = key => pair && key === name ? [0, pair[0][1] + pair[1][1]] : calls[key]
  if (!known && !order) return null
  // Give the lineup on its first trip through. Rotate three readings of
  // “Now batting” on later trips, occasionally reminding fans of the slot.
  const key = ((play.index ?? 0) + (before.inning ?? 1) + slot) >>> 0
  const useOrder = order && (first || key % 3 === 0)
  const tag = pinch ? 'pinch' : useOrder ? order : 'now' + (1 + Math.floor(key / 3) % 3)
  const options = known ? [[tag, name], [name]] : [[order]]
  const close = before.inning >= 7 && Math.abs(before.score?.[0] - before.score?.[1]) <= 2
  const pressure = (close ? .25 : 0) + (before.bases?.slice(1).some(id => id != null) ? .18 : 0)
  for (const keys of options) {
    // Leave as much of the organ clear as possible. Move the full call
    // earlier in the walk before resorting to just the name.
    const seconds = keys.reduce((sum, key) => sum + take(key)[1] / 1000, 0) + .12 * (keys.length - 1)
    const at = Math.min(preferred, until - seconds * rate)
    if (at < earliest) continue
    let end = at
    const parts = keys.map(key => {
      const [from, ms] = take(key)
      const start = end
      end += ms / 1000 * rate
      const part = { key, at: start, end, offset: from / 1000 }
      if (pair && key === name) part.pair = pair
      end += .12 * rate
      return part
    })
    end = parts.at(-1).end
    return { parts, at, end, entrance: Math.min(entrance, at),
      visiting: before.top === true, support: before.top ? 0 : 1 + pressure }
  }
  return null
}

export function batterIntro(play, next, change, seed, rate = 1, substitute = false, first = false) {
  if (!(change?.walkUp || change?.walkUpAt != null) || !batterChanged(play, next) || play.pitch?.lineScore?.final) return null
  const cues = musicCues(play, next, change, seed, rate)
  const song = cues.find(c => c.kind === 'walkUp')
  const organ = cues.find(c => c.kind === 'organ')
  const leadoff = !change.walkUp
  const pinch = substitute || !leadoff && play.batter === next.batter
  const finish = play.duration + change.duration
  const depart = play.duration + (change.walkUp?.depart ?? change.walkUpAt ?? 0)
  // At the turn of an inning allow the score and public notices to finish.
  // On defense give the organ a reply before naming the visiting hitter.
  const entrance = song?.at ?? Math.max(depart, play.duration + 1.45 * rate,
    leadoff ? finish - 6.5 * rate : 0, organ ? organ.at + organ.length : 0)
  const until = finish - .60 * rate
  const preferred = entrance + (song ? .94 : .27) * rate
  // When the hitter has already started walking, keep the full .9 s
  // after play without charging the entrance delay a second time.
  const earliest = leadoff ? preferred : Math.max(play.duration + .9 * rate,
    Math.max(depart, organ?.at ?? song?.at ?? 0) + .14 * rate)
  return introduction(next, pinch, first, entrance, preferred, until, rate, earliest)
}

// The first batter, old recordings without walk-ups and a last-second
// pinch hitter can all be at the plate already when playback starts.
export function openingIntro(play, opening, rate) {
  if (!opening) return null
  return introduction(play, opening.substitute, opening.first, opening.at,
    opening.at + .14 * rate, -.65 * rate, rate)
}

// Join at most one player's two trimmed takes on demand. A single source
// keeps the surname on time even when a frame is late between the words.
function joinName(context, bank, pair) {
  const samples = bank.getChannelData(0)
  const perMs = bank.sampleRate / 1000
  const [[start, first], [last, second]] = pair
  const clip = context.createBuffer(1, (first + second) * perMs, bank.sampleRate)
  const channel = clip.getChannelData(0)
  channel.set(samples.subarray(start * perMs, (start + first) * perMs))
  channel.set(samples.subarray(last * perMs, (last + second) * perMs), first * perMs)
  return clip
}

async function loadBank(url) {
  if (!window.OfflineAudioContext) return null
  try {
    const response = await fetch(url)
    if (response.ok) return await new window.OfflineAudioContext(1, 1, 16000).decodeAudioData(await response.arrayBuffer())
  } catch { /* The field, crowd and music still work without the PA. */ }
  return null
}

async function loadCalls() {
  const [original, names, visitingCalls, visitingNames] = await Promise.all([
    loadBank(new URL('./audio/introductions.mp3', import.meta.url)),
    loadBank(new URL('./audio/roster-names.mp3', import.meta.url)),
    loadBank(new URL('./audio/visiting-introductions.mp3', import.meta.url)),
    loadBank(new URL('./audio/visiting-roster-names.mp3', import.meta.url)),
  ])
  // The visiting takes use exactly the original offsets. Fall back for
  // the entire introduction so a missing file can't change voices halfway.
  const home = { original, names }
  const visiting = visitingCalls && visitingNames ? { original: visitingCalls, names: visitingNames } : home
  return { home, visiting }
}

function duckAt(call, elapsed, rate) {
  return .32 + .68 * Math.min(1, Math.max(0, (call.at - elapsed) / (.24 * rate), (elapsed - call.end) / (.45 * rate)))
}

export function stadiumIntroductions() {
  let banks, plan, speed, intro, previous, finish, output, duckGain
  const scheduled = new Map()
  let onLoad
  const ready = loadCalls().then(loaded => {
    banks = loaded
    onLoad?.()
    onLoad = null
  })

  function cancel(part) {
    const voice = scheduled.get(part)
    if (!voice) return
    scheduled.delete(part)
    if (output.state === 'closed') return
    const now = output.currentTime
    voice.gain.setTargetAtTime(0, now, .005)
    voice.source.stop(voice.when > now ? now : now + .03)
  }
  function stop() {
    for (const part of scheduled.keys()) cancel(part)
    if (duckGain && output.state !== 'closed') {
      duckGain.cancelScheduledValues(output.currentTime)
      duckGain.setValueAtTime(1, output.currentTime)
    }
    output = duckGain = onLoad = null
  }

  // Book both takes against the same audio time, even if the next draw
  // will be after the order and halfway through the name. Only joining a
  // call in progress (e.g. a seek or resume) uses a partial recording.
  function schedule(context, pa, elapsed, rate, musicGain) {
    output = context
    duckGain = musicGain
    const now = context.currentTime
    const time = at => now + Math.max(0, at - elapsed) / rate
    if (duckGain) {
      duckGain.cancelScheduledValues(now)
      duckGain.setValueAtTime(1, now)
    }
    for (const call of intro) {
      if (!call || call.end + .45 * rate <= elapsed) continue
      const recording = call.visiting ? banks.visiting : banks.home
      if (!recording.original) continue
      for (const part of call.parts) {
        if (scheduled.has(part) || part.end <= Math.max(elapsed, part.at) || part.pair && !recording.names) continue
        const source = context.createBufferSource()
        source.buffer = part.pair ? joinName(context, recording.names, part.pair) : recording.original
        const level = context.createGain()
        level.gain.value = part === call.parts[0] && call.parts.length > 1 ? .47 : .42
        source.connect(level).connect(pa)
        const when = time(part.at)
        const age = Math.max(0, elapsed - part.at) / rate
        source.start(when, part.offset + age, (part.end - part.at) / rate - age)
        scheduled.set(part, { source, gain: level.gain, when })
      }
      // Use a separate gain so neither the slider nor a slow frame can
      // overwrite the dip under the words or the release through the echo.
      if (duckGain) {
        duckGain.setValueAtTime(duckAt(call, elapsed, rate), time(call.at - .24 * rate))
        if (call.end > elapsed) {
          duckGain.linearRampToValueAtTime(.32, time(call.at))
          duckGain.setValueAtTime(.32, time(call.end))
        }
        duckGain.linearRampToValueAtTime(1, time(call.end + .45 * rate))
      }
    }
  }
  function select(play, next, change, seed, { pinch, opening, first } = {}) {
    stop()
    speed = intro = previous = null
    finish = play.duration + (change?.duration ?? 0)
    plan = rate => [openingIntro(play, opening, rate), batterIntro(play, next, change, seed, rate, pinch, first)]
  }
  function update(context, pa, skip, elapsed, rate, levels, attendance, musicGain) {
    const from = previous
    previous = elapsed
    if (output && output !== context) stop()
    if (elapsed < from || (skip && elapsed !== from && rate <= 2)) {
      stop()
      speed = intro = null
    }
    if (skip || !plan || !(rate > 0 && rate <= 2)) {
      stop()
      return 1
    }
    const changed = speed !== rate
    if (changed) {
      const fresh = plan(rate)
      // The opening hitter and the next one have separate introductions.
      // Re-plan only an unspoken call. Move the timing of the current
      // words and their crowd response together, keeping the source live.
      const move = at => from + (at - from) * rate / speed
      intro?.forEach((call, i) => {
        if (!call) return
        if (call.at > from) {
          call.parts.forEach(cancel)
          return
        }
        const until = i === 0 ? -.65 * rate : finish - .60 * rate
        call.entrance = move(call.entrance)
        call.at = move(call.at)
        call.end = Math.min(until, move(call.end))
        for (const part of call.parts) {
          part.at = move(part.at)
          part.end = move(part.end)
          if (part.end > until) {
            part.end = until
            const active = scheduled.get(part)
            if (part.at >= until || until <= elapsed) cancel(part)
            else if (active) {
              const cutoff = context.currentTime + (until - elapsed) / rate
              active.gain.setTargetAtTime(0, Math.max(context.currentTime, cutoff - .03), .005)
              active.source.stop(cutoff)
            }
          }
        }
        fresh[i] = call
      })
      speed = rate
      intro = fresh
    }
    if (!banks && (!onLoad || changed)) {
      // The recordings can finish decoding between Play and the first
      // slow draw. Book them immediately, unless playback was interrupted.
      const start = context.currentTime
      onLoad = () => {
        if (context.state === 'closed') return
        const at = elapsed + (context.currentTime - start) * rate
        schedule(context, pa, at, rate, musicGain)
      }
    } else if (banks && (!output || changed)) schedule(context, pa, elapsed, rate, musicGain)
    const call = intro.find(c => c && elapsed >= c.entrance && elapsed < c.end + 2.4 * rate)
    const part = call?.parts.find(p => elapsed >= p.at && elapsed < p.end)
    if (!call) return 1
    if (levels && call.support) {
      // Hands as the music starts, voices as the announcer lands the name.
      const swell = (at, span) => {
        const phase = (elapsed - at) / (span * rate)
        return phase <= 0 || phase >= 1 ? 0 : Math.sin(Math.PI * phase)
      }
      const walk = swell(call.entrance, 1.38), response = swell(call.end - .38 * rate, 2.72)
      // A replacement already at the plate may only have the windup.
      // Let the seats settle again before the pitch reaches the catcher.
      const settle = call.end < 0 ? Math.min(1, Math.max(0, -elapsed / (.55 * rate))) : 1
      const size = attendance * call.support * settle
      levels.applause = Math.max(levels.applause, size * (.215 * walk + .27 * response))
      levels.cheer = Math.max(levels.cheer, size * (.11 * walk + .31 * response))
    }
    // Use the incoming batter's half of the inning, including after a
    // change of sides. The managed club and replay speed are irrelevant.
    const recording = call.visiting ? banks?.visiting : banks?.home
    if (!recording?.original || (part?.pair && !recording.names)) return 1
    return duckAt(call, elapsed, rate)
  }
  return { ready, select, update, stop }
}
