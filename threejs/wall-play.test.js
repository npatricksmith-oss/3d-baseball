import assert from 'node:assert/strict'
import test from 'node:test'
import { playerPose } from './defense.js'
import { nearest, walls } from './ease-down.js'
import { fieldingEvents } from './events.js'
import { gamesUntil } from './movement-fixtures.js'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'
import { meetTheWall, wallPlan } from './wall-play.js'

// Every man who comes to a wall in a game (#253), found by where he goes.
const found = new WeakMap()
function atWalls(game) {
  if (found.has(game)) return found.get(game)
  const { park, plays } = game
  const men = []
  found.set(game, men)
  const sides = walls(park).filter((w) => w.height > 0.6)
  const gapAt = ({ x, y }) => Math.min(...sides.map((w) => nearest(w.from, w.to, x, y)))
  for (const recorded of plays) {
    if (recorded.pitch?.call !== 'InPlay') continue
    if (!recorded.actors.some((a) => a.fielding && a.track.some(([, [x, y]]) => gapAt({ x, y }) < 1.2))) continue
    const play = stagedPlay(recorded, park)
    const info = review(play)
    const contact = info.timing.contact
    for (const actor of play.actors.filter((a) => a.fielding)) {
      const route = []
      for (let t = contact; t <= play.duration; t += 1 / 30) route.push([t, gapAt(poseAt(actor.track, t).position)])
      if (!route.some(([, gap]) => gap < 1.2)) continue
      men.push({
        play, park, actor, contact, gapAt, route, info,
        own: fieldingEvents(play, contact).filter((e) => e.actor === actor && !e.reachOnly),
        plan: wallPlan(play, actor, park, info.events, contact),
        moment: (t) => momentAt(play, t, info, park),
        pose: (t) => momentAt(play, t, info, park).poseOf(actor),
        label: `play ${recorded.index} (${recorded.summary}) fielder ${actor.id & 127}`,
      })
    }
  }
  return men
}

// The moments in which he stands at a wall under a ball in the air. None when he has to
// get ready for it, or when the wall is not on the side of his free hand.
function waitsAt({ play, contact, route, own, info, plan }) {
  // Until he has to get ready for it, or until nobody can catch it any more.
  const taken = Math.min(...info.events.map((e) => e.at), ...play.ball.filter(([t, p]) => t > contact + 0.2 && p[2] < 0.15).map(([t]) => t), play.duration)
  if (own.some((e) => e.at === taken && (!e.caughtInAir || e.diving))) return []
  const there = route.filter(([t, gap]) => t < taken - 0.5 && gap < 0.75).map(([t]) => t)
  return there.length < 5 || there.some((t) => plan.reaches(t) < 0.9) ? [] : there
}

// The moments in which he comes to a wall too fast to stop, with his speed.
function hitsAt({ route, own, actor }) {
  return route.flatMap(([at, gap], i) => {
    if (i < 4 || i >= route.length - 30) return []
    const speed = (route[i - 4][1] - gap) * 30 / 4
    if (gap > 0.42 || route[i - 1][1] <= 0.42 || speed < 2.6) return []
    // He has no time for it just before or after he takes or throws the ball.
    if (own.some((e) => [e.at, e.throwAt].some((s) => s != null && s > at - 0.55 && s < at + 1.6) || e.riseAt > at - 0.6)) return []
    // Nor does he come back off it if he goes on along it.
    const stops = [at + 0.2, at + 0.6].map((s) => poseAt(actor.track, s).position)
    if (stops[0].distanceTo(stops[1]) > 0.7 || route.slice(i, i + 24).some(([, g]) => g > 0.6)) return []
    return [{ at, speed }]
  })
}
const span = (from, to, step = 1 / 30) => Array.from({ length: Math.max(0, Math.floor((to - from) / step) + 1) }, (_, i) => from + i * step)
const handOut = (man, at) => !span(at - 0.3, at + 0.4).some((t) => man.plan.reaches(t) < 0.95)

// Sixteen games, and more until somebody waits at a wall. One who goes into it with a
// hand out is rarer still, so that test can read on.
const first = Array.from({ length: 16 }, (_, i) => i + 1)
const waited = (game) => atWalls(game).some((man) => waitsAt(man).length)
const goesIn = (game) => atWalls(game).some((man) => hitsAt(man).some(({ at }) => handOut(man, at)))
const men = (await gamesUntil(first, [waited], 100, wholeGames)).flatMap(atWalls)
const palm = (man, t) => {
  const pose = man.pose(t)
  return man.gapAt(pose.arms[1 - pose.gloveArm].hand)
}

test('a man at a wall under a ball in the air has his free hand on it', (ctx) => {
  let waits = 0
  for (const man of men) {
    const there = waitsAt(man)
    if (!there.length) continue
    waits++
    const last = there.at(-1)
    for (const t of span(last - 0.06, last))
      assert.ok(palm(man, t) < 0.08, `${man.label}, t=${t.toFixed(2)}: his hand is ${palm(man, t).toFixed(2)} m from the wall`)
  }
  assert.ok(waits, 'nobody waits for a ball at a wall')
  ctx.diagnostic(`${waits} men wait at a wall`)
})

