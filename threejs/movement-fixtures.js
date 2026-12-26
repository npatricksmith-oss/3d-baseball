// Test input selectors. Keep all occurrences within the sampled reels and
// stop the test if the action disappears from the sample.
import { Vector3 } from 'three'
import { exportReplay, wholeGames } from './pool-games.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

export function matching(items, action, predicate) {
  const found = items.filter(predicate)
  if (!found.length) throw new Error('No examples of ' + action)
  return found
}

export function reels(...seeds) {
  return seeds.flatMap((seed) => exportReplay(seed).plays)
}

// A rare action: read one game after another until some of them have it, so
// the check does not depend on which games still do.
const searches = new Map()
export function firstWith(action, predicate, seed = 1, wanted = 2, games = 150) {
  if (!searches.has(action)) {
    const found = []
    for (const last = seed + games; seed < last && found.length < wanted; seed++)
      found.push(...reels(seed).filter(predicate))
    searches.set(action, matching(found, action, () => true))
  }
  return structuredClone(searches.get(action))
}

// Whole games `seeds`, then the next ones after them until one of the games
// has each kind of play in `kinds`. A test of a rare play reads these, so that
// it does not depend on which games still have it.
export async function gamesUntil(seeds, kinds, limit = 100, whole = wholeGames) {
  const games = await whole(seeds)
  const missing = () => kinds.filter((has) => !games.some(has))
  let next = Math.max(...seeds) + 1
  for (const last = next + limit; missing().length && next < last; next += 4) {
    const more = await whole([next, next + 1, next + 2, next + 3])
    const lacking = missing()
    games.push(...more.filter((game) => lacking.some((has) => has(game))))
  }
  return games
}

// He stays down with the ball long enough to see him there. One who dived, knocked
// the ball down and picks it up from the ground can be on his way up already.
export function staysDown({ heldAt, riseAt }) {
  return riseAt - heldAt > 0.86
}

// A pivot by a man standing on second. One who takes the feed on the run
// crosses the bag with other steps.
export function relays() {
  const second = new Vector3(0, 27.432 * Math.SQRT2, 0)
  return firstWith('a relay at second to first', ({ catches = [], actors }) =>
    catches.some((e, i) => {
      if (e.base !== 2 || !e.throwAt || catches[i + 1]?.base !== 1) return false
      const { track } = actors.find((a) => a.id === e.id)
      return [e.at, e.throwAt + 0.32].every((t) => poseAt(track, t).position.distanceTo(second) < 0.12)
    }), 136, 3)
}

export function firstToHome(play) {
  return play.actors.filter((a) => !a.fielding && a.id !== play.batter &&
    a.track[0][1][0] > 10 && Math.hypot(...a.track.at(-1)[1]) < 0.5)
}

export function scoringDoubles() {
  return firstWith('a double scoring a runner from first',
    (p) => /\bdouble to\b/i.test(p.summary) && firstToHome(p).length, 28, 1)
}

function walksBack(p) {
  if (!/\bsingle to\b/i.test(p.summary)) return false
  const { track } = p.actors.find((a) => a.id === p.batter)
  const [, [x, y]] = track.at(-1)
  return x > 10 && track.some(([, [a, b]]) => a + b > x + y + 4)
}

export function overruns(plays) {
  return matching(plays, 'a single followed by a walk back to first', walksBack)
}

// An infield single, run out straight through the bag at full speed, and the walk back.
const beatOut = (p) => walksBack(p) && /\bsingle to (the (pitcher|catcher)|first|second|third|short)\b/i.test(p.summary)

export function beatenOut() {
  return firstWith('an infield single followed by a walk back to first', beatOut, 1, 5)
}

// One such play by a hitter from each side of the plate (third-base side first).
export function overrunsFromBothBoxes() {
  return [-1, 1].flatMap((side) => firstWith(
    `an infield single from box ${side} followed by a walk back to first`,
    (p) => beatOut(p) && Math.sign(p.actors.find((a) => a.id === p.batter).track[0][1][0]) === side,
    1, 1,
  ))
}

// Hitters who run through first on a single, stop and walk back. Several
// games, so the checks see both boxes and more than one pace.
const walkBackPools = new Map()
export function walkBacks(...seeds) {
  if (!seeds.length) return firstWith('a single followed by a walk back to first', walksBack, 1, 4)
  const key = seeds.join()
  if (!walkBackPools.has(key)) walkBackPools.set(key, overruns(reels(...seeds)))
  return walkBackPools.get(key)
}

// Where a runner who went through first stops and turns back: the farthest
// point of his route down the line.
export function turnaround(actor) {
  let far = actor.track[0]
  for (const knot of actor.track) if (knot[1][0] + knot[1][1] > far[1][0] + far[1][1]) far = knot
  return far[0]
}

// When he comes to the bag: the nearest point of the first stretch of his
// route that passes within 0.22 m of it. At full speed the recorded points
// are 0.7 m apart, so the bag can lie between two of them.
export function arrival(actor, bag) {
  const { track } = actor
  for (let i = 1; i < track.length; i++) {
    const [[t0, [x0, y0]], [t1, [x1, y1]]] = [track[i - 1], track[i]]
    if (t1 <= 1) continue
    const [dx, dy] = [x1 - x0, y1 - y0]
    const length = dx * dx + dy * dy
    const f = length ? Math.min(1, Math.max(0, ((bag.x - x0) * dx + (bag.y - y0) * dy) / length)) : 0
    if (Math.hypot(x0 + f * dx - bag.x, y0 + f * dy - bag.y) < 0.22) return t0 + f * (t1 - t0)
  }
  throw new Error('The route does not reach the expected base')
}
