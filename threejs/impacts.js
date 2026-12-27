import { standSounds } from './stands-sound.js'
import { Vector3 } from 'three'
import { BALL_RADIUS } from './ball-trail.js'
import { readPitch } from './catcher.js'
import { homeThrow } from './cut-call.js'
import { bases, poppedCatches } from './events.js'
import { ballAt, batAt, poseAt } from './tracks.js'
import { divesBack, stealSlide } from './field-slide.js'
import { moundHeight } from './mound.js'
import { pitchLocation } from './pitch-marker.js'
import { STRIKE_ZONE } from './strike-zone.js'
import { umpireSignals } from './umpires.js'

function distance([x, y], [a, b], [c, d]) {
  const dx = c - a, dy = d - b
  const u = Math.max(0, Math.min(1, ((x-a)*dx + (y-b)*dy) / (dx*dx + dy*dy || 1)))
  return Math.hypot(x-a-u*dx, y-b-u*dy)
}

function nearFence(point, park, limit) {
  return park.fence.some((p, i, fence) => i && distance(point, fence[i-1], p) <= limit &&
    point[2] <= (park.heights?.[i] ?? park.height) + .06)
}

// Use the same cutouts, path widths and grass edges as the painted diamond.
export function surface([x, y], p) {
  if (nearFence([x,y,0], p, 4.5)) return 'track'
  const u = (y+x) / Math.SQRT2, w = (y-x) / Math.SQRT2
  const b = p.base / Math.SQRT2, edge = p.base - .9144
  if (Math.hypot(x,y-.216) < p.homeRadius || Math.hypot(x,y-p.mound) < p.moundRadius ||
      Math.hypot(x,y-2*b) < p.cut || (Math.min(u,w) >= 0 && Math.hypot(Math.abs(x)-b,y-b) < p.cut))
    return 'dirt'
  const inside = w > .6096 && u > .9144 && u < edge && w < edge
  return !inside && Math.min(u,w) >= -.9144 && Math.hypot(x,y-p.rubber) <= p.dirt ? 'dirt' : 'grass'
}

function batHit(play, at) {
  const { pitch } = play
  if (pitch?.call === 'FoulTip' ||
      (pitch?.call === 'SwingingStrike' && pitch.contact != null && !pitch.hitBatter)) return 'bat_tip'
  const bat = batAt(play.bat, at)
  if (!bat) return 'bat_off'
  const axis = new Vector3(1,0,0).applyQuaternion(bat.rotation)
  const fromTip = .8636 - ballAt(play.ball, at).sub(bat.position).dot(axis)
  return fromTip >= .114 && fromTip <= .194 ? 'bat_sweet' : 'bat_off'
}

