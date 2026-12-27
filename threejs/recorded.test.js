import { fullDive, rareFielding } from './replay-fixtures.js'
import { exportReplay, savedPlays, wholeGame } from './pool-games.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import { PerspectiveCamera } from 'three'
import { framing, shotAt } from './camera.js'
import { solveArm, shoulderCap } from './arms.js'
import { profile } from './profiles.js'
import { playerPose } from './defense.js'
import { cleatRise } from './cleat.js'
import { bagOffset, fitToBase, forward } from './motion.js'
import { review } from './review.js'
import { swingPose } from './swing.js'
import { fieldingAt } from './tags.js'
import { ballAt, poseAt } from './tracks.js'

// These seeds supply a mix of broadcast reels and an inning. Any play
// can provide a regression, and a change in order cannot hide a match.
let samples
function recordedPlays() {
  if (samples) return samples
  const reels = [1, 58, 108, 17, 14, 159, 13, 48].map((seed) => exportReplay(seed))
  const inning = exportReplay(223, 1)
  reels.push(inning)
  samples = reels.flatMap(({ plays, park }) =>
    plays.filter((p) => !p.pitch || p.pitch.call === 'InPlay').map((p) => analyze(p, park)),
  )
  for (const p of [...savedPlays.feeds, ...rareFielding.divingCatches, fullDive]) samples.push(analyze(p, inning.park))
  return samples
}

// Read one more game after another when the samples hold no example.
function* moreGames(last = 150) {
  for (let seed = 200; seed < 200 + last; seed++) {
    const { plays, park } = exportReplay(seed)
    yield* plays.map((p) => analyze(p, park))
  }
}

// A play too rare for the short samples: read whole games, from near one
// that was seen to have it.
function* fullGames(first = 20, last = 120) {
  for (let seed = first; seed <= last; seed++) {
    const { plays, park } = wholeGame(seed)
    yield* plays.filter((p) => p.pitch?.call === 'InPlay').map((p) => analyze(p, park))
  }
}

function checkEvents(title, matches, check, more = moreGames) {
  test(title, (t) => {
    let count = 0
    const all = (game) => {
      for (const [index, event] of game.events.entries()) {
        if (!matches(event, game, index)) continue
        check(event, game, index)
        count++
      }
    }
    for (const game of recordedPlays()) all(game)
    for (const game of count ? [] : more()) {
      all(game)
      if (count) break
    }
    assert.ok(count, 'no matching events in the replays')
    t.diagnostic(count + (count === 1 ? ' event' : ' events'))
  })
}

function analyze(play, park) {
  const { events, timing, cues } = review(play)
  const pose = (e, t) => playerPose(play, e.actor, t, timing.contact, events, park.base)
  return { play, park, events, timing, cues, pose }
}

function onFirst(pose, park) {
  const d = park.base / Math.SQRT2
  return pose.legs.some((leg) => {
    fitToBase(leg, park.base)
    // The sole is on the bag, flat or up on the ball of the foot.
    return Math.hypot(leg.ankle.x - d, leg.ankle.y - d) < 0.16 &&
      Math.abs(cleatRise(leg, bagOffset(leg.ankle, park.base))) < 0.001
  })
}

function glove(pose) {
  return pose.arms[pose.gloveArm]
}

checkEvents('a short force keeps a foot on first',
  (e) => e.base === 1 && !e.reachOnly && e.stretchDistance < 1.1,
  (e, { pose, park }) => {
    const receiver = pose(e, e.at)
    assert.ok(onFirst(receiver, park))
    let prev
    for (let i = -42; i <= 90; i++) {
      const p = pose(e, e.at + i / 120)
      const [a, b] = p.legs
      assert.ok(a.ankle.distanceTo(b.ankle) > 0.2)
      for (const [j, leg] of p.legs.entries()) {
        const other = prev?.legs[j]
        if (other && leg.print.z === 0.092 && other.print.z === 0.092)
          assert.ok(other.print.distanceTo(leg.print) < 1e-8)
      }
      prev = p
    }
    assert.ok(glove(receiver).hand.distanceTo(e.point) < 1e-6)
  },
)

