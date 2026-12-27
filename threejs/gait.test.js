import {
  arrival, firstToHome, firstWith, matching, overrunsFromBothBoxes, reels, scoringDoubles, turnaround, walkBacks,
} from './movement-fixtures.js'
import { reel } from './pool-games.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import { Line3, Vector3 } from 'three'
import { pickupSteps } from './field-steps.js'
import { gait } from './gait.js'
import { savedRunningPlays, runningReel } from './running-fixtures.js'
import { cleatRise } from './cleat.js'
import { soleHeight } from './legs.js'
import { playerPose } from './defense.js'
import { slideIn } from './field-slide.js'
import { review } from './review.js'
import { poseAt } from './tracks.js'
import { bagOffset, course, fitToBase, forward, across } from './motion.js'
import { profile } from './profiles.js'
import { swingPose, swingTiming } from './swing.js'

const { park, plays } = reel()
const doubles = firstWith('a double to center', (p) => /\bdouble to center\b/i.test(p.summary))
const d = park.base / Math.SQRT2
const second = new Vector3(0, 2 * d)
const fromFirst = savedRunningPlays.flatMap((play) => play.actors
  .filter((actor) => !actor.fielding && actor.id !== play.batter && actor.track[0][1][0] > d / 2)
  .map((actor) => ({ play, actor })))
// Find each moment of a run from the recorded route, never from the clock:
// a change elsewhere in the game moves every time in a play.
function closestTo(actor, bag, from = 0, to = actor.track.at(-1)[0]) {
  let best = from
  for (let t = from; t <= to; t += 1 / 240)
    if (poseAt(actor.track, t).position.distanceTo(bag) < poseAt(actor.track, best).position.distanceTo(bag))
      best = t
  return best
}

function runner(play) {
  const actor = play.actors.find((a) => a.id === play.batter)
  const timing = swingTiming(play)
  const first = timing.finish + 0.13
  const mirror = Math.sign(actor.track[0][1][0])
  return {
    actor,
    first,
    pose: (t) => swingPose(play, actor, t, timing, park.base),
    run: (t) => gait(actor, t, first, { mirror, base: park.base, stature: profile(actor).stature }),
  }
}

function leftAnkle({ play, actor }) {
  const { timing, events } = review(play)
  return (t) => {
    const leg = playerPose(play, actor, t, timing.contact, events, park.base).legs[0]
    fitToBase(leg, park.base)
    return leg.ankle
  }
}

test('a runner lifts the left heel clear of second before pushing off for third', () => {
  for (const clip of matching(fromFirst, 'a turn through second on a single', ({ play, actor }) =>
    /single/i.test(play.summary) && actor.track.at(-1)[1][0] < -d / 2)) {
    const left = leftAnkle(clip)
    // Follow the whole push-off in 0.1 ms increments, including the
    // old 19 mm drop at 6.288 s even if the contact time shifts.
    let last = left(6.27)
    assert.ok(last.z > 0.11)
    for (let i = 1; i <= 800; i++) {
      const t = 6.27 + i / 10000
      const ankle = left(t)
      assert.ok(ankle.distanceTo(last) < 0.002, `left ankle jumped at ${t} s`)
      last = ankle
    }
    assert.ok(last.z > 0.2)
  }
})

test('a runner swings the folded cleat over the shoulder of second', () => {
  for (const clip of matching(fromFirst, 'a runner forced at second', ({ play, actor }) =>
    /out at second/i.test(play.summary) && new Vector3(...actor.track.at(-1)[1]).distanceTo(second) < 0.22)) {
    const left = leftAnkle(clip)
    const start = arrival(clip.actor, second) - 0.06
    let last = left(start)
    for (let i = 1; i <= 500; i++) {
      const t = start + i / 10000
      const ankle = left(t)
      assert.ok(ankle.distanceTo(last) < 0.002, `left ankle jumped at ${t} s`)
      last = ankle
    }
  }
})

test('both boxes cross first on a held cleat without redirecting the replay', () => {
  const boxes = new Set()
  for (const play of [...overrunsFromBothBoxes(), ...doubles]) {
    const { actor, pose, run } = runner(play)
    const at = arrival(actor, new Vector3(d, d))
    const p = pose(at)
    boxes.add(p.mirror)
    const bag = new Vector3(p.mirror * d, d, 0)
    const support = p.legs.findIndex((l) => l.ankle.distanceTo(bag) < 0.2)
    assert.notEqual(support, -1)
    const leg = p.legs[support]
    assert.equal(leg.ankle.z, 0.092)
    assert.deepEqual(leg.ankle, pose(at + 0.023).legs[support].ankle)
    fitToBase(leg, park.base)
    assert.equal(leg.ankle.z, 0.182)
    // His hips stand over the recorded place, but for the lean into a turn.
    assert.ok(p.pelvis.clone().setZ(0).distanceTo(run(at).root) < 0.01 + Math.abs(run(at).bank))
    if (doubles.includes(play)) {
      const lean = p.neck
        .clone()
        .sub(p.pelvis)
        .dot(across(run(at).heading))
      // Left, toward second: the pose of a man from the other box is mirrored.
      assert.ok(-p.mirror * lean > 0.07)
    }
  }
  assert.equal(boxes.size, 2)
})

