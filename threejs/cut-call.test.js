import assert from 'node:assert/strict'
import test from 'node:test'
import { Vector3 } from 'three'
import { cutPlan, homeThrow } from './cut-call.js'
import { playerPose } from './defense.js'
import { coveringStance } from './footwork.js'
import { voiceCues } from './impacts.js'
import { angle, turn } from './motion.js'
import { stagedPlay } from './moment.js'
import { letBy, wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'

// Every outfield throw toward the plate in these games, and every man such a
// throw is let through by (#251). Throws he shows his hands for are rare, and a
// change to the game moves them: play on until there are enough of them. A man who
// lets one by and stays there is rarer still, so four of them are kept.
const home = []
const passed = []
const inPlay = []
// Whether a man the throw is let through by stays where he is, or has gone off to a new place.
const WATCH_S = 0.9
const stays = ({ actor, plan }) => {
  const at = plan.pass + WATCH_S
  return poseAt(actor.track, at + 0.1).position.distanceTo(poseAt(actor.track, at - 0.1).position) <= 0.2
}
const enough = () => home.filter((m) => m.plan).length >= 6 &&
  home.some((m) => m.throwHome.callAt != null)
function look({ park, plays }) {
  for (const recorded of plays) {
    if (recorded.pitch?.call !== 'InPlay') continue
    const play = stagedPlay(recorded, park)
    const info = review(play)
    const { timing, events } = info
    if (!timing) continue
    const label = `play ${recorded.index} of ${park.name ?? 'a game'}`
    const man = (actor) => ({
      play, park, info, events, timing, actor, label: `${label}, fielder ${actor.id & 127}`,
      plan: cutPlan(play, actor, events),
      pose: (t) => playerPose(play, actor, t, timing.contact, events, park.base),
    })
    const catcher = play.actors.find((a) => a.fielding && (a.id & 127) === 2)
    inPlay.push(man(catcher))
    if (homeThrow(play, events)) home.push({ ...man(catcher), throwHome: homeThrow(play, events) })
    if (!events.some((e) => (e.actor.id & 127) >= 7 && e.throwAt != null)) continue
    for (const actor of play.actors.filter((a) => a.fielding && (a.id & 127) >= 3 && (a.id & 127) <= 6)) {
      const m = man(actor)
      if (m.plan) passed.push(m)
    }
  }
}
for (const { park, play } of letBy) look({ park, plays: [play] })
for (let seed = 1; seed <= 60 && !enough(); seed += 4) (await wholeGames([0, 1, 2, 3].map((i) => seed + i))).forEach(look)
// How far his chest, or his head, is turned from the ball.
const away = ({ play, pose }, t, part = 'chest') => {
  const p = pose(t)
  return Math.abs(turn(0, angle(ballAt(play.ball, t).sub(p.pelvis)) - p[part], 1))
}
const hands = (p) => p.arms.map(({ hand }) => hand)

test('the catcher watches the ball in play when he stands still', (ctx) => {
  let still = 0
  let back = 0
  for (const m of inPlay) {
    const { play, timing, events, actor } = m
    const until = Math.min(play.duration, events.find((e) => e.actor === actor)?.at - 0.3 || Infinity)
    for (let t = timing.contact + 1.5; t < until; t += 0.2) {
      if (poseAt(actor.track, t + 0.1).position.distanceTo(poseAt(actor.track, t - 0.1).position) > 0.1) continue
      still++
      if (away(m, t) > Math.PI / 2) back++
    }
  }
  ctx.diagnostic(`his back to the ball in ${back} of ${still}`)
  assert.ok(still > 500)
  assert.ok(back < 0.08 * still, `${back} of ${still}`)
})

test('he holds both hands up for a throw home and brings them down when it is cut', (ctx) => {
  const shown = home.filter((m) => m.plan)
  ctx.diagnostic(`${shown.length} of ${home.length}`)
  assert.ok(shown.length >= 5)
  for (const m of shown) {
    const { plan, pose, label } = m
    const up = pose((plan.up + plan.until) / 2)
    assert.ok(hands(up).every((hand) => hand.z > up.neck.z), `${label}: his hands are not up`)
    assert.ok(away(m, plan.up) < 0.9, `${label}: turned ${away(m, plan.up).toFixed(2)} from the ball`)
    const after = pose(plan.end + 0.45)
    assert.ok(hands(after).every((hand) => hand.z < after.neck.z), `${label}: his hands stay up`)
  }
})

test('he calls the cut after the throw and before the cutoff man takes it', () => {
  const cuts = home.filter((m) => m.throwHome.callAt != null)
  assert.ok(cuts.length)
  for (const { play, info, park, throwHome: { thrown, taken, callAt }, label } of cuts) {
    assert.ok(callAt > thrown.throwAt && callAt < taken.at, label)
    const calls = voiceCues(play, info, park).filter((cue) => cue.kind === 'fielder/cut')
    assert.deepEqual(calls.map((cue) => cue.at), [callAt], label)
  }
})

// Cut throws that go on to another base than home are too rare to wait for (one in about 40
// games). Here the man who cuts a throw off sends it to second.
function redirected({ play, events, timing, park, actor, throwHome, label }) {
  const cut = events.indexOf(throwHome.taken)
  const second = new Vector3(0, park.base * Math.SQRT2, 0)
  const thrown = { ...throwHome.taken, throwAt: throwHome.taken.throwAt ?? throwHome.taken.at + 0.8,
    target: second.sub(throwHome.taken.point).setZ(0).normalize() }
  const sent = [...events.slice(0, cut), thrown]
  return {
    label, plan: cutPlan(play, actor, sent),
    pose: (t) => playerPose(play, actor, t, timing.contact, sent, park.base),
  }
}

test('on a redirect he points toward the base the ball goes on to', () => {
  const redirects = home.filter((m) => m.throwHome.callAt != null).map(redirected).filter((m) => m.plan?.to != null)
  assert.ok(redirects.length, 'no cut throw in these games')
  for (const { plan, pose, label } of redirects) {
    const p = pose(plan.until + 0.5)
    const [arm] = p.arms.filter((a, i) => (i ? 1 : -1) === plan.side)
    const { hand } = arm
    const off = Math.abs(turn(0, angle(hand.clone().sub(arm.shoulder)) - plan.to, 1))
    assert.ok(off < 0.5, `${label}: points ${off.toFixed(2)} from it`)
    assert.ok(hand.clone().sub(arm.shoulder).setZ(0).length() > 0.4, `${label}: his arm is not out`)
  }
})

test('a man who lets the throw through shows his hands and turns to watch it', (ctx) => {
  ctx.diagnostic(`${passed.length} men`)
  assert.ok(passed.length)
  let turned = 0
  for (const m of passed) {
    const { plan, pose, label } = m
    const fake = pose(plan.pass + 0.25)
    for (const hand of hands(fake)) assert.ok(hand.z > fake.pelvis.z + 0.2, `${label}: hands down`)
    // He has the ball in view: his neck alone reaches 77 degrees. A man at a bag stands
    // side-on to leave the lane to a runner who comes in (footwork.js).
    assert.ok(away(m, plan.pass - 0.4) < 1.34, `${label}: ${away(m, plan.pass - 0.4).toFixed(2)} before`)
    if (!stays(m)) continue
    turned++
    const at = plan.pass + WATCH_S
    // At a bag with a runner on his way there, he keeps his feet and looks over his shoulder.
    const part = coveringStance(m.play, m.actor.track, m.park.base) ? 'head' : 'chest'
    assert.ok(away(m, at, part) < 1.6, `${label}: ${away(m, at, part).toFixed(2)} after`)
  }
  assert.ok(turned, 'nobody stands and watches')
})

test('their hands move no faster than a man can move them', (ctx) => {
  const DT = 1 / 120
  let top = 0
  for (const { plan, pose, label } of [...home, ...passed].filter((m) => m.plan)) {
    let last
    for (let t = plan.start - 0.1; t < (plan.end ?? plan.pass) + 1; t += DT) {
      // Against his body: a man who runs swings his arms and carries them along.
      const p = pose(t)
      const now = hands(p).map((hand) => hand.clone().sub(p.pelvis))
      if (last) for (const i of [0, 1]) {
        const pace = now[i].distanceTo(last[i]) / DT
        top = Math.max(top, pace)
        assert.ok(pace < 12, `${label}: a hand at ${pace.toFixed(1)} m/s at ${t.toFixed(2)}`)
      }
      last = now
    }
  }
  ctx.diagnostic(`at most ${top.toFixed(1)} m/s`)
})
