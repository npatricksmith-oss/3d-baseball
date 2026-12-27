// Two local files keep the launcher and saved replays self-contained without
// opening a connection per take. See audio/README.md for the packing layout.
// [start ms, slot length ms, number of takes], with 100 ms between slots.
export const noticeDelay = 4.5 // Replay seconds after the last play of the half.
export function noticeIndex(pitch) {
  if (!pitch?.lineScore || pitch.lineScore.final) return -1
  const half = pitch.before?.inning * 2 - Number(pitch.before?.top)
  return [1, 8].indexOf(half) // Middle of the first and end of the fourth.
}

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
  'umpire/hit_by_pitch': [60600, 835, 1],
  'umpire/out': [61535, 850, 4],
  'umpire/safe': [65335, 1055, 4],
  'umpire/strike': [69955, 400, 3],
  'umpire/strike_three': [71455, 920, 2],
  slide: [73495, 740, 3],
  bounce_dirt: [76015, 145, 4],
  bat_tip: [76995, 160, 2],
  return: [77515, 180, 4],
  pa: [78635, 3630, 2],
}

export const standBank = {
  applause: [0, 7430, 1],
  breeze: [7530, 19900, 1],
  cheer: [27530, 12100, 1],
  crowd: [39730, 29660, 1],
  groan: [69490, 5260, 1],
  rain: [74850, 14270, 1],
  stands: [89220, 79120, 1],
  roar: [168440, 18000, 1],
  eruption: [186540, 7500, 1],
  clapping: [194140, 1740, 4],
  whoop: [201500, 1840, 3],
  whistle: [207320, 1200, 3],
  surge: [211220, 4470, 1],
  chant: [215790, 1660, 8],
  rallyClap: [229870, 560, 5],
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
