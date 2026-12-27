import assert from 'node:assert/strict'
import test from 'node:test'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

const flat = (v) => v.clone().setZ(0)
const spot = (track, t) => flat(poseAt(track, t).position)
// The men at a base that a throw goes by in reach, and when.
function goneBy(recorded, park) {
  const found = []
  const d = park.base / Math.SQRT2
  const bags = [[d, d], [0, 2 * d], [-d, d], [0, 0]]
  for (const { id, throwAt } of recorded.catches) {
    if (throwAt == null) continue
    const next = recorded.catches.find((c) => c.at > throwAt)?.at ?? recorded.ball.at(-1)[0]
    for (const actor of recorded.actors.filter((a) => a.fielding && a.id !== id)) {
      const gap = (t) => spot(actor.track, t).distanceTo(flat(ballAt(recorded.ball, t)))
      // The first time it goes by him, not when he runs it down.
      let at = throwAt + 0.3
      while (at < next && (gap(at) > 2 || gap(at + 1 / 60) < gap(at))) at += 1 / 60
      const { x, y } = spot(actor.track, at)
      const ball = ballAt(recorded.ball, at)
      const pace = ballAt(recorded.ball, at + 0.02).distanceTo(ball) / 0.02
      // A ball that nobody has for a second after it went by him in reach.
      if (next - at < 1.25 || ball.z > 2.5 || pace < 9) continue
      if (!bags.some(([a, b]) => Math.hypot(a - x, b - y) < 2.5)) continue
      if (recorded.missedDives?.some((e) => e.id === actor.id)) continue
      found.push({ actor, at })
    }
  }
  return found
}

const isThrown = (p) => p.pitch?.call === 'InPlay' && p.catches?.some((c) => c.throwAt != null)
// Thirty games, and after them the next ones with a throw that gets by a man at
// a base, until there are three. Some runs of games have hardly any.
const games = await wholeGames(Array.from({ length: 30 }, (_, i) => i + 1))
const byIn = ({ park, plays }) => plays.filter(isThrown).flatMap((p) => goneBy(p, park)).length
let throwsBy = games.reduce((sum, game) => sum + byIn(game), 0)
for (let seed = 31; throwsBy < 3 && seed < 115; seed++) {
  const [game] = await wholeGames([seed])
  if (!byIn(game)) continue
  throwsBy += byIn(game)
  games.push(game)
}

// Every throw to a fielder in these games (#252).
const played = []
for (const { park, plays } of games) {
  for (const recorded of plays) {
    if (!isThrown(recorded)) continue
    const play = stagedPlay(recorded, park)
    const info = review(play)
    played.push({
      recorded, play, park, label: `play ${recorded.index}`,
      pose: (actor, t) => momentAt(play, t, info, park).poseOf(actor),
    })
  }
}
const was = ({ recorded }, id) => recorded.actors.find((a) => a.id === id)
const glove = (pose) => {
  const hand = pose.arms[pose.gloveArm].hand.clone()
  hand.x *= pose.mirror
  return hand
}
const reaches = played.flatMap((p) => (p.play.reaches ?? []).map((r) => ({
  ...p, ...r, actor: p.play.actors.find((a) => a.id === r.id), label: `${p.label} fielder ${r.id & 127}`,
})))
const steps = played.flatMap((p) => p.play.actors.flatMap((actor) => (actor.toThrow ?? []).map((move) => ({
  ...p, actor, move, reach: p.play.reaches.find((r) => r.id === actor.id && r.at === move.at),
  label: `${p.label} fielder ${actor.id & 127}`,
}))))
const wide = steps.filter((s) => !s.reach)

test('nobody at a base lets a throw go by with his glove down', (ctx) => {
  let near = 0
  for (const p of played) {
    const { recorded, play, park, pose } = p
    for (const { actor, at } of goneBy(recorded, park)) {
      near++
      const man = play.actors.find((a) => a.id === actor.id)
      const drawn = pose(man, at)
      const hand = glove(drawn)
      const off = Math.min(...[-0.1, -0.05, 0, 0.05, 0.1].map((dt) => glove(pose(man, at + dt)).distanceTo(ballAt(recorded.ball, at + dt))))
      assert.ok(off < 1.4, `${p.label} fielder ${actor.id & 127}: his glove is ${off.toFixed(2)} m from the ball`)
      const body = flat(drawn.pelvis).setX(drawn.pelvis.x * drawn.mirror)
      assert.ok(flat(hand).distanceTo(body) > 0.35 || hand.z > 1.6 || hand.z < 0.6, `${p.label}: his glove is at his side`)
    }
  }
  ctx.diagnostic(`${near} throws by a man at a base, ${reaches.length} reaches`)
  assert.ok(near > 1 && reaches.length > 4, `${near} and ${reaches.length}`)
})