// Not one who takes a throw in his last step to the bag: that step is already on its way.
const CARRIED_S = 0.25
checkEvents('a fielder carrying the ball to first plants on the recorded touch',
  (e) => !e.throwAt && e.touches.some((touch) => touch.base === 1 && touch.at > e.at + CARRIED_S),
  (pickup, game, index) => {
    const { pose, park, cues, play } = game
    const touch = play.catches[index].touches.find((c) => c.base === 1 && c.at > pickup.at + CARRIED_S)
    // A runner at third can get a sign after this touch.
    assert.ok(cues.some((cue) => cue.name === 'Touch' && cue.t === touch.at))
    assert.ok(!onFirst(pose(pickup, pickup.at), park))
    for (let i = 0; i <= 17; i++)
      assert.ok(onFirst(pose(pickup, touch.at + i / 120), park))
    assert.ok(!onFirst(pose(pickup, touch.at + 0.48), park))
    visible(game, index, touch.at)
  },
)

checkEvents('a diving catch stays in the closed glove while the fielder slides after the catch',
  (e, { play }) => {
    if (!e.terminal || !e.caughtInAir || !e.diving) return false
    const root = (t) => poseAt(e.actor.track, t).position
    return root(e.at).distanceTo(root(play.duration)) > 0.75
  },
  (e, { play, events, timing, park }) => {
    for (let i = 0; i <= 90; i++) {
      const t = e.at + (play.duration - e.at) * i / 90
      const { pose: fielder, ball } = fieldingAt(play, events, t, timing.contact, park.base)
      assert.ok(glove(fielder).hand.distanceTo(ball) < 0.035)
      if (t > e.at + 0.08) assert.ok(fielder.glove.close > 0.8)
    }
  },
)

// Few men get to a ball that far away, and they take most of those in the air.
checkEvents('a full dive keeps both arms in proportion through the rise',
  (e) => e.diving && e.riseAt != null && e.offset > 1.7,
  (e, { pose }) => {
    assert.ok(glove(pose(e, e.at)).hand.distanceTo(e.point) < 0.1)
    const { stature } = profile(e.actor)
    const previous = []
    for (let i = -24; i <= 36; i++) {
      const p = pose(e, e.at + i / 60)
      assert.ok(p.neck.distanceTo(p.pelvis) < 0.68)
      for (const [j, arm] of p.arms.entries()) {
        const cap = shoulderCap(p, arm)
        assert.ok(arm.shoulder.distanceTo(arm.hand) < 0.8)
        solveArm(arm, cap, j ? 1 : -1, stature, j === p.gloveArm ? p.glove : null)
        const upper = arm.elbow.clone().sub(cap)
        const lower = arm.wrist.clone().sub(arm.elbow)
        const bend = upper.angleTo(lower)
        if (previous[j]) {
          assert.ok(upper.angleTo(previous[j].upper) < 0.45)
          assert.ok(Math.abs(bend - previous[j].bend) < 0.46)
        }
        previous[j] = { upper, bend }
        if (i >= 0 && i < 12) {
          // He is still in the air at the catch, and his legs come up as he lands.
          assert.ok(p.legs[j].knee.z > 0.075 && p.legs[j].knee.z < p.pelvis.z)
          assert.ok(p.legs[j].ankle.z > 0.2)
        }
      }
    }
    const stand = pose(e, e.riseAt + 0.115)
    const plant = stand.legs[stand.gloveArm].ankle
    assert.ok(plant.z < 0.095)
    assert.ok(plant.distanceTo(pose(e, e.riseAt + 0.16).legs[stand.gloveArm].ankle) < 0.001)
  },
  fullGames,
)

function visible({ play, events, timing, park }, index, t, expectedMode) {
  const shot = shotAt('broadcast', t, timing, events, play)
  if (expectedMode) assert.deepEqual(shot, { mode: expectedMode, index })
  else assert.ok(shot.mode === 'broadcast-high' || shot.mode === 'broadcast-base', `unexpected shot ${shot.mode}`)
  const { position, target, fov } = framing(play, t, shot, 16 / 9, events, { base: park?.base, park })
  const camera = new PerspectiveCamera(fov, 16 / 9, 0.1, 500)
  camera.up.set(0, 0, 1)
  camera.position.copy(position)
  camera.lookAt(target)
  camera.updateMatrixWorld()
  const { x, y, z } = ballAt(play.ball, t).project(camera)
  assert.ok(Math.abs(x) < 0.93 && Math.abs(y) < 0.93 && Math.abs(z) < 1)
}

