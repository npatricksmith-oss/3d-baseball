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

export function stadiumSound(button, slider) {
  let context, master, bed
  let muted = false
  function enable() {
    if (!window.AudioContext || muted) return
    if (!context) {
      context = new AudioContext()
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
    if (context.state === 'suspended') context.resume().catch(() => {})
  }
  button.onclick = () => {
    muted = !muted
    button.setAttribute('aria-pressed', String(muted))
    button.textContent = muted ? 'Unmute' : 'Mute'
    if (muted && master) master.gain.setTargetAtTime(0, context.currentTime, .012)
    if (!muted) enable()
  }
  slider.oninput = enable
  return {
    enable,
    update(playing, strength, attendance) {
      if (!context) return
      const time = context.currentTime
      master.gain.setTargetAtTime(playing && !muted ? Number(slider.value) : 0, time, .012)
      bed.gain.setTargetAtTime((.105 + strength * .62) * attendance, time, .11)
    },
  }
}
