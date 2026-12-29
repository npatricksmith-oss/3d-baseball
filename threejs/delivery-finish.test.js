// The stride, the front knee and the finish of the delivery, measured on the
// mound as it is drawn, for left- and right-handers (#230). Lab figures: Oi et
// al. 2019, 19 American professionals. Finish: MLB clips. See
// MOTION-REFERENCES.md, "Stride, front leg and finish".
import test from 'node:test'
import assert from 'node:assert/strict'
import { wholeGames } from './replay-fixtures.js'
import { playerPose } from './defense.js'
import { HOME_S } from './delivery.js'
import { staysBent } from './fielding-body.js'
import { momentAt, stagedPlay } from './moment.js'
import { segmentDistance } from './arms.js'
import { forward } from './axes.js'
import { soleHeight } from './legs.js'
import { Euler, Vector3 } from 'three'
import { fitMound, PITCHERS_MOUND } from './mound.js'
import { BUILD, pitchingForm, profile, STATURE } from './profiles.js'
import { review } from './review.js'
import { sideChangePlan, sideChangePose } from './side-change.js'

const games = await wholeGames([1, 2, 3])
const degrees = 180 / Math.PI
const HEIGHT_M = 1.81
const pitchesOf = (games) => games.flatMap(({ plays, park }) =>
  plays.filter((p) => p.pitch.call !== 'Pickoff').map((play) => {
    const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    const { timing, events } = review(play)
    const hand = pitcher.throwingSide
    const front = hand > 0 ? 0 : 1
    return {
      play, pitcher, hand, front, back: 1 - front, events, contact: timing?.contact ?? 0.45,
      height: HEIGHT_M * profile(pitcher).stature,
      pose(t) {
        const pose = playerPose(play, pitcher, t, timing?.contact ?? 0.45, events, park.base)
        fitMound(pose, park, t)
        return pose
      },
    }
  }),
)
const pitches = pitchesOf(games)
const hands = [-1, 1].map((hand) => pitches.filter((p) => p.hand === hand))
const where = ({ play }, t) => ` at ${t.toFixed(2)} s, pitch ${play.index} (${play.summary})`
const mean = (rows) => rows.reduce((sum, v) => sum + v, 0) / rows.length
const knee = ({ hip, knee, ankle }) => knee.clone().sub(hip).angleTo(ankle.clone().sub(knee)) * degrees
const lean = ({ pelvis, neck }) => Math.asin(-neck.clone().sub(pelvis).normalize().y) * degrees
// Toward his throwing side, in metres.
const across = (p, a, b) => -p.hand * (a.x - b.x)
const off = (leg) => leg.ankle.z - 0.092 - (leg.floor ?? 0)
const PLANT = -0.14
const TURNED = 0.04

function backFootDown(p) {
  let t = 0.4
  while (off(p.pose(t).legs[p.back]) > 0.005 && t < 1.3) t += 0.01
  return t
}
// A pitcher with a ball to field or a base to cover comes out of it sooner.
const staysPut = (p) => p.pitcher.track.length < 2 && !p.events.some((e) => e.actor === p.pitcher)

test('stride, front knee and trunk are those of professional pitchers, with either hand', () => {
  for (const group of hands) {
    assert.ok(group.length, 'no pitcher of one hand')
    const near = (name, [usual, spread], read) => {
      const got = mean(group.map(read))
      assert.ok(Math.abs(got - usual) <= 1.25 * spread,
        `${name}: ${got.toFixed(1)}, measured ${usual} ± ${spread}, hand ${group[0].hand}`)
    }
    const print = (p) => p.pose(PLANT).legs[p.front].ankle
    const start = (p) => p.pose(-0.8).legs[p.back].ankle
    near('stride, % of height', [82, 6], (p) => 100 * start(p).distanceTo(print(p)) / p.height)
    near('front knee as the foot lands', [45, 10], (p) => knee(p.pose(PLANT).legs[p.front]))
    near('front knee at release', [38, 13], (p) => knee(p.pose(0).legs[p.front]))
    near('front knee just after release', [28, 14], (p) => knee(p.pose(TURNED).legs[p.front]))
    near('trunk forward at release', [31, 6], (p) => lean(p.pose(0)))
    near('trunk forward just after release', [41, 8], (p) => lean(p.pose(TURNED)))
    // The foot lands on the closed side: 8 ± 11 cm in Japan, 26 ± 11 in America.
    near('front foot closed, cm', [17, 11], (p) => 100 * across(p, print(p), start(p)))
  }
})

