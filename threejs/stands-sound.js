// A seat a few rows behind the plate. The stands stay put across camera cuts.
import { crowdResponse } from './fan-reactions.js'
import { umpireSignals } from './umpires.js'
import { ballAt } from './tracks.js'

export const standSounds = ['crowd', 'stands', 'cheer', 'applause', 'groan', 'aisle', 'vendor', 'rain', 'breeze', 'roar', 'eruption', 'pa', 'clapping', 'whoop', 'whistle', 'surge', 'chant', 'rallyClap']

// Only react to what the spectator has seen. A long fly and a home run
// sound alike until the catch or the ball reaching the seats.
export function listenTo(play, info, park) {
  const calls = umpireSignals(play, info.events, park.base)
  const before = play.pitch?.before
  const crowd = crowdResponse(play, info, calls)
  const wind = Math.min(1, Math.max(0, park.weather?.windMph ?? 5) / 22)
  // Long changes of sides run on the replay clock. Short gaps, skipped
  // breaks and the end of the game never reach these announcements.
  const half = before?.inning * 2 - Number(before?.top)
  const message = play.pitch?.lineScore && !play.pitch.lineScore.final ? [1, 8].indexOf(half) : -1
  const lull = t => message < 0 && !crowd.lead && crowd.stakes < .36 && crowd.tension < .25 &&
    before?.strikes !== 2 && (t < -.65 || t > play.duration)
  const reactions = [...crowd.reactions]
  if (message >= 0) reactions.push({ kind: 'pa', at: play.duration + 4.5, level: .24, message })

  function levels(t, _strength, attendance) {
    const { anticipation, drive, impact, cheer, hush, energy } = crowd.at(t)
    const size = Math.sqrt(attendance)
    // As fans turn to the play, the conversations under the canopy
    // recede. A bad break can briefly quiet most of the home section.
    return {
      crowd: (.14 + .18 * energy - .085 * hush) * size,
      stands: (.092 - .07 * energy - .04 * hush) * size,
      breeze: .024 + .068 * wind,
      rain: park.weather?.rain ? .084 : 0,
      cheer: (.16 * anticipation + .17 * drive + .38 * impact + .48 * cheer + .04 * hush) * attendance,
      roar: (.21 * anticipation ** 2 + .34 * drive + .76 * cheer ** 2) * size,
      applause: (.29 * anticipation + .36 * cheer + .09 * impact) * size,
    }
  }

  function point({ kind, at, spot }) {
    if (spot) return Array.isArray(spot) ? { x: spot[0], y: spot[1] } : spot
    if (kind === 'return') return { x: 0, y: 18 }
    if (kind.startsWith('umpire/')) {
      const signal = calls.find(s => s.at === at)
      return signal?.umpire ? signal.point : null
    }
    if (kind === 'fielder/cut') return null
    if (kind.startsWith('fielder/')) return info.events.find(e => e.at > at)?.point
    return play.ball?.length ? ballAt(play.ball, at) : null
  }
  return { levels, reactions, point, lull }
}

export function fieldPosition(point) {
  const { x = 0, y = 0 } = point ?? {}
  const distance = Math.hypot(x, y + 22)
  return {
    pan: Math.max(-.85, Math.min(.85, 1.4*x / Math.max(1, distance))),
    gain: Math.min(1, (23 / Math.max(1, distance)) ** .64),
    cutoff: 16000 / (1 + distance / 50),
  }
}

export function fieldMixer(context, master) {
  if (!context.createStereoPanner) return () => master
  // The return is shared. A few hard reflections off the seating bowl
  // arrive before the diffuse tail. Keep the direct hit on the cue.
  const rate = context.sampleRate
  const impulse = context.createBuffer(2, Math.ceil(rate * .74), rate)
  let seed = 1231
  for (let side = 0; side < 2; side++) {
    const data = impulse.getChannelData(side)
    for (let i = Math.floor(rate * .038); i < data.length; i++) {
      seed = (Math.imul(1664525, seed) + 1013904223) >>> 0
      data[i] = (seed/2147483648-1) * .009 * Math.exp(-8*i/rate) * Math.sqrt(48000/rate)
    }
    for (const [delay, level] of [[.026,.19], [.072,-.14], [.13,.08], [.216,.05]]) {
      data[Math.floor(rate*(delay + side*.011))] = level
    }
  }
  const bowl = context.createConvolver()
  bowl.normalize = false
  bowl.buffer = impulse
  bowl.connect(master)
  return (point, kind) => {
    const { pan, gain, cutoff } = fieldPosition(point)
    const filter = context.createBiquadFilter()
    filter.frequency.value = Math.min(cutoff, rate*.45)
    filter.Q.value = -3
    const panner = context.createStereoPanner()
    panner.pan.value = pan
    const level = context.createGain()
    const call = kind.startsWith('umpire/') || kind.startsWith('fielder/')
    const ball = kind.startsWith('umpire/ball') && kind !== 'umpire/ball_four'
    level.gain.value = gain * (ball ? .35 : call ? .54 : 1)
    filter.connect(panner).connect(level)
    level.connect(master)
    level.connect(bowl)
    return filter
  }
}

export function standEffect(context, master, kit, cue, key) {
  const takes = kit.get(cue.kind)
  if (!takes?.length) return null
  const source = context.createBufferSource()
  source.buffer = takes[(cue.take ?? key) % takes.length]
  const gain = context.createGain()
  gain.gain.value = cue.level
  source.connect(gain)
  if (cue.kind === 'pa' && context.createBiquadFilter) {
    // A distant horn and a quieter copy from the far end of the deck.
    const horn = context.createBiquadFilter()
    horn.type = 'bandpass'
    horn.frequency.value = 1280
    horn.Q.value = .64
    const echo = context.createDelay()
    echo.delayTime.value = .108
    const far = context.createGain()
    far.gain.value = .41
    gain.connect(horn).connect(master)
    horn.connect(echo).connect(far).connect(master)
  } else if (cue.pan && context.createStereoPanner) {
    const panner = context.createStereoPanner()
    panner.pan.value = cue.pan
    gain.connect(panner).connect(master)
  } else gain.connect(master)
  source.start()
  return source
}
