import test from 'node:test'
import assert from 'node:assert/strict'
import { playerPose } from './defense.js'
import { walls } from './ease-down.js'
import { receivingStance } from './footwork.js'
import { soleHeight } from './legs.js'
import { fitToBase, forward } from './motion.js'
import { profile } from './profiles.js'
import { wholeGame as averageGame } from './pool-games.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
import { stealCover } from './steal-cover.js'
import { poseAt } from './tracks.js'
import { offTheWall } from './wall-room.js'

// Issue #203. Everyone is found by what he does, in whole games.
const games = [1, 4].map(wholeGame)

function* players(keep) {
  for (const { park, plays } of games) {
    for (const play of plays) {
      const { timing, events } = review(play)
      const contact = timing?.contact ?? events[0]?.at ?? play.ball.at(-1)[0]
      for (const actor of play.actors) {
        if (actor.id === play.batter || !keep(actor, play, park)) continue
        const pose = (t) => playerPose(play, actor, t, contact, events, park.base)
        yield { park, play, actor, events, contact, pose, label: `play ${play.index} (${play.summary}) actor ${actor.id}` }
      }
    }
  }
}

// The thigh and the shin as drawn, with the shoe set on the bag, against his own.
function drawnLength(leg, base) {
  fitToBase(leg, base)
  return (leg.hip.distanceTo(leg.knee) + leg.knee.distanceTo(leg.ankle)) / (2 * leg.length)
}

test('the legs of pitchers and fielders keep their own length', (ctx) => {
  let longest = 0
  const seen = { pitcher: 0, thrower: 0 }
  // Every pitcher, and every fielder who takes the ball.
  const busy = (actor, play) => actor.fielding &&
    ((actor.id & 127) === 1 || review(play).events.some((e) => e.actor === actor))
  for (const { park, play, actor, events, pose, label } of players(busy)) {
    const pitcher = (actor.id & 127) === 1
    seen[pitcher ? 'pitcher' : 'thrower']++
    const own = events.filter((e) => e.actor === actor)
    const [from, to] = pitcher ? [-1.4, 1.2] : [own[0].at - 0.6, (own.at(-1).throwAt ?? own.at(-1).at) + 0.5]
    for (let t = from; t <= to; t += 1 / 30) {
      const p = pose(t)
      if (p.slide || p.dive || p.pelvis.z < 0.35) continue
      for (const leg of p.legs) {
        const drawn = drawnLength(leg, park.base)
        longest = Math.max(longest, drawn)
        assert.ok(drawn < 1.08, `${label}, t=${t.toFixed(2)}: leg drawn at ${(100 * drawn).toFixed(1)}% of its length`)
      }
    }
  }
  assert.ok(seen.pitcher && seen.thrower, 'no pitchers or no fielders with the ball')
  ctx.diagnostic(`${seen.pitcher} pitchers, ${seen.thrower} fielders, longest leg ${(100 * longest).toFixed(1)}%`)
})

// Issue #725. More games, to have wide throws on steals and left-handed men at first,
// with the players of an exhibition and with average ones.
test('a man who stretches for a throw or covers a steal stands on legs of his own length', (ctx) => {
  const seen = { left: 0, right: 0, covers: 0, wide: 0 }
  let longest = 0
  for (const { park: { base }, plays } of [...games, ...[2, 9, 10].map(wholeGame), ...[1, 2].map(averageGame)]) {
    for (const play of plays) {
      const { timing, events } = review(play)
      for (const event of events) {
        const { actor, at } = event
        // Draw him first, as the scene does: his feet are planned from where he looks.
        playerPose(play, actor, at, timing?.contact ?? events[0].at, events, base)
        const cover = stealCover(play, actor, event, base)
        if (!cover && !receivingStance(event)) continue
        if (cover) {
          seen.covers++
          if (cover.step.length() > 0.9) seen.wide++
        } else seen[event.throwingSide > 0 ? 'right' : 'left']++
        const label = `play ${play.index} (${play.summary}) actor ${actor.id}`
        const [from, to] = cover ? [cover.rest - 0.4, cover.tag + 0.5] : [at - 0.5, at + 0.7]
        let last
        let hung = 0
        for (let t = from; t <= Math.min(to, play.duration); t += 1 / 60) {
          const { legs } = playerPose(play, actor, t, timing?.contact ?? events[0].at, events, base)
          const shoes = legs.map((leg) => leg.ankle.clone())
          // He gets there in steps, not hanging over the dirt with his feet trailing.
          const off = cover && t > cover.rest && t < cover.tag && legs.every((l) => l.ankle.z - soleHeight(l.heel) > 0.02)
          hung = off ? hung + 1 / 60 : 0
          assert.ok(hung < 0.1, `${label}, t=${t.toFixed(2)}: both shoes off the ground for ${hung.toFixed(2)} s`)
          for (const [i, leg] of legs.entries()) {
            const drawn = drawnLength(leg, base)
            longest = Math.max(longest, drawn)
            assert.ok(drawn < 1.04, `${label}, t=${t.toFixed(2)}: leg drawn at ${(100 * drawn).toFixed(1)}% of its length`)
            // He steps to a wide throw. A shoe flat on the dirt does not slide there.
            if (!cover || !last || t < cover.rest || t > cover.tag) continue
            const [now, before] = [shoes[i], last[i]]
            if (Math.max(now.z, before.z) > 0.0935) continue
            const slid = 60 * Math.hypot(now.x - before.x, now.y - before.y)
            assert.ok(slid < 1, `${label}, t=${t.toFixed(2)}: his shoe slides at ${slid.toFixed(1)} m/s`)
          }
          last = shoes
        }
      }
    }
  }
  for (const [kind, count] of Object.entries(seen)) assert.ok(count, `no examples: ${kind}`)
  ctx.diagnostic(`${JSON.stringify(seen)}, longest leg ${(100 * longest).toFixed(1)}%`)
})

