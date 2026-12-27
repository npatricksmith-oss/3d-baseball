import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { BAT_COM, batDrop, batPose, lowestBatPoint, REST_PITCH } from './bat-drop.js'
import { review } from './review.js'
import { segmentDistance } from './arms.js'
import { profile } from './profiles.js'
import { carriedBat, swingBat, swingPose } from './swing.js'
import { poseAt } from './tracks.js'
import { gamesUntil } from './movement-fixtures.js'
import { reel, wholeGame } from './pool-games.js'
import { batToss } from './bat-toss.js'
import { onDeckCircle } from './dugouts.js'
import { umpireSignals, umpireSpot } from './umpires.js'
import { BOTTOM_GRIP } from './grips.js'

const X_AXIS = new V(1, 0, 0)

function batCenter({ position, rotation }) {
  return position.clone().addScaledVector(X_AXIS.clone().applyQuaternion(rotation), BAT_COM)
}

// From the end of the swing to the drop the bottom hand has the bat. It comes
// down off his shoulder without going through him or the dirt.
function checkCarry(play, base, drop, label) {
  const { batting } = review(play)
  const hitter = play.actors.find((a) => a.id === play.batter)
  assert.ok(drop.at > batting.finish + 0.3, label + ' lets go of the bat in the box')
  let previous = swingBat(play, hitter, batting.finish)
  const step = 1 / 240
  for (let t = batting.finish + 1e-6; t <= drop.at; t += step) {
    const at = label + ' at ' + (t - batting.finish).toFixed(3) + ' s after the swing'
    const bat = carriedBat(play, hitter, t, batting, base)
    assert.ok(bat, 'no bat in his hand, ' + at)
    const pose = swingPose(play, hitter, t, batting, base)
    const field = (v) => new V(pose.mirror * v.x, v.y, v.z)
    const along = X_AXIS.clone().applyQuaternion(bat.rotation)
    const [bottom, top] = [pose.arms[1], pose.arms[0]]
    assert.equal(bottom.release, 0, 'his bottom hand opens, ' + at)
    assert.ok(!top.grip, 'his top hand is still on the bat, ' + at)
    assert.ok(field(bottom.hand).distanceTo(bat.position.clone().addScaledVector(along, BOTTOM_GRIP)) < 1e-6, 'the bat leaves his hand, ' + at)
    assert.ok(lowestBatPoint(batCenter(bat), bat.rotation) > 0.05, 'the bat is in the dirt, ' + at)
    const tip = bat.position.clone().addScaledVector(along, 0.8636)
    const barrel = bat.position.clone().addScaledVector(along, 0.2)
    const head = field(pose.neck).setZ(pose.neck.z + 0.17 * profile(hitter).stature)
    assert.ok(segmentDistance(barrel, tip, head, head) > 0.2, 'the bat goes through his head, ' + at)
    // A bunter has the bat across his chest, nearer to it than after a swing.
    assert.ok(segmentDistance(barrel, tip, field(pose.neck), field(pose.pelvis)) > (batting.bunt ? 0.15 : 0.2), 'the bat goes through his chest, ' + at)
    for (const { hip, knee, ankle } of pose.legs)
      for (const [a, b] of [[hip, knee], [knee, ankle]])
        assert.ok(segmentDistance(barrel, tip, field(a), field(b)) > 0.1, 'the bat goes through a leg, ' + at)
    assert.ok(bat.position.distanceTo(previous.position) < 14 * step, 'the bat jumps, ' + at)
    // On film the bat goes from over his shoulder to behind him in 0.17 s, 130 degrees.
    // That is 14 radians a second on average and more at the fastest. Ours come to 23.3
    // in the quickest of 689 swings.
    assert.ok(bat.rotation.angleTo(previous.rotation) < 24 * step + 1e-3, 'the bat jerks round, ' + at)
    previous = bat
  }
  // It falls behind him: once it is on the dirt he has gone on past it.
  const down = drop.at + drop.restDuration
  if (hitter.track.at(-1)[0] < down) return
  const here = poseAt(hitter.track, down).position
  const way = here.clone().sub(poseAt(hitter.track, down - 0.2).position).setZ(0)
  if (way.length() < 0.4) return
  assert.ok(here.sub(batCenter(batPose(drop, down))).setZ(0).dot(way.normalize()) > 0.4, label + ' has the bat lying ahead of him')
}

