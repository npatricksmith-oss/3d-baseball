import assert from 'node:assert/strict'
import test from 'node:test'
import { HOP, hopThrows } from './crow-hop.js'
import { playerPose } from './defense.js'
import { soleHeight, studShift } from './legs.js'
import { angle, forward } from './motion.js'
import { momentAt, stagedPlay } from './moment.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

// Every throw by an outfielder on his feet in some games (#251).
const read = async (seeds) => {
  const throws = []
  for (const { park, plays } of await wholeGames(seeds)) {
    for (const recorded of plays) {
      if (!recorded.catches?.some((c) => (c.id & 127) >= 7 && c.throwAt != null)) continue
      const play = stagedPlay(recorded, park)
      const info = review(play)
      const { timing, events } = info
      if (!timing) continue
      for (const e of events) {
        const { actor, throwAt } = e
        if ((actor.id & 127) < 7 || throwAt == null || !e.target || e.diving || e.riseAt) continue
        const hand = actor.throwingSide ?? e.throwingSide ?? 1
        const was = recorded.actors.find((a) => a.id === actor.id)
        throws.push({
          e, actor, was, recorded, play, park, info, throwAt, hop: e.hop,
          before: review(recorded).events.find((o) => o.actor.id === actor.id && Math.abs(o.at - e.at) < 0.001).throwAt,
          toward: forward(angle(e.target)),
          back: hand > 0 ? 1 : 0,
          pose: (dt) => playerPose(play, actor, throwAt + dt, timing.contact, events, park.base),
          label: `play ${recorded.index} fielder ${actor.id & 127}`,
        })
      }
    }
  }
  return throws
}
const throws = await read([1, 2, 3, 4, 6, 8])
const hops = throws.filter((t) => t.hop)
const bend = ({ hip, knee, ankle }) =>
  180 - hip.clone().sub(knee).angleTo(ankle.clone().sub(knee)) * (180 / Math.PI)
const DT = 1 / 120

// A man with his back to the target as he gathers has to come round first:
// he pivots on the spot, and has little left to go forward with.
const comesRound = ({ pose, toward, actor, e }) => {
  const { legs } = pose(HOP.push - 0.17)
  const across = legs[1].hip.clone().sub(legs[0].hip).setZ(0)
  const facing = across.set(-across.y, across.x, 0)
  return facing.angleTo(toward) > (Math.PI * 2) / 3
}

test('most outfielders with time take a hop, and a man going away from his target does not', (ctx) => {
  // With nobody to throw out he tosses it in, and walks into that throw.
  const hard = throws.filter(({ e }) => (e.share ?? 1) >= 0.75)
  ctx.diagnostic(`${hops.length} hops in ${hard.length} hard throws of ${throws.length}`)
  assert.ok(hops.length > 20 && hops.length > 0.3 * hard.length, `only ${hops.length} of ${hard.length}`)
  for (const { hop, was, before, toward, label } of throws) {
    const at = before - 0.5
    const pace = poseAt(was.track, at + 0.05).position.sub(poseAt(was.track, at - 0.05).position).dot(toward) * 10
    if (pace < -1) assert.ok(!hop, label)
  }
})

test('both shoes are off the grass in the hop and he lands in front of where he took off', () => {
  let short = 0
  for (const hop of hops) {
    const { pose, back, toward, label } = hop
    let air = 0
    for (let dt = HOP.push - 0.05; dt < HOP.land + 0.05; dt += DT)
      if (pose(dt).legs.every(({ ankle, heel }) => ankle.z - soleHeight(heel) > 0.01)) air += DT
    assert.ok(air > 0.07 && air < 0.23, `${label}: in the air for ${air.toFixed(3)} s`)
    // From where the shoe stands: up on its toes the ankle is in front of that.
    const front = pose(HOP.push - 0.03).legs[1 - back]
    const off = front.ankle.clone().addScaledVector(forward(front.toe), -studShift(front.heel))
    const on = pose(HOP.land + 0.03).legs[back].ankle
    const past = on.clone().sub(off).dot(toward)
    assert.ok(past > 0.03, `${label}: lands ${past.toFixed(2)} m on`)
    if (past < 0.2 && !comesRound(hop)) short++
  }
  // A few have no room for more before the throw.
  assert.ok(short < 0.1 * hops.length, `${short} short hops`)
})

test('the back knee gives with the landing and pushes him on', () => {
  let weak = 0
  for (const { pose, back, label } of hops) {
    const knee = (dt) => bend(pose(dt).legs[back])
    let deepest = 0
    for (let dt = HOP.land; dt < -0.12; dt += DT) deepest = Math.max(deepest, knee(dt))
    const landed = knee(HOP.land)
    assert.ok(deepest > landed + 5, `${label}: ${landed.toFixed(0)} to ${deepest.toFixed(0)} degrees`)
    assert.ok(deepest < 100, `${label}: sits down to ${deepest.toFixed(0)} degrees`)
    // It is straighter again when he leaves that foot. On the move he leaves it earlier.
    let straight = deepest
    for (let dt = -0.25; dt < 0; dt += DT) straight = Math.min(straight, knee(dt))
    // One who drifts across his way to the target leaves it with the knee still bent.
    assert.ok(straight < deepest - 7, `${label}: pushes off by ${(deepest - straight).toFixed(0)} degrees`)
    if (straight > deepest - 18) weak++
  }
  assert.ok(weak < 0.1 * hops.length, `${weak} hardly push off`)
})

