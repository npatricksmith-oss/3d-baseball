import { exportReplay, reel } from './pool-games.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import { Line3, Vector3 as V } from 'three'
import { ballAt, batAt, poseAt } from './tracks.js'
import { drawnBat } from './bat-look.js'
import { playStart, setupStart, swingPose, swingBat } from './swing.js'
import { HOME_S } from './delivery.js'
import { playerPose } from './defense.js'
import { review } from './review.js'
import { fitToBase } from './motion.js'
import { fitMound } from './mound.js'
import { pitchingForm, profile } from './profiles.js'
import { BOTTOM_GRIP, TOP_GRIP } from './grips.js'

const { park, plays } = reel()
const pitcher = (p) => p.actors.find((a) => a.fielding && (a.id & 127) === 1)
const batter = (p) => p.actors.find((a) => a.id === p.batter)
const pose = (p, actor, t) => {
  const { timing, events } = review(p)
  return playerPose(p, actor, t, timing.contact, events)
}
// The arms as they are drawn: the mound lifts the man, but not the pitch.
const drawnArms = (current, t) => {
  fitMound(current, park, t)
  return current.arms
}

test('the setup waggle converges to the first sample and never replaces the bat of the swing', () => {
  for (const p of plays) {
    const hitter = batter(p)
    const one = swingBat(p, hitter, -1)
    const two = swingBat(p, hitter, -0.8)
    assert.ok(one.rotation.angleTo(two.rotation) > 0.02)
    const setup = swingBat(p, hitter, -0.0001)
    const drawn = drawnBat(p)
    const first = batAt(drawn, 0)
    assert.ok(setup.rotation.angleTo(first.rotation) < 1e-6)
    assert.ok(setup.position.distanceTo(first.position) < 1e-6)
    for (const [t] of p.bat) assert.deepEqual(swingBat(p, hitter, t), batAt(drawn, t))
    assert.equal(swingBat(p, hitter, p.bat.at(-1)[0] + 1e-6), null)
  }
})

test('style and stance stay with the player across seeks', (t) => {
  const styles = plays.map((p) => profile(batter(p)))
  // Each man of a team has a stance of his own.
  for (const team of [0, 1]) {
    const men = plays.map(batter).filter((man) => ((man.id >> 8) & 1) === team)
    assert.equal(new Set(men.map((man) => profile(man).stance)).size, new Set(men.map((man) => man.playerId ?? man.id)).size)
  }
  for (const field of ['build', 'jaw', 'stature', 'skin', 'beard'])
    assert.ok(new Set(styles.map((s) => s[field])).size >= 3)
  // Every hitter who comes back on a later play as a runner keeps the
  // look and stance he had at the plate.
  let returning = 0
  for (const sequence of [plays, exportReplay(97).plays]) {
    for (const [i, earlier] of sequence.entries()) {
      for (const later of sequence.slice(i + 1)) {
        const runner = later.actors.find((a) => !a.fielding && a.id === earlier.batter && a.id !== later.batter)
        if (!runner) continue
        returning++
        assert.deepEqual(profile(runner), profile(batter(earlier)),
          `the hitter on play ${earlier.index} looks different running on play ${later.index}`)
      }
    }
  }
  assert.ok(returning, 'no hitter came back as a runner in the sampled reels')
  t.diagnostic(returning + ' hitters seen again as runners')
  // Nine hitters of a team stand differently.
  const nine = Array.from({ length: 9 }, (_, i) => ({ ...batter(plays[0]), playerId: 400 + i }))
  const widths = nine.map((man) => {
    const s = swingPose(plays[0], man, -1, review(plays[0]).timing)
    return s.legs[1].ankle.y - s.legs[0].ankle.y
  })
  assert.ok(Math.max(...widths) - Math.min(...widths) > 0.09)
})

const menOn = (p) => p.actors.some((a) => !a.fielding && a.id !== p.batter)
const deliveryStyle = (p) => (menOn(p) ? 'stretch' : profile(pitcher(p)).delivery.windup)