test('sprint recovery clears the dirt and support does not overstretch either leg', () => {
  for (const play of plays) {
    const { first, actor, pose } = runner(play)
    let maxLift = 0
    let prior
    for (let t = first + 0.18; t < play.duration; t += 1 / 240) {
      const p = pose(t)
      for (const [i, leg] of p.legs.entries()) {
        const { hip, ankle, heel } = leg
        assert.ok(ankle.distanceTo(hip) < 0.98 * profile(actor).stature)
        // Check both rows of studs and the toe, including a heel-first
        // landing. A single point at +17.4 cm would miss the rear studs
        // and hold the front ones above the dirt during toe-off.
        for (const [h, d] of [
          [0.09, -0.082],
          [0.092, -0.056],
          [0.092, 0.13],
          [0.083, 0.142],
          [0.072, 0.158],
          [0.055, 0.181],
          [0.035, 0.203],
        ]) {
          assert.ok(ankle.z >= h * Math.cos(heel) + d * Math.sin(heel) - 1e-6)
        }
        if (prior) {
          const last = prior.legs[i]
          assert.ok(ankle.distanceTo(last.ankle) < 0.088)
          if (ankle.z === 0.092 && last.ankle.z === 0.092) {
            assert.ok(ankle.distanceTo(last.ankle) < 1e-8)
            assert.equal(leg.toe, last.toe)
          }
        }
        maxLift = Math.max(maxLift, ankle.z)
      }
      prior = p
    }
    assert.ok(maxLift > 0.46)
  }
})

// When a runner who turned back past first is walking toward the bag at a
// normal pace, from the recorded route alone. Null if he never does with
// time left for a full step.
function walkingBack(play, actor) {
  const bag = new Vector3(d, d)
  const at = (t) => poseAt(actor.track, t).position
  const toward = (t) => (at(t - 0.05).distanceTo(bag) - at(t + 0.05).distanceTo(bag)) / 0.1
  for (let t = turnaround(actor); t < play.duration - 1; t += 1 / 240) if (toward(t) > 1.3) return t
  return null
}

