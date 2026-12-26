// Two local files keep the launcher and saved replays self-contained without
// opening a connection per take. See audio/README.md for the packing layout.
// [start ms, slot length ms, number of takes], with 100 ms between slots.
export const fieldBank = {
  'fielder/cut': [0, 445, 4],
  'fielder/i_got_it': [2180, 840, 4],
  'fielder/take_it': [5940, 555, 3],
  aisle: [7905, 2830, 4],
  bat_off: [19625, 400, 4],
  bat_sweet: [21625, 400, 4],
  glove: [23625, 400, 3],
  mitt: [25125, 400, 3],
  vendor: [26625, 2270, 7],
  'umpire/ball': [43215, 630, 5],
  'umpire/ball_four': [46865, 1065, 3],
  'umpire/ball_high': [50360, 1090, 2],
  'umpire/ball_inside': [52740, 1255, 2],
  'umpire/ball_low': [55450, 1200, 2],
  'umpire/ball_outside': [58050, 1175, 2],
  'umpire/foul': [60600, 1105, 3],
  'umpire/hit_by_pitch': [64215, 835, 1],
  'umpire/out': [65150, 850, 4],
  'umpire/safe': [68950, 1055, 4],
  'umpire/strike': [73570, 400, 3],
  'umpire/strike_three': [75070, 920, 2],
  slide: [77110, 740, 3],
  bounce_dirt: [79630, 145, 4],
  bat_tip: [80610, 160, 2],
  return: [81130, 180, 4],
  pa: [82250, 3630, 2],
}

export const standBank = {
  applause: [0, 7430, 1],
  breeze: [7530, 19900, 1],
  cheer: [27530, 12100, 1],
  crowd: [39730, 29660, 1],
  groan: [69490, 3610, 1],
  rain: [73200, 14270, 1],
  stands: [87570, 79120, 1],
  roar: [166790, 18000, 1],
  eruption: [184890, 7500, 1],
}

export function unpack(context, audio, layout) {
  const bank = new Map()
  const sample = ms => Math.round(ms * audio.sampleRate / 1000)
  for (const [kind, [offset, duration, count]] of Object.entries(layout)) {
    const takes = []
    for (let i = 0; i < count; i++) {
      const start = sample(offset + i * (duration + 100))
      const length = sample(duration)
      if (start + length > audio.length) break
      const buffer = context.createBuffer(audio.numberOfChannels, length, audio.sampleRate)
      for (let ch = 0; ch < audio.numberOfChannels; ch++) {
        const data = audio.getChannelData(ch).subarray(start, start + length)
        buffer.copyToChannel(data, ch)
      }
      takes.push(buffer)
    }
    if (takes.length) bank.set(kind, takes)
  }
  return bank
}

// Decode before Play, without opening a speaker or waiting on permissions.
// If one file is missing, the other and the procedural effects still work.
export async function loadBanks(add) {
  if (!window.OfflineAudioContext) return
  let decoder
  try {
    decoder = new window.OfflineAudioContext(2, 1, 48000)
  } catch { return }
  async function load(url, layout) {
    try {
      const response = await fetch(url)
      if (response.ok) {
        const audio = await decoder.decodeAudioData(await response.arrayBuffer())
        add(unpack(decoder, audio, layout))
      }
    } catch { /* Offline or unsupported codec. */ }
  }
  await Promise.all([
    load(new URL('./audio/field.mp3', import.meta.url), fieldBank),
    load(new URL('./audio/stands.mp3', import.meta.url), standBank),
  ])
}