test('the front leg firms up through release and carries him', () => {
  for (const p of pitches) {
    const bend = (t) => knee(p.pose(t).legs[p.front])
    assert.ok(bend(0) < bend(PLANT) - 4, 'his front knee does not start to straighten' + where(p, 0))
    assert.ok(bend(TURNED) < bend(0), 'his front knee gives way after the pitch' + where(p, TURNED))
    assert.ok(bend(0.2) < 30, 'he stands on a bent front leg' + where(p, 0.2))
  }
})

test('the back leg swings out on his throwing side, as high as his belt or higher', () => {
  for (const p of pitches) {
    let [wide, high] = [0, 0]
    for (let t = 0.15; t < 0.55; t += 0.02) {
      const { legs, pelvis } = p.pose(t)
      const foot = legs[p.back].ankle
      const out = across(p, foot, legs[p.front].ankle)
      if (out > wide) wide = out
      high = Math.max(high, foot.z / pelvis.z)
    }
    assert.ok(wide > 0.45 && wide < 0.95, `his foot swings ${wide.toFixed(2)} m wide` + where(p, 0.35))
    // Some men kick it up to the height of their shoulders.
    assert.ok(high > 0.85 && high < 1.65, `his foot goes to ${high.toFixed(2)} of his belt` + where(p, 0.35))
  }
})

test('with nowhere to go he lands beside his front foot, stays a moment and walks back', () => {
  const calm = pitches.filter(staysPut)
  const busy = pitches.filter((p) => !staysPut(p))
  assert.ok(calm.length && busy.length)
  for (const p of calm) {
    // MLB: 0.6 to 1.05 s after release, about 0.75 in the middle.
    const lands = backFootDown(p)
    assert.ok(lands > 0.6 && lands < 0.85, `his back foot lands ${lands.toFixed(2)} s after release` + where(p, lands))
    const { legs } = p.pose(lands + 0.02)
    assert.ok(Math.abs(legs[p.back].ankle.y - legs[p.front].ankle.y) < 0.35, 'he lands with a foot far behind' + where(p, lands))
    // One foot at a time, never sliding, and back where the game has him.
    let prior = p.pose(lands + 0.02).legs
    for (let t = lands + 0.04; t <= HOME_S; t += 0.02) {
      const { legs: now, pelvis } = p.pose(t)
      // A heel can rise while the toe studs still carry him. Measure
      // ground contact at the sole, not the centre of the ankle.
      const up = now.map((leg) => leg.ankle.z - soleHeight(leg.heel) - (leg.floor ?? 0) > 0.01)
      assert.ok(!(up[0] && up[1]), 'both feet are off the mound' + where(p, t))
      now.forEach((leg, i) => {
        const moved = Math.hypot(leg.ankle.x - prior[i].ankle.x, leg.ankle.y - prior[i].ankle.y)
        assert.ok(moved < 0.012 || off(leg) > 0.004 || off(prior[i]) > 0.004, 'he slides a planted shoe' + where(p, t))
      })
      assert.ok(pelvis.z > 0.7, 'he sinks on the way back' + where(p, t))
      prior = now
    }
    const home = p.pose(HOME_S).pelvis
    const [x, y] = p.pitcher.track[0][1]
    assert.ok(Math.hypot(home.x - x, home.y - y) < 0.15, 'he is not back on the rubber' + where(p, HOME_S))
  }
  // A ball in play cannot wait for that.
  for (const p of busy) {
    const lands = backFootDown(p)
    // With the ball right back at him the leg comes through late, into his step to the ball.
    // On film that foot is up for 0.7 s after the release and down just before the ball.
    const right = p.events.find((e) => e.actor === p.pitcher && staysBent(e, p.contact) > 0.5)
    assert.ok(lands < (right ? right.at - 0.03 : 0.85), `his back foot lands ${lands.toFixed(2)} s after release` + where(p, lands))
  }
})

