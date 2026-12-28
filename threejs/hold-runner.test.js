import test from 'node:test'
import assert from 'node:assert/strict'
import { shoulderCap, segmentDistance, solveArm } from './arms.js'
import { bodyAngles } from './body-angles.js'
import { bodyCapsules } from './body-tag.js'
import { soleHeight, studShift } from './legs.js'
import { momentAt, stagedPlay } from './moment.js'
import { angle, forward, turn } from './motion.js'
import { profile } from './profiles.js'
import { wholeGames } from './replay-fixtures.js'
import { review } from './review.js'
import { playStart, setTime } from './swing.js'
import { ballAt, pitchEnd, poseAt } from './tracks.js'
import { Vector3 as V } from 'three'

// The first baseman who holds a runner, as the viewer shows him (#242, #437).
// Few games have a throw over to him, so play games until three have one, but
// look at the pitches of the first games only: every one of them is staged.
const held = []
let overs = 0
for (let seed = 1; seed <= 48 && (overs < 3 || seed < 9); seed += 4) {
  for (const { plays, park } of await wholeGames([seed, seed + 1, seed + 2, seed + 3])) {
    let over = false
    plays.forEach((recorded, i) => {
      const { bases } = recorded.pitch.before
      const man = recorded.actors.find((a) => a.fielding && (a.id & 127) === 3)
      const d = park.base / Math.SQRT2
      const bag = new V(d, d)
      const off = new V(...man.track[0][1]).setZ(0).distanceTo(bag)
      if (bases[0] == null || off > 1) return
      const throwOver = recorded.pitch.call === 'Pickoff'
      if (!throwOver && seed > 16) return
      over ||= throwOver && recorded.catches?.some((c) => c.id === man.id)
      const play = stagedPlay(recorded, park, plays[i + 1])
      const info = review(play)
      const actor = play.actors.find((a) => a.id === man.id)
      const runner = play.actors.find((a) => a.id === bases[0])
      const glove = momentAt(play, 0, info, park).poseOf(actor).gloveArm
      const mound = new V(...play.actors.find((a) => a.fielding && (a.id & 127) === 1).track[0][1]).setZ(0)
      held.push({
        play, info, park, bag, mound, actor, runner, throwOver, glove, scale: profile(actor).stature,
        pose: (t, who = actor) => momentAt(play, t, info, park).poseOf(who),
        contact: info.timing?.contact ?? pitchEnd(play, info.events) ?? 0.45,
        label: `${play.index ?? 'throw over'} (${play.summary})`,
      })
    })
    if (over) overs++
  }
}
const pitches = held.filter((p) => !p.throwOver)
const flat = (a, b) => Math.hypot(a.x - b.x, a.y - b.y)
// The throw that he takes at the bag. One that gets away he runs after.
const taken = (p) => p.info.events.find((e) => e.actor === p.actor && flat(poseAt(p.actor.track, e.at).position, p.bag) < 1.2)
const throws = held.filter((p) => p.throwOver && taken(p))
const some = (list, what) => (assert.ok(list.length, 'no example of ' + what), list)
const off = (a, b) => Math.abs(turn(0, a - b, 1))
// The corner infielders run in from this moment on when the hitter turns to bunt, s.
const CHARGES = -0.45
const leaves = ({ play, throwOver }) => throwOver ? 0 : play.deliveryCommit

test('the games have held runners, throws over, and first basemen who throw with either hand', () => {
  assert.ok(pitches.length > 100 && throws.length >= 2, `${pitches.length} pitches, ${throws.length} throws over`)
  assert.equal(new Set(pitches.map((p) => p.glove)).size, 2)
})

test('he stands with his right shoe against the bag and does not move it', () => {
  for (const p of some(held, 'a held runner')) {
    const from = playStart(p.play)
    const first = p.pose(from).legs.map((leg) => leg.ankle)
    for (let t = from; t < leaves(p); t += 0.1) {
      const { legs } = p.pose(t)
      legs.forEach((leg, i) => {
        assert.ok(leg.ankle.distanceTo(first[i]) < 0.03, `${p.label}: a shoe moves at ${t.toFixed(2)}`)
        assert.ok(Math.abs(leg.ankle.z - soleHeight(leg.heel)) < 0.01, `${p.label}: a shoe is off the dirt at ${t.toFixed(2)}`)
      })
      // The bag is a square, 0.46 m across, that lies along the base lines.
      const heel = legs[1].ankle.clone().addScaledVector(forward(legs[1].toe), -0.08).sub(p.bag)
      const gap = Math.max(Math.abs(heel.x + heel.y), Math.abs(heel.x - heel.y)) / Math.SQRT2 - 0.23
      assert.ok(gap > 0 && gap < 0.09, `${p.label}: his heel is ${gap.toFixed(3)} m from the bag`)
    }
  }
})

