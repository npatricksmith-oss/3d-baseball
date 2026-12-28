import assert from 'node:assert/strict'
import test from 'node:test'
import { Vector3 } from 'three'
import { shoulderCap, solveArm } from './arms.js'
import { bareHanded } from './bare-hand.js'
import { CATCH, catchForm } from './catch-form.js'
import { playerPose } from './defense.js'
import { across, angle, bagOffset, fitToBase, forward, turn, lerp } from './motion.js'
import { canGather } from './exchange.js'
import { momentAt, stagedPlay } from './moment.js'
import { gamesUntil } from './movement-fixtures.js'
import { profile } from './profiles.js'
import { wholeGame } from './pool-games.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'

// Every catch, pickup and throw taken in three whole games, as drawn at
// the instant the ball reaches the glove. Dives, tags and the catcher's
// pitches have their own poses.
const degrees = (a) => Math.abs(turn(0, a, 1)) * (180 / Math.PI)
const catches = []
for (const seed of [3, 5, 11]) {
  const { park, plays } = wholeGame(seed)
  for (const play of plays) {
    const { timing, events } = review(play)
    if (!timing) continue
    for (const event of events) {
      if (event.receive || event.reachOnly || event.diving || event.riseAt != null || event.tags.length) continue
      const at = (dt) => playerPose(play, event.actor, event.at + dt, timing.contact, events, park.base)
      const pose = at(0)
      const arm = pose.arms[pose.gloveArm]
      solveArm(arm, shoulderCap(pose, arm), pose.gloveArm ? 1 : -1, profile(event.actor).stature, pose.glove)
      const palm = new Vector3(-1, 0, 0).applyMatrix4(pose.glove.frame)
      const fingers = new Vector3(0, 0, 1).applyMatrix4(pose.glove.frame)
      catches.push({ name: `game ${seed} play ${play.index}`, event, form: event.form, pose, at, palm, fingers, base: park.base })
    }
  }
}
const find = (what, test) => {
  const found = catches.filter(test)
  assert.ok(found.length, 'no ' + what)
  return found
}

test('a fielder faces where the ball came from when he catches it', (t) => {
  const found = find('catches facing the ball', ({ event, form }) =>
    !event.bag && (form.kind === 'one' || form.kind === 'two' || form.kind === 'basket'))
  for (const { name, event, form, pose } of found) {
    assert.ok(degrees(pose.glove.angle - form.from) <= CATCH.openRun + 0.01, name + ' body')
    // On film he reaches for a backhand with his glove shoulder ahead, side-on to the ball.
    assert.ok(degrees(pose.chest - form.from) < lerp(48, 80, form.backhand ?? 0), name + ' chest')
    // A ball that drops straight down comes from no side, so its line is only a rough one.
    const straight = Math.hypot(event.incoming.x, event.incoming.y) < 0.1 * Math.abs(event.incoming.z)
    assert.ok(degrees(pose.head - form.from) < (straight ? 40 : 30), name + ' eyes')
  }
  t.diagnostic(found.length + ' catches')
})

test('fingers point up above the waist and down below it, with the palm to the ball', (t) => {
  const found = find('catches of a moving ball', ({ event }) => event.incoming.length() > 0.12)
  let wrong = 0
  for (const { name, event, form, palm, fingers } of found) {
    assert.equal(form.fingers, form.kind === 'basket' || form.height < CATCH.waist ? -1 : 1)
    // The glove hangs at his side as he picks one up with his bare hand.
    if (bareHanded(event)) continue
    // A throw that comes up at him off the ground meets the palm at a slant.
    assert.ok(palm.angleTo(event.incoming) < (event.incoming.z > 0.1 ? 0.8 : 0.68), name + ' palm')
    if (form.fingers < 0) assert.ok(fingers.z < 0.05, name + ' fingers down')
    // At his belt either way is natural, and for a throw that comes up at him off the ground.
    else if (form.height < CATCH.waist + 0.02 || event.incoming.z > 0.1) continue
    // A ball dropping almost straight down can leave them level.
    else {
      assert.ok(fingers.z > -0.25, name + ' fingers up')
      if (fingers.z < -0.05) wrong++
    }
  }
  assert.ok(wrong / found.length < 0.02, `${wrong} of ${found.length} turned over`)
  t.diagnostic(found.length + ' catches')
})

