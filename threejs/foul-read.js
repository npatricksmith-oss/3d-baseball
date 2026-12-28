import { divesBack } from './field-slide.js'
import { clamp, ease } from './axes.js'
import { ballAt, poseAt } from './tracks.js'

// A hitter and the runners see when a ball is clearly foul (Nathan, #248). The
// simulator sends them on until the foul is called, most of the way to the next
// base on a high one. In the viewer's copy the hitter stays at the plate, or
// stops, and the runners go back. Which balls are "clear" and the times are
// estimates. That hitters stay was read from MLB clips (MOTION-REFERENCES.md).
export const FOUL_READ = Object.freeze({
  // How long after contact anybody can tell, in seconds.
  look: 0.3,
  // They see where it is going: this far ahead of where it is, in seconds.
  ahead: 0.5,
  // The ball is this far outside the line as seen from home, in radians and metres.
  angle: (7 * Math.PI) / 180,
  room: 2,
  // A hitter who can tell this soon after contact does not start for first.
  stays: 0.8,
  // From seeing it until his legs do something about it.
  react: 0.25,
})
const STEP_S = 0.02

export const isFoul = (play) => play.pitch?.call === 'Foul' && play.pitch.contact != null
// Caught in foul ground. The ball stays in play, but the hitter is out.
const foulOut = ({ pitch }) => pitch?.call === 'InPlay' && pitch.contact != null && pitch.fair === false

// When everybody can see that the ball is foul, or null if it stays near the line until the end.
export function foulSeenAt(play) {
  if (!isFoul(play) && !foulOut(play)) return null
  const end = Math.min(play.catches?.[0]?.at ?? Infinity, play.ball.at(-1)[0])
  for (let t = play.pitch.contact + FOUL_READ.look; t <= end; t += STEP_S) {
    const { x, y } = ballAt(play.ball, Math.min(end, t + FOUL_READ.ahead))
    const wide = Math.atan2(Math.abs(x), y) - Math.PI / 4
    if (wide > FOUL_READ.angle && (Math.abs(x) - y) / Math.SQRT2 > FOUL_READ.room) return t
  }
  return null
}

const until = (track, t) => {
  const { position, yaw } = poseAt(track, t)
  return [...track.filter(([at]) => at < t - 0.001), [t, position.toArray(), yaw]]
}

// Cut each man's recording where he sees it. ease-down.js slows him down from
// there and takes him back. Fielders go on as recorded.
export function readFouls(play) {
  const seen = play.actors && play.pitch?.before ? foulSeenAt(play) : null
  if (seen == null) return play
  const foul = isFoul(play)
  // On a foul that is caught the runners tag up as recorded, unless it is the third out.
  const runnersToo = foul || play.pitch.before.outs === 2
  const stop = seen + FOUL_READ.react
  // One who is already sliding or diving finishes that.
  const busy = new Set([
    ...divesBack(play).filter((e) => e.leave < stop + 0.2),
    ...(play.slides ?? []).filter((e) => e.start < stop + 0.2),
  ].map((e) => e.runner))
  let foulStay = null
  const actors = play.actors.map((actor) => {
    const { id, track, fielding } = actor
    if (fielding || track.length < 2 || busy.has(id)) return actor
    if (id !== play.batter) return runnersToo && track.at(-1)[0] > stop + 0.05 ? { ...actor, track: until(track, stop) } : actor
    if (foul && seen <= play.pitch.contact + FOUL_READ.stays) {
      foulStay = id
      return { ...actor, track: track.slice(0, 1) }
    }
    return track.at(-1)[0] > stop + 0.05 ? { ...actor, track: until(track, stop) } : actor
  })
  // What he would have done after that does not happen any more.
  const cut = new Set(actors.filter((a, i) => a !== play.actors[i]).map((a) => a.id))
  const still = (list) => list?.filter((e) => !cut.has(e.runner))
  return {
    ...play, foulSeen: seen, foulStay,
    slides: still(play.slides), divesBack: still(play.divesBack),
    dive: cut.has(play.dive?.runner) ? undefined : play.dive,
    actors: foulStay == null ? actors : roundHitter(play, actors, foulStay),
  }
}

// The recorded hitter is gone when the catcher runs after a pop-up, often
// straight over his place. Now he is still there, so they go round him.
const ROOM_M = 0.95
const BEND_M = 1.7 // the way round starts and ends this far from him
const FINE_S = 0.04

function roundHitter(play, actors, hitter) {
  const [, [x, y]] = actors.find((a) => a.id === hitter).track[0]
  const { contact } = play.pitch
  return actors.map((actor) => {
    if (!actor.fielding || actor.track.length < 2) return actor
    let { track } = actor
    // Coming back he can pass a second time.
    for (let pass = 0; pass < 3; pass++) {
      const next = wayRound(track, x, y, contact, play.catches?.filter((c) => c.id === actor.id) ?? [])
      if (!next) break
      track = next
    }
    return track === actor.track ? actor : { ...actor, track }
  })
}