test('the shoulders and arms follow the collar as the pitcher steps out of his finish', () => {
  // Tilt raises one shoulder and lowers the other. A shrug raises both.
  const height = ({ arms, neck }, key) => mean(arms.map((a) => a[key].z - neck.z))
  const seen = new Set()
  for (const p of pitches) {
    const { call, before } = p.play.pitch
    const result = call === 'Ball' || call === 'CalledStrike' ? 'take'
      : call === 'SwingingStrike' ? 'miss' : call === 'InPlay' ? 'hit' : null
    if (!result) continue
    const stretch = before.bases.some((id) => id != null)
    seen.add([p.hand, stretch, result].join('/'))
    // A ball coming back to him can end the delivery early. Otherwise the
    // arms finish blending into the standing pose 1.25 s after release.
    const first = p.events.some((e) => e.actor === p.pitcher) ? 42 : 72
    const walking = staysPut(p)
    let prev = p.pose(first / 60)
    for (let frame = first + 1; frame <= 78; frame++) {
      const t = frame / 60
      const pose = p.pose(t)
      const rise = height(pose, 'shoulder') - height(prev, 'shoulder')
      assert.ok(Math.abs(rise) < 0.015, 'shoulders jump relative to the collar' + where(p, t))
      if (walking) {
        for (const key of ['elbow', 'hand'])
          assert.ok(Math.abs(height(pose, key) - height(prev, key)) < 0.015, key + ' jumps' + where(p, t))
      }
      prev = pose
    }
  }
  for (const hand of [-1, 1]) for (const stretch of [true, false]) for (const result of ['take', 'miss', 'hit']) {
    const delivery = [hand, stretch, result].join('/')
    assert.ok(seen.has(delivery), 'no pitch for hand/stretch/result ' + delivery)
  }
})

test('on a ball in play he goes on from where the pitch leaves him, and not back up the mound', () => {
  const RUBBER_M = 60 * 0.3048
  const played = pitches.filter((p) => p.pitcher.track[0][1][1] < RUBBER_M - 0.6)
  assert.ok(played.length, 'no ball in play')
  for (const p of played) {
    // He still throws from the rubber.
    assert.ok(Math.abs(p.pose(-0.8).legs[p.back].ankle.y - RUBBER_M) < 0.25, 'he does not throw from the rubber' + where(p, -0.8))
    let prior = p.pose(0.3).pelvis
    const far = prior.y
    // After that he can have a reason to go anywhere.
    for (let t = 0.32; t <= 0.64; t += 0.02) {
      const { pelvis } = p.pose(t)
      const pace = Math.hypot(pelvis.x - prior.x, pelvis.y - prior.y) / 0.02
      assert.ok(pace < 3, `his hips move at ${pace.toFixed(1)} m/s` + where(p, t))
      assert.ok(pelvis.y < far + 0.25, 'he goes back up the mound' + where(p, t))
      prior = pelvis
    }
  }
})

test('a pitcher with a higher arm leans his trunk farther to his glove side', async () => {
  // Trunk lean for low, middle and high arms, 288 professionals: "A motion of
  // his own" in MOTION-REFERENCES.md. Each man also lets the ball go lower and
  // higher here, because a few games do not hold every arm slot.
  const bands = [[10, 20, 24, 11], [27, 37, 30, 9], [41, 51, 34, 8]].map(([from, to, usual, spread]) => ({ from, to, usual, spread, leans: [] }))
  // Men differ much more than the bands do, so this one reads more games.
  const all = [...pitches, ...pitchesOf(await wholeGames([4, 5, 6, 7, 8, 9]))]
  const men = all.filter((p, i) => all.findIndex((q) => q.pitcher.playerId === p.pitcher.playerId) === i)
  for (const p of men) {
    const [[t0, [x, y, z], ...rest], ...flight] = p.play.ball
    for (let up = -0.4; up <= 0.2; up += 0.05) {
      const point = [x - Math.sign(x) * 0.5 * up, y, z + up]
      const play = { ...p.play, ball: [[t0, point, ...rest], ...flight] }
      const { pelvis, neck, arms } = playerPose(play, p.pitcher, 0, 0.45, [], 27.432)
      const { shoulder, hand } = arms[p.back]
      const arm = Math.atan2(hand.z - shoulder.z, Math.abs(hand.x - shoulder.x)) * degrees
      const band = bands.find(({ from, to }) => arm >= from && arm <= to)
      if (!band) continue
      assert.ok(hand.distanceTo(new Vector3(...point)) < 1e-6, 'the ball leaves from beside his hand' + where(p, 0))
      band.leans.push(Math.atan2((neck.x - pelvis.x) * p.hand, neck.z - pelvis.z) * degrees)
    }
  }
  const [low, middle, high] = bands.map(({ from, to, usual, spread, leans }) => {
    assert.ok(leans.length, `no arm between ${from} and ${to} degrees`)
    const got = mean(leans)
    assert.ok(Math.abs(got - usual) < spread, `arm ${from} to ${to} degrees: leans ${got.toFixed(1)}, measured ${usual} ± ${spread}`)
    return got
  })
  // Over 143 pitchers of 24 games the means are 25.6, 30.7 and 32.9; the few here differ by some tenths.
  assert.ok(low < middle - 2 && middle < high - 1.5, `leans ${[low, middle, high].map((v) => v.toFixed(1))}`)
})