const highFly = (e) => e.caughtInAir && e.height > 2.79
checkEvents('Broadcast leaves room above a high fly at 16:9', highFly, (e, game, index) => {
  visible(game, index, e.at)
}, () => fullGames(26))

checkEvents('a high catch lifts the lead knee and bends into the landing', highFly, (e, { pose }) => {
  const caught = pose(e, e.at)
  assert.ok(glove(caught).hand.distanceTo(e.point) < 1e-6)
  const lead = (p) => p.legs[p.gloveArm]
  const kneeBend = ({ hip, knee, ankle }) => knee.clone().sub(hip).angleTo(ankle.clone().sub(knee))
  assert.ok(kneeBend(lead(caught)) > 1.1)
  assert.ok(lead(caught).ankle.z > caught.legs[1 - caught.gloveArm].ankle.z + 0.08)
  // The higher he is, the later his lead foot is down.
  let down = 0
  while (lead(pose(e, e.at + down)).ankle.z >= 0.1) {
    down += 1 / 240
    assert.ok(down < 0.55, 'he hangs in the air after a high catch')
  }
  assert.ok(down > 0.2)
  // He can touch down on a long leg. It gives as his weight comes onto it.
  const give = [0, 0.03, 0.06, 0.09].map((later) => kneeBend(lead(pose(e, e.at + down + later))))
  assert.ok(Math.max(...give) > 0.76, 'he lands on a stiff leg')
  let previous
  for (let i = -21; i <= 23; i++) {
    const p = pose(e, e.at + i / 60)
    const arm = glove(p)
    const cap = shoulderCap(p, arm)
    solveArm(arm, cap, p.gloveArm ? 1 : -1, profile(e.actor).stature, p.glove)
    const forearm = arm.wrist.clone().sub(arm.elbow)
    if (previous) assert.ok(forearm.angleTo(previous) < 0.46)
    previous = forearm
  }
}, () => fullGames(26))

test('the home run trot plants on second without a sudden drop off the edge', (ctx) => {
  let checked = 0
  // The short samples can hold a single trot. Whole games have more.
  const whole = [2, 6].flatMap((seed) => {
    const { plays, park } = wholeGame(seed)
    return plays.filter((p) => p.pitch?.call === 'InPlay' && /home run/i.test(p.summary)).map((p) => analyze(p, park))
  })
  for (const { play, timing, park } of [...recordedPlays(), ...whole]) {
    if (!/home run/i.test(play.summary)) continue
    const runner = play.actors.find((a) => a.id === play.batter)
    const y = park.base * Math.SQRT2
    const distance = ([, [x, depth]]) => Math.hypot(x, depth - y)
    const [crossing] = runner.track.reduce((a, b) => distance(a) < distance(b) ? a : b)
    const previous = []
    const hold = [0, 0]
    let longest = 0
    // Either foot may plant. Check both shoes at 1 ms intervals through
    // the approach and the turn, including the instant each leaves the edge.
    for (let j = -200; j <= 200; j++) {
      const t = crossing + j / 1000
      const { legs } = swingPose(play, runner, t, timing, park.base)
      for (const [i, leg] of legs.entries()) {
        fitToBase(leg, park.base)
        const { ankle } = leg
        const prev = previous[i]
        if (prev) assert.ok(Math.abs(ankle.z - prev.z) < 0.006)
        // His leg leans to one side and then to the other as he goes over the bag, and the shoe
        // rolls from edge to edge with it: the ankle rises up to 25 mm on a planted shoe. So look
        // at the studs, which stay on the bag. The ankle moves at 2 m/s at the most, and a
        // swinging foot goes at 7 m/s and more.
        const onBag = Math.hypot(ankle.x, ankle.y - y) < 0.36 && ankle.z > 0.17 &&
          Math.abs(cleatRise(leg, bagOffset(ankle, park.base))) < 0.002
        if (onBag && prev?.distanceTo(ankle) < 2e-3) {
          hold[i]++
          longest = Math.max(longest, hold[i])
        } else hold[i] = 0
        previous[i] = ankle
      }
    }
    assert.ok(longest >= 100, `one print on second for at least 100 ms, play ${play.index} (${play.summary}): ${longest} ms`)
    checked++
  }
  assert.ok(checked, 'no home run trots')
  ctx.diagnostic(checked + ' trots')
})

