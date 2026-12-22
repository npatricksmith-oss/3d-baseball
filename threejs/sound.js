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

export function stadiumSound(button, slider, kitButton, files) {
  let context, master, bed
  let pendingResume, retryAt = 0
  let muted = false
  const sources = new Set(), fallback = new Map()
  let kit = new Map(), cues = [], seed = 0, previous
  function stopEffects() {
    for (const source of sources) source.stop()
    sources.clear()
  }
  function needsResume() {
    return context.state === 'suspended' || context.state === 'interrupted'
  }
  function enable() {
    if (!window.AudioContext) return
    // The browser may have interrupted or closed audio during a pause
    // (for example, while writing a play report). Keep the kit and cue clock.
    if (!context || context.state === 'closed') {
      sources.clear()
      pendingResume = null
      context = new window.AudioContext()
      master = context.createGain()
      master.gain.value = 0
      master.connect(context.destination)
      bed = context.createGain()
      bed.connect(master)
      const source = context.createBufferSource()
      source.loop = true
      source.buffer = crowdLoop(context)
      source.connect(bed)
      source.start()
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
  button.onclick = () => {
    muted = !muted
    button.setAttribute('aria-pressed', String(muted))
    button.textContent = muted ? 'Unmute' : 'Mute'
    if (muted) stopEffects()
    if (muted && master) master.gain.setTargetAtTime(0, context.currentTime, .012)
    if (!muted) enable()
  }
  slider.oninput = enable
  kitButton.onclick = () => {
    enable()
    if (context) files.click()
  }
  files.onchange = async () => {
    if (!files.files.length) return
    kitButton.disabled = true
    kitButton.textContent = 'Loading…'
    kit = await readKit(context, files.files)
    kitButton.textContent = kit.size ? 'Kit (' + kit.size + ')' : 'No takes'
    kitButton.disabled = false
    files.value = ''
  }
  return {
    enable,
    select(play, info, park, nextPlay, gameSeed) {
      const sfx = impacts(play, info, park, nextPlay)
      cues = [...sfx, ...voiceCues(play, info, park, sfx)].sort((a, b) => a.at - b.at)
      seed = hashSeed(gameSeed, play.index)
      previous = undefined
      stopEffects()
    },
    update(playing, strength, attendance, elapsed) {
      const from = previous
      previous = elapsed
      if (!context) return
      // The browser can interrupt audio just after Play returns from a report.
      // Keep the cue clock moving without queuing effects on a frozen clock.
      const audible = playing && !muted
      if (audible && (context.state === 'closed' ||
        (needsResume() && !pendingResume && performance.now() >= retryAt))) enable()
      if (!audible || needsResume() || elapsed < from || elapsed - from > .5) stopEffects()
      else for (let i = 0; i < cues.length; i++) {
        const cue = cues[i]
        if (!(cue.at > from && cue.at <= elapsed)) continue
        if (isVoice(cue.kind) && !resolveVoice(kit, cue.kind)) continue
        if (sources.size >= 48) {
          const oldest = sources.values().next().value
          oldest.stop()
          sources.delete(oldest)
        }
        const key = (seed ^ Math.imul(Math.round(cue.at * 1000), 2654435761) ^ Math.imul(i + 1, 2246822519)) >>> 0
        const source = playEffect(context, master, kit, fallback, cue, key)
        if (!source) continue
        sources.add(source)
        source.onended = () => sources.delete(source)
      }
      const time = context.currentTime
      master.gain.setTargetAtTime(audible ? Number(slider.value) : 0, time, .012)
      bed.gain.setTargetAtTime((.105 + strength * .62) * attendance, time, .11)
    },
  }
}