test('after a backhand his arm stays long until the hands meet', () => {
  let seen = 0
  for (const seed of [3, 5, 11]) {
    const { park, plays } = wholeGame(seed)
    for (const recorded of plays) {
      const play = stagedPlay(recorded, park)
      const info = review(play)
      for (const event of info.events) {
        if (!(event.form?.backhand > 0.9) || !canGather(event) || (event.actor.id & 127) > 6 || event.throwAt - event.at < 0.9) continue
        seen++
        for (const dt of [0, 0.05, 0.1, 0.15, 0.2, 0.25, 0.3]) {
          const pose = momentAt(play, event.at + dt, info, park).poseOf(event.actor)
          const { shoulder, hand } = pose.arms[pose.gloveArm]
          const long = shoulder.distanceTo(hand) / profile(event.actor).stature
          assert.ok(long > 0.5, `game ${seed} play ${play.index}: ${long.toFixed(2)} of his size ${dt} s after it`)
        }
      }
    }
  }
  assert.ok(seen, 'no backhand')
})

test('routine catches use two hands, in front of the chest', (t) => {
  const found = find('two-handed catches', ({ event, form }) => form.kind === 'two' && !event.bag && !event.touches.length)
  for (const { name, event, form, pose } of found) {
    const glove = pose.arms[pose.gloveArm].hand
    const bare = pose.arms[1 - pose.gloveArm].hand
    assert.ok(bare.distanceTo(glove) < 0.22, name + ' hands apart')
    // Bent over a grounder his neck is above the glove. Measure from the hips.
    const from = form.height < CATCH.waist ? pose.pelvis : pose.neck
    // A ball over his cap is nearly above him: the glove is in front of his forehead, not out at arm's length.
    assert.ok(glove.clone().sub(from).dot(forward(pose.chest)) > (form.height > 1.9 ? 0.12 : 0.2), name + ' jammed')
    if (form.height < 0.35) assert.ok(bare.z > glove.z + 0.05, name + ' hand over the top')
    if (form.height < 1.5) assert.ok(pose.pelvis.z < 0.9 * profile(event.actor).stature, name + ' knees straight')
  }
  t.diagnostic(found.length + ' catches')
})

test('no basket or over-the-shoulder catch on a routine play', () => {
  for (const { name, event, form } of catches) {
    if (form.kind === 'shoulder') {
      assert.ok(event.caughtInAir && form.speed >= CATCH.shoulderSpeed && form.away > 0.8 * form.speed, name)
    }
    if (form.kind === 'basket') {
      assert.ok(event.caughtInAir && form.speed >= CATCH.basketSpeed && form.height < CATCH.chest, name)
    }
  }
})