test('each pitcher has his own windup, leg lift and hands before the same release', () => {
  // These short reels do not say who pitches, so give each pitch to several men.
  const men = Array.from({ length: 24 }, (_, i) => 400 + i)
  const forms = men.map(pitchingForm)
  assert.equal(new Set(forms.map((form) => JSON.stringify(form))).size, men.length)
  const lifts = []
  for (const [i, p] of [...plays, ...exportReplay(108).plays].entries()) {
    const stretch = menOn(p)
    for (const playerId of men.filter((id) => (id + i) % 4 === 0)) {
      const actor = { ...pitcher(p), playerId }
      const { delivery: form, stature } = profile(actor)
      assert.equal(form, pitchingForm(playerId), 'his motion changes from pitch to pitch')
      const balance = pose(p, actor, stretch ? -0.66 : form.top)
      const lead = balance.gloveArm
      lifts.push({ stretch, kind: form.windup, rise: 0.414 * form.knee + 0.25 * form.kick, height: balance.legs[lead].ankle.z / stature })
      const hands = (t) => pose(p, actor, t).arms.map((a) => a.hand)
      // With men on he takes the sign with his hands apart, then comes set (#595).
      const [left, right] = hands(stretch ? -1.2 : setupStart)
      assert.ok(left.distanceTo(right) < 0.13)
      assert.ok(hands(-0.2)[0].distanceTo(hands(-0.2)[1]) > 0.85)
      assert.ok(hands(-1e-6)[1 - lead].distanceTo(ballAt(p.ball, 0)) < 0.0001)
    }
  }
  const free = lifts.filter((one) => !one.stretch).sort((a, b) => a.rise - b.rise)
  const withMen = lifts.filter((one) => one.stretch)
  assert.ok(withMen.length && ['rocker', 'side'].every((kind) => free.some((one) => one.kind === kind)))
  // A man with a bigger leg lift takes the foot higher, and lower with men on.
  assert.ok(free.at(-1).height > free[0].height + 0.15)
  for (const [i, one] of free.entries())
    for (const two of free.slice(i + 1))
      if (two.rise > one.rise + 0.03) assert.ok(two.height > one.height)
  assert.ok(Math.max(...withMen.map((m) => m.height)) < Math.min(...free.map((m) => m.height)) - 0.08)
})

test('catcher shows a target, stays down through contact and then rises', () => {
  for (const p of plays) {
    const actor = p.actors.find((a) => a.fielding && (a.id & 127) === 2)
    const { contact } = review(p).timing
    const set = pose(p, actor, playStart(p))
    const target = pose(p, actor, -0.6)
    assert.ok(target.arms[0].hand.z - set.arms[0].hand.z > 0.25)
    assert.ok(pose(p, actor, contact).pelvis.z < 0.56)
    assert.ok(pose(p, actor, contact + 0.6).pelvis.z > 0.8)
  }
})

test('cleats rise by bag thickness at all three bases, never out on dirt', () => {
  const d = park.base / Math.SQRT2
  for (const [x, y] of [
    [-d, d],
    [d, d],
    [0, d * 2],
    [0, 0],
  ]) {
    const leg = {
      ankle: new V(x, y, 0.092),
      knee: new V(x, y - 0.25, 0.49),
      hip: new V(x, y, 0.878),
      toe: 0,
    }
    fitToBase(leg, park.base)
    assert.equal(leg.ankle.z, y === 0 ? 0.092 : 0.182)
    assert.ok(leg.knee.toArray().every(Number.isFinite))
  }
})

test('delivery leads with the elbow and accelerates into the recorded release', () => {
  for (const p of plays) {
    const actor = pitcher(p)
    const { timing, events } = review(p)
    const at = (t) => playerPose(p, actor, t, timing.contact, events)
    const lead = at(0).gloveArm
    const arm = (t) => drawnArms(at(t), t)[1 - lead]
    // The forearm lies farthest back 0.035 to 0.05 s before the release.
    for (const t of [-0.05, -0.035]) assert.ok(arm(t).elbow.y < arm(t).hand.y - 0.2)
    assert.ok(arm(-0.012).hand.y > arm(0).hand.y + 0.28)
    assert.deepEqual(at(-0.12).legs[lead].ankle, at(0.4).legs[lead].ankle)
    const { stature } = profile(actor)
    let prior
    for (let i = -650; i <= 890; i += 2) {
      const current = at(i / 1000)
      const arms = drawnArms(at(i / 1000), i / 1000)
      for (const [j, a] of arms.entries()) {
        assert.ok(a.hand.distanceTo(a.shoulder) < 0.735 * stature)
        // The hand goes at about 40 m/s at the release, the elbow at half of that.
        if (prior) assert.ok(a.elbow.distanceTo(prior[j].elbow) < 0.044)
        const { ankle, hip, heel } = current.legs[j]
        // Both the studs and the curved toe box must clear the dirt.
        for (const [height, depth] of [
          [0.092, 0.13],
          [0.055, 0.181],
          [0.035, 0.203],
        ])
          assert.ok(ankle.z >= height * Math.cos(heel) + depth * Math.sin(heel) - 1e-6)
        assert.ok(ankle.distanceTo(hip) < 1.01 * stature)
      }
      prior = arms
    }
  }
})

