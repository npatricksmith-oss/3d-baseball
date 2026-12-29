import { paSystem } from './pa-system.js'
import { stadiumIntroductions } from './batter-pa.js'
import { stadiumMusic } from './music.js'
import { loadBanks } from './sound-bank.js'
import { ease } from './axes.js'
import { listenTo, fieldMixer, standEffect } from './stands-sound.js'
import { impacts, isVoice, playEffect, readKit, resolveVoice, voiceCues } from './impacts.js'

// A stereo murmur with independent bands for low voices, vowel resonance
// and applause. The loop contains no sampled voices or external audio.
export function crowdLoop(context) {
  const rate = context.sampleRate
  const buffer = context.createBuffer(2, 6 * rate, rate)
  let seed = 5341
  for (let channel = 0; channel < 2; channel++) {
    const out = buffer.getChannelData(channel)
    let low = 0, mid = 0, voice = 0, prior = 0
    for (let i = 0; i < out.length; i++) {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
      const noise = seed / 2147483648 - 1
      low += (noise - low) * (900 / rate)
      mid += (noise - mid) * (5200 / rate)
      const freq = 540 + 105 * Math.sin(i * 3.1 / rate + channel)
      const next = 1.97 * Math.cos(2*Math.PI * freq / rate) * voice - .970225 * prior + noise * .002
      prior = voice
      voice = next
      out[i] = (.52 * (mid - low) + .63 * voice + noise * .028) *
        Math.min(1, i / 240, (out.length - i - 1) / 240)
    }
  }
  return buffer
}

function hashSeed(gameSeed, playIndex) {
  let h = 2166136261
  for (const ch of String(gameSeed ?? 0)) h = Math.imul(h ^ ch.charCodeAt(0), 16777619)
  return (h ^ Math.imul(playIndex ?? 0, 16777619)) >>> 0
}

const CROWD_LAYERS = new Set(['crowd', 'stands', 'cheer', 'applause', 'roar'])