// The rare kinds may not come up in three games. Run one fielder into the
// same fly at different speeds and heights.
test('running speed, direction and height choose the kind of catch', () => {
  const kind = ({ velocity = [0, 0], height = 1.5, incoming = [0, -0.6, 0.6], wide = 0, air = true, playerId = 3, id = 8 }) => {
    const at = 4
    const spot = new Vector3(0, 80, 0)
    const actor = { id, playerId, fielding: true, physique: { stature: 1, build: 1 }, track: [
      [at - 2, [-2 * velocity[0], 80 - 2 * velocity[1], 0], 0], [at + 1, [velocity[0], 80 + velocity[1], 0], 0]] }
    return catchForm({ actor, at, height, point: spot.clone().add(new Vector3(wide, 0, height)),
      incoming: new Vector3(...incoming), caughtInAir: air, touches: [], tags: [], stretchDistance: 0 })
  }
  assert.equal(kind({}).kind, 'two', 'waiting under it')
  assert.equal(kind({ velocity: [0, 3] }).kind, 'two', 'drifting back')
  assert.equal(kind({ wide: 0.4 }).kind, 'two', 'a step to one side')
  // Most outfielders put up the glove alone. An infielder uses both hands.
  assert.equal(kind({ playerId: 4 }).kind, 'one', 'waiting under it, glove alone')
  assert.equal(kind({ playerId: 4, velocity: [0, -7], height: 0.9 }).kind, 'one', 'running in on a low one')
  assert.equal(kind({ playerId: 4, height: 0.9 }).kind, 'two', 'a low one right at him')
  assert.equal(kind({ playerId: 4, air: false }).kind, 'two', 'a ball on the bounce')
  assert.equal(kind({ playerId: 4, id: 4 }).kind, 'two', 'a second baseman')
  assert.equal(kind({ velocity: [0, 7] }).kind, 'shoulder', 'sprinting straight back')
  assert.equal(kind({ velocity: [6, 4] }).kind, 'one', 'sprinting across')
  assert.equal(kind({ velocity: [0, -7] }).kind, 'two', 'charging a ball at his chest')
  assert.equal(kind({ velocity: [0, -6], height: 1.1 }).kind, 'basket', 'charging a sinking fly')
  assert.equal(kind({ velocity: [0, -2], height: 1.1 }).kind, 'two', 'jogging in on it')
  assert.equal(kind({ wide: 1 }).kind, 'one', 'outside his shoulders')
  assert.equal(kind({ height: 2.3 }).kind, 'one', 'over his head')
  assert.equal(kind({ velocity: [0, 6], height: 0.05, incoming: [0, -1, 0], air: false }).kind, 'chase', 'running a ball down')
})

// Not a toss taken on the way over the base: that one can come a little behind him.
test('on the run to his throwing side he takes a grounder backhand, with the bare hand behind him', () => {
  for (const { name, event, pose, form } of find('backhand', ({ form, event }) => form.backhand > 0.9 && !event.touches.length)) {
    const side = event.throwingSide ?? 1
    // Over from where his hips point: his glove shoulder goes with the glove.
    const out = across(pose.hips).multiplyScalar(side)
    const glove = pose.arms[pose.gloveArm].hand.clone().sub(pose.neck)
    const bare = pose.arms[1 - pose.gloveArm].hand.clone().sub(pose.neck)
    assert.ok(glove.dot(out) > 0.1, `${name}: glove ${glove.dot(out).toFixed(2)} m over`)
    assert.ok(bare.dot(forward(pose.hips)) < -0.1, `${name}: bare hand ${bare.dot(forward(pose.hips)).toFixed(2)} m ahead`)
    for (const leg of pose.legs) {
      const past = event.point.clone().sub(leg.ankle).dot(forward(pose.hips))
      assert.ok(past > 0.15, `${name}: glove only ${past.toFixed(2)} m past a foot`)
    }
    assert.equal(form.kind, 'one')
  }
})