test('setup waggles clear the helmet while both hands stay on the grip', () => {
  for (const p of plays) {
    const actor = batter(p)
    const { timing } = review(p)
    for (let i = -288; i < 0; i++) {
      const t = i / 120
      const s = swingPose(p, actor, t, timing)
      const bat = swingBat(p, actor, t)
      const axis = new V(1, 0, 0).applyQuaternion(bat.rotation)
      const head = s.neck.clone().addScaledVector(s.neck.clone().sub(s.pelvis).normalize(), 0.106)
      head.z += 0.094
      head.x *= s.mirror
      const along = Math.max(0, Math.min(0.8636, head.clone().sub(bat.position).dot(axis)))
      assert.ok(bat.position.clone().addScaledVector(axis, along).distanceTo(head) > 0.17)
      for (const [j, arm] of s.arms.entries()) {
        const grip = bat.position.clone().addScaledVector(axis, j ? BOTTOM_GRIP : TOP_GRIP)
        grip.x *= s.mirror
        assert.ok(grip.distanceTo(arm.hand) < 1e-6)
      }
    }
  }
})

// A hitter waiting in the box is almost still (Nathan, 2026-12-21). Over
// every setup window before the load, the shoulders and hands move only a
// couple of centimetres, and the barrel moves a little, slowly, but never
// freezes. Chest yaw does not change at all.
test('batters stand almost still in setup, with a small, slow bat rhythm', (t) => {
  const range = (points) => {
    const lo = points[0].clone()
    const hi = points[0].clone()
    for (const p of points) {
      lo.min(p)
      hi.max(p)
    }
    return hi.sub(lo).length()
  }
  let setups = 0
  const worst = { shoulder: 0, hand: 0, barrel: 0, speed: 0 }
  for (const p of plays) {
    const actor = batter(p)
    const { timing } = review(p)
    if (!timing || !p.bat.length) continue
    setups++
    const shoulders = [[], []]
    const hands = [[], []]
    const barrels = []
    let minChest = Infinity
    let maxChest = -Infinity
    let speed = 0
    // The bat eases onto its first recorded sample from -0.59 s on.
    for (let i = Math.ceil(setupStart * 120); i <= -72; i++) {
      const at = i / 120
      const s = swingPose(p, actor, at, timing)
      const bat = swingBat(p, actor, at)
      const barrel = bat.position.clone().add(new V(0.8636, 0, 0).applyQuaternion(bat.rotation))
      if (barrels.length) speed = Math.max(speed, barrel.distanceTo(barrels.at(-1)) * 120)
      barrels.push(barrel)
      for (const [j, arm] of s.arms.entries()) {
        shoulders[j].push(arm.shoulder.clone())
        hands[j].push(arm.hand.clone())
      }
      minChest = Math.min(minChest, s.chest)
      maxChest = Math.max(maxChest, s.chest)
    }
    const where = `play ${p.index}`
    assert.ok(maxChest - minChest < 1e-6, `${where}: chest yaw drifted ${maxChest - minChest} rad during setup`)
    const shoulder = Math.max(...shoulders.map(range))
    const hand = Math.max(...hands.map(range))
    const barrel = range(barrels)
    assert.ok(shoulder < 0.04, `${where}: shoulders moved ${shoulder.toFixed(3)} m during setup`)
    assert.ok(hand < 0.04, `${where}: hands moved ${hand.toFixed(3)} m during setup`)
    assert.ok(barrel < 0.16, `${where}: barrel moved ${barrel.toFixed(3)} m during setup`)
    assert.ok(speed < 0.3, `${where}: barrel moved at ${speed.toFixed(2)} m/s during setup`)
    assert.ok(barrel > 0.02, `${where}: barrel froze (${barrel.toFixed(3)} m) during setup`)
    worst.shoulder = Math.max(worst.shoulder, shoulder)
    worst.hand = Math.max(worst.hand, hand)
    worst.barrel = Math.max(worst.barrel, barrel)
    worst.speed = Math.max(worst.speed, speed)
  }
  assert.ok(setups, 'no at-bat setups found')
  t.diagnostic(`${setups} setups; most movement ${JSON.stringify(worst, (_, v) => (typeof v === 'number' ? +v.toFixed(3) : v))}`)
})