// Every hitter walking back to first at a normal pace must take a step
// that lands on the heel, rolls to the toe and moves his weight across.
function walkStep(play) {
  const { run, pose, actor } = runner(play)
  const walk = walkingBack(play, actor)
  if (walk == null) return false
  const named = `play ${play.index} (${play.summary})`
  const heelDown = (t) => {
    const { ankle, heel } = pose(t).legs[0]
    return heel < -0.1 && ankle.z - soleHeight(heel) < 1e-6
  }
  const step = 1 / 480
  let start = walk
  while (start < play.duration - 0.4 && !(heelDown(start) && !heelDown(start - step))) start += step
  assert.ok(start < play.duration - 0.4,
    `no left heel strike while walking back to first, ${named} walking from ${walk.toFixed(2)} s`)
  const contact = pose(start)
  const down = pose(start + 0.066)
  const pass = pose(start + 0.22)
  const up = pose(start + 0.265)
  // The push comes later in a slower step and sooner in a quick one, so find it by the raised heel.
  let off = start + 0.32
  while (off < start + 0.55 && pose(off).legs[0].heel <= 0.35) off += step
  const push = pose(off)
  const heading = run(start).heading
  const along = forward(heading)
  const ahead = (a, b) => a.clone().sub(b).dot(along)
  const flex = ({ hip, knee, ankle }) => knee.clone().sub(hip).angleTo(ankle.clone().sub(knee))
  const where = `play ${play.index} (${play.summary}) at ${start.toFixed(3)} s`
  assert.ok(contact.legs[0].heel < -0.14 && push.legs[0].heel > 0.2, 'the step rolls from heel to toe, ' + where)
  // His first step after the turn is short and slow. The knee gives later in it.
  const given = Math.max(...[0.066, 0.1, 0.13].map((late) => flex(pose(start + late).legs[0])))
  assert.ok(given > flex(contact.legs[0]) + 0.12, 'the knee gives as the weight comes on, ' + where)
  assert.ok(pass.legs[0].heel < 0.02 && pass.legs[1].ankle.z > 0.12, 'the free foot swings through, ' + where)
  assert.ok(up.pelvis.z > down.pelvis.z + 0.029, 'the hips rise over the supporting leg, ' + where)
  assert.ok(pass.legs[0].hip.z > pass.legs[1].hip.z + 0.007, `the supporting hip is higher, ${pass.legs[0].hip.z - pass.legs[1].hip.z} ` + where)
  assert.ok(
    pass.neck
      .clone()
      .sub(pass.pelvis)
      .dot(across(run(start + 0.22).heading)) < -0.03,
    'the body shifts over the supporting leg, ' + where,
  )
  // The opposite arm and shoulder reach forward with the leading foot.
  for (const [p, i] of [
    [contact, 0],
    [push, 1],
  ]) {
    assert.ok(ahead(p.legs[i].ankle, p.legs[1 - i].ankle) > 0.4, 'stride length, ' + where)
    assert.ok(ahead(p.arms[1 - i].hand, p.arms[i].hand) > 0.25, `the opposite hand swings forward by ${ahead(p.arms[1 - i].hand, p.arms[i].hand).toFixed(3)} m, leg ${i}, speed ${run(start).speed?.toFixed(2)}, ` + where)
    assert.ok(ahead(p.arms[1 - i].shoulder, p.arms[i].shoulder) > 0.02, 'the opposite shoulder leads, ' + where)
    assert.ok(ahead(p.legs[i].hip, p.legs[1 - i].hip) > 0, 'the leading hip reaches, ' + where)
  }
  // The same heel or toe stud stays put as the ankle moves over it,
  // for as long as the shoe is on the ground.
  const flat = pass.legs[0]
  let planted = 0
  for (let i = 0; i <= 96; i++) {
    const leg = pose(start + i / 240).legs[0]
    if (leg.ankle.z - soleHeight(leg.heel) > 1e-6) break
    planted = i / 240
    const stud = leg.heel < 0 ? -0.056 : 0.13
    const offset = stud - stud * Math.cos(leg.heel) + 0.092 * Math.sin(leg.heel)
    const mark = leg.ankle.clone().addScaledVector(forward(leg.toe), -offset)
    assert.ok(mark.setZ(0.092).distanceTo(flat.ankle) < 0.0001, 'a planted stud slid, ' + where)
  }
  assert.ok(planted > 0.3, `the shoe stays down through the step (${planted.toFixed(3)} s), ` + where)
  return true
}

test('the walk back rolls from heel to toe and transfers weight over the supporting leg', (t) => {
  let walks = 0
  for (const play of walkBacks()) if (walkStep(play)) walks++
  assert.ok(walks, 'no walk back to first at a walking pace in the sampled games')
  t.diagnostic(`${walks} walks back checked`)
})