// One who tried to stop and put the ball in play has the bat low in front of
// him. He lets it go there, and it falls clear of his legs as he starts to run.
function checkLetGo(play, base, drop, label) {
  const { batting } = review(play)
  const hitter = play.actors.find((a) => a.id === play.batter)
  assert.equal(drop.at, batting.finish, label + ' lets go where the bat stopped')
  for (let t = drop.at; t <= drop.at + drop.flightDuration; t += 1 / 120) {
    const { legs, mirror } = swingPose(play, hitter, t, batting, base)
    const field = (v) => new V(mirror * v.x, v.y, v.z)
    const { position, rotation } = batPose(drop, t)
    const along = X_AXIS.clone().applyQuaternion(rotation)
    const [barrel, tip] = [0.2, 0.8636].map((d) => position.clone().addScaledVector(along, d))
    for (const { hip, knee, ankle } of legs)
      for (const [a, b] of [[hip, knee], [knee, ankle]])
        assert.ok(segmentDistance(barrel, tip, field(a), field(b)) > 0.15, `${label}: the bat falls through a leg at ${(t - drop.at).toFixed(3)} s`)
  }
}

// Given first base, he brings the bat down and tosses it underhand with his front
// arm to his own dugout. It goes through nobody and lies clear of the men at the
// plate and of the man on deck.
function checkToss(play, park, drop, label) {
  const { base } = park
  const { batting, events } = review(play)
  const hitter = play.actors.find((a) => a.id === play.batter)
  const { stature } = profile(hitter)
  const toss = batToss(play, hitter, batting)
  const side = play.pitch.before.top ? -1 : 1
  const step = 1 / 120
  let previous = carriedBat(play, hitter, toss.from + 1e-6, batting, base)
  for (let t = toss.from + step; t <= drop.at + drop.flightDuration; t += step) {
    const at = label + ' at ' + (t - drop.at).toFixed(3) + ' s from the toss'
    const held = t <= drop.at
    const bat = held ? carriedBat(play, hitter, t, batting, base) : batPose(drop, t)
    assert.ok(bat, 'no bat, ' + at)
    const pose = swingPose(play, hitter, t, batting, base)
    const field = (v) => new V(pose.mirror * v.x, v.y, v.z)
    const along = X_AXIS.clone().applyQuaternion(bat.rotation)
    if (held) {
      assert.ok(field(pose.arms[1].hand).distanceTo(bat.position.clone().addScaledVector(along, BOTTOM_GRIP)) < 1e-6, 'the bat leaves his hand, ' + at)
      assert.ok(lowestBatPoint(batCenter(bat), bat.rotation) > 0.05, 'the bat is in the dirt, ' + at)
    }
    const [barrel, tip] = [0.2, 0.8636].map((d) => bat.position.clone().addScaledVector(along, d))
    assert.ok(segmentDistance(barrel, tip, field(pose.neck), field(pose.pelvis)) > 0.13, 'the bat goes through his chest, ' + at)
    for (const { hip, knee, ankle } of pose.legs)
      for (const [a, b] of [[hip, knee], [knee, ankle]])
        assert.ok(segmentDistance(barrel, tip, field(a), field(b)) > 0.1, 'the bat goes through a leg, ' + at)
    assert.ok(bat.position.distanceTo(previous.position) < 14 * step, 'the bat jumps, ' + at)
    assert.ok(bat.rotation.angleTo(previous.rotation) < 23 * step + 1e-3, 'the bat jerks round, ' + at)
    previous = bat
  }
  // One who runs on a foul needs no bat boy: he only lets it fall.
  if (play.pitch.call === 'Foul') return
  // Underhand: the hand is below his ribs as it opens, on its way up and to the dugout.
  const hand = (t) => {
    const { arms, mirror } = swingPose(play, hitter, t, batting, base)
    return arms[1].hand.clone().multiply(new V(mirror, 1, 1))
  }
  const open = hand(drop.at)
  assert.ok(open.z < 1.1 * stature, label + ' tosses it from ' + open.z.toFixed(2) + ' m up')
  const moves = hand(drop.at + 0.02).sub(hand(drop.at - 0.02)).divideScalar(0.04)
  assert.ok(moves.z > 0 && side * moves.x > 1, `${label} does not swing his arm up to the dugout: ${moves.toArray().map((x) => x.toFixed(1))}`)
  const lies = batCenter(batPose(drop, drop.at + drop.restDuration))
  assert.ok(side * (lies.x - open.x) > 1.8, `${label}: it lies only ${(side * (lies.x - open.x)).toFixed(1)} m from him`)
  assert.ok(lies.distanceTo(onDeckCircle(play.pitch.before.top ? 0 : 1, park)) > 2, label + ' tosses it at the man on deck')
  // Nobody at the plate is in its way.
  const signals = umpireSignals(play, events, base)
  for (let t = drop.at; t <= drop.at + drop.restDuration; t += 0.05) {
    const { position, rotation } = batPose(drop, t)
    const tip = X_AXIS.clone().applyQuaternion(rotation).multiplyScalar(0.8636).add(position)
    const men = play.actors.filter((a) => a !== hitter).map((a) => poseAt(a.track, t).position)
    men.push(umpireSpot(0, play, t, events, signals, base).position)
    for (const man of men) {
      const spot = man.clone().setZ(0)
      const gap = segmentDistance(position.clone().setZ(0), tip.clone().setZ(0), spot, spot)
      assert.ok(gap > 0.7, `${label}: the bat passes ${gap.toFixed(2)} m from a man at the plate`)
    }
  }
}

