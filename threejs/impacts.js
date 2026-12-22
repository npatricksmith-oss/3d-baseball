import { Vector3 } from 'three'
import { ballAt, batAt } from './tracks.js'
import { stealSlide } from './field-slide.js'
import { moundHeight } from './mound.js'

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
  if (play.pitch?.call === 'FoulTip') return 'bat_tip'
  const bat = batAt(play.bat, at)
  if (!bat) return 'bat_off'
  const axis = new Vector3(1,0,0).applyQuaternion(bat.rotation)
  const fromTip = .8636 - ballAt(play.ball, at).sub(bat.position).dot(axis)
  return fromTip >= .114 && fromTip <= .194 ? 'bat_sweet' : 'bat_off'
}

export function impacts(play, info, park, nextPlay) {
  const cues = []
  function add(kind, at, speed) {
    if (!Number.isFinite(at)) return
    cues.push({ kind, at, speed: Math.max(0, Math.min(60, speed)) })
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
  for (const e of info.events) {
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
  for (const slide of slides)
    if (slide) add('slide', slide.start ?? slide.end - .42, slide.speed ?? 8)
  if (play.dive) add('slide', play.dive.touch - .25, 7)

  // Recorded arrays are authoritative independently, including an empty array.
  for (const e of play.groundContacts ?? []) {
    const point = e.point ?? ballAt(ball, e.at).toArray()
    add('bounce_' + (['track','grass','dirt'].includes(e.surface) ? e.surface : surface(point, park)), e.at, e.speed ?? atSpeed(e.at))
  }
  for (const e of play.wallContacts ?? [])
    add(e.backstop ? 'backstop' : 'wall', e.at, e.speed ?? atSpeed(e.at))
  let lastBounce = -Infinity, lastWall = -Infinity
  for (let i = 1; i < ball.length; i++) {
    const [at, point, outgoing] = ball[i], [prev, , incoming] = ball[i-1]
    if (at > info.ballEnd || at <= prev || Math.abs(at - contact) < .035 ||
        info.events.some(e => Math.abs(e.at - at) < .05)) continue
    const [x,y,z] = point
    if (!play.groundContacts && at - lastBounce > .085 && incoming[2] < -.65 &&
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
  bounce_grass: [.1, 110, 189, .51, .37], bounce_dirt: [.095, 249, 412, .65, .56],
  bounce_track: [.14, 352, 605, .94, .55], wall: [.31, 87, 138, .21, .77],
  backstop: [.36, 216, 963, .64, .74], slide: [.48, 108, 171, 1, .42],
  whoosh: [.16, 141, 190, 1, .31], return: [.16, 190, 310, .64, .45],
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
    if (kind === 'whoosh') value = filtered*Math.sin(Math.PI*u)**2
    if (kind === 'slide') value = filtered*.57*Math.sin(Math.PI*u) + body*Math.exp(-30*u)
    if (kind === 'break' && t > .037) value += filtered*Math.exp(-23*(t-.037))
    samples[i] = Math.tanh(value) * Math.min(1, i / 9, (samples.length - i - 1) / 60)
  }
  return buffer
}

export function playEffect(context, master, kit, fallback, cue, seed) {
  const { kind, speed } = cue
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

export async function readKit(context, files) {
  const kit = new Map()
  for (const file of Array.from(files).sort((a,b) => a.name.localeCompare(b.name))) {
    const kind = file.webkitRelativePath.split('/').at(-2)
    if (!Object.hasOwn(voices, kind) || !/\.wav$/i.test(file.name)) continue
    try {
      const sound = await context.decodeAudioData(await file.arrayBuffer())
      if (!kit.has(kind)) kit.set(kind, [])
      kit.get(kind).push(sound)
    } catch { /* A corrupt take leaves the synthesized effect available. */ }
  }
  return kit
}
