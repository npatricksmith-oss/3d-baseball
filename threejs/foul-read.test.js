import test from 'node:test'
import assert from 'node:assert/strict'
import { foulSeenAt, FOUL_READ, isFoul } from './foul-read.js'
import { foulWait } from './hitter-walk.js'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

const foulsOf = (games) => games.flatMap(({ park, plays }) => plays.flatMap((raw, i) =>
  isFoul(raw) ? [{ raw, park, next: plays[i + 1], play: stagedPlay(raw, park, plays[i + 1]), seen: foulSeenAt(raw) }] : []))
const games = await wholeGames([1, 2, 3, 4])
const fouls = foulsOf(games)
const hitterOf = (play) => play.actors.find((a) => a.id === play.batter)
const at = (actor, t) => poseAt(actor.track, t).position.setZ(0)
const since = ({ raw, seen }) => seen - raw.pitch.contact

test('a ball near the line is not a clear foul, and a fair ball stays as recorded', (ctx) => {
  let near = 0, fair = 0
  for (const { raw, seen } of fouls) {
    const { x, y } = ballAt(raw.ball, raw.ball.at(-1)[0])
    const wide = Math.atan2(Math.abs(x), y) - Math.PI / 4
    if (wide < FOUL_READ.angle) {
      if (seen == null) near++
    } else if (Math.abs(x) - y > 2 * FOUL_READ.room) assert.ok(seen != null, `${raw.summary}: clear at the end, so he sees it`)
  }
  for (const { park, plays } of games) for (const [i, raw] of plays.entries()) {
    if (raw.pitch?.call !== 'InPlay' || raw.pitch.fair === false) continue
    assert.equal(stagedPlay(raw, park, plays[i + 1]).foulSeen, undefined)
    fair++
  }
  assert.ok(near > 5 && fair > 100, `need both kinds: ${near} ${fair}`)
  ctx.diagnostic(`${near} fouls near the line, ${fair} fair balls`)
})

test('on a clear foul the hitter stays at the plate, or slows down when he sees it', async (ctx) => {
  // A foul that he sees only on his way is rare, so read more games for those.
  const late = (foul) => foul.seen != null && since(foul) > FOUL_READ.stays && foul.raw.duration >= foul.seen + 2.5
  const pool = [...fouls]
  for (let seed = 5; seed < 65 && pool.filter(late).length < 6; seed += 4)
    pool.push(...foulsOf(await wholeGames([seed, seed + 1, seed + 2, seed + 3])).filter(late))
  let stays = 0, stops = 0
  for (const foul of pool) {
    const { raw, play, seen } = foul
    if (seen == null) continue
    const hitter = hitterOf(play)
    const home = at(hitter, 0)
    const far = (t) => at(hitter, t).distanceTo(home)
    if (since(foul) <= FOUL_READ.stays) {
      stays++
      for (let t = 0; t <= play.duration; t += 0.1) assert.ok(far(t) < 0.01, `${raw.summary}: he leaves the box`)
      continue
    }
    if (!late(foul)) continue
    stops++
    const later = Math.max(...hitterOf(raw).track.map(([t]) => t < raw.duration ? at(hitterOf(raw), t).distanceTo(home) : 0))
    assert.ok(far(seen + 2.4) - far(seen + 2.1) < 0.6, `${raw.summary}: he runs on`)
    assert.ok(far(raw.duration) < later, `${raw.summary}: no farther than recorded`)
    assert.ok(far(play.duration) < far(raw.duration), `${raw.summary}: he walks back`)
  }
  assert.ok(stays > 40 && stops > 3, `${stays} ${stops}`)
  ctx.diagnostic(`${stays} stay, ${stops} stop on the way`)
})