// How far his hips go back on the way from the hop to the release.
const goesBack = ({ pose, toward }) => {
  const along = (dt) => pose(dt).pelvis.dot(toward)
  let farthest = along(HOP.push)
  let back = 0
  for (let dt = HOP.push; dt <= 0.1; dt += DT) {
    const now = along(dt)
    back = Math.max(back, farthest - now)
    farthest = Math.max(farthest, now)
  }
  return back
}

test('he goes at his target from the hop to the release', async (ctx) => {
  let short = 0
  let round = 0
  for (const hop of hops) {
    const { pose, toward, label } = hop
    const along = (dt) => pose(dt).pelvis.dot(toward)
    const back = goesBack(hop)
    if (comesRound(hop)) {
      round++
      assert.ok(back < 0.5, `${label}: goes back ${back.toFixed(2)} m as he comes round`)
      continue
    }
    // His hips can sway back over the leg he lands on.
    assert.ok(back < 0.2, `${label}: goes back ${back.toFixed(2)} m`)
    const gone = along(0) - along(HOP.push)
    // One who stops and turns back at once after the throw goes a little less.
    assert.ok(gone > 0.28, `${label}: goes ${gone.toFixed(2)} m`)
    if (gone < 0.4) short++
  }
  assert.ok(short < 0.05 * hops.length, `${short} hardly go anywhere`)
  assert.ok(round < 0.05 * hops.length, `${round} come round`)
  // Few do. The share needs more hops than those games have: of sixty, one or two decide it.
  const many = [...hops]
  for (let seed = 9; seed < 60 && many.length < 200; seed += 4)
    many.push(...(await read([seed, seed + 1, seed + 2, seed + 3])).filter((t) => t.hop))
  const sways = many.filter((hop) => goesBack(hop) > 0.05).length
  ctx.diagnostic(`${sways} of ${many.length} go back`)
  assert.ok(sways < 0.15 * many.length, `${sways} of ${many.length} go back`)
})

test('the ball keeps its recorded flight and leaves his hand on it', () => {
  for (const { play, recorded, throwAt, before, info, park, e, actor, was, label } of hops) {
    assert.ok(throwAt >= before && throwAt - before < 0.075, `${label}: ${(throwAt - before).toFixed(3)} s later`)
    for (let t = throwAt; t < throwAt + 1; t += 0.01)
      assert.ok(ballAt(play.ball, t).distanceTo(ballAt(recorded.ball, t)) < 0.002, `${label}: off its flight`)
    const held = momentAt(play, throwAt - 0.001, info, park).ball
    assert.ok(held.distanceTo(ballAt(play.ball, throwAt)) < 0.1, `${label}: jumps out of his hand`)
    // He takes the ball where the recording has him.
    assert.ok(poseAt(actor.track, e.at).position.distanceTo(poseAt(was.track, e.at).position) < 1e-6, label)
  }
})

test('his hand reaches the ball as he lets it go', () => {
  for (const { pose, e, label } of hops) {
    const p = pose(0)
    const arm = p.arms[1 - p.gloveArm]
    const long = arm.hand.distanceTo(arm.shoulder)
    assert.ok(long < 0.85, `${label}: his arm is ${long.toFixed(2)} m long, ${(e.throwAt - e.at).toFixed(2)} s after the catch`)
  }
})

test('his shoes and hips move no faster than a man can move them', () => {
  for (const { pose, label } of hops) {
    let last
    // From when he has come up from the ball.
    for (let dt = -0.6; dt <= 0.7; dt += DT) {
      const p = pose(dt)
      if (last) {
        for (const i of [0, 1]) {
          const pace = p.legs[i].ankle.distanceTo(last.legs[i].ankle) / DT
          // A swing foot that comes round as he turns to run off can be quicker for a moment.
          assert.ok(pace < 20, `${label}: a shoe at ${pace.toFixed(1)} m/s, ${dt.toFixed(2)} s from release`)
        }
        const hips = p.pelvis.distanceTo(last.pelvis) / DT
        assert.ok(hips < 7.6, `${label}: hips at ${hips.toFixed(1)} m/s, ${dt.toFixed(2)} s from release`)
      }
      last = p
    }
  }
})

test('a play without an outfield throw is left as it was', () => {
  const play = { catches: [], actors: [], ball: [] }
  assert.equal(hopThrows(play), play)
})