function checkDrop(play, park, label) {
  const { base } = park
  const { batting } = review(play)
  assert.ok(batting, label + ' has batting timing')
  const hitter = play.actors.find((a) => a.id === play.batter)
  const drop = batDrop(play, hitter, batting, base)
  assert.ok(drop, label + ' produces a bat drop')

  const swung = drop.kind === 'swing'
  // A man who bunts has not swung either, but he takes his bat along as after a swing.
  const stopped = swung && batting.stopped && !batting.bunt
  if (stopped) checkLetGo(play, base, drop, label)
  else if (swung) checkCarry(play, base, drop, label)
  if (!swung) checkToss(play, park, drop, label)
  const held = !stopped ? carriedBat(play, hitter, drop.at, batting, base) : swingBat(play, hitter, drop.sampleAt)
  assert.ok(held, label + ' has a valid bat at release')
  const atRelease = batPose(drop, drop.at)
  assert.ok(atRelease, label + ' returns a pose at drop.at')
  assert.equal(batPose(drop, drop.at - 1e-4), null, label + ' returns null before drop.at')
  assert.ok(
    atRelease.position.distanceTo(held.position) < 1e-6,
    label + ' jumps at release position',
  )
  assert.ok(
    atRelease.rotation.angleTo(held.rotation) < 1e-5,
    label + ' jumps at release rotation',
  )

  if (drop.kind === 'walk') {
    const dugout = play.pitch.before.top ? -1 : 1
    assert.equal(Math.sign(drop.targetX), dugout, label + ' tosses toward the batting dugout')
  }

  let prev = atRelease
  const step = 0.005
  for (let t = drop.at; t <= play.duration; t += step) {
    const pose = batPose(drop, t)
    assert.ok(pose, label + ' missing bat at ' + t.toFixed(3))
    const center = batCenter(pose)
    for (const v of [pose.position.x, pose.position.y, pose.position.z, center.z])
      assert.ok(Number.isFinite(v), label + ' non-finite bat coordinate at ' + t.toFixed(3))
    const low = lowestBatPoint(center, pose.rotation)
    assert.ok(low >= -1e-6, label + ' bat sinks to ' + low.toFixed(4) + ' m at ' + t.toFixed(3))
    assert.ok(
      pose.position.distanceTo(prev.position) < 0.08,
      label + ' bat position jumped at ' + t.toFixed(3),
    )
    assert.ok(
      pose.rotation.angleTo(prev.rotation) < 0.12,
      label + ' bat rotation jumped at ' + t.toFixed(3),
    )
    prev = pose
  }

  // After settling, the bat stays flat on the dirt until the end of the play.
  const settledAt = drop.at + drop.restDuration + 0.01
  if (settledAt < play.duration) {
    const settled = batPose(drop, settledAt)
    const end = batPose(drop, play.duration)
    assert.ok(settled.position.distanceTo(end.position) < 1e-6, label + ' drifted after settling')
    assert.ok(settled.rotation.angleTo(end.rotation) < 1e-6, label + ' rotated after settling')
    const axis = X_AXIS.clone().applyQuaternion(settled.rotation)
    assert.ok(
      Math.abs(Math.asin(axis.z) - REST_PITCH) < 1e-4,
      label + ' did not settle to flat dirt angle',
    )
    assert.ok(
      Math.abs(lowestBatPoint(batCenter(settled), settled.rotation)) < 1e-4,
      label + ' did not rest on the dirt',
    )
  }

  // Backward seeks produce the exact same pose.
  const mid = drop.at + drop.flightDuration * 0.5
  const first = batPose(drop, mid)
  batPose(drop, play.duration)
  const again = batPose(drop, mid)
  assert.deepEqual(again, first)
  return drop
}