test('runners go back to their bases on a clear foul', async (ctx) => {
  let men = 0, flies = 0, back = 0
  // High fouls with a man on and less than two out are rare, so read more games until there are enough.
  const pool = [...fouls]
  for (let seed = 5; pool.length; ) {
    const foul = pool.shift()
    if (!pool.length && flies <= 5 && seed < 45) {
      pool.push(...foulsOf(await wholeGames([seed, seed + 1, seed + 2, seed + 3])))
      seed += 4
    }
    const { raw, play, seen, park } = foul
    if (seen == null || since(foul) > FOUL_READ.stays) continue
    const d = park.base / Math.SQRT2
    const bags = [[d, d], [0, 2 * d], [-d, d]]
    raw.pitch.before.bases.forEach((id, i) => {
      const runner = play.actors.find((a) => a.id === id)
      if (id == null || !runner) return
      const off = (t) => { const p = at(runner, t); return Math.hypot(p.x - bags[i][0], p.y - bags[i][1]) }
      men++
      // One who was stealing is at a run and first has to stop, at 4.5 m/s2 (ease-down.js): he can go that much
      // farther than where he sees it, and is looked at once he has had the time.
      const pace = at(runner, seen + 0.2).distanceTo(at(runner, seen)) / 0.2
      const steals = at(runner, raw.pitch.contact).distanceTo(at(runner, raw.pitch.contact - 0.2)) / 0.2 > 3
      const far = Math.max(0.6 * park.base, steals ? off(seen + FOUL_READ.react) + pace ** 2 / (2 * 4.5) + 0.1 * pace + 0.5 : 0)
      for (let t = 0; t <= play.duration; t += 0.1) assert.ok(off(t) < far, `${raw.summary}: ${id} runs on, ${off(t).toFixed(1)} of ${far.toFixed(1)} m`)
      const by = raw.duration > seen + 1.5 + pace / 4.5 ? raw.duration : play.duration
      if (raw.duration > seen + 1.5) assert.ok(off(by) < off(seen + 1), `${raw.summary}: ${id} is not on his way back`)
      // A high one with less than two out can be caught: he has to be back by then.
      if (raw.pitch.before.outs < 2 && raw.duration > raw.pitch.contact + 3.8) {
        flies++
        if (off(raw.duration) < 1.6) back++
      }
    })
  }
  assert.ok(men > 20 && flies > 5, `${men} ${flies}`)
  assert.ok(back >= 0.7 * flies, `${back} of ${flies} are at the base as a high foul comes down`)
  ctx.diagnostic(`${men} runners, ${back} of ${flies} back under a high foul`)
})

test('nobody runs through the hitter who stays', () => {
  let passes = 0
  for (const { raw, play } of fouls) {
    if (play.foulStay == null) continue
    const spot = at(hitterOf(play), 0)
    for (const actor of play.actors) {
      if (!actor.fielding) continue
      const old = raw.actors.find((a) => a.id === actor.id)
      const { contact } = raw.pitch
      for (let t = contact; t <= play.duration; t += 0.05)
        assert.ok(at(actor, t).distanceTo(spot) > 0.8, `${raw.summary}: ${actor.id} is at ${at(actor, t).distanceTo(spot).toFixed(2)} m`)
      if (old.track === actor.track) continue
      let moved = 0
      for (let t = contact; t < raw.duration - 0.1; t += 0.05) {
        moved = Math.max(moved, at(old, t).distanceTo(at(actor, t)))
        assert.ok(at(actor, t + 0.05).distanceTo(at(actor, t)) < 0.05 * 10.5, `${raw.summary}: ${actor.id} jumps`)
      }
      if (moved > 0.3) passes++
    }
  }
  assert.ok(passes > 3, 'need men who go round him: ' + passes)
})

test('the hitter who stays keeps his bat, watches the ball and is set for the next pitch', (ctx) => {
  let stood = 0, checked = 0
  for (const { raw, play, park } of fouls) {
    if (play.foulStay == null) continue
    checked++
    const info = review(play)
    const wait = foulWait(play, park.base)
    const hitter = hitterOf(play)
    let last = null
    const look = (t) => momentAt(play, t, info, park).poseOf(hitter)
    for (let t = wait.from + 0.001; t <= play.duration; t += 1 / 30) {
      const pose = look(t)
      assert.ok(pose.carriedBat, `${raw.summary}: no bat at ${t}`)
      for (const p of [pose.pelvis, pose.neck, ...pose.arms.map((a) => a.hand), ...pose.legs.map((l) => l.ankle), pose.carriedBat.position]) {
        assert.ok(Number.isFinite(p.length()))
        assert.ok(p.z > -0.05, `${raw.summary}: below the ground at ${t}`)
      }
      if (last) {
        for (const part of ['pelvis', 'neck'])
          assert.ok(pose[part].distanceTo(last[part]) * 30 < 4, `${raw.summary}: ${part} jumps at ${t.toFixed(2)}`)
        for (const i of [0, 1]) assert.ok(pose.arms[i].hand.distanceTo(last.arms[i].hand) * 30 < 15, `${raw.summary}: hand ${i} jumps at ${t.toFixed(2)}`)
      }
      last = pose
    }
    // The same stance as he had when his swing had been brought back.
    const end = look(play.duration)
    const set = look(wait.home - 0.001)
    assert.ok(end.pelvis.distanceTo(set.pelvis) < 0.05 && end.carriedBat.position.distanceTo(set.carriedBat.position) < 0.08, `${raw.summary}: he is not set`)
    if (wait.stands) {
      stood++
      // Some bat from a tall stance, so his hips can stay where they are.
      const watching = look(play.duration - 1.65)
      assert.ok(watching.pelvis.z > set.pelvis.z - 0.01, `${raw.summary}: he sinks`)
      assert.ok(watching.carriedBat.position.z < set.carriedBat.position.z - 0.2, `${raw.summary}: the bat stays up`)
    }
  }
  assert.ok(checked > 40 && stood > 20, `${checked} ${stood}`)
  ctx.diagnostic(`${stood} of ${checked} stand up and watch`)
})
