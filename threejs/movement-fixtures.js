// Test input selectors. Keep all occurrences within the sampled reels and
// stop the test if the action disappears from the sample.
import { exportReplay } from './replay-fixtures.js'
import { review } from './review.js'

export function matching(items, action, predicate) {
  const found = items.filter(predicate)
  if (!found.length) throw new Error('No examples of ' + action)
  return found
}

export function reels(...seeds) {
  return seeds.flatMap((seed) => exportReplay(seed).plays)
}

export function relays() {
  return matching(reels(97), 'a relay at second to first', (p) => {
    const { events } = review(p)
    return events.some((e, i) => e.base === 2 && e.throwAt && events[i + 1]?.base === 1)
  })
}

export function firstToHome(play) {
  return play.actors.filter((a) => !a.fielding && a.id !== play.batter &&
    a.track[0][1][0] > 10 && Math.hypot(...a.track.at(-1)[1]) < 0.5)
}

export function scoringDoubles() {
  return matching(reels(28), 'a double scoring a runner from first',
    (p) => /\bdouble to\b/i.test(p.summary) && firstToHome(p).length)
}

export function overruns(plays) {
  return matching(plays, 'a single followed by a walk back to first', (p) => {
    if (!/\bsingle to\b/i.test(p.summary)) return false
    const { track } = p.actors.find((a) => a.id === p.batter)
    const [, [x, y]] = track.at(-1)
    return x > 10 && track.some(([, [a, b]]) => a + b > x + y + 4)
  })
}

export function arrival(actor, bag) {
  const knot = actor.track.find(([t, [x, y]]) => t > 1 && Math.hypot(x - bag.x, y - bag.y) < 0.22)
  if (!knot) throw new Error('The route does not reach the expected base')
  return knot[0]
}