test('once the pitcher is set he is down and shows him the open mitt', () => {
  for (const p of some(held, 'a held runner')) {
    const tall = p.pose(playStart(p.play)), pose = p.pose(setTime(p.play) + 0.05)
    assert.ok(tall.pelvis.z - pose.pelvis.z > 0.08 * p.scale, p.label + ': he does not bend his knees')
    const way = p.mound.clone().sub(pose.neck).setZ(0).normalize()
    assert.ok(off(pose.chest, angle(way)) < 0.45 && off(pose.head, angle(way)) < 0.1, p.label + ': he does not face the pitcher')
    const arm = pose.arms[pose.gloveArm]
    assert.ok(arm.hand.clone().sub(pose.neck).dot(way) > 0.45 * p.scale, p.label + ': the mitt is not out in front')
    assert.ok(arm.hand.z > 0.8 * p.scale, p.label + ': the mitt hangs')
    const test = { ...arm, shoulder: arm.shoulder.clone(), hand: arm.hand.clone(), elbow: arm.elbow.clone() }
    const glove = { ...pose.glove }
    solveArm(test, shoulderCap(pose, arm), pose.gloveArm ? 1 : -1, p.scale, glove)
    const palm = new V(-1, 0, 0).transformDirection(glove.frame)
    assert.ok(palm.dot(way) > 0.9, `${p.label}: the pocket is turned away (${palm.dot(way).toFixed(2)})`)
    assert.ok(glove.close < 0.05, p.label + ': the mitt is closed')
  }
})

// The limits are those of upper-body.test.js. A throw over takes the mitt where the ball is.
test('his mitt hand stays within the reach of a wrist, from the target to his fielding spot', () => {
  for (const p of some(pitches, 'a pitch with a held runner')) {
    for (let t = playStart(p.play); t < p.play.deliveryCommit + 0.7; t += 1 / 20) {
      const pose = p.pose(t)
      const m = bodyAngles(pose, p.actor).arms[p.glove].m
      const say = `${p.label} at ${t.toFixed(2)} s`
      assert.ok(m['wrist toward thumb'] > -47 && m['wrist toward thumb'] < 43, `${say}: sideways ${m['wrist toward thumb'].toFixed(0)}`)
      assert.ok(m['wrist toward palm'] > -70 && m['wrist toward palm'] < 75, `${say}: bent ${m['wrist toward palm'].toFixed(0)}`)
      assert.ok(m['palm up'] > -95 && m['palm up'] < 100, `${say}: forearm turned ${m['palm up'].toFixed(0)}`)
    }
  }
})

test('he goes to his fielding spot with his face to the hitter and is set for the pitch', () => {
  for (const p of some(pitches, 'a pitch with a held runner')) {
    const home = (pose) => angle(pose.pelvis.clone().setZ(0).negate())
    for (let t = leaves(p); t <= p.contact; t += 0.05) {
      const pose = p.pose(t)
      assert.ok(off(pose.chest, home(pose)) < 0.85, `${p.label}: he turns away from the hitter at ${t.toFixed(2)}`)
    }
    // When the hitter turns to bunt he does not stay there: he runs in at once.
    if (p.play.pitch.bunt) continue
    const pose = p.pose(Math.min(p.contact, 0.3))
    const spot = poseAt(p.actor.track, 0.1).position
    assert.ok(off(pose.chest, home(pose)) < 0.25, p.label + ': he is not square to the hitter')
    assert.ok(flat(pose.pelvis, spot) < 0.25, p.label + ': he is not where the recording has him')
    for (const [i, leg] of pose.legs.entries())
      assert.ok(leg.ankle.distanceTo(p.pose(0.1).legs[i].ankle) < 0.03, p.label + ': he still steps as the pitch comes in')
  }
})