test('a full stride lands on the forefoot, absorbs the step, drives past and has flight', () => {
  for (const play of matching(runningReel, 'a groundout sprint',
    (p) => /ground out/i.test(p.summary))) {
    const { pose, run, first, actor } = runner(play)
    // Find a left-foot contact at full speed by what the foot does: the
    // landing, the flattest moment, late in the push, and mid-flight.
    const grounded = (t, i) => {
      const { ankle, heel } = pose(t).legs[i]
      return ankle.z - soleHeight(heel) < 1e-6
    }
    const step = 1 / 480
    let at = first + 1
    while (at < actor.track.at(-1)[0] && !(run(at).speed > 7 && !grounded(at - step, 0) && grounded(at, 0)))
      at += step
    assert.ok(run(at).speed > 7, 'no left-foot landing at full speed')
    let off = at
    while (grounded(off + step, 0)) off += step
    let next = off
    while (!grounded(next + step, 1)) next += step
    assert.ok(off - at > 0.07 && next - off > 0.06, 'a full stride has a contact and a flight')
    let flattest = at
    for (let t = at; t <= off; t += step)
      if (pose(t).legs[0].heel < pose(flattest).legs[0].heel) flattest = t
    at += step
    const hit = pose(at)
    const down = pose(flattest)
    const passing = pose(at + 0.8 * (off - at))
    const airborne = pose((off + next) / 2)
    const ahead = forward(run(at).heading)
    const distance = (a, b) => a.clone().sub(b).dot(ahead)
    const kneeBend = ({ hip, knee, ankle }) => knee.clone().sub(hip).angleTo(ankle.clone().sub(knee))
    assert.ok(hit.legs[0].heel > 0.185 && down.legs[0].heel < 0.02 && passing.legs[0].heel > 0.29)
    // The knee gives as the weight comes onto the leg, before the push.
    let deepest = 0
    for (let t = at; t <= (at + off) / 2; t += step)
      deepest = Math.max(deepest, kneeBend(pose(t).legs[0]))
    // The hip over that leg rises by a centimetre meanwhile (stride.js, list).
    assert.ok(deepest > kneeBend(hit.legs[0]) + 0.09)
    assert.ok(distance(passing.legs[1].knee, passing.legs[0].knee) > 0.16)
    assert.ok(airborne.legs.every(({ ankle }) => ankle.z > 0.18))
    assert.ok(airborne.pelvis.z > down.pelvis.z + 0.02)
    assert.ok(down.legs[0].hip.z > down.legs[1].hip.z + 0.009)
    const stud = ({ ankle, toe, heel }) =>
      ankle
        .clone()
        .addScaledVector(forward(toe), 0.13 * Math.cos(heel) - 0.092 * Math.sin(heel))
        .setZ(ankle.z - 0.13 * Math.sin(heel) - 0.092 * Math.cos(heel))
    const planted = stud(hit.legs[0])
    assert.ok(Math.abs(planted.z) < 1e-6)
    // The front studs hold their spot on the dirt for the whole contact.
    // Late in the push the shoe rolls onto its toe cap and they lift a little.
    for (let t = at; t <= off; t += 1 / 240) {
      const now = stud(pose(t).legs[0])
      assert.ok(Math.hypot(now.x - planted.x, now.y - planted.y) < 1e-6)
      assert.ok(now.z > -1e-6 && now.z < 0.05)
    }
    // The push ends on the toes with the leg nearly straight behind the hips.
    const last = pose(off).legs[0]
    assert.ok(last.heel > 0.6, 'the heel comes up at toe-off')
    assert.ok(distance(last.hip, last.ankle) > 0.3, 'the foot leaves the ground behind the hips')
    assert.ok(last.hip.distanceTo(last.ankle) < 0.98 * profile(actor).stature)
    for (const [p, leg] of [
      [hit, 0],
      [airborne, 1],
    ]) {
      assert.ok(distance(p.legs[leg].ankle, p.legs[1 - leg].ankle) > 0.41)
      assert.ok(distance(p.arms[1 - leg].hand, p.arms[leg].hand) > 0.36)
      assert.ok(distance(p.arms[1 - leg].shoulder, p.arms[leg].shoulder) > 0.04)
    }
    // The hips turn with the stride too, some degrees each way.
    const turns = Array.from({ length: 48 }, (_, i) => pose(at + (i / 48) * 2 * (next - at)))
      .map((p) => distance(p.legs[0].hip, p.legs[1].hip))
    assert.ok(Math.max(...turns) > 0.014 && Math.min(...turns) < -0.014, 'the hips turn with the stride')
  }
})

test('the scoring runner lowers his trailing cleat beside the plate without a kick back', () => {
  for (const play of scoringDoubles()) {
    const { events, timing } = review(play)
    for (const actor of firstToHome(play)) {
      const pose = (t) => playerPose(play, actor, t, timing.contact, events, park.base)
      const home = arrival(actor, new Vector3())
      const end = pose(home + 0.36).legs[1].ankle
      for (let i = 0; i <= 120; i++) {
        const { hip, knee, ankle } = pose(home - 0.29 + i / 200).legs[1]
        if (i > 103) assert.ok(ankle.clone().setZ(end.z).distanceTo(end) < 0.061)
        assert.ok(knee.clone().sub(hip).angleTo(ankle.clone().sub(knee)) < 2.41)
      }
    }
  }
})

test('turning back to first takes several steps with room between the shoes', () => {
  for (const play of walkBacks()) {
    const { pose, actor } = runner(play)
    // The second around the moment he stops past first and turns back.
    const turn = turnaround(actor)
    const where = `play ${play.index} (${play.summary}) turning at ${turn.toFixed(2)} s`
    const start = pose(turn - 0.5)
    let prev = start
    const lifted = new Set()
    for (let t = turn - 0.5; t < turn + 0.5; t += 1 / 240) {
      const p = pose(t)
      assert.ok(forward(p.chest).angleTo(forward(prev.chest)) < 6 / 240, 'the chest swings round smoothly, ' + where)
      assert.ok(p.legs[0].ankle.distanceTo(p.legs[1].ankle) > 0.2, 'room between the shoes, ' + where)
      for (const [i, leg] of p.legs.entries()) {
        if (leg.ankle.z > 0.152) lifted.add(i)
      }
      prev = p
    }
    assert.ok(forward(start.chest).angleTo(forward(prev.chest)) > 2.55, 'he turns to face first, ' + where)
    assert.equal(lifted.size, 2, 'he steps round on both feet, ' + where)
  }
})