export function stadiumSound(button, slider, kitButton, files, musicVolume) {
  const introductions = musicVolume && stadiumIntroductions()
  const music = musicVolume && stadiumMusic(musicVolume)
  let context, master, musicBus, pa, field, scene, fallbackCrowd
  const layers = new Map()
  let pendingResume, retryAt = 0
  let muted = false
  let crowdVolume = 1, voicesEnabled = true
  const sources = new Set(), fallback = new Map()
  const section = new Map()
  const defaults = new Map()
  let local = new Map(), kit = defaults
  let cues = [], seed = 0, callSeed = 0, previous, nextIndex, nextSeed, end
  let aisleIn = 8, vendorIn = 48, lastTick, announcement
  const banks = loadBanks(bank => {
    for (const [kind, takes] of bank) defaults.set(kind, takes)
    mergeKit()
  })

  const ready = Promise.all([banks, music?.ready, introductions?.ready])

  function mergeKit() {
    kit = new Map([...defaults, ...local])
    // A local catch-all should still cover any call without a local
    // specific take (a generic ball or strike covers its variants).
    for (const kind of defaults.keys()) {
      const choices = resolveVoice(local, kind)
      if (choices) kit.set(kind, choices)
      // The plate umpire only occasionally explains which way it missed.
      else if (/^umpire\/ball_(high|low|inside|outside)$/.test(kind))
        kit.set(kind, [...defaults.get(kind), ...defaults.get('umpire/ball')])
    }
    if (context) installCrowd()
  }
  function stopSection() {
    for (const source of section.values()) {
      if (sources.delete(source)) source.stop()
    }
    section.clear()
  }
  function stopEffects() {
    for (const source of sources) source.stop()
    sources.clear()
    section.clear()
  }
  function needsResume() {
    return context.state === 'suspended' || context.state === 'interrupted'
  }
  function installCrowd() {
    for (const name of ['crowd', 'stands', 'cheer', 'applause', 'breeze', 'rain', 'roar']) {
      let buffer = kit.get(name)?.[0]
      if (!buffer && name === 'crowd') buffer = fallbackCrowd ??= crowdLoop(context)
      const old = layers.get(name)
      if (old && buffer === old.source.buffer) continue
      if (old) {
        old.gain.setTargetAtTime(0, context.currentTime, .025)
        old.source.stop(context.currentTime + .18)
        layers.delete(name)
      }
      if (!buffer) continue
      const source = context.createBufferSource()
      source.buffer = buffer
      source.loop = true
      const gain = context.createGain()
      gain.gain.value = 0
      gain.connect(master)
      source.connect(gain)
      source.start()
      layers.set(name, { source, gain: gain.gain })
    }
  }
  function enable() {
    if (!window.AudioContext) return
    // The browser may have interrupted or closed audio during a pause
    // (for example, while writing a play report). Keep the kit and cue clock.
    if (!context || context.state === 'closed') {
      sources.clear()
      section.clear()
      layers.clear()
      lastTick = undefined
      pendingResume = null
      context = new window.AudioContext()
      master = context.createGain()
      master.gain.value = 0
      if (context.createWaveShaper) {
        // Leave quiet details linear and round only the loudest transients
        // when a crack, call and roar overlap at full slider volume.
        const output = context.createWaveShaper()
        output.curve = Float32Array.from({ length: 2049 }, (_, i) => {
          const x = (i / 1024 - 1) * 1.9
          if (Math.abs(x) <= .66) return x
          return Math.sign(x) * (.66 + .28 * Math.tanh((Math.abs(x) - .66) / .28))
        })
        master.connect(output).connect(context.destination)
      } else master.connect(context.destination)
      field = fieldMixer(context, master)
      pa = paSystem(context, master)
      if (music) {
        musicBus = context.createGain()
        musicBus.connect(master)
      }
      installCrowd()
    }
    if (needsResume()) {
      // A new Play gesture can always try again, even if a previous request
      // is waiting for permission. Limit automatic retries to one per second.
      retryAt = performance.now() + 1000
      const request = context.resume()
      pendingResume = request
      request.catch(() => {}).finally(() => {
        if (pendingResume === request) pendingResume = null
      })
    }
  }
  function setMuted(next, { activate = false } = {}) {
    muted = Boolean(next)
    button.setAttribute('aria-pressed', String(muted))
    button.textContent = muted ? 'Unmute' : 'Mute'
    if (muted) {
      stopEffects()
      music?.stop()
      introductions?.stop()
    }
    if (muted && master) master.gain.setTargetAtTime(0, context.currentTime, .012)
    if (!muted && activate) enable()
  }
  button.onclick = () => setMuted(!muted, { activate: true })
  slider.oninput = enable
  if (musicVolume) musicVolume.oninput = enable
  kitButton.onclick = () => {
    enable()
    if (context) files.click()
  }
  files.onchange = async () => {
    if (!files.files.length) return
    kitButton.disabled = true
    kitButton.textContent = 'Loading…'
    local = await readKit(context, files.files)
    mergeKit()
    kitButton.textContent = local.size ? 'Kit (' + local.size + ')' : 'No takes'
    kitButton.disabled = false
    files.value = ''
  }
  function track(source) {
    if (!source) return
    if (sources.size >= 48) {
      const oldest = sources.values().next().value
      oldest.stop()
      sources.delete(oldest)
    }
    sources.add(source)
    source.onended = () => sources.delete(source)
  }

  // Count real seconds heard, independent of the speed of the replay.
  // Hold the vendor until the action dies down, usually between pitches.
  function nearby(time, elapsed, attendance, strength) {
    const dt = Math.min(.5, time - lastTick)
    if (!(dt > 0) || crowdVolume <= 0) return
    aisleIn -= dt
    vendorIn -= dt
    if (strength > .09 || attendance < .15) return
    const pan = seed & 1 ? .67 : -.67
    if (vendorIn <= 0 && attendance > .55 && scene.lull(elapsed)) {
      track(standEffect(context, master, kit, { kind: 'vendor', level: .13 * crowdVolume, pan }, seed))
      vendorIn = 117 + seed % 74
      aisleIn = Math.max(aisleIn, 5)
    } else if (aisleIn <= 0) {
      track(standEffect(context, master, kit, { kind: 'aisle', level: .095 * crowdVolume, pan }, seed))
      aisleIn = 16 + seed % 23
    }
  }
  function planMusic(play, nextPlay, change, gameSeed, introductionsForPlay) {
    music?.select(play, nextPlay, change, gameSeed, introductionsForPlay?.opening)
    introductions?.select(play, nextPlay, change, gameSeed, introductionsForPlay)
  }
  return {
    ready, enable, planMusic,
    select(play, info, park, nextPlay, gameSeed, change, options = {}) {
      planMusic(play, nextPlay, change, gameSeed, options)
      const sfx = impacts(play, info, park, nextPlay)
      scene = listenTo(play, info, park)
      // A mid-count substitution keeps the count. Let the new introduction
      // take the place of any chant that was due during this windup.
      const reactions = options.opening ? scene.reactions.filter(cue => !cue.coordinated) : scene.reactions
      cues = [...reactions, ...sfx, ...voiceCues(play, info, park, sfx)].sort((a, b) => a.at - b.at)
      // Only the viewer knows whether the player stepped ahead by hand.
      // A live game may not have had the next pitch when we set up this one.
      const follows = options.continuous && (nextIndex == null || play.index === nextIndex) &&
        gameSeed === nextSeed && previous >= end - .05
      if (!follows) stopEffects()
      else {
        stopSection()
        if (sources.has(announcement)) announcement.stop()
      }
      nextIndex = nextPlay?.index
      nextSeed = gameSeed
      end = play.duration
      seed = hashSeed(gameSeed, play.index)
      // Advance the plate umpire by one take per pitch so consecutive
      // strikes sound different even when both are called at the same time.
      callSeed = hashSeed(gameSeed, 0) + (play.index ?? 0)
      previous = undefined
    },
    update(playing, strength, attendance, elapsed, rate = 1, frameMs = 0) {
      const from = previous
      previous = elapsed
      if (!context) return
      // The browser can interrupt audio just after Play returns from a report.
      // Keep the cue clock moving without queuing effects on a frozen clock.
      const audible = playing && !muted
      if (audible && (context.state === 'closed' ||
        (needsResume() && !pendingResume && performance.now() >= retryAt))) enable()
      const time = context.currentTime
      if (rate !== 1 && section.size) stopSection()
      // A slow draw advances the replay by the same amount as its frame
      // clock. Only an unexplained jump should interrupt the band and PA.
      const step = elapsed - from
      const jumped = step > .5 && step > frameMs * rate / 1000 + .001
      const skip = !audible || needsResume() || step < 0 || jumped
      if (skip) stopEffects()
      else for (let i = 0; i < cues.length; i++) {
        const cue = cues[i]
        // Schedule the whole response on the audio clock, so a slow
        // draw between beats cannot drop or bunch the claps. Never
        // catch up old beats when joining in the middle of a windup.
        if (cue.coordinated) {
          if (rate !== 1 || crowdVolume <= 0 || section.has(cue) || cue.at <= from || elapsed - cue.at > .2) continue
          const when = time + Math.max(0, cue.at - elapsed)
          const source = standEffect(context, master, kit, { ...cue, level: cue.level * attendance * crowdVolume }, seed, when)
          if (source) {
            section.set(cue, source)
            track(source)
          }
          continue
        }
        if (!(cue.at > from && cue.at <= elapsed)) continue
        // Keep recent impacts on a slow frame, but never catch up a whole
        // backlog when a tab comes back from the background.
        if (step > .5 && elapsed - cue.at > .75 * rate) continue
        const voice = isVoice(cue.kind)
        if (voice && (!voicesEnabled || !resolveVoice(kit, cue.kind))) continue
        const plate = /^umpire\/(ball|strike)/.test(cue.kind)
        const key = plate ? callSeed :
          (seed ^ Math.imul(Math.round(cue.at * 1000), 2654435761) ^ Math.imul(i + 1, 2246822519)) >>> 0
        if (cue.kind === 'pa') {
          announcement = standEffect(context, pa, kit, cue, hashSeed(nextSeed, 0) + cue.message)
          track(announcement)
        } else if (cue.level != null) {
          if (crowdVolume > 0)
            track(standEffect(context, master, kit, { ...cue, level: cue.level * attendance * crowdVolume }, key))
        } else {
          const source = playEffect(context, field(scene.point(cue), cue.kind), kit, fallback, cue, key)
          if (source && voice) source.isVoice = true
          track(source)
        }
      }
      const levels = scene?.levels(elapsed, strength, attendance)
      const quiet = skip || sources.has(announcement)
      const duck = introductions?.update(context, pa, quiet, elapsed, rate, levels, attendance, musicBus.gain)
      const song = music?.update(context, musicBus, quiet, elapsed, rate)
      if (!skip && !song && (duck ?? 1) === 1 && levels) nearby(time, elapsed, attendance, Math.max(strength, levels.roar))
      lastTick = skip ? undefined : time
      // Let the last whistle and roar recede before the final card.
      const fade = scene?.finalAt == null ? 1 : ease(scene.finalAt - elapsed, 0, .65)
      master.gain.setTargetAtTime(audible ? Number(slider.value) * fade : 0, time, .012)
      for (const [name, { gain }] of layers) {
        const target = (levels?.[name] ?? 0) * (CROWD_LAYERS.has(name) ? crowdVolume : 1)
        const swell = name === 'cheer' || name === 'applause' || name === 'roar'
        // Release a pre-pitch swell quickly enough for the mitt. After
        // a jump, replace the old play's residual roar immediately.
        const decay = skip || from == null ? .012 : swell && target < gain.value && elapsed > .5 ? .37 : .1
        gain.setTargetAtTime(target, time, decay)
      }
    },
    applySettings({ muted: nextMuted, volume, crowdVolume: nextCrowd, voices } = {}, { activate = false } = {}) {
      if (typeof nextMuted === 'boolean') {
        if (nextMuted !== muted) setMuted(nextMuted, { activate })
        else {
          button.setAttribute('aria-pressed', String(muted))
          button.textContent = muted ? 'Unmute' : 'Mute'
        }
      }
      if (typeof volume === 'number' && Number.isFinite(volume)) {
        const clamped = Math.max(0, Math.min(1, volume))
        slider.value = String(clamped)
        if (context && master && !muted && master.gain.value > 0)
          master.gain.setTargetAtTime(clamped, context.currentTime, .012)
      }
      if (typeof nextCrowd === 'number' && Number.isFinite(nextCrowd)) {
        crowdVolume = Math.max(0, Math.min(1, nextCrowd))
        if (crowdVolume <= 0) stopSection()
      }
      if (typeof voices === 'boolean') {
        voicesEnabled = voices
        if (!voicesEnabled) {
          for (const source of [...sources]) {
            if (!source.isVoice) continue
            source.stop()
            sources.delete(source)
          }
        }
      }
    },
    finalCardAt(t) { scene.finalAt = t },
  }
}