// Where the studs under the ball of the foot are. They stay on their spot when
// his heel comes up as he goes down on that knee for the tag.
const studs = (leg) => leg.ankle.clone().addScaledVector(forward(leg.toe), -studShift(leg.heel))

test('on a throw over he takes the ball and tags with both shoes where they were', () => {
  for (const p of some(throws, 'a throw over')) {
    const event = taken(p)
    const before = p.pose(-0.1).legs.map(studs)
    const [tag] = event.tags
    // He steps out to a man he cannot reach from his spot, once he has the ball.
    const far = tag && poseAt(p.play.actors.find((a) => a.id === tag.runner).track, tag.at).position
      .distanceTo(poseAt(p.actor.track, tag.at).position) > p.scale
    const until = far ? event.at : tag?.at ?? event.at
    // To a ball more than a stretch from the bag he has to step (`FAR_M`).
    const wide = flat(ballAt(p.play.ball, event.at), p.bag) > 1.1
    if (!wide)
      for (let t = 0; t <= until; t += 1 / 60) for (const [i, leg] of p.pose(t).legs.entries())
        assert.ok(flat(studs(leg), before[i]) < 0.06, `${p.label}: shoe ${i} moves ${flat(studs(leg), before[i]).toFixed(2)} m at ${t.toFixed(2)}`)
    const pose = p.pose(event.at)
    assert.ok(pose.arms[pose.gloveArm].hand.distanceTo(ballAt(p.play.ball, event.at)) < 0.02, p.label + ': the mitt misses the ball')
  }
})

test('he moves smoothly, his limbs keep their length, and he keeps clear of the runner', (ctx) => {
  const step = 1 / 60
  const LIMIT = { belt: 4.5, neck: 4.5, mitt: 8, hand: 8, shoe: 9 } // m/s, our choice
  // He goes down quicker for a throw at the runner's hands, half a metre up.
  const LOW = { ...LIMIT, neck: 5 }
  let nearest = Infinity, where
  for (const p of some(held, 'a held runner')) {
    const event = p.throwOver && taken(p)
    // On a bunt the arms of a run take over as he charges from his spot.
    const until = p.throwOver ? event?.at ?? 0 : p.play.pitch.bunt ? CHARGES : p.contact
    let before = null
    for (let t = setTime(p.play) - 0.7; t < until; t += step) {
      // Nothing moves while he waits for the pitcher.
      if (t > setTime(p.play) + 0.2 && t < leaves(p) - 0.1) t = leaves(p) - 0.1
      const pose = p.pose(t)
      const at = `${p.label} at ${t.toFixed(2)}: `
      const points = { belt: pose.pelvis, neck: pose.neck, mitt: pose.arms[pose.gloveArm].hand, hand: pose.arms[1 - pose.gloveArm].hand }
      pose.legs.forEach((leg, i) => {
        points['shoe ' + i] = leg.ankle
        assert.ok(leg.hip.distanceTo(leg.ankle) < 2.04 * leg.length, at + `leg ${i} is stretched`)
      })
      const back = pose.neck.distanceTo(pose.pelvis) / p.scale
      // He folds a little more for a throw in the dirt.
      const dirt = event && ballAt(p.play.ball, event.at).z < 0.2
      assert.ok(back > (dirt ? 0.4 : 0.42) && back < 0.6, at + `his back is ${back.toFixed(2)} long`)
      if (before) for (const key in points) {
        const speed = points[key].distanceTo(before.points[key]) / (t - before.t)
        assert.ok(speed < (p.throwOver ? LOW : LIMIT)[key.split(' ')[0]], at + `${key} goes ${speed.toFixed(1)} m/s`)
      }
      before = { points, t }
      const [mine, his] = [pose, p.pose(t, p.runner)].map(bodyCapsules)
      if (!p.throwOver || t < 0.5) for (const [a, b, r] of mine) for (const [c, d, q] of his)
        if (segmentDistance(a, b, c, d) - r - q < nearest) [nearest, where] = [segmentDistance(a, b, c, d) - r - q, at]
    }
  }
  ctx.diagnostic(`nearest to the runner ${nearest.toFixed(3)} m`)
  assert.ok(nearest > 0, `${where}he is ${-nearest.toFixed(3)} m inside the runner`)
})