export function impacts(play, info, park, nextPlay) {
  const cues = []
  function add(kind, at, speed, spot) {
    if (!Number.isFinite(at)) return
    cues.push({ kind, at, speed: Math.max(0, Math.min(60, speed)), spot })
  }
  const { ball, pitch } = play
  const contact = pitch?.contact ?? info.timing?.contact
  const atSpeed = (at, dt = -.035) =>
    ballAt(ball, at).distanceTo(ballAt(ball, at + dt)) / Math.abs(dt)
  if (contact != null) {
    add(batHit(play, contact), contact, atSpeed(contact, .035) + .28 * atSpeed(contact))
    if (play.brokenBat || pitch?.brokenBat || /broken[- ]bat/i.test(play.summary))
      add('break', contact + .012, 32)
  } else if (pitch?.swing && !info.batting?.checked) {
    add('whoosh', pitch.swing[1] - .11, 22)
  }
  const touches = [...poppedCatches(play), ...info.events]
  for (const e of touches) {
    if (e.reachOnly) continue
    add(e.receive || (e.actor?.id & 127) === 2 ? 'mitt' : 'glove', e.at, atSpeed(e.at))
    // A routine return fits in the gap between pitches. Never play it
    // over a steal, side change, or a throw already in the ball track.
    if (e.receive && e.throwAt == null && info.events.length === 1 &&
        nextPlay && nextPlay.batter === play.batter && !pitch?.hitBatter && play.returnAt == null)
      add('return', play.duration + .27, 15)
  }
  if (play.returnAt != null) {
    add('return', play.returnAt, 16)
  }
  const slides = [...(play.slides ?? []), play.pivotSlide, ...(play.actors ?? []).map(a => stealSlide(play, a))]
  for (const slide of slides) {
    if (!slide) continue
    const at = slide.start ?? slide.end - .42
    const runner = play.actors?.find(a => !a.fielding && a.id === slide.runner)
    const spot = slide.spot ?? slide.to ?? (runner?.track?.length
      ? poseAt(runner.track, at).position : bases[slide.base])
    add('slide', at, slide.speed ?? 8, spot)
  }
  for (const dive of divesBack(play)) add('slide', (dive.touch ?? dive.end) - .25, 7, dive.to)

  // Recorded arrays are authoritative independently, including an empty array.
  for (const e of play.groundContacts ?? []) {
    const point = e.point ?? ballAt(ball, e.at).toArray()
    add('bounce_' + (['track','grass','dirt'].includes(e.surface) ? e.surface : surface(point, park)), e.at, e.speed ?? atSpeed(e.at), e.point)
  }
  for (const e of play.wallContacts ?? [])
    add(e.backstop ? 'backstop' : 'wall', e.at, e.speed ?? atSpeed(e.at), e.point)

  // The pitch track stops at the dirt. Use the viewer's hop into the
  // catcher's block instead of looking for a reversal on that pitch.
  const hop = !play.groundContacts && pitch && !info.events.length
    ? readPitch(play, null, contact ?? 0).bounce : null
  if (hop) add('bounce_dirt', hop.at, atSpeed(hop.at), hop.from.toArray())

  let lastBounce = -Infinity, lastWall = -Infinity
  for (let i = 1; i < ball.length; i++) {
    const [at, point, outgoing] = ball[i], [prev, , incoming] = ball[i-1]
    if (at > info.ballEnd || at <= prev || Math.abs(at - contact) < .035 ||
        touches.some(e => Math.abs(e.at - at) < .05)) continue
    const [x,y,z] = point
    if (!play.groundContacts && !hop && at - lastBounce > .085 && incoming[2] < -.65 &&
        outgoing[2] >= 0 && z < .135 + moundHeight(x,y,park)) {
      add('bounce_' + surface(point, park), at, -incoming[2] + .23 * Math.hypot(...incoming))
      lastBounce = at
    }
    if (play.wallContacts || at - lastWall < .15) continue
    const run = Math.hypot(incoming[0],incoming[1])
    const deflected = incoming[0]*outgoing[0] + incoming[1]*outgoing[1] < .55*run*run
    if (run < 2 || (!deflected && i !== ball.length - 1)) continue
    const panel = park.foulWalls?.find(w => z <= w.height + .06 && distance(point,w.from,w.to) < .65)
    if (!panel && !nearFence(point, park, .65)) continue
    add(panel && y < -8 ? 'backstop' : 'wall', at, run)
    lastWall = at
  }
  return cues.sort((a,b) => a.at - b.at)
}

// Decay time, resonances, noise level and mix trim. The slide and swing
// have an extended envelope. Wood splinters produce a second transient.
const voices = {
  bat_sweet: [.19, 1080, 2470, .64, .83], bat_off: [.24, 162, 460, .51, .66],
  bat_tip: [.055, 1930, 3300, .53, .32], break: [.3, 580, 1520, 1, .72],
  mitt: [.16, 243, 740, .72, .79], glove: [.14, 184, 390, .53, .67],
  bounce_grass: [.1, 110, 189, .51, .14], bounce_dirt: [.095, 249, 412, .65, .24],
  bounce_track: [.14, 352, 605, .94, .21], wall: [.31, 87, 138, .21, .77],
  backstop: [.36, 216, 963, .64, .74], slide: [.48, 108, 171, 1, .265],
  whoosh: [.16, 141, 190, 1, .31], return: [.16, 190, 310, .64, .27],
}

