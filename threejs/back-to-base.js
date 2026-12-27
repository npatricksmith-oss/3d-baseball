import { Vector3 as V } from 'three'
import { clamp } from './motion.js'
import { poseAt } from './tracks.js'

// After a pitch that nobody hits, the recording takes a runner back to where he
// led from and stops. On film he goes on to his base: he comes back a step or two
// with his chest to the catcher while the ball can still be thrown behind him, then
// turns and walks to the base with his arms loose (Santander, 2024-06-24, after two
// foul balls; clip in MOTION-REFERENCES.md). Nathan saw ours shuffle,
// crouch and stop 4 m short, and stand on the base when the next pitch began.
// Only the viewer's copy changes.

// He turns this long after he has started back, in seconds [E].
export const SHUFFLE_BACK_S = 0.75
// A brisk walk, m/s, and the jog of a man who is far off when the ball is back [E].
export const WALK_BACK_MPS = 1.8
const JOG_BACK_MPS = 2.8
// From the end of the recording he has about this long, in seconds: the pitcher
// needs most of it to get the ball back and set himself.
const BACK_WITHIN_S = 2.6
const LEAST_M = 0.6
// He walks round a man who stands in his way: this far from him, bowing his path
// by the first of these distances that does it, m.
const ROOM_M = 0.95
const BOWS = [0, 0.4, -0.4, 0.7, -0.7, 1, -1, 1.4, -1.4]
// He closes his feet on the base and turns to the infield before the next pitch, s [E].
export const ON_BASE_S = 0.6
const DT = 0.05

const place = (track, t) => poseAt(track, t).position

// The moment he turns for his base, or null for a man who does not go back to it.
function turnsAt(track, bag, until) {
  const away = (t) => { const p = place(track, t); return Math.hypot(p.x - bag.x, p.y - bag.y) }
  const end = track.at(-1)[0]
  let far = 0
  for (let t = 0; t <= end; t += 0.02) if (away(t) > away(far)) far = t
  const last = away(end)
  if (end < 0.3 || away(far) > 14 || last > away(far) + 0.01) return null
  // Still on his way out, or already back.
  if (far >= end - 0.02 && away(end) - away(end - 0.1) > 0.02) return null
  if (last < LEAST_M) return null
  return Math.min(far + SHUFFLE_BACK_S, Math.max(far, until))
}

function walk(track, from, bag, until, bow = 0) {
  const start = place(track, from)
  const before = place(track, from - 0.1)
  const p = new V(start.x, start.y, 0)
  const z = start.z
  const yaw = track.at(-1)[2]
  const line = bag.clone().sub(p).setZ(0)
  const long = line.length()
  line.normalize()
  const side = new V(-line.y, line.x, 0)
  const pace = clamp(long / Math.max(0.5, until - from - 0.6), WALK_BACK_MPS, JOG_BACK_MPS)
  let speed = Math.max(0.3, start.clone().sub(before).setZ(0).dot(line) / 0.1)
  let gone = 0
  const knots = []
  for (let t = from + DT; gone < long - 0.01 && knots.length < 200; t += DT) {
    const left = long - gone
    const most = Math.min(pace, 0.25 + Math.sqrt(2 * 1.6 * left))
    speed = speed > most ? Math.max(most, speed - 4 * DT) : Math.min(most, speed + 2 * DT)
    gone = Math.min(long, gone + speed * DT)
    const spot = p.clone().addScaledVector(line, gone).addScaledVector(side, bow * Math.sin(Math.PI * (gone / long) ** 1.3))
    knots.push([t, [spot.x, spot.y, z], yaw])
  }
  return knots
}

// The way with the most room, or the straightest that has enough.
function clearest(play, actor, from, bag, until) {
  const others = play.actors.filter((a) => a !== actor && a.track?.length)
  let best = null
  for (const bow of BOWS) {
    const knots = walk(actor.track, from, bag, until, bow)
    let room = Infinity
    for (const [t, [x, y]] of knots)
      for (const other of others) {
        const p = place(other.track, t)
        room = Math.min(room, Math.hypot(p.x - x, p.y - y))
      }
    if (!best || room > best.room + 0.02) best = { knots, room }
    if (room >= ROOM_M) break
  }
  return best.knots
}

const UNHIT = ['Ball', 'CalledStrike', 'SwingingStrike']

export function backToBase(play, base) {
  const { pitch } = play
  if (!pitch?.before || !pitch.after || pitch.contact != null || pitch.hitBatter || !UNHIT.includes(pitch.call)) return play
  const { before, after } = pitch
  if (after.outs >= 3 || after.inning !== before.inning || after.top !== before.top) return play
  const d = base / Math.SQRT2
  const bags = [new V(d, d, 0), new V(0, 2 * d, 0), new V(-d, d, 0)]
  const recorded = play.recordedEnd ?? play.duration
  let end = play.duration
  let changed = false
  const actors = play.actors.map((actor) => {
    const at = before.bases.indexOf(actor.id)
    if (actor.fielding || at < 0 || after.bases[at] !== actor.id) return actor
    if (play.slides?.some((s) => s.runner === actor.id)) return actor
    const from = turnsAt(actor.track, bags[at], recorded)
    if (from == null) return actor
    const knots = clearest(play, actor, from, bags[at], recorded + BACK_WITHIN_S)
    if (!knots.length) return actor
    changed = true
    const { position } = poseAt(actor.track, from)
    const kept = actor.track.filter(([t]) => t < from - 0.001)
    const [there, spot, yaw] = knots.at(-1)
    const track = [...kept, [from, position.toArray(), yaw], ...knots, [there + ON_BASE_S, spot, yaw]]
    end = Math.max(end, there + ON_BASE_S)
    return { ...actor, track, turnsBack: from, backOn: there }
  })
  return changed ? { ...play, recordedEnd: recorded, duration: end, walkedBack: end, actors } : play
}