test('acceleration, braking and settling remain repeatable after a backward seek', () => {
  // The hitters who stop on second. One who turns past it is still moving.
  const stops = firstWith('a double to center on which the hitter stops on second', (play) => {
    if (!/\bdouble to center\b/i.test(play.summary)) return false
    const { track } = runner(play).actor
    const at = arrival({ track }, second)
    return [0.5, 1, 2].every((dt) => poseAt(track, at + dt).position.distanceTo(second) < 0.3)
  })
  for (const play of stops) {
    const { pose, run, actor, first } = runner(play)
    const lean = (t) => {
      const p = pose(t)
      return p.neck
        .clone()
        .sub(p.pelvis)
        .dot(forward(run(t).heading))
    }
    // Moments of the run, found from the route: just out of the box, flat
    // out halfway to first, braking into second, and standing on the bag.
    const atSecond = arrival(actor, second)
    const accelerating = first + 0.25
    const flatOut = (first + closestTo(actor, new Vector3(d, d), first, atSecond)) / 2
    const braking = atSecond - 0.15
    // He goes a little past the base and comes back to it. A second after that he stands.
    const back = actor.track.findLast(([t, at], i, all) => t < atSecond + 2.5 && i && new Vector3(...at).distanceTo(new Vector3(...all[i - 1][1])) > 0.02)[0]
    const standing = Math.max(atSecond, back) + 1
    const later = Math.min(standing + 1, play.duration)
    const where = `play ${play.index} (${play.summary})`
    assert.ok(lean(accelerating) > lean(flatOut) + 0.09, 'he leans in to accelerate, ' + where)
    assert.ok(lean(braking) < lean(flatOut) - 0.06, 'he leans back to brake, ' + where)
    const stopped = pose(standing)
    // Flat to 4 mm: no eye sees less, and a shoe with its toe at the edge of the bag rests that high.
    for (const leg of stopped.legs) assert.ok(Math.abs(leg.ankle.z - 0.092) < 0.004, 'he settles on both feet within a second, ' + where)
    pose(later).legs.forEach((leg, i) =>
      assert.ok(leg.ankle.distanceTo(stopped.legs[i].ankle) < 0.003, 'he stays put on the bag, ' + where))
    pose(accelerating)
    assert.deepEqual(pose(standing), stopped, 'a backward seek gives the same pose, ' + where)
  }
})

test('runners lead off facing in, shuffle and turn up the line without crossing feet', () => {
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const a of play.actors.filter((a) => !a.fielding && a.id !== play.batter)) {
      const pose = (t) => playerPose(play, a, t, timing.contact, events, park.base)
      const ready = pose(-1.5)
      const [x, y] = a.track[0][1]
      // Nobody holds the man on third: he stands taller, half turned to home.
      const third = x < -5
      assert.ok(ready.pelvis.z < (third ? 0.9 : 0.83) * profile(a).stature)
      // Each lead points down the line to the next base. On a
      // fly the runner may already have turned back at 1.4 seconds.
      const line = Math.abs(x) < 5 ? -Math.PI / 4 : x > 0 ? Math.PI / 4 : -3 * Math.PI / 4
      assert.ok(Math.hypot(x, y) > 20, 'he starts at a base')
      assert.ok(forward(ready.chest).dot(forward(line - Math.PI / 2)) > (third ? 0.77 : 0.95))
      const motion = poseAt(a.track, 1.5).position.sub(poseAt(a.track, 1.3).position)
      // Let a reversing runner finish his pivot before checking his facing.
      const returning = motion.dot(forward(line)) < 0
      const direction = returning ? line + Math.PI : line
      // Running, his chest turns up to about 23 degrees with his arms. One who only
      // drifts off while he watches a fly stays side-on.
      if (motion.length() > 0.6) assert.ok(forward(pose(returning ? 2 : 1.4).chest).dot(forward(direction)) > 0.9)
      const stop = pose(play.duration)
      // A slide carries his hips off the recorded place until he is up.
      const slide = play.slides?.find((s) => s.runner === a.id)
      const drawn = slide && slideIn(a, slide)
      let prev
      for (let t = -1.5; t < play.duration; t += 1 / 120) {
        const p = pose(t)
        // He lets himself down for a quarter of a second before the glide starts.
        if (!drawn || t <= drawn.start - 0.25 || t >= (drawn.up ?? drawn.end + 1.18))
          // His hips go in with the chest on a turn, a step's width at most.
          assert.ok(p.pelvis.clone().setZ(0).distanceTo(poseAt(a.track, t).position) < 0.3, `hips off his path at ${t}`)
        assert.ok(p.legs[0].ankle.distanceTo(p.legs[1].ankle) > 0.2 * profile(a).stature)
        for (const [i, { ankle, hip }] of p.legs.entries()) {
          assert.ok(ankle.distanceTo(hip) < 0.98 * profile(a).stature)
          if (prev && ankle.z === 0.092 && prev.legs[i].ankle.z === 0.092)
            assert.ok(ankle.distanceTo(prev.legs[i].ankle) < 1e-8)
        }
        if (prev) assert.ok(Math.abs(p.look - prev.look) < 0.05)
        prev = p
      }
      assert.deepEqual(pose(play.duration), stop)
    }
  }
})