test('some pitchers swing the back leg right across in front, and all of them walk back', () => {
  const calm = pitches.filter(staysPut)
  assert.ok(calm.length, 'no pitch after which he has nowhere to go')
  const ids = Array.from({ length: 200 }, (_, i) => 1000 + i)
  const spinners = ids.filter((id) => pitchingForm(id).spinsOff)
  const others = ids.filter((id) => !pitchingForm(id).spinsOff)
  // About 1 in 9 of the MLB pitchers on the clips.
  assert.ok(spinners.length > 10 && spinners.length < 40, `${spinners.length} of ${ids.length} spin off`)
  for (const [men, spins] of [[spinners, true], [others, false]]) {
    for (const [i, p] of calm.entries()) {
      const playerId = men[i % men.length]
      const pitcher = { ...p.pitcher, playerId }
      const pose = (t) => playerPose(p.play, pitcher, t, 0.45, [])
      const { lands } = profile(pitcher).delivery
      const { legs } = pose(lands + 0.02)
      const past = -across(p, legs[p.back].ankle, legs[p.front].ankle)
      assert.ok(spins ? past > 0.1 : past < -0.1, `player ${playerId} lands ${past.toFixed(2)} m past his front foot` + where(p, lands))
      const home = pose(HOME_S).pelvis
      const [x, y] = pitcher.track[0][1]
      assert.ok(Math.hypot(home.x - x, home.y - y) < 0.15, `player ${playerId} is not back on the rubber` + where(p, HOME_S))
    }
  }
})

// Spin-offs (#1099). A whole game can have none. Give stationary pitchers
// different deliveries and frames, keeping the actual pitch and release.
function spinOffs(group) {
  const calm = group.filter((p) => staysPut(p) && p.pitcher.track[0][1][1] > 18)
  assert.ok(calm.length, 'no pitch with a walk back to the rubber')
  const ids = Array.from({ length: 160 }, (_, i) => i + 1).filter((id) => pitchingForm(id).spinsOff)
  assert.ok(ids.length)
  return ids.map((playerId, i) => {
    const p = calm[i % calm.length]
    const build = BUILD[i % 2], stature = STATURE[(i >> 1) % 2]
    const pitcher = { ...p.pitcher, playerId, physique: { build, stature } }
    return {
      ...p, pitcher, build,
      pose(t, actor = pitcher) {
        const pose = playerPose(p.play, actor, t, p.contact, p.events)
        fitMound(pose, PITCHERS_MOUND, t)
        return pose
      },
    }
  })
}

// Capsules along both trouser legs and from the heel to the toe cap.
// Rotate the shoe about the ankle the same way as the rig.
function legParts({ hip, knee, ankle, bank, heel, toe }, build) {
  const shoe = (d) => new Vector3(-d, 0, -0.04).applyEuler(new Euler(bank, -heel, -toe, 'ZYX')).add(ankle)
  return [
    [hip, knee, 0.075 * build],
    [knee, ankle, 0.062 * build],
    [shoe(-0.035), shoe(0.155), 0.06],
  ]
}

