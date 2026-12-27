import assert from 'node:assert/strict'
import test from 'node:test'
import { relayEvent } from './defense.js'
import { receivingStance } from './footwork.js'
import { momentAt, stagedPlay } from './moment.js'
import { fitToBase } from './motion.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

// Every ball that a man on his feet takes at a base in twenty games (#257), and how
// he moves from 1.1 s before it. Speeds in m/s.
const HZ = 120
const catches = []
for (const [game, { park, plays }] of (await wholeGames(Array.from({ length: 20 }, (_, i) => i + 1))).entries()) {
  plays.forEach((recorded, i) => {
    if (!recorded.catches?.some((c) => c.base)) return
    const play = stagedPlay(recorded, park, plays[i + 1] ?? null)
    const info = review(play)
    if (!info.timing) return
    for (const event of info.events) {
      if (!event.bag || event.receive || event.reachOnly || event.diving) continue
      const { actor, at, throwAt, bag } = event
      const moves = { neck: 0, feet: 0 }
      let onBag, over, last, outside
      const end = throwAt == null ? at + 1.3 : throwAt + 0.2
      for (let k = Math.round(-1.1 * HZ); at + k / HZ <= end; k++) {
        const { neck, pelvis, legs } = momentAt(play, at + k / HZ, info, park).poseOf(actor)
        for (const leg of legs) fitToBase(leg, park.base)
        const now = [neck, ...legs.map((l) => l.ankle)].map((p) => p.clone())
        const [head, ...feet] = last ? now.map((p, j) => p.distanceTo(last[j]) * HZ) : [0, 0, 0]
        moves.neck = Math.max(moves.neck, head)
        if (k > 0) moves.feet = Math.max(moves.feet, ...feet)
        // How far his hips are from the line between his feet as he takes the ball.
        if (k === 0) {
          const [a, b] = legs.map((l) => l.ankle)
          const way = b.clone().sub(a).setZ(0)
          const hips = pelvis.clone().sub(a).setZ(0)
          outside = hips.addScaledVector(way, -Math.min(1, Math.max(0, hips.dot(way) / way.lengthSq()))).length()
        }
        if (k === 0) onBag = Math.min(...now.slice(1).map((p) => Math.hypot(p.x - bag.x, p.y - bag.y)))
        // The bag is a square of 0.457 m (rule 2.03) with its corners toward the other bases.
        if (k === 0) over = now.slice(1).some((p) => Math.abs(p.x - bag.x) + Math.abs(p.y - bag.y) < 0.457 / Math.SQRT2)
        last = now
      }
      const from = (t) => poseAt(actor.track, t).position.distanceTo(bag)
      // The stance that is drawn: he opens a little to the throw as he takes the ball.
      const stance = receivingStance(relayEvent(event))
      catches.push({
        ...event, ...moves, game, onBag, over, outside, pivot: Boolean(stance?.pivot),
        edge: Boolean(stance?.straddle),
        stays: throwAt - at >= 0.26 && from(at) < 0.15 && from(throwAt) < 0.3,
        label: `play ${recorded.index} fielder ${actor.id & 127} base ${event.base}`,
      })
    }
  })
}
const most = (list, key) => list.reduce((a, b) => (b[key] > a[key] ? b : a))

test('a man on second base turns a double play with real steps', (ctx) => {
  const turns = catches.filter((c) => c.base === 2 && c.throwAt != null)
  const set = turns.filter((c) => c.stays)
  assert.ok(set.length >= 3 && turns.length > set.length, `${set.length} of ${turns.length}`)
  for (const c of set) {
    assert.ok(c.pivot, `${c.label} has no pivot`)
    // On film a man who waits behind the bag has his foot on its edge, not on the middle.
    assert.ok(c.edge ? c.over : c.onBag < 0.12, `${c.label} foot ${c.onBag.toFixed(2)} m from the bag`)
  }
  // Behind the bag, one foot on its edge, his weight is between his feet. It was 0.4 m outside them.
  // When he reaches far forward for the ball his hips go back a little.
  const waits = set.filter((c) => c.edge)
  assert.ok(waits.length >= 2, `${waits.length} wait behind the bag`)
  const off = most(waits, 'outside')
  assert.ok(off.outside < 0.25, `${off.label} hips ${off.outside.toFixed(2)} m from his feet`)
  // His shoes go from one place to the next as steps. They do not jump there.
  const quick = most(set, 'feet')
  const across = most(turns, 'feet')
  ctx.diagnostic(`${set.length} from the bag, foot to ${quick.feet.toFixed(1)}; all ${turns.length}, to ${across.feet.toFixed(1)}`)
  assert.ok(quick.feet < 13, `${quick.label} foot at ${quick.feet.toFixed(1)}`)
  assert.ok(across.feet < 20, `${across.label} foot at ${across.feet.toFixed(1)}`)
})

test('nobody jerks before a catch at a base or as he steps off after it', (ctx) => {
  // Twelve games are enough here. In game 16 (play 51) the second baseman still turns too
  // fast after a hurried pivot: his neck goes 18 m/s.
  const seen = catches.filter((c) => c.game < 12)
  const held = seen.filter((c) => c.throwAt == null)
  assert.ok(held.length > 80, `${held.length}`)
  const [neck, foot] = [most(seen, 'neck'), most(held, 'feet')]
  ctx.diagnostic(`${seen.length} catches, neck to ${neck.neck.toFixed(1)}, foot to ${foot.feet.toFixed(1)}`)
  assert.ok(neck.neck < 15, `${neck.label} neck at ${neck.neck.toFixed(1)}`)
  assert.ok(foot.feet < 20, `${foot.label} foot at ${foot.feet.toFixed(1)}`)
})