// One who turns back just there does not go past. He turns a little sooner.
function stayOff(track, x, y, contact, end) {
  const times = new Set(track.map(([t]) => t))
  for (let t = contact + FINE_S; t < end; t += FINE_S) times.add(t)
  return [...times].sort((a, b) => a - b).map((t) => {
    const { position: p, yaw } = poseAt(track, t)
    const gap = Math.hypot(p.x - x, p.y - y)
    const out = t > contact && gap > 0.05 ? Math.max(1, ROOM_M / gap) : 1
    return [t, [x + out * (p.x - x), y + out * (p.y - y), p.z], yaw]
  })
}

export function wayRound(track, x, y, contact, catches) {
  const end = track.at(-1)[0]
  const at = (t) => poseAt(track, t).position
  let near = null
  for (let t = Math.max(contact, track[0][0]); t <= end; t += FINE_S) {
    const p = at(t)
    const gap = Math.hypot(p.x - x, p.y - y)
    if (gap < ROOM_M - 0.02 && (!near || gap < near.gap)) near = { t, p, gap }
  }
  if (!near) return null
  // The way he runs there, and the side of the hitter he is on already.
  const go = at(Math.min(end, near.t + 0.15)).sub(at(near.t - 0.15)).setZ(0)
  let [enter, exit] = [near.t, near.t]
  const inside = (t) => Math.hypot(at(t).x - x, at(t).y - y) < ROOM_M
  while (enter - FINE_S > contact && inside(enter - FINE_S)) enter -= FINE_S
  while (exit + FINE_S < end && inside(exit + FINE_S)) exit += FINE_S
  const unit = (t) => {
    const p = at(t)
    const gap = Math.hypot(p.x - x, p.y - y) || 1
    return { x: (p.x - x) / gap, y: (p.y - y) / gap }
  }
  const [a, b] = [unit(enter), unit(exit)]
  // He is where the recording has him when he takes the ball.
  const takes = catches.some((c) => c.at > enter - FINE_S && c.at < exit + FINE_S)
  if (!takes && (go.length() < 0.05 || a.x * b.x + a.y * b.y > 0)) {
    // He comes near and goes back again. He stays off on the side he comes from
    // and goes back to: one direction all the way, however near he came.
    let way = { x: a.x + b.x, y: a.y + b.y }
    if (Math.hypot(way.x, way.y) < 0.1) way = { x: -a.y, y: a.x }
    const size = Math.hypot(way.x, way.y)
    const times = new Set(track.map(([t]) => t))
    for (let t = enter - FINE_S; t < exit + 2 * FINE_S; t += FINE_S) if (t > contact && t < end) times.add(t)
    return [...times].sort((c, d) => c - d).map((t) => {
      const { position: p, yaw } = poseAt(track, t)
      const [rx, ry] = [p.x - x, p.y - y]
      const short = ROOM_M ** 2 - rx * rx - ry * ry
      if (short <= 0 || t <= contact || t < enter - FINE_S || t > exit + FINE_S) return [t, [p.x, p.y, p.z], yaw]
      const along = (rx * way.x + ry * way.y) / size
      const push = Math.sqrt(short + along * along) - along
      return [t, [p.x + (push * way.x) / size, p.y + (push * way.y) / size, p.z], yaw]
    })
  }
  if (go.length() < 0.05) return stayOff(track, x, y, contact, end)
  go.normalize()
  const across = { x: go.y, y: -go.x }
  const along = (p) => (p.x - near.p.x) * go.x + (p.y - near.p.y) * go.y
  const off = (near.p.x - x) * across.x + (near.p.y - y) * across.y
  const side = off < 0 ? -1 : 1
  const push = side * ROOM_M - off
  // He is on his recorded place where he starts and wherever he has the ball.
  const start = -along(at(contact))
  const before = clamp(start, 0.4, BEND_M)
  const fixed = catches.map((c) => along(at(c.at))).filter((s) => s > 0)
  const after = clamp(Math.min(BEND_M, ...fixed), 0.4, BEND_M)
  // Only while he goes past, however slowly, not when he comes that way again later.
  let [from, to] = [near.t, near.t]
  while (from > contact && along(at(from)) > -before) from -= FINE_S
  while (to < end && along(at(to)) < after) to += FINE_S
  const beside = start < before
  const times = new Set(track.map(([t]) => t))
  for (let t = from; t < Math.min(end, to); t += FINE_S) if (t > contact) times.add(t)
  return [...times].sort((a, b) => a - b).map((t) => {
    const { position: p, yaw } = poseAt(track, t)
    const s = along(p)
    const passing = s < 0 ? ease(s, -before, 0) : 1 - ease(s, 0, after)
    // Beside him from the start, the catcher moves aside bit by bit.
    const share = t < from || t > to ? 0 : beside ? passing * ease(t, contact, near.t) : passing
    return [t, [p.x + push * share * across.x, p.y + push * share * across.y, p.z], yaw]
  })
}