test('the glove meets a ball that comes off it, and stays short of one that gets by', (ctx) => {
  const seen = { knocked: 0, by: 0 }
  for (const { actor, at, knocked, play, pose, label } of reaches) {
    if (knocked) {
      const off = glove(pose(actor, at)).distanceTo(ballAt(play.ball, at))
      assert.ok(off < 0.3, `${label}: the glove is ${off.toFixed(2)} m from the ball`)
      seen.knocked++
      continue
    }
    let least = Infinity
    for (let t = at - 0.15; t < at + 0.15; t += 1 / 240)
      least = Math.min(least, glove(pose(actor, t)).distanceTo(ballAt(play.ball, t)))
    assert.ok(least > 0.12, `${label}: the ball goes through his glove, ${least.toFixed(2)} m`)
    seen.by++
  }
  ctx.diagnostic(JSON.stringify(seen))
  assert.ok(seen.knocked && seen.by, JSON.stringify(seen))
})

test('he moves over to a throw he takes wide of his body', (ctx) => {
  assert.ok(wide.length > 25, `only ${wide.length}`)
  const gains = []
  for (const s of wide) {
    const { actor, move, play, label } = s
    // An arm's bend in front of him is where he takes it best.
    const ball = flat(ballAt(play.ball, move.at))
    const front = flat(ballAt(play.ball, move.at - 0.12)).sub(ball).setLength(0.3)
    const off = (track) => ball.clone().sub(front).distanceTo(spot(track, move.at))
    const before = off(actor.stepsFrom.track)
    const now = off(actor.stepsFrom.to)
    assert.ok(now < before - 0.05, `${label}: ${before.toFixed(2)} to ${now.toFixed(2)} m`)
    gains.push(before - now)
  }
  ctx.diagnostic(`${wide.length} steps, ${(gains.reduce((a, b) => a + b) / gains.length).toFixed(2)} m nearer on average`)
})

test('a man who takes the throw on a base stays on it', () => {
  let held = 0
  for (const { recorded, play } of played)
    for (const c of play.catches) {
      if (c.base == null) continue
      const actor = play.actors.find((a) => a.id === c.id)
      assert.ok(!actor.toThrow?.some((m) => Math.abs(m.at - c.at) < 1e-6), `play ${recorded.index}`)
      held++
    }
  assert.ok(held > 100)
})

test('the ball flies as the game has it, and he is back on his path afterwards', () => {
  for (const s of steps) {
    const { actor, move, recorded, play, label } = s
    const { track, to } = actor.stepsFrom
    for (const t of [move.from, move.home])
      if (!actor.toThrow.some((m) => m !== move && t > m.from && t < m.home))
        assert.ok(spot(to, t).distanceTo(spot(track, t)) < 0.01, `${label} at ${t}`)
    for (let t = move.from; t < move.at; t += 0.05)
      if (recorded.catches.every((c) => !c.hop && !(t > c.at && t <= (c.throwAt ?? c.at) + 0.1)))
        assert.ok(ballAt(play.ball, t).distanceTo(ballAt(recorded.ball, t)) < 0.05, `${label}: the ball at ${t}`)
  }
})

test('his steps keep clear of the other men', () => {
  for (const { actor, move, play, label } of steps) {
    const { track, to } = actor.stepsFrom
    for (let t = move.from; t <= move.home; t += 0.05)
      for (const other of play.actors) {
        if (other.id === actor.id) continue
        const room = spot(other.track, t).distanceTo(spot(to, t))
        assert.ok(room > 0.7 || room > spot(other.track, t).distanceTo(spot(track, t)) - 0.12, `${label}: ${room.toFixed(2)} m from ${other.id & 127}`)
      }
  }
})

test('he steps and turns no quicker than a man can', (ctx) => {
  const most = { foot: 0, hips: 0, turn: 0 }
  const moves = [...wide, ...reaches.map((r) => ({ ...r, move: { at: r.at } }))]
  for (const { actor, move, pose, label, knocked } of moves) {
    let last
    for (let t = move.at - 0.7; t < move.at + 1; t += 1 / 60) {
      const now = pose(actor, t)
      const kept = { hips: now.hips, pelvis: now.pelvis.clone(), feet: now.legs.map((l) => l.ankle.clone()) }
      if (last) {
        const by = kept.hips - last.hips
        const turn = Math.abs(Math.atan2(Math.sin(by), Math.cos(by))) * 60 * (180 / Math.PI)
        const foot = Math.max(...kept.feet.map((f, i) => f.distanceTo(last.feet[i]) * 60))
        const hips = kept.pelvis.distanceTo(last.pelvis) * 60
        assert.ok(turn < 1100, `${label}: turns at ${turn.toFixed(0)} degrees a second`)
        // One who has knocked the ball down steps after it as fast as he can.
        assert.ok(foot < (knocked ? 27 : 24), `${label}: a shoe at ${foot.toFixed(1)} m/s`)
        assert.ok(hips < 12, `${label}: his hips at ${hips.toFixed(1)} m/s`)
        most.foot = Math.max(most.foot, foot)
        most.hips = Math.max(most.hips, hips)
        most.turn = Math.max(most.turn, turn)
      }
      last = kept
    }
  }
  ctx.diagnostic(JSON.stringify(most))
})