// When his back foot comes down after the pitch.
function backFootDown(at, back) {
  let t = 0.4
  while (at(t).legs[back].ankle.z > 0.092 + 1e-6 && t < 1) t += 0.002
  assert.ok(t < 1, 'his back foot does not come down')
  return t
}

test('the windup lifts above the belt and transfers weight before the recovery step', () => {
  for (const p of plays) {
    const actor = pitcher(p)
    const { timing, events } = review(p)
    const at = (t) => playerPose(p, actor, t, timing.contact, events)
    const lead = at(0).gloveArm
    const back = 1 - lead
    const { stature } = profile(actor)
    const balance = at(profile(actor).delivery.top)
    if (!menOn(p)) assert.ok(balance.legs[lead].knee.z > balance.pelvis.z)
    if (deliveryStyle(p) === 'stretch') assert.ok(at(-0.47).legs[lead].knee.z < at(-0.47).pelvis.z - 0.14)
    // The back foot lands sooner when he has a ball to field or a base to cover.
    const lands = backFootDown(at, back)
    const print = at(lands).legs[back].ankle
    // Until he lets go of the ground with the back one: at 0.726 s if he hurries off
    // the mound to the ball or a base, else later.
    for (let i = 0; i <= 812; i += 4) {
      const pose = at(i / 1000)
      const foot = pose.legs[i / 1000 < lands ? lead : back]
      if (i > 726 && foot.ankle.z > 0.092 + 1e-6) break
      assert.ok(Math.abs(foot.ankle.z - 0.092) < 1e-6)
      if (i / 1000 >= lands) assert.ok(foot.ankle.distanceTo(print) < 1e-6)
      for (const { elbow, hand, shoulder } of drawnArms(at(i / 1000), i / 1000)) {
        for (const end of [hand, shoulder]) {
          const length = elbow.distanceTo(end) / stature
          assert.ok(length > 0.33 && length < 0.37)
        }
      }
      for (const { hip, knee, ankle } of pose.legs) {
        assert.ok(hip.distanceTo(knee) > 0.43 * stature)
        assert.ok(knee.distanceTo(ankle) > 0.43 * stature)
      }
    }
  }
})