export function effect(context, kind) {
  const [duration, low, high, grit] = voices[kind]
  const rate = context.sampleRate
  const buffer = context.createBuffer(1, Math.floor(duration * rate), rate)
  const samples = buffer.getChannelData(0)
  let seed = 1492, filtered = 0
  for (let i = 0; i < samples.length; i++) {
    const t = i / rate, u = t / duration
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    filtered += (seed / 2147483648 - 1 - filtered) * (kind === 'whoosh' ? .12 : .56)
    const phase = t * 2*Math.PI
    const body = .46*Math.sin(low*phase) + .25*Math.sin(high*phase)
    let value = body*Math.exp(-6*u) + grit*filtered*Math.exp(-10*u)
    if (kind.startsWith('bounce_')) value = body*.44*Math.exp(-12*u) + filtered*grit*Math.exp(-6*u)
    if (kind === 'whoosh') value = filtered*Math.sin(Math.PI*u)**2
    if (kind === 'slide') value = filtered*.57*Math.sin(Math.PI*u) + body*Math.exp(-30*u)
    if (kind === 'break' && t > .037) value += filtered*Math.exp(-23*(t-.037))
    samples[i] = Math.tanh(value) * Math.min(1, i / 9, (samples.length - i - 1) / 60)
  }
  return buffer
}

const voiceFallbacks = {
  'umpire/strike': null,
  'umpire/strike_three': 'umpire/strike',
  'umpire/ball': null,
  'umpire/ball_low': 'umpire/ball',
  'umpire/ball_high': 'umpire/ball',
  'umpire/ball_inside': 'umpire/ball',
  'umpire/ball_outside': 'umpire/ball',
  'umpire/ball_four': 'umpire/ball',
  'umpire/hit_by_pitch': null,
  'umpire/out': null,
  'umpire/safe': null,
  'fielder/i_got_it': null,
  'fielder/take_it': null,
  'fielder/cut': null,
}
const VOICE_GAIN = 0.9
const FLY_ANSWER_DELAY = 0.45
const FLY_ANSWER_RANGE = 20

export function isVoice(kind) {
  return Object.hasOwn(voiceFallbacks, kind)
}

export function resolveVoice(kit, kind) {
  let name = kind
  while (name) {
    const choices = kit.get(name)
    if (choices?.length) return choices
    name = voiceFallbacks[name] ?? null
  }
  return null
}

function isStrikeout(pitch, summary) {
  if (/\bstrikeout\b/i.test(summary)) return true
  const before = pitch?.before
  const after = pitch?.after
  if (before?.strikes !== 2 || !after) return false
  const outsAdded =
    after.inning !== before.inning || after.top !== before.top
      ? 3 - before.outs
      : after.outs - before.outs
  return outsAdded > 0
}

function ballLocationCall(play, plate) {
  if (!plate) return 'umpire/ball'
  const r = BALL_RADIUS
  const low = STRIKE_ZONE.bottom - (plate.z + r)
  const high = (plate.z - r) - STRIKE_ZONE.top
  const wide = Math.abs(plate.x) - r - STRIKE_ZONE.halfWidth
  const most = Math.max(low, high, wide)
  if (!(most > 0)) return 'umpire/ball'
  if (most === low) return 'umpire/ball_low'
  if (most === high) return 'umpire/ball_high'
  const batter = play.actors?.find((a) => !a.fielding && a.id === play.batter)
  const batterX = batter?.track?.[0]?.[1]?.[0] ?? -0.8
  // Sim coordinates: +x is the 1B-side box (left-handed batter), -x is the 3B-side box (right-handed batter).
  const inside = (plate.x > 0) === (batterX > 0)
  return inside ? 'umpire/ball_inside' : 'umpire/ball_outside'
}

