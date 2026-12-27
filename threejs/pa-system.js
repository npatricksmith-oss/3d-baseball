// Route the announcer and stadium notices through the same bank of horns.
// One set of reflections per sound system, even for a call in several parts.
export function paSystem(context, master) {
  if (!context.createBiquadFilter) return master
  const filter = (type, hz, q) => {
    const node = context.createBiquadFilter()
    node.type = type
    node.frequency.value = hz
    node.Q.value = q
    return node
  }
  const horn = filter('bandpass', 1420, .64)
  const presence = filter('peaking', 2790, 1.15)
  presence.gain.value = 3.2
  const speaker = filter('lowpass', 5300, -3)
  horn.connect(presence).connect(speaker).connect(master)
  if (!context.createConvolver) return horn

  // A repeat from the opposite deck and softer returns off the upper
  // seats. Keep the direct words centered and let their tails spread out.
  const rate = context.sampleRate
  const impulse = context.createBuffer(2, Math.ceil(rate * .85), rate)
  let seed = 1919
  for (let side = 0; side < 2; side++) {
    const data = impulse.getChannelData(side)
    for (let i = Math.floor(rate * .052); i < data.length; i++) {
      seed = (Math.imul(1664525, seed) + 1013904223) >>> 0
      data[i] = (seed / 2147483648 - 1) * .015 * Math.exp(-6.3 * i / rate) * Math.sqrt(48000 / rate)
    }
    for (const [delay, strength, spread] of [
      [.031, .19, .004], [.064, -.12, .011], [.108, .44, .002],
      [.149, .18, -.009], [.198, -.12, .007], [.246, .09, -.013],
    ]) data[Math.floor(rate * (delay + side * spread))] += strength
  }
  const bowl = context.createConvolver()
  bowl.normalize = false
  bowl.buffer = impulse
  speaker.connect(filter('lowpass', 3150, -3)).connect(bowl).connect(master)
  return horn
}