test('a man who comes to a wall too fast goes into it with his hand out, and comes back off it', async (ctx) => {
  let [hits, hands] = [0, 0]
  for (const man of (await gamesUntil(first, [waited, goesIn], 100, wholeGames)).flatMap(atWalls)) {
    for (const { at, speed } of hitsAt(man)) {
      hits++
      const neck = span(at, at + 0.9, 1 / 60).map((t) => man.gapAt(man.pose(t).neck))
      const deep = Math.min(...neck.slice(0, 18))
      assert.ok(deep < 0.42, `${man.label}, t=${at.toFixed(2)}: his chest stays ${deep.toFixed(2)} m from the wall`)
      // A soft one only gives a little.
      if (speed > 3.6) assert.ok(Math.max(...neck.slice(neck.indexOf(deep))) > deep + 0.02, `${man.label}, t=${at.toFixed(2)}: he stays in the wall`)
      if (!handOut(man, at)) continue
      hands++
      assert.ok(span(at, at + 0.3).some((t) => palm(man, t) < 0.08), `${man.label}, t=${at.toFixed(2)}: no hand on the wall`)
    }
  }
  assert.ok(hits && hands, `${hits} men hit a wall, ${hands} with a hand out`)
  ctx.diagnostic(`${hits} men hit a wall, ${hands} with a hand out`)
})

test('a man leans back as he pulls up for a wall', (ctx) => {
  let brakes = 0
  for (const { play, park, actor, route, plan, own, info, contact, label } of men) {
    const spot = (t) => poseAt(actor.track, t).position
    for (const { at, way } of plan?.bumps ?? []) {
      const t = at - 0.25
      const pace = (s) => spot(s + 0.1).sub(spot(s - 0.1)).dot(way) / 0.2
      if (t < route[0][0] || pace(t - 0.25) - pace(t + 0.1) < 1.6 || pace(t) < 1) continue
      if (own.some((e) => [e.at, e.throwAt].some((s) => s != null && Math.abs(s - t) < 0.5))) continue
      brakes++
      const plain = playerPose(play, actor, t, contact, info.events, park.base)
      if (plain.prone) continue
      const before = plain.neck.clone().sub(plain.pelvis).dot(way)
      meetTheWall(plain, actor, t, park, plan)
      const lean = before - plain.neck.clone().sub(plain.pelvis).dot(way)
      assert.ok(lean > 0, `${label}, t=${t.toFixed(2)}: he leans at the wall as he brakes`)
    }
  }
  assert.ok(brakes, 'nobody brakes for a wall')
  ctx.diagnostic(`${brakes} men brake for a wall`)
})

test('the ball, his legs and his arms are right while he is at the wall', () => {
  let held = 0
  for (const { play, actor, plan, own, moment, gapAt, label } of men) {
    if (!plan) continue
    for (const [from, to] of [...plan.feels.map((f) => [f.from, f.to]), ...plan.bumps.map((b) => [b.at - 0.4, b.at + 1])]) {
      for (const t of span(Math.max(0, from), Math.min(to, play.duration))) {
        const now = moment(t)
        const pose = now.poseOf(actor)
        if (pose.prone) continue
        const name = `${label}, t=${t.toFixed(2)}`
        for (const leg of pose.legs) {
          const long = (leg.hip.distanceTo(leg.knee) + leg.knee.distanceTo(leg.ankle)) / (2 * leg.length)
          assert.ok(long < 1.08, `${name}: leg drawn at ${(100 * long).toFixed(1)}% of its length`)
        }
        const bare = pose.arms[1 - pose.gloveArm]
        // As he lets a throw go his hand is where the recording has the ball, wall or no wall.
        const throwing = own.some((e) => e.throwAt != null && Math.abs(t - e.throwAt) < 0.05)
        assert.ok(throwing || bare.hand.distanceTo(bare.shoulder) < 0.85, `${name}: his arm is too long`)
        const mine = own.find((e) => t >= e.at && t < (e.throwAt ?? Infinity))
        // The ball is never in the hand that is on the wall.
        if (mine && gapAt(bare.hand) < 0.06 && bare.open > 0.9) {
          held++
          assert.ok(now.ball.distanceTo(bare.hand) > 0.12, `${name}: the ball is in the hand on the wall`)
        }
      }
    }
    // The glove is still where the game has the ball as he takes it, if he uses the glove.
    for (const e of own.filter((e) => !e.diving && !e.bag && !e.bare)) {
      const pose = moment(e.at).poseOf(actor)
      if (plan.feels.length + plan.bumps.length)
        assert.ok(pose.arms[pose.gloveArm].hand.distanceTo(ballAt(play.ball, e.at)) < 0.2, `${label}: his glove misses the ball`)
    }
  }
  assert.ok(held, 'nobody has the ball with his hand on a wall')
})