// Estimate where a high ball will reach glove height from the flight so
// far. The catch, whether it happens and who makes it are still unknown.
function callForFly(play, contact, events, effects, add) {
  const impact = effects?.find(c => c.kind.startsWith('bounce_') ||
    ['wall', 'backstop', 'glove', 'mitt'].includes(c.kind))
  const stop = Math.min(impact?.at ?? Infinity, events.find(e => !e.reachOnly)?.at ?? Infinity,
    play.groundContacts?.[0]?.at ?? Infinity, play.wallContacts?.[0]?.at ?? Infinity)
  for (const [at, [x, y, z], velocity] of play.ball ?? []) {
    if (at <= contact) continue
    if (at >= stop || (!play.groundContacts && z < .16)) break
    if (at < contact + 1.2 || z < 1.5 || !velocity?.length) continue
    const [vx, vy, vz] = velocity
    const left = (vz + Math.sqrt(vz * vz + 2 * 9.81 * (z - 1.5))) / 9.81
    if (left < .8 || left > 2.2 || at + left < contact + 2.5) continue

    // Allow for some loss of horizontal speed over the last two seconds.
    const carry = left / (1 + .04 * left)
    const targetX = x + vx * carry, targetY = y + vy * carry
    const nearby = []
    for (const actor of play.actors ?? []) {
      if (!actor.fielding) continue
      const spot = actor.track?.findLast(([t]) => t <= at)?.[1]
      if (!spot) continue
      const distance = Math.hypot(spot[0] - targetX, spot[1] - targetY)
      if (distance < FLY_ANSWER_RANGE) nearby.push({ actor, spot, distance })
    }
    const [caller, helper] = nearby.sort((a, b) => a.distance - b.distance)
    // He can cover six metres a second and reach another metre with the glove.
    if (!caller || caller.distance > 6 * left + 1) continue
    add('fielder/i_got_it', at, caller.spot)
    const reply = at + FLY_ANSWER_DELAY
    if (reply < stop && reply <= (play.duration ?? Infinity) && helper && helper.distance < 2 * caller.distance + 5) {
      const spot = helper.actor.track.findLast(([t]) => t <= reply)[1]
      add('fielder/take_it', reply, spot)
    }
    return
  }
}

export function voiceCues(play, info, park, sfxCues = null) {
  const cues = []
  const duration = play?.duration
  const clampAt = (at) => (Number.isFinite(duration) ? Math.min(at, duration) : at)
  const add = (kind, at, spot) => {
    if (!Number.isFinite(at)) return
    cues.push({ kind, at: clampAt(at), speed: 0, spot })
  }
  const pitch = play?.pitch
  const summary = play?.summary ?? ''
  const events = info?.events ?? []
  const signals = umpireSignals(play, events, park?.base)
  if (pitch?.hitBatter || pitch?.call === 'HitByPitch') {
    const hbpAt = Number.isFinite(info?.ballEnd)
      ? info.ballEnd
      : pitchLocation(play)?.at ?? pitch?.decision ?? play.ball?.at(-1)?.[0]
    add('umpire/hit_by_pitch', hbpAt)
    return cues
  }

  let hasStrike = false
  for (const sig of signals) {
    if (sig.kind === 'strike') {
      hasStrike = true
      const three = sig.strikeThree || isStrikeout(pitch, summary)
      add(three ? 'umpire/strike_three' : 'umpire/strike', sig.at)
    } else if (sig.kind === 'out') {
      add('umpire/out', sig.at)
    } else if (sig.kind === 'safe') {
      add('umpire/safe', sig.at)
    }
  }

  const contact = pitch?.contact ?? info?.timing?.contact
  // An uncaught tip gets the umpire’s foul gesture and no voice.
  if (pitch?.call === 'FoulTip' && !hasStrike && !signals.some(sig => sig.kind === 'foul')) {
    const receive = events.find((e) => e.receive)?.at ?? events[0]?.at
    let callBase = receive
    if (callBase == null && play.ball?.length) {
      const crossing = play.ball.find(([, p]) => p[1] <= -0.35)
      callBase = crossing ? crossing[0] : play.ball.at(-1)[0]
    }
    callBase ??= contact ?? pitch.decision ?? 0.45
    const at = Number.isFinite(duration)
      ? Math.min(callBase + 0.04, Math.max(callBase, duration - 0.05))
      : callBase + 0.04
    add(isStrikeout(pitch, summary) ? 'umpire/strike_three' : 'umpire/strike', at)
  } else if (pitch?.call === 'Ball' && contact == null) {
    const plate = pitchLocation(play)
    let callBase = events.find((e) => e.receive)?.at ?? pitch.loose?.at
    if (callBase == null && play.ball?.length) {
      const crossing = play.ball.find(([, p]) => p[1] <= -0.35)
      callBase = crossing ? crossing[0] : (plate?.at ?? play.ball.at(-1)[0])
    }
    callBase ??= plate?.at ?? pitch.decision ?? 0.45
    const at = Number.isFinite(duration)
      ? Math.min(callBase + 0.06, Math.max(callBase, duration - 0.05))
      : callBase + 0.06
    const isWalk = pitch.before?.balls === 3 || /^(?:walk|ball four)\b|\bwalks\b/i.test(summary)
    add(isWalk ? 'umpire/ball_four' : ballLocationCall(play, plate), at)
  }

  if (contact != null && pitch?.call !== 'FoulTip' && pitch?.call !== 'SwingingStrike')
    callForFly(play, contact, events, sfxCues, add)

  // The first baseman tells the pitcher he will take the ball to first himself.
  if (play.firstBaseCall) {
    const { id, at } = play.firstBaseCall
    const caller = play.actors?.find(a => a.id === id)
    add('fielder/i_got_it', at, caller?.track?.findLast(([t]) => t <= at)?.[1])
  }

  // The catcher calls for the cut on a throw home.
  const cutAt = homeThrow(play, events)?.callAt
  if (cutAt != null) add('fielder/cut', cutAt)

  return cues.sort((a, b) => a.at - b.at)
}