test('a pitcher staying on the mound picks up the planted front cleat before stepping back', () => {
  let checked = 0
  for (const p of [...plays, ...exportReplay(1, 1).plays]) {
    if (p.pitch?.call === 'Pickoff') continue
    const actor = pitcher(p)
    const origin = poseAt(actor.track, 0).position
    // He stays until the walk back is over. After that he may go to back up a base.
    if (actor.track.some(([t, xyz]) => t <= HOME_S && new V(...xyz).distanceTo(origin) > 0.001)) continue
    if (poseAt(actor.track, HOME_S).position.distanceTo(origin) > 0.001) continue
    const { timing, events } = review(p)
    const at = (t) => playerPose(p, actor, t, timing?.contact ?? events[0]?.at ?? 0.4, events)
    const lead = at(0).gloveArm
    const plant = at(-0.14).legs[lead].ankle
    // With nowhere to go he stays a moment, then walks back in short steps.
    const lands = backFootDown(at, 1 - lead)
    const landing = at(HOME_S).legs[lead].ankle
    // After a hit he stays near his finish and only sets his feet under him.
    const back = origin.y > 18
    assert.ok(back ? plant.distanceTo(landing) > 1 : plant.distanceTo(landing) < 0.8)
    assert.ok(at(-0.18).legs[lead].ankle.z > plant.z + 0.02)
    assert.ok(Math.abs(plant.z - 0.092) < 1e-6)
    assert.ok(Math.abs(landing.z - plant.z) < 1e-6)
    let lift = 0
    let prior = plant
    for (let i = -14; i <= 100 * HOME_S; i++) {
      const { legs } = at(i / 100)
      const foot = legs[lead].ankle
      const height = foot.z - plant.z
      lift = Math.max(lift, height)
      if (i / 100 <= lands) assert.ok(foot.distanceTo(plant) < 1e-6)
      // The front cleat moves only off the ground, with the back one under him.
      if (foot.distanceTo(prior) > 0.01) {
        assert.ok(height > 0.002 || prior.z > plant.z + 0.002)
        assert.ok(Math.abs(legs[1 - lead].ankle.z - 0.092) < 1e-6)
      }
      prior = foot
    }
    assert.ok(lift > 0.12 && lift < 0.24)
    checked++
  }
  assert.ok(checked, 'no pitches with a stationary pitcher')
})

test('the wrap clears the helmet and the arms keep their length into the first steps', () => {
  for (const p of plays) {
    const actor = batter(p)
    const { timing } = review(p)
    const { stature } = profile(actor)
    const at = (t) => swingPose(p, actor, t, timing, park.base)
    const distance = (a, b, point) =>
      new Line3(a, b).closestPointToPoint(point, true, new V()).distanceTo(point)
    const last = at(timing.finish)
    const first = at(timing.finish + 1e-7)
    for (const [i, arm] of last.arms.entries()) {
      // Half a millimetre at the change from one to the other is not to be seen.
      assert.ok(arm.hand.distanceTo(first.arms[i].hand) < 5e-4)
      assert.ok(arm.elbow.distanceTo(first.arms[i].elbow) < 5e-4)
    }
    let prior
    for (let i = 0; i < (timing.finish + 0.44) * 240; i++) {
      const t = i / 240
      const s = at(t)
      const head = s.neck.clone().addScaledVector(s.neck.clone().sub(s.pelvis).normalize(), 0.106)
      head.z += 0.094
      const bat = swingBat(p, actor, t)
      if (bat) {
        const tip = new V(0.8636, 0, 0).applyQuaternion(bat.rotation).add(bat.position)
        tip.x *= s.mirror
        bat.position.x *= s.mirror
        assert.ok(distance(bat.position, tip, head) > 0.17)
      }
      for (const [j, { shoulder, elbow, hand }] of s.arms.entries()) {
        assert.ok(distance(elbow, hand, head) > 0.17)
        assert.ok(shoulder.distanceTo(hand) > 0.12 * stature)
        for (const end of [shoulder, hand]) {
          const length = elbow.distanceTo(end) / stature
          assert.ok(length > 0.33 && length < 0.38)
        }
        if (prior) assert.ok(elbow.distanceTo(prior.arms[j].elbow) < 20 / 240)
      }
      prior = s
    }
  }
})

test('the pitcher keeps both shoulders apart when turning to chase a hit up the middle', () => {
  assert.ok(plays.length)
  for (const play of plays) {
    const origin = pitcher(play).track[0][1]
    for (const hand of [-1, 1]) {
      // A break towards second can turn the chest almost a half turn
      // while the throwing arm is still coming back up.
      const track = [
        [0, origin, 0],
        [0.59, origin, 0],
        [0.7, [-hand * 0.003, origin[1] + 0.03, 0], -hand * 0.1],
        [1.2, [-hand * 0.19, origin[1] + 1.9, 0], -hand * 0.1],
      ]
      const actor = { ...pitcher(play), throwingSide: hand, track }
      let previous
      for (let j = 50; j <= 120; ++j) {
        const { arms } = pose(play, actor, j / 120)
        const width = arms[1].shoulder.clone().sub(arms[0].shoulder)
        assert.ok(width.length() > 0.34)
        if (previous) assert.ok(previous.angleTo(width) < 0.17)
        previous = width
      }
    }
  }
})
