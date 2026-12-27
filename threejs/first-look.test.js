import test from 'node:test'
import assert from 'node:assert/strict'
import { framing, shotAt } from './camera.js'
import { playerPose } from './defense.js'
import { review } from './review.js'
import { wholeGames } from './replay-fixtures.js'
import { fieldingAt } from './tags.js'
import { poseAt } from './tracks.js'
import { umpirePose, umpires } from './umpires.js'

// Nobody on the field, and no camera, may give the play away before the ball
// is hit (#164, #259). Draw each batted ball twice: once as recorded and once
// from a copy that knows nothing after contact. Up to contact both must look
// the same.
const games = await wholeGames([1, 2, 3])
const hit = games.flatMap(({ park, plays }) => plays.filter((p) => p.pitch?.contact != null)
  .map((play) => ({ play, park, contact: play.pitch.contact })))

function untilContact(play, contact) {
  const { pitch } = play
  const held = (track, value) => [...track.filter(([t]) => t <= contact + 1e-6), value(contact + 3)]
  return {
    ...play,
    pitch: { ...pitch, after: pitch.before },
    catches: [], slides: [], homeDecisions: [], firstSign: null, pivotSlide: null, dive: null, missedDives: undefined,
    duration: contact + 3,
    ball: held(play.ball, (t) => [t, play.ball.findLast(([at]) => at <= contact + 1e-6)[1], [0, 0, 0]]),
    actors: play.actors.map((a) => {
      const { position, yaw } = poseAt(a.track, contact)
      return { ...a, track: held(a.track, (t) => [t, position.toArray(), yaw]) }
    }),
  }
}

const before = [-0.8, -0.5, -0.35, -0.25, -0.15, -0.1, -0.05, 0]

test('fielders do not turn or lift a hand toward the play before contact', (ctx) => {
  let men = 0, holding = 0, worst = 0
  for (const { play, park, contact } of hit) {
    const { events } = review(play)
    const blind = untilContact(play, contact)
    for (const [i, actor] of play.actors.entries()) {
      const role = actor.id & 127
      if (!actor.fielding || role < 3) continue
      const at = (t) => poseAt(actor.track, t).position
      // A man going to cover a base for a steal is on the run with good reason.
      if (at(contact).distanceTo(at(contact - 0.1)) > 0.03) continue
      men++
      // The first baseman has come off the bag with the pitch.
      if (at(0).distanceTo(at(actor.track[0][0])) > 1) holding++
      for (const dt of before) {
        const t = contact + dt
        const own = fieldingAt(play, events, t, contact, park.base)
        const pose = own?.actor === actor ? own.pose : playerPose(play, actor, t, contact, events, park.base)
        const still = playerPose(blind, blind.actors[i], t, contact, [], park.base)
        const where = `${play.summary}: fielder ${role}, ${dt} s from contact`
        const turned = Math.abs(Math.atan2(Math.sin(pose.hips - still.hips), Math.cos(pose.hips - still.hips)))
        assert.ok(turned < 0.03, `${where} has turned ${turned} rad`)
        for (const side of [0, 1]) {
          const moved = pose.arms[side].hand.distanceTo(still.arms[side].hand)
          worst = Math.max(worst, moved)
          assert.ok(moved < 0.12, `${where} has moved a hand ${moved} m`)
        }
      }
    }
  }
  assert.ok(men > 1000 && holding > 20, 'the games need batted balls, some with a runner held on first')
  ctx.diagnostic(`${men} fielders, ${holding} of them off the bag from holding a runner, most a hand moved ${worst.toFixed(3)} m`)
})

test('no fielder moves a foot toward the play before contact', () => {
  let men = 0, hops = 0
  for (const { play, park, contact } of hit) {
    const { events } = review(play)
    const blind = untilContact(play, contact)
    for (const [i, actor] of play.actors.entries()) {
      const role = actor.id & 127
      // From the place he has kept all through the pitch.
      if (!actor.fielding || role < 3 || actor.track.some(([t, [x, y]]) => t <= contact &&
        Math.hypot(x - actor.track[0][1][0], y - actor.track[0][1][1]) > 0.01)) continue
      men++
      const [first, last] = [contact - 0.25, contact].map((t) => {
        const now = playerPose(play, actor, t, contact, events, park.base)
        const still = playerPose(blind, blind.actors[i], t, contact, [], park.base)
        for (const side of [0, 1]) {
          const moved = now.legs[side].ankle.distanceTo(still.legs[side].ankle)
          assert.ok(moved < 0.05, `${play.summary}: fielder ${role} has moved a foot ${moved} m at contact`)
        }
        return now
      })
      // The hop into his stance is the same for every ball, and is over by then.
      if ([0, 1].some((side) => first.legs[side].ankle.distanceTo(last.legs[side].ankle) > 0.05)) hops++
      for (const { ankle } of last.legs) assert.ok(ankle.z < 0.13, `${play.summary}: fielder ${role} has a foot in the air at contact`)
    }
  }
  assert.ok(men > 1000 && hops > 0.9 * men)
})

test('the umpires and every camera wait for contact too', () => {
  const crew = umpires()
  for (const { play, park, contact } of hit) {
    const blind = untilContact(play, contact)
    const [a, b] = [play, blind].map((p) => ({ p, ...review(p) }))
    for (const dt of before) {
      const t = contact + dt
      for (const umpire of crew) {
        const [p, q] = [a, b].map((x) => umpirePose(x.p, umpire, t, x.events, park.base, x.timing))
        assert.ok(p.pelvis.distanceTo(q.pelvis) < 0.02 && p.neck.distanceTo(q.neck) < 0.02,
          `${play.summary}: umpire ${umpire.id & 127} moves ${dt} s from contact`)
      }
      for (const view of ['broadcast', 'action', 'stands-home', 'birds-eye']) {
        const [f, g] = [a, b].map((x) => framing(x.p, t, shotAt(view, t, x.timing, x.events, x.p), 16 / 9, x.events, { base: park.base, park }))
        assert.ok(f.position.distanceTo(g.position) < 0.01 && f.target.distanceTo(g.target) < 0.01 && Math.abs(f.fov - g.fov) < 0.01,
          `${play.summary}: the ${view} camera moves ${dt} s from contact`)
      }
    }
  }
})