test('a runner scoring from first plants on second, third and home', () => {
  for (const play of scoringDoubles()) {
    const { timing, events } = review(play)
    for (const runner of firstToHome(play)) {
      const legs = (t) => playerPose(play, runner, t, timing.contact, events, park.base).legs
      const d = park.base / Math.SQRT2
      for (const bag of [second, new Vector3(-d, d), new Vector3()]) {
        // The foot can land either side of the runner's recorded center.
        const at = arrival(runner, bag)
        let planted = false
        for (let i = -12; i <= 12; i++) {
          const t = at + i / 240
          const pair = legs(t)
          for (const [foot, leg] of pair.entries()) {
            if (leg.ankle.distanceTo(bag) >= 0.2 ||
                leg.ankle.distanceTo(legs(t - 0.025)[foot].ankle) >= 1e-8) continue
            fitToBase(leg, park.base)
            if (bag.y) {
              const gap = cleatRise(leg, bagOffset(leg.ankle, park.base))
              if (Math.abs(gap) < 1e-6) planted = true
            } else if (leg.ankle.z === 0.092) planted = true
          }
        }
        assert.ok(planted, `no held foot at ${at} s`)
      }
    }
  }
})

test('arm drive relaxes into the jog and clears the inside thigh on turns', () => {
  for (const play of walkBacks()) {
    const { actor, pose } = runner(play)
    const where = `play ${play.index} (${play.summary})`
    const length = 0.34 * profile(actor).stature
    function highestHand(start, end) {
      let highest = -Infinity
      for (let i = start * 120; i < end * 120; i++) {
        const p = pose(i / 120)
        for (const [j, { hand, elbow, shoulder }] of p.arms.entries()) {
          const { hip, knee } = p.legs[j]
          const closest = new Line3(hip, knee).closestPointToPoint(hand, true, new Vector3())
          assert.ok(hand.distanceTo(closest) > 0.12, 'the hand clears the thigh, ' + where)
          // A loose arm hangs up to 4 cm lower than its two equal links (gait.js strideArm).
          const forearm = hand.distanceTo(elbow) - length
          assert.ok(forearm > -1e-6 && forearm < 0.041, `forearm ${forearm} m too long, ` + where)
          assert.ok(Math.abs(elbow.distanceTo(shoulder) - length) < 1e-6)
          highest = Math.max(highest, hand.z - p.neck.z)
        }
      }
      return highest
    }
    // The last two seconds to first, the second around his turn, and the
    // walk back after it, all found from his route.
    const atFirst = closestTo(actor, new Vector3(d, d), 0, turnaround(actor))
    const turnAt = turnaround(actor)
    const sprint = highestHand(atFirst - 2, atFirst)
    const turn = highestHand(turnAt - 0.5, turnAt + 0.5)
    const jog = highestHand(turnAt + 0.5, Math.min(turnAt + 2.25, play.duration))
    assert.ok(sprint > turn + 0.15 && sprint > jog + 0.2, 'the hands drive high in the sprint and relax after, ' + where)
  }
})

test('both cleats follow the same turn as the hips on a long pivot to receive a throw', () => {
  const actor = {
    fielding: true,
    track: [
      [0, [0, 0, 0], 0],
      [3, [0, 0, 0], 0],
    ],
  }
  // The receiving stance already picked which way to turn. Two successive
  // prints on the same side can span more than a half circle.
  for (const direction of [-1, 1]) {
    const cover = {
      center: () => new Vector3(),
      brace: () => 0,
      facing: (t) => direction * 3.6 * Math.max(0, Math.min(1, (t - 1.23) / 0.46)),
    }
    for (const side of [-1, 1]) {
      let previous
      for (let j = 48; j <= 132; j++) {
        const { toe } = gait(actor, j / 60, 0, { cover }).foot(side)
        if (previous !== undefined) {
          const step = (toe - previous) * direction
          assert.ok(step >= -1e-8 && step < 0.3)
        }
        previous = toe
      }
    }
  }
})