test('a man on any base stretches off it with the throwing-side foot down', (t) => {
  const found = find('stretches', ({ event }) => event.bag && event.throwAt == null && !event.touches.length &&
    event.stretchDistance > 0.3 && poseAt(event.actor.track, event.at).position.distanceTo(event.bag) < 0.1 &&
    poseAt(event.actor.track, event.at + 0.6).position.distanceTo(event.bag) < 0.9)
  let far = 0
  for (const { name, event, pose, base } of found) {
    const { stature } = profile(event.actor)
    for (const leg of pose.legs) fitToBase(leg, base)
    const back = pose.legs[1 - pose.gloveArm]
    const lead = pose.legs[pose.gloveArm]
    // At a full stretch only the front of his shoe is on the bag, and his heel is up over it or past it.
    const front = 0.15 * Math.cos(back.heel) - 0.09 * Math.sin(back.heel)
    const toes = back.ankle.clone().add(forward(back.toe).multiplyScalar(front))
    const onBag = Math.min(...[back.ankle, toes].map((p) => p.clone().setZ(0).distanceTo(event.bag)))
    assert.ok(onBag < 0.22, name + ' off the bag')
    const step = lead.ankle.clone().sub(back.ankle).setZ(0)
    // A ball over the bag needs no step out, only his feet under him.
    const ahead = event.point.clone().sub(event.bag).dot(forward(event.form.from))
    if (ahead > 0.6) assert.ok(step.length() > 0.35, name + ' no stride')
    const trunk = pose.neck.clone().sub(pose.pelvis)
    // He may lean sideways to a wide throw. He then faces the ball, not the thrower.
    if (ahead > -0.5) assert.ok(trunk.dot(forward(angle(event.facing))) > -0.3 * trunk.z, name + ' leans back')
    if (event.stretchDistance <= CATCH.stretch) continue
    far++
    // He stays taller over a shorter step for a throw above his shoulders.
    // For a ball beside the bag he steps no farther out than it is.
    if (ahead > 0.6) assert.ok(step.dot(forward(angle(event.facing))) > (event.height < 1.6 ? 0.6 : event.height < 1.9 ? 0.45 : 0.4), name + ' stride')
    const arm = pose.arms[pose.gloveArm]
    // For one below his knees his chest comes down to the ball as well, and less so above them.
    const least = 0.4 + 0.17 * Math.min(1, Math.max(0, (event.height - 0.6) / 0.2))
    assert.ok(arm.shoulder.distanceTo(arm.hand) > least * stature, name + ' arm not out')
    // He stands taller only to reach a throw above his shoulders.
    if (event.height < 1.6) assert.ok(pose.pelvis.z < 0.92 * stature, name + ' hips high')
  }
  assert.ok(far, 'no full stretches')
  assert.ok(bagOffset(found[0].event.bag.clone(), found[0].base).length() < 1e-6)
  t.diagnostic(`${found.length} stretches, ${far} at full reach`)
})

test('a replay saved without throwing hands still draws every man at a bag', async () => {
  let near = 0
  const nearFirst = (e) => e.base === 1 && e.stretchDistance > 0.25 && e.stretchDistance < 1.1
  const games = await gamesUntil([5], [({ plays }) => plays.some((p) => p.pitch?.contact != null && review(p).events.some(nearFirst))])
  for (const { park, saved } of games.flatMap(({ park, plays }) => plays.map((saved) => ({ park, saved })))) {
    const play = { ...saved, actors: saved.actors.map(({ throwingSide, ...actor }) => actor) }
    const { timing, events } = review(play)
    if (!timing) continue
    for (const event of events) {
      if (!event.bag || event.throwingSide != null) continue
      if (nearFirst(event)) near++
      const pose = playerPose(play, event.actor, event.at, timing.contact, events, park.base)
      const joints = [pose.pelvis, pose.neck, ...pose.legs.map((leg) => leg.ankle), ...pose.arms.map((arm) => arm.hand)]
      assert.ok(joints.every((p) => Number.isFinite(p.x + p.y + p.z)), `play ${play.index}`)
    }
  }
  assert.ok(near, 'no throws near first')
})

test('neither hand jumps as he goes down for a ball', (t) => {
  let count = 0
  for (const seed of [7, 10]) {
    const { park, plays } = wholeGame(seed)
    for (const play of plays) {
      const { timing, events } = review(play)
      if (!timing) continue
      for (const event of events) {
        if (event.receive || event.bag || event.diving || event.throwAt == null && !event.form) continue
        count++
        let before
        for (let dt = -0.6; dt < 0; dt += 1 / 120) {
          const { arms, gloveArm } = playerPose(play, event.actor, event.at + dt, timing.contact, events, park.base)
          arms.forEach(({ hand }, i) => {
            const speed = before ? hand.distanceTo(before[i].hand) * 120 : 0
            // The empty hand is lighter and swings up faster.
            assert.ok(speed < (i === gloveArm ? 25 : 38), `game ${seed} play ${play.index} ${dt.toFixed(2)} s: ${i === gloveArm ? 'glove' : 'bare'} hand ${speed.toFixed(0)} m/s`)
          })
          before = arms
        }
      }
    }
  }
  assert.ok(count > 0, 'no catches')
  t.diagnostic(`${count} catches`)
})
