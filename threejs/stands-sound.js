// A seat a few rows behind the plate. The stands stay put across camera cuts.
import { umpireSignals } from './umpires.js'
import { ballAt } from './tracks.js'

export const standSounds = ['crowd', 'stands', 'cheer', 'applause', 'groan', 'aisle', 'vendor', 'rain', 'breeze', 'roar', 'eruption', 'pa']

// Follow the visible flight only until the first bounce, catch or landing.
// A deep foul and a home run get the same build as long as the paths agree.
function flightOf(play, contact, events) {
  const rise = []
  if (contact == null) return () => 0
  const fielded = events.find(e => !e.reachOnly)?.at ?? Infinity
  let end = contact
  for (const [at, [x, y, z]] of play.ball) {
    if (at <= contact) continue
    end = Math.min(fielded, at)
    if (at >= fielded || z < .16) break
    const depth = Math.min(1, (Math.hypot(x, y) - 12) / 88)
    const level = depth * Math.min(1, z / 8)
    if (level > (rise.at(-1)?.level ?? 0)) rise.push({ at, level })
  }
  return t => (rise.findLast(r => r.at <= t)?.level ?? 0) * Math.exp(-Math.max(0, t - end) / .65)
}

function celebration(age, runners) {
  // A solo shot gets three loud seconds, a slam nearly five. Fade as
  // the runners circle the bases, independent of the score box update.
  const hold = 3 + runners * .6
  const u = Math.min(1, Math.max(0, age - hold) / (10 + runners * 2))
  return 1 - u * u * (3 - 2 * u)
}

// Only react to what the spectator has seen. A long fly and a home run
// sound alike until the catch or the ball reaching the seats.
export function listenTo(play, info, park) {
  const calls = umpireSignals(play, info.events, park.base)
  const before = play.pitch?.before
  const close = before?.inning >= 7 && before.score && Math.abs(before.score[0] - before.score[1]) <= 2
  const bigCount = before?.strikes === 2
  const contact = play.pitch?.contact ?? info.timing?.contact
  const action = calls.filter(s => s.kind === 'out' || s.strikeThree || s.kind === 'safe' || s.kind === 'homeRun')
  if (!action.some(s => s.kind === 'homeRun')) {
    const runs = play.actors?.filter(a => Number.isFinite(a.scoredAt)) ?? []
    for (const { scoredAt } of runs) action.push({ kind: 'run', at: scoredAt })
    // Old replays without the runner's crossing time reveal runs at the end.
    const end = play.recordedEnd ?? play.duration
    if (!runs.length && play.pitch?.after?.score?.some((n, i) => n > before?.score?.[i]))
      action.push({ kind: 'run', at: end })
    action.sort((a, b) => a.at - b.at)
  }
  const wind = Math.min(1, Math.max(0, park.weather?.windMph ?? 5) / 22)
  function homeLikes(signal) {
    return !before || (signal.kind === 'out' || signal.strikeThree === true) === before.top
  }
  const flight = flightOf(play, contact, info.events)
  const runners = before?.bases?.filter(n => n != null).length ?? 0
  const loaded = runners === 3
  // Long changes of sides run on the replay clock. Short gaps, skipped
  // breaks and the end of the game never reach these announcements.
  const half = before?.inning * 2 - Number(before?.top)
  const message = play.pitch?.lineScore && !play.pitch.lineScore.final ? [1, 8].indexOf(half) : -1
  const lull = t => message < 0 && !close && !bigCount && !loaded && (t < -.65 || t > play.duration)
  const deficit = before?.score ? before.score[0] - before.score[1] : -1
  const goAhead = deficit >= 0 && deficit <= runners
  const homer = action.find(s => s.kind === 'homeRun' && homeLikes(s))
  const loss = action.find(s => !homeLikes(s) && (close || s.kind === 'homeRun' || s.kind === 'run'))
  const reactions = []
  if (message >= 0) reactions.push({ kind: 'pa', at: play.duration + 4.5, level: .24, message })
  if (loss) reactions.push({ kind: 'groan', at: loss.at, level: close ? .43 : .27 })
  if (homer) reactions.push({ kind: 'eruption', at: homer.at, level: .28 + .05 * runners + (goAhead ? .11 : 0) })

  function levels(t, strength, attendance) {
    const call = action.findLast(s => s.at <= t)
    const home = call && homeLikes(call)
    const waiting = t < (contact ?? info.ballEnd)
    const tension = waiting ? (loaded ? .105 : 0) + (bigCount && (before.top || close) ? (close ? .15 : .08) : 0) : 0
    const size = Math.sqrt(attendance)
    const drive = call ? 0 : flight(t)
    // A jump in the visible score when the runner touches home should
    // never cause a second celebration after the ball cleared the wall.
    const over = call?.kind === 'homeRun'
    if (over) strength = Math.exp(-(t - call.at) / 2.8)
    const circuit = over && home ? celebration(t - call.at, runners) : 0
    const run = call?.kind === 'run' && home ? Math.exp(-(t - call.at) / 4) : 0
    const energy = Math.max(tension, strength, drive, circuit)
    const support = call ? (home ? 1 : .15) : contact != null && t >= contact ? .63 : .12
    const playCheer = (close ? .5 : .32) * strength * support
    return {
      crowd: (.14 + .17 * energy) * size,
      stands: (.092 - .06 * energy) * size,
      breeze: .024 + .068 * wind,
      rain: park.weather?.rain ? .084 : 0,
      cheer: (playCheer + .14 * drive + .2 * circuit + .2 * run) * attendance,
      roar: (.075 * tension + .36 * drive + .32 * run +
        circuit * (.47 + runners * .075 + (goAhead ? .13 : 0))) * size,
      applause: size * (tension * .7 + support * (call && !over ? .32 : .08) * strength + .14 * circuit),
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
  source.buffer = takes[key % takes.length]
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