const counts = {
  inPlay: 0,
  foulRun: 0,
  walk: 0,
  hbp: 0,
  stationary: 0,
  walkDugoutLeft: 0,
  walkDugoutRight: 0,
  swingBoxLeft: 0,
  swingBoxRight: 0,
}

// A hit batter is rare: play on until there is one.
const hitBatter = (p) => p.pitch?.call === 'HitByPitch' || p.pitch?.hitBatter
for (const [i, { park, plays }] of (await gamesUntil([1, 2, 3], [({ plays }) => plays.some(hitBatter)])).entries()) {
  test('released bats stay visible, land cleanly, and open the fingers in game ' + (i + 1), () => {
    for (const play of plays) {
      const { batting } = review(play)
      if (!batting) continue
      const hitter = play.actors.find((a) => a.id === play.batter)
      const [x0, y0] = hitter.track[0][1]
      const moved = hitter.track.some(([, p]) => p[0] !== x0 || p[1] !== y0)
      const label = `game ${i + 1} play ${play.index} (${play.summary})`
      if (!moved) {
        assert.equal(batDrop(play, hitter, batting, park.base), null, label + ' should keep bat in hand')
        counts.stationary++
        continue
      }

      const drop = checkDrop(play, park, label)
      if (play.pitch.call === 'InPlay') counts.inPlay++
      else if (play.pitch.call === 'Foul') counts.foulRun++
      else if (hitBatter(play)) counts.hbp++
      else if (play.pitch.call === 'Ball' && play.pitch.before.balls === 3) counts.walk++

      if (drop.kind === 'walk') {
        if (drop.targetX < 0) counts.walkDugoutLeft++
        else counts.walkDugoutRight++
      } else {
        if (x0 < 0) counts.swingBoxLeft++
        else counts.swingBoxRight++
      }

      // Check finger release opening and elbow continuity around drop.at.
      let peakOpen = 0
      const before = swingPose(play, hitter, drop.at, batting, park.base)
      // The top hand has already let go, except of a bat that he tried to stop.
      const holding = before.arms.filter((arm) => arm.grip)
      assert.ok(holding.includes(before.arms[1]), label + ' has no hand on the bat')
      for (const arm of holding) assert.equal(arm.release, 0, label + ' released early')
      for (let dt = 0.01; dt <= 0.35; dt += 0.01) {
        const p = swingPose(play, hitter, drop.at + dt, batting, park.base)
        for (const arm of p.arms.slice(-holding.length)) peakOpen = Math.max(peakOpen, arm.open ?? 0)
        if (dt === 0.01) {
          // He is on the run by now, so the elbow counts from his neck.
          const ran = p.neck.clone().sub(before.neck)
          p.arms.forEach((arm, i) => {
            assert.ok(
              arm.elbow.clone().sub(ran).distanceTo(before.arms[i].elbow) < 0.05,
              label + ' elbow jumped on release',
            )
          })
        }
      }
      assert.ok(peakOpen > 0.85, label + ' fingers did not open when releasing the bat')
      // After a toss the hand floats up first.
      const after = swingPose(play, hitter, drop.at + (drop.kind === 'walk' ? 0.8 : 0.4), batting, park.base)
      for (const arm of after.arms.slice(-holding.length))
        assert.ok(Math.abs(arm.open - 0.35) < 1e-6, label + ' fingers did not relax after release')
    }
  })
}

