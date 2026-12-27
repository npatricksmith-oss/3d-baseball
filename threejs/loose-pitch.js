import { ease } from './motion.js'

// The catcher runs straight to a pitch that got away from him, and the
// simulation has nobody in his way. In the viewer the hitter still stands in
// the box, so the catcher goes round him, on the side that is nearer to his way.
const ROOM_M = 1.05

export function roundHitter(play) {
  if (!play.pitch?.loose) return play
  const hitter = play.actors.find((a) => a.id === play.batter)
  const catcher = play.actors.find((a) => a.fielding && (a.id & 127) === 2)
  if (!hitter || !(catcher?.track.length > 2)) return play
  const [hx, hy] = hitter.track[0][1]
  const [x0, y0] = catcher.track[0][1]
  // Where he has the ball: the farthest place from where he knelt.
  const away = ([, [x, y]]) => Math.hypot(x - x0, y - y0)
  const far = catcher.track.reduce((a, b) => (away(b) > away(a) ? b : a))
  const length = away(far)
  if (length < 0.5) return play
  const [ux, uy] = [(far[1][0] - x0) / length, (far[1][1] - y0) / length]
  const along = (hx - x0) * ux + (hy - y0) * uy
  const aside = (hx - x0) * -uy + (hy - y0) * ux
  // There is no way round to a ball that lies beside the hitter.
  const short = (ROOM_M - Math.abs(aside)) * ease(length - along, 0, 1.5)
  if (short <= 0 || along < 0 || along > length) return play
  const side = aside > 0 ? -1 : 1
  const track = catcher.track.map(([t, [x, y, z], ...rest]) => {
    const gone = (x - x0) * ux + (y - y0) * uy
    const near = Math.cos(Math.PI / 2 * Math.min(1, Math.abs(gone - along) / (2 * ROOM_M))) ** 2
    const by = side * short * near * ease(gone, 0, 0.6 * along) * (1 - ease(gone, length - 0.6, length))
    return [t, [x - uy * by, y + ux * by, z], ...rest]
  })
  return { ...play, actors: play.actors.map((a) => (a === catcher ? { ...a, track } : a)) }
}

// When the catcher has gone by the hitter, or null if his way does not lead past him.
export function goneBy(play) {
  const recorded = play.source ?? play
  if (roundHitter(recorded) === recorded) return null
  const [hx, hy] = play.actors.find((a) => a.id === play.batter).track[0][1]
  const { track } = play.actors.find((a) => a.fielding && (a.id & 127) === 2)
  const off = ([, [x, y]]) => Math.hypot(x - hx, y - hy)
  return track.reduce((a, b) => (off(b) < off(a) ? b : a))[0]
}