export function playEffect(context, master, kit, fallback, cue, seed) {
  const { kind, speed } = cue
  if (isVoice(kind)) {
    const choices = resolveVoice(kit, kind)
    if (!choices?.length) return null
    const source = context.createBufferSource()
    source.buffer = choices[seed % choices.length]
    const gain = context.createGain()
    gain.gain.value = VOICE_GAIN
    source.playbackRate.value = 1
    source.connect(gain).connect(master)
    // Let the leather pop come through before the plate umpire speaks.
    const plate = kind.startsWith('umpire/ball') || kind.startsWith('umpire/strike')
    source.start(plate ? context.currentTime + .105 : 0)
    return source
  }
  const choices = kit.get(kind)
  const source = context.createBufferSource()
  if (choices?.length) source.buffer = choices[seed % choices.length]
  else {
    if (!fallback.has(kind)) fallback.set(kind, effect(context, kind))
    source.buffer = fallback.get(kind)
  }
  const gain = context.createGain()
  gain.gain.value = voices[kind][4] * (.26 + .74 * Math.min(1, speed / 40))
  source.playbackRate.value = .97 + .06 * ((seed % 101) / 100)
  source.connect(gain).connect(master)
  source.start()
  return source
}

function kitKey(file) {
  const parts = (file.webkitRelativePath || file.name).replace(/\\/g, '/').split('/').filter(Boolean)
  if (parts.length < 2 || !/\.wav$/i.test(parts.at(-1))) return null
  const parent = parts.at(-2)
  if (Object.hasOwn(voices, parent) || standSounds.includes(parent)) return parent
  const grand = parts.at(-3)?.toLowerCase()
  if (grand === 'umpire' || grand === 'fielder') {
    const voice = `${grand}/${parent.toLowerCase()}`
    return Object.hasOwn(voiceFallbacks, voice) ? voice : null
  }
  const dir = parent.toLowerCase()
  if (dir === 'umpire' || dir === 'fielder') {
    const stem = parts.at(-1).replace(/\.wav$/i, '').toLowerCase().replace(/_\d+$/, '')
    const voice = `${dir}/${stem}`
    return Object.hasOwn(voiceFallbacks, voice) ? voice : null
  }
  return null
}

export async function readKit(context, files) {
  const kit = new Map()
  const sorted = Array.from(files).sort((a, b) =>
    a.name.localeCompare(b.name) || (a.webkitRelativePath ?? '').localeCompare(b.webkitRelativePath ?? ''),
  )
  for (const file of sorted) {
    const kind = kitKey(file)
    if (!kind) continue
    try {
      const sound = await context.decodeAudioData(await file.arrayBuffer())
      if (!kit.has(kind)) kit.set(kind, [])
      kit.get(kind).push(sound)
    } catch { /* A corrupt take leaves the synthesized effect available, or a missing voice silent. */ }
  }
  return kit
}