test('a track ending during the first step clears the front cleat in the box', () => {
  // The running track can stop during the very first plant on a quick foul.
  // A second running step cannot be used to locate the supporting shoe.
  const first = 0.9
  for (const end of [0.94, 0.955, 0.97]) {
    const actor = {
      fielding: false,
      track: [
        [0, [0.92, -0.05, 0], 0],
        [0.505, [0.92, -0.05, 0], 0],
        [0.605, [0.922, -0.048, 0], 0.59],
        [0.705, [0.964, 0.017, 0], 0.59],
        [0.805, [1.058, 0.159, 0], 0.59],
        [0.905, [1.197, 0.368, 0], 0.59],
        [end, [1.252, 0.451, 0], 0.59],
      ],
    }
    const ankle = (t) => gait(actor, t, first, { base: park.base, mirror: 1 }).foot(-1).ankle
    const plant = ankle(first)
    // The planted front ankle is 35 mm outside the center of the stance.
    assert.ok(plant.x - (actor.track[0][1][0] + 0.035) >= 0.22 - 1e-6)
    assert.deepEqual(ankle(end), plant)
  }
})

test('a fielder keeps turning both feet with the body after the throw', () => {
  for (const direction of [-1, 1]) {
    const event = {
      at: 1,
      height: 1.15,
      actor: { track: [[0], [5]] },
      throwAt: 2,
      target: forward(0),
    }
    // A pitcher returning to cover after fielding in game 15 turns
    // farther than a half circle while the left foot is airborne.
    const sample = (t) => {
      const heading = direction * 4.3 * Math.max(0, Math.min(1, (t - 3.87) / 0.32))
      return {
        hips: heading,
        heading,
        throwingSide: direction,
        pelvis: new Vector3(0, 0, 0.92),
        speed: 2.5,
        low: 0,
      }
    }
    for (const side of [-1, 1]) {
      let previous
      for (let j = 210; j <= 273; j++) {
        const t = j / 60
        const { pelvis, hips } = sample(t)
        const { toe } = pickupSteps(event, t, sample).foot(side, pelvis, hips)
        if (previous !== undefined) {
          const step = (toe - previous) * direction
          assert.ok(step >= -1e-8 && step < 0.38)
        }
        previous = toe
      }
    }
  }
})

test('a relay man steps around the ball as he turns to carry it away', () => {
  // A chest-high catch without a return throw. The ball travels
  // with the recorded root, so the pelvis turns behind it.
  for (const direction of [-1, 1]) {
    const event = {
      at: 1,
      height: 1.3,
      heldAt: 1.03,
      actor: { track: [[0], [3]] },
    }
    const sample = (t) => {
      const u = Math.max(0, Math.min(1, (t - 1.23) / 0.46))
      const heading = direction * Math.PI * u * u * (3 - 2 * u)
      const pelvis = new Vector3(-2.1 * t, 0, 0.95).addScaledVector(forward(heading), -0.226)
      return { heading, hips: heading, throwingSide: direction, speed: 2.1, pelvis, low: 0 }
    }
    for (const side of [-1, 1]) {
      let previous
      let planted = 0
      for (let j = 144; j <= 228; j++) {
        const t = j / 120
        const { pelvis, hips } = sample(t)
        const ankle = pickupSteps(event, t, sample).foot(side, pelvis, hips).ankle
        const hip = pelvis.clone().addScaledVector(across(hips), side * 0.109)
        assert.ok(hip.distanceTo(ankle) < 0.98)
        if (previous && previous.z === 0.092 && ankle.z === 0.092) {
          assert.deepEqual(previous, ankle)
          planted++
        }
        previous = ankle
      }
      assert.ok(planted >= 8)
    }
  }
})

test('the shortstop carries the running rhythm through the last step into a grounder', () => {
  for (const play of firstWith('a running shortstop pickup', (p) => {
    const e = review(p).events[0]
    return e?.throwAt && (e.actor.id & 127) === 6 && !e.diving && e.height < 0.3
  }, 17)) {
    const { timing, events } = review(play)
    const e = events[0]
    let air = 0
    let steps = 0
    let last = 0
    for (let i = -164; i <= -58; i++) {
      const p = playerPose(play, e.actor, e.at + i / 120, timing.contact, events, park.base)
      const [l, r] = p.legs
      const along = forward(p.hips)
      const lead = l.ankle.clone().sub(r.ankle).dot(along)
      const clear = ({ ankle, heel }) => ankle.z - soleHeight(heel) > 0.01
      air = clear(l) && clear(r) ? air + 1 : 0
      assert.ok(air <= 20)
      // The arms pass each other a little before the feet do: on film a runner's
      // hands are already low beside his belt as his foot lands.
      // He takes shorter steps as he slows down for the ball. Each one counts.
      if (Math.abs(lead) > 0.35 && Math.sign(lead) !== last) {
        steps++
        last = Math.sign(lead)
      }
      if (Math.abs(lead) < 0.68) continue
      const [a, b] = p.arms
      for (const key of ['shoulder', 'elbow', 'hand'])
        assert.ok(b[key].clone().sub(a[key]).dot(along) * lead > 0, key + ' at ' + i)
    }
    assert.ok(steps >= 3)
  }
})