test('games exercised every bat-drop case across both boxes and dugouts', () => {
  assert.ok(counts.inPlay >= 30, 'too few balls in play: ' + counts.inPlay)
  assert.ok(counts.foulRun >= 15, 'too few running fouls: ' + counts.foulRun)
  assert.ok(counts.walk >= 10, 'too few walks: ' + counts.walk)
  assert.ok(counts.hbp >= 1, 'no hit-by-pitch found')
  assert.ok(counts.stationary >= 100, 'too few stationary pitches: ' + counts.stationary)
  assert.ok(counts.walkDugoutLeft >= 1, 'no top-half walk toss toward third-base dugout')
  assert.ok(counts.walkDugoutRight >= 1, 'no bottom-half walk toss toward first-base dugout')
  assert.ok(counts.swingBoxLeft >= 10, 'too few right-handed swing drops')
  assert.ok(counts.swingBoxRight >= 10, 'too few left-handed swing drops')
})

test('default reel plays drop the bat cleanly without vanishing', () => {
  const { park, plays } = reel()
  let dropped = 0
  for (const play of plays) {
    const { batting } = review(play)
    const hitter = play.actors.find((a) => a.id === play.batter)
    const [x0, y0] = hitter.track[0][1]
    if (!hitter.track.some(([, p]) => p[0] !== x0 || p[1] !== y0)) continue
    const drop = batDrop(play, hitter, batting, park.base)
    assert.ok(drop, 'reel play ' + play.index + ' dropped no bat')
    const atEnd = batPose(drop, play.duration)
    assert.ok(atEnd && lowestBatPoint(batCenter(atEnd), atEnd.rotation) >= -1e-6)
    dropped++
  }
  assert.ok(dropped >= 1, 'expected at least one running batter in the reel')
})

test('dropped third strike where the batter runs drops the bat as a swing', () => {
  const { park, plays } = wholeGame(1)
  const k = plays.find((p) => p.pitch.call === 'SwingingStrike' && p.pitch.swing)
  assert.ok(k, 'expected a swinging strike')
  const running = {
    ...k,
    duration: Math.max(k.duration, k.bat.at(-1)[0] + 2),
    actors: k.actors.map((a) =>
      a.id !== k.batter
        ? a
        : {
            ...a,
            track: [
              [0, a.track[0][1], 0],
              [k.bat.at(-1)[0] + 0.05, a.track[0][1], 0],
              [k.bat.at(-1)[0] + 0.5, [a.track[0][1][0] + 1.5, a.track[0][1][1] + 1.5, 0], 0.7],
            ],
          },
    ),
  }
  const drop = checkDrop(running, park, 'dropped third strike')
  assert.equal(drop.kind, 'swing')
})

test('corrupted or below-ground finish poses stay finite and above the dirt', () => {
  const { park, plays } = wholeGame(1)
  const base = plays.find((p) => p.pitch.call === 'InPlay')
  assert.ok(base)
  const hitter = base.actors.find((a) => a.id === base.batter)
  const variants = [
    ['below ground', [0, 0, -0.5], [0, 0, 0, 1]],
    ['NaN position', [NaN, 0, 1], [0, 0, 0, 1]],
    ['zero quaternion', [0.8, 0.2, 1.3], [0, 0, 0, 0]],
  ]
  for (const [name, pos, rot] of variants) {
    const play = {
      ...base,
      bat: base.bat.map((sample, i) => (i === base.bat.length - 1 ? [sample[0], pos, rot] : sample)),
    }
    const { batting } = review(play)
    const drop = batDrop(play, hitter, batting, park.base)
    assert.ok(drop, name + ' drop created')
    for (let t = drop.at; t <= drop.at + drop.restDuration + 0.2; t += 0.02) {
      const pose = batPose(drop, t)
      const center = batCenter(pose)
      for (const v of [pose.position.x, pose.position.y, pose.position.z, center.z])
        assert.ok(Number.isFinite(v), name + ' finite at ' + t.toFixed(2))
      assert.ok(lowestBatPoint(center, pose.rotation) >= -1e-6, name + ' above dirt at ' + t.toFixed(2))
    }
  }
})
