import assert from 'node:assert/strict'
import test from 'node:test'
import { playerPose } from './defense.js'
import { softness } from './easy-throw.js'
import { angle, turn } from './motion.js'
import { wholeGames } from './pool-games.js'
import { review } from './review.js'
import { ballAt, poseAt } from './tracks.js'
import { lerp } from './axes.js'

const degrees = 180 / Math.PI

// Every overhand throw a fielder had time to set himself for, in two games.
const throws = []
for (const { park, plays } of await wholeGames([3, 5])) {
  for (const play of plays) {
    const { timing, events } = review(play)
    if (!timing) continue
    for (const e of events) {
      const { actor, throwAt } = e
      if (throwAt == null || throwAt - e.at < 0.62 || !e.target || e.bag || e.diving || e.riseAt ||
          e.touches?.length || e.receive || ballAt(play.ball, throwAt).z < 1.25) continue
      const release = ballAt(play.ball, throwAt)
      const speed = ballAt(play.ball, throwAt + 0.04).distanceTo(release) / 0.04
      const pace = poseAt(actor.track, throwAt + 0.1).position
        .distanceTo(poseAt(actor.track, throwAt - 0.1).position) / 0.2
      const pose = (dt) => playerPose(play, actor, throwAt + dt, timing.contact, events, park.base)
      const hand = actor.throwingSide ?? e.throwingSide ?? 1
      const aim = angle(e.target)
      // Degrees away from facing the target, glove shoulder leading.
      const closed = (heading) => hand * turn(0, heading - aim, 1) * degrees
      const toward = e.target.clone().setZ(0).normalize()
      const lead = hand > 0 ? 0 : 1
      const label = `play ${play.index} fielder ${actor.id}`
      // His own way toward the target over the step. He can be going away from it.
      const moved = poseAt(actor.track, throwAt).position
        .sub(poseAt(actor.track, throwAt - 0.4).position)
      const travel = moved.dot(toward)
      const sideways = moved.addScaledVector(toward, -travel).length()
      // Or he has only just stopped going away from it, and comes round on the spot.
      const place = (dt) => poseAt(actor.track, throwAt + dt).position.dot(toward)
      const retreat = Math.max(place(-0.6) - place(0), place(-0.9) - place(-0.3))
      // 0 for a full throw, 1 for the softest one, which needs less of all this.
      const soft = softness(e)
      throws.push({ e, soft, speed, pace, pose, closed, toward, travel, retreat, sideways, lead, label })
    }
  }
}

test('a fielder turns side-on, then his hips open before his chest', () => {
  assert.ok(throws.length, 'no overhand throws with time to set')
  for (const { pose, closed, soft, label } of throws) {
    const { hips, chest } = pose(-0.18)
    assert.ok(closed(chest) > lerp(55, 25, soft), `${label}: chest only ${closed(chest).toFixed(0)} degrees side-on`)
    assert.ok(closed(hips) > lerp(40, 15, soft), `${label}: hips only ${closed(hips).toFixed(0)} degrees side-on`)
    let most = 0, last
    for (let dt = -0.6; dt <= 0.4; dt += 1 / 120) {
      const p = pose(dt)
      if (dt > -0.2 && dt < 0) most = Math.max(most, closed(p.chest) - closed(p.hips))
      if (last) for (const part of ['hips', 'chest'])
        assert.ok(Math.abs(p[part] - last[part]) * 120 < 22, `${label}: ${part} snap round at ${dt.toFixed(2)}`)
      last = p
    }
    assert.ok(most > lerp(35, 10, soft) && most < 60, `${label}: upper body twists ${most.toFixed(0)} degrees`)
    // On film the chest still opens as the ball goes. It is square just after.
    assert.ok(closed(pose(0).chest) < 10, `${label}: chest not round at release`)
  }
})

test('he steps at the target with his lead foot', (t) => {
  let steps = 0
  const short = []
  for (const { speed, soft, pose, toward, travel, retreat, sideways, lead, label } of throws) {
    // Going away from the target, or running across the line to it (2.5 m/s or
    // more), he throws off his running stride.
    if (travel < -0.05 || retreat > 0.15 || sideways > 1) continue
    steps++
    const along = (dt) => pose(dt).legs[lead].ankle.dot(toward)
    const start = Math.min(...[-0.5, -0.42, -0.35, -0.3, -0.25, -0.2].map(along))
    const { legs } = pose(-0.03)
    // The softer the throw, the shorter the step.
    const least = Math.min(0.4, Math.max(0.35, 0.35 + (speed - 25) * 0.05 / 3))
    const moves = along(-0.03) - start
    // From feet already apart a short one will do, and more so for a soft throw. How far
    // apart they end is what the films show, and that is checked below.
    // In an easy one that foot is down long before the release (easy-throw.js).
    assert.ok(soft > 0.3 || moves > 0.15, `${label}: lead foot moves ${moves.toFixed(2)} m`)
    // One whose front foot already stands well out has less of a step to take.
    if (soft <= 0.3 && moves < least) short.push(label)
    assert.ok(legs[lead].ankle.z < 0.13, `${label}: lead foot not down`)
    const spread = legs[lead].ankle.clone().sub(pose(-0.14).legs[1 - lead].ankle).dot(toward)
    // An infielder steps out about two fifths of his height or more.
    assert.ok(spread > lerp(0.65, 0.5, soft), `${label}: feet only ${spread.toFixed(2)} m apart`)
  }
  assert.ok(steps, 'no throws toward the target')
  assert.ok(short.length <= 0.06 * steps, `short steps: ${short.join(', ')}`)
  t.diagnostic(`${steps} of ${throws.length} throws`)
})

test('a hard throw takes a bigger turn and a longer step than an easy one', () => {
  const mean = (list) => list.reduce((sum, x) => sum + x, 0) / list.length
  // Men who stand: one who still walks has his hips farther over his front foot.
  const still = throws.filter(({ pace }) => pace < 0.5)
  const hard = still.filter(({ speed }) => speed > 33)
  const easy = still.filter(({ speed }) => speed < 29)
  assert.ok(hard.length && easy.length, 'need hard and easy throws')
  const chest = ({ pose, closed }) => closed(pose(-0.18).chest)
  const step = ({ pose, toward, lead }) => {
    const { legs, pelvis } = pose(-0.03)
    return legs[lead].ankle.clone().sub(pelvis).dot(toward)
  }
  assert.ok(mean(hard.map(chest)) > mean(easy.map(chest)) + 5)
  assert.ok(mean(hard.map(step)) > mean(easy.map(step)) + 0.02)
})