for (const group of hands) {
  const side = group[0]?.hand === 1 ? 'right' : 'left'
  test(`spin-off (${side}): the return stays within walking and pitching recovery angles`, () => {
    // CMU walks and pitch recoveries, see MOTION-REFERENCES.md. Measure
    // the actual bend plane and belt after fitting the legs to the slope.
    const down = new Vector3(0, 0, -1)
    const maxima = { spread: 0, direction: 0, lift: 0, bend: 0, clearance: 0 }
    const record = (key, value) => { maxima[key] = Math.max(maxima[key], value) }
    const forms = spinOffs(group).sort((a, b) => pitchingForm(a.pitcher.playerId).falls - pitchingForm(b.pitcher.playerId).falls)
    for (const p of [forms[0], forms.at(-1)]) {
      for (const build of [...BUILD, 1]) for (const stature of [...STATURE, 1]) {
        const actor = { ...p.pitcher, physique: { build, stature } }
        // From the first toe-off through all three steps.
        for (let frame = 0.85 * 120; frame <= HOME_S * 120; frame++) {
          const { legs } = p.pose(frame / 120, actor)
          const belt = legs[1].hip.clone().sub(legs[0].hip)
          for (const { hip, knee, ankle, toe, heel, floor } of legs) {
            const thigh = knee.clone().sub(hip)
            const shin = ankle.clone().sub(knee)
            record('spread', Math.abs(90 - degrees * thigh.angleTo(belt)))
            record('lift', degrees * thigh.angleTo(down))
            record('bend', degrees * thigh.angleTo(shin))
            // The horizontal normal to the hinge points out through the kneecap.
            const hinge = thigh.cross(shin)
            const way = new Vector3(hinge.y, -hinge.x, 0)
            record('direction', degrees * way.angleTo(forward(toe)))
            record('clearance', ankle.z - (floor ?? 0) - soleHeight(heel))
          }
        }
      }
    }
    const limits = { spread: 22, direction: 32, lift: 45, bend: 79, clearance: 0.06 }
    for (const key of Object.keys(limits))
      assert.ok(maxima[key] <= limits[key], `${key} exceeds ${limits[key]} in ${JSON.stringify(maxima)}`)
  })

  test(`spin-off (${side}): feet stay on their own sides from the first step down`, () => {
    for (const p of spinOffs(group)) {
      for (let t = 1.21; t <= HOME_S; t += 1 / 120) {
        const { legs } = p.pose(t)
        const width = across(p, legs[p.back].ankle, legs[p.front].ankle)
        assert.ok(width > 0.12, `feet only ${width.toFixed(3)} m apart` + where(p, t))
        assert.ok(across(p, legs[p.back].knee, legs[p.front].knee) > 0.08, 'knees cross in Broadcast' + where(p, t))
      }
    }
  })

  test(`spin-off (${side}): both legs and shoes clear each other through the turn and walk`, () => {
    for (const p of spinOffs(group)) {
      let prev
      for (let t = 0.45; t <= HOME_S; t += 1 / 120) {
        const pose = p.pose(t)
        const [left, right] = pose.legs.map((leg) => legParts(leg, p.build))
        for (const [a, b, r] of left) for (const [c, d, s] of right) {
          const gap = segmentDistance(a, b, c, d) - r - s
          assert.ok(gap > 0, `legs overlap by ${(-gap).toFixed(3)} m` + where(p, t))
        }
        if (prev && t > pitchingForm(p.pitcher.playerId).lands + 0.02) {
          assert.ok(prev.pelvis.distanceTo(pose.pelvis) < 0.03, 'hips jump' + where(p, t))
          pose.legs.forEach((leg, i) => {
            const prior = prev.legs[i]
            assert.ok(prior.knee.distanceTo(leg.knee) < 0.065, 'knee jumps' + where(p, t))
            if (leg.grip === 1 && prior.grip === 1) {
              assert.ok(leg.print.distanceTo(prior.print) < 0.001, 'planted shoe moves' + where(p, t))
              assert.ok(Math.abs(leg.toe - prior.toe) < 0.01, 'planted shoe twists' + where(p, t))
            }
          })
        }
        prev = pose
      }
    }
  })
}

test('the ball clears his back thigh and the forearm clears his shirt as the arm swings back', () => {
  for (const p of pitches) {
    for (let t = -0.6; t < 0; t += 0.02) {
      const { arms, legs } = p.pose(t)
      const { hip, knee } = legs[p.back]
      const { hand } = arms[p.back]
      const thigh = knee.clone().sub(hip)
      const u = Math.min(1, Math.max(0, hand.clone().sub(hip).dot(thigh) / thigh.lengthSq()))
      const gap = hand.distanceTo(hip.clone().addScaledVector(thigh, u))
      // His thigh is about 9 cm thick there, and the ball 3.7 cm.
      assert.ok(gap > 0.13, `the ball is ${(100 * gap).toFixed(0)} cm from the middle of his thigh` + where(p, t))
    }
  }
})

test('a strikeout that ends the half does not move him: he jogs off from where he finished', () => {
  let seen = 0
  for (const { plays, park } of games) {
    plays.slice(0, -1).forEach((recorded, i) => {
      const next = plays[i + 1]
      const play = stagedPlay(recorded, park, next)
      const plan = play.duration < HOME_S && sideChangePlan(play, next, park)
      if (!plan) return
      const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
      const mover = plan.movers.find((m) => m.kind === 'exit-fielder' && m.actor.id === pitcher.id)
      const last = momentAt(play, play.duration, review(play), park).poseOf(pitcher).pelvis
      const first = sideChangePose(mover, 0, plan).pelvis
      const jump = Math.hypot(last.x - first.x, last.y - first.y)
      assert.ok(jump < 0.15, `he jumps ${jump.toFixed(2)} m after pitch ${play.index} (${play.summary})`)
      seen++
    })
  }
  assert.ok(seen, 'no half ends on a pitch he has not come back from')
})