test('a runner shuffles off his base with his feet near each other', (ctx) => {
  let runners = 0
  let widest = 0
  for (const { actor, contact, pose, label } of players((a) => !a.fielding && a.track[0][0] < 0)) {
    runners++
    const { stature } = profile(actor)
    for (let t = actor.track[0][0]; t < Math.min(contact, 0.45); t += 1 / 60) {
      const [left, right] = pose(t).legs.map((leg) => leg.ankle)
      const apart = Math.hypot(left.x - right.x, left.y - right.y) / stature
      widest = Math.max(widest, apart)
      assert.ok(apart < 1.36, `${label}, t=${t.toFixed(2)}: feet ${apart.toFixed(2)} statures apart`)
    }
  }
  assert.ok(runners, 'no runners with a lead')
  ctx.diagnostic(`${runners} leads, widest step ${widest.toFixed(2)} at standard stature`)
})

test('no part of a fielder at the wall is drawn inside it', () => {
  const room = (park, p) => {
    let best = { gap: Infinity }
    for (const { from, to, height } of walls(park)) {
      const [dx, dy] = [to[0] - from[0], to[1] - from[1]]
      const u = Math.max(0, Math.min(1, ((p.x - from[0]) * dx + (p.y - from[1]) * dy) / (dx * dx + dy * dy)))
      const gap = Math.hypot(p.x - from[0] - u * dx, p.y - from[1] - u * dy)
      if (gap < best.gap) best = { gap, height, from, dx, dy }
    }
    return best
  }
  let throws = 0
  const close = (actor, play, park) => actor.fielding && (actor.id & 127) >= 7 &&
    actor.track.some(([, [x, y]]) => room(park, { x, y }).gap < 1)
  for (const { park, actor, events, play, contact, pose, label } of players(close)) {
    if (events.some((e) => e.actor === actor && e.throwAt != null &&
      room(park, poseAt(actor.track, e.throwAt).position).gap < 1)) throws++
    for (let t = 0; t < play.duration; t += 1 / 30) {
      const root = poseAt(actor.track, t).position
      if (room(park, root).gap > 1.8) continue
      const p = offTheWall(pose(t), actor, t, park, events, play, contact)
      const parts = {
        neck: p.neck, pelvis: p.pelvis,
        ...Object.fromEntries(p.arms.flatMap((a, i) => [['shoulder' + i, a.shoulder], ['elbow' + i, a.elbow], ['hand' + i, a.hand]])),
        ...Object.fromEntries(p.legs.flatMap((l, i) => [['hip' + i, l.hip], ['knee' + i, l.knee], ['ankle' + i, l.ankle],
          ['toe' + i, l.ankle.clone().addScaledVector(forward(l.toe), 0.19)]])),
      }
      for (const [name, at] of Object.entries(parts)) {
        const { height, from, dx, dy } = room(park, at)
        if (at.z > height - 0.1) continue
        const side = (q) => Math.sign(dx * (q.y - from[1]) - dy * (q.x - from[0]))
        assert.ok(side(at) === side(root), `${label}, t=${t.toFixed(2)}: his ${name} is in the wall`)
      }
    }
  }
  assert.ok(throws, 'no outfielder throws from the foot of the wall')
})