test('the first step opens toward the play without spinning on a tiny read step', () => {
  const secondBaseman = (play) => play.actors.find((a) => a.fielding && (a.id & 127) === 4)
  // He is off at once, and not straight ahead.
  const goes = firstWith('a double to center that sends the second baseman off', (play) => {
    if (!/\bdouble to center\b/i.test(play.summary)) return false
    const { track } = secondBaseman(play)
    const { timing: { contact }, events } = review(play)
    const { hips } = playerPose(play, secondBaseman(play), contact, contact, events, park.base)
    return poseAt(track, contact + 0.71).position.distanceTo(poseAt(track, contact).position) > 0.7 &&
      Math.abs(course(track, contact).first - hips) > 0.4
  }, 1, 3)
  for (const play of goes) {
    const actor = secondBaseman(play)
    const { timing, events } = review(play)
    const pose = (t) => playerPose(play, actor, t, timing.contact, events, park.base)
    // Compare the turn with the route after the initial read step.
    // A short cut across the infield needs less turn than a run into the outfield.
    const ready = pose(timing.contact)
    const way = (t) => course(actor.track, t)
    const side = Math.sign(way(timing.contact).first - ready.hips)
    const opening = forward(ready.hips).angleTo(forward(way(timing.contact).first))
    let turn = 0
    let bend = 0
    let most = 0
    let previous = ready
    const lifted = new Set()
    for (let t = timing.contact; t < timing.contact + 0.71; t += 1 / 120) {
      const p = pose(t)
      turn += Math.abs(p.hips - previous.hips)
      bend += Math.abs(way(t + 1 / 120).heading - way(t).heading)
      most = Math.max(most, side * (p.hips - ready.hips))
      for (const [i, leg] of p.legs.entries()) {
        if (leg.ankle.z - soleHeight(leg.heel) > 0.028) lifted.add(i)
      }
      previous = p
    }
    // The foot on the side of the play goes first.
    assert.deepEqual([...lifted], side > 0 ? [1, 0] : [0, 1])
    assert.ok(most > 0.8 * opening, `turned ${most} of ${opening} rad`)
    // Only a bend in the route itself takes more turning than that.
    assert.ok(turn < opening + bend + 0.31, `turned ${turn} for ${opening} rad and a bend of ${bend}`)
  }
})

test('a flat cleat stays put on the break from the ready stance and the crouch', () => {
  for (const play of plays) {
    const { timing, events } = review(play)
    for (const actor of play.actors) {
      if (!actor.fielding || (actor.id & 127) === 1) continue
      const start = course(actor.track, 0)?.start ?? timing.contact
      let previous
      for (let j = -24; j <= 60; j++) {
        const t = start + j / 120
        const { legs } = playerPose(play, actor, t, timing.contact, events, park.base)
        for (const [i, leg] of legs.entries()) {
          const last = previous?.[i]
          if (last && last.print.z <= 0.092001 && leg.print.z <= 0.092001) {
            assert.ok(last.print.distanceTo(leg.print) < 0.001)
            assert.ok(Math.abs(Math.sin(last.toe - leg.toe)) < 0.05)
          }
        }
        previous = legs
      }
    }
  }
})

test('the pitching recovery steps around the front leg on a turn to cover first', () => {
  for (const play of plays) {
    const { timing } = review(play)
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    const [, [x, y]] = pitcher.track[0]
    for (const throwingSide of [-1, 1]) {
      const actor = {
        ...pitcher,
        throwingSide,
        track: [
          [0, [x, y, 0]],
          [0.695, [x, y, 0]],
          [0.795, [x + 0.056, y, 0]],
          [0.995, [x + 0.358, y, 0]],
          [1.295, [x + 1.39, y, 0]],
        ],
      }
      let prev
      let flight = 0
      for (let i = 60; i <= 144; i++) {
        const { legs } = playerPose(play, actor, i / 120, timing.contact, [])
        assert.ok(legs[0].ankle.distanceTo(legs[1].ankle) > 0.19)
        flight = legs.every((l) => l.ankle.z - soleHeight(l.heel) > 0.01) ? flight + 1 : 0
        assert.ok(flight < 18)
        for (const [j, leg] of legs.entries()) {
          if (prev && prev[j].print.z <= 0.092001 && leg.print.z <= 0.092001)
            assert.ok(prev[j].print.distanceTo(leg.print) < 0.001)
        }
        prev = legs
      }
    }
  }
})