checkEvents('Broadcast cuts to the pitcher covering first before the catch',
  (e, game, i) => i > 0 && (e.actor.id & 127) === 1 && e.base === 1,
  (e, game, index) => {
    const { events, timing, cues } = game
    const at = e.at
    assert.ok(cues.some((c) => c.name === 'Receive' && c.t === at))
    assert.equal(shotAt('broadcast', events[index - 1].throwAt, timing, events, game.play).mode, 'broadcast-high')
    const pitcher = game.pose(e, at)
    const pocket = glove(pitcher).hand
    assert.ok(pocket.distanceTo(e.point) < 1e-6)
    assert.ok(pocket.clone().sub(pitcher.neck).dot(forward(pitcher.chest)) > 0.25)
    visible(game, index, at - 1 / 60, 'broadcast-base')
    visible(game, index, at, 'broadcast-base')
  },
)

checkEvents('a long reach on a low pickup brings the web up gradually',
  (e, game, i) => i === 0 && e.throwAt != null && !e.diving && !e.caughtInAir &&
    e.offset > 0.6 && e.height < 0.2 &&
    // After a backhand the arm stays long: catch-form.test.js.
    !e.form?.backhand,
  (event, { pose }) => {
    const { stature } = profile(event.actor)
    function bend(t) {
      const p = pose(event, t)
      const arm = glove(p)
      const cap = shoulderCap(p, arm)
      solveArm(arm, cap, p.gloveArm ? 1 : -1, stature, p.glove)
      const upper = arm.elbow.clone().sub(cap)
      const fore = arm.wrist.clone().sub(arm.elbow)
      return (upper.angleTo(fore) * 180) / Math.PI
    }
    assert.ok(bend(event.at) < 18)
    assert.ok(bend(event.at + 0.17) > 105)
    for (let i = 0; i < 54; i++) {
      const t = event.at + i / 240
      // 26 to 34 degrees on the pickups in these games.
      assert.ok(Math.abs(bend(t + 1 / 60) - bend(t)) < 35)
    }
  },
)

checkEvents('underhand feeds on a running turn leave the palm facing up',
  (event, { play }) => {
    if (event.throwAt == null || ballAt(play.ball, event.throwAt).z >= 1.25) return false
    const position = (dt) => poseAt(event.actor.track, event.at + dt).position
    const approach = position(0.05).sub(position(-0.05))
    return approach.length() > 0.6 && approach.angleTo(event.target) > 1
  },
  (event, { play, pose }) => {
    const { stature } = profile(event.actor)
    function sample(dt) {
      const p = pose(event, event.throwAt + dt)
      const side = p.gloveArm ? -1 : 1
      const arm = p.arms[1 - p.gloveArm]
      const cap = shoulderCap(p, arm)
      solveArm(arm, cap, side, stature)
      return arm
    }
    const release = sample(0)
    assert.ok(release.hand.distanceTo(ballAt(play.ball, event.throwAt)) < 1e-6)
    assert.ok(release.hand.z > release.wrist.z + 0.04)
    assert.ok(release.hand.z > release.elbow.z - 0.04)
    assert.ok(sample(-0.035).hand.z < release.hand.z)
    // The hand goes on up a little after the ball. On film (a second baseman's toss, slow replay,
    // see "Underhand tosses" in MOTION-REFERENCES.md) it is hardly higher 0.05 s after it than at the release.
    // On two others with a long swing it is 0.2 m higher by then.
    const rise = sample(0.055).hand.z - release.hand.z
    assert.ok(rise > 0.02 && rise < 0.26, `hand rises ${rise.toFixed(3)} m`)
    const side = pose(event, event.throwAt).gloveArm ? -1 : 1
    assert.ok(-side * release.palm.elements[10] > 0.83)
  },
)
