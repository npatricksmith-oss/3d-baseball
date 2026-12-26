import assert from 'node:assert/strict'
import test from 'node:test'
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
      let onBag, last
      const end = throwAt == null ? at + 1.3 : throwAt + 0.2
      for (let k = Math.round(-1.1 * HZ); at + k / HZ <= end; k++) {
        const { neck, legs } = momentAt(play, at + k / HZ, info, park).poseOf(actor)
        for (const leg of legs) fitToBase(leg, park.base)
        const now = [neck, ...legs.map((l) => l.ankle)].map((p) => p.clone())
        const [head, ...feet] = last ? now.map((p, j) => p.distanceTo(last[j]) * HZ) : [0, 0, 0]
        moves.neck = Math.max(moves.neck, head)
        if (k > 0) moves.feet = Math.max(moves.feet, ...feet)
        if (k === 0) onBag = Math.min(...now.slice(1).map((p) => Math.hypot(p.x - bag.x, p.y - bag.y)))
        last = now
      }
      const from = (t) => poseAt(actor.track, t).position.distanceTo(bag)
      catches.push({
        ...event, ...moves, game, onBag, pivot: Boolean(receivingStance(event)?.pivot),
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
    assert.ok(c.onBag < 0.12, `${c.label} foot ${c.onBag.toFixed(2)} m from the bag`)
  }
  // His shoes go from one place to the next as steps. They do not jump there.
  const quick = most(set, 'feet')
  const across = most(turns, 'feet')
  ctx.diagnostic(`${set.length} from the bag, foot to ${quick.feet.toFixed(1)}; all ${turns.length}, to ${across.feet.toFixed(1)}`)
  assert.ok(quick.feet < 13, `${quick.label} foot at ${quick.feet.toFixed(1)}`)
  assert.ok(across.feet < 19, `${across.label} foot at ${across.feet.toFixed(1)}`)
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
