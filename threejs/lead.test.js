import test from 'node:test'
import assert from 'node:assert/strict'
import { wholeGame } from './pool-games.js'
import { review } from './review.js'
import { playerPose } from './defense.js'
import { profile } from './profiles.js'
import { poseAt, ballAt, pitchEnd } from './tracks.js'
import { angle, forward } from './motion.js'
import { soleHeight } from './legs.js'
import { playStart } from './swing.js'

// Runners leading off a base, in whole games. Every runner is found by what
// he does on the pitch (holds a lead, comes back, runs, stops to watch),
// never by which play it is, and every one found is checked.
const flat = soleHeight(0)
const games = [1, 2, 3].map(wholeGame)
const park = games[0].park
const d = park.base / Math.SQRT2
const bags = [null, [d, d], [0, 2 * d], [-d, d], [0, 0]]
const apart = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1])
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a))

// One entry for each runner who has a lead when the pitcher lets go.
const leads = games.flatMap(({ plays }) => plays).flatMap((play) => {
  if (!play.pitch || play.pitch.call === 'Pickoff') return []
  const { timing, events, ballEnd } = review(play)
  // The viewer gives a taken pitch the time it reaches the plate.
  const arrives = timing?.contact ?? pitchEnd(play, events) ?? Math.min(ballEnd, play.ball.at(-1)[0])
  return play.actors.filter((a) => !a.fielding && a.id !== play.batter && a.track[0][0] < 0).map((actor) => {
    const start = actor.track[0][1]
    const from = [1, 2, 3].reduce((best, k) => (apart(start, bags[k]) < apart(start, bags[best]) ? k : best), 1)
    const line = angle({ x: bags[from + 1][0] - bags[from][0], y: bags[from + 1][1] - bags[from][1] })
    const along = forward(line)
    const at = (t) => poseAt(actor.track, t).position
    const gone = (t) => at(t).sub({ x: bags[from][0], y: bags[from][1], z: 0 }).dot(along)
    const speed = (t) => at(t + 0.05).distanceTo(at(t - 0.05)) / 0.1
    // He holds his lead until the pitcher goes home.
    let goes = Math.min(arrives, 0.3)
    while (goes > actor.track[0][0] && speed(goes) > 0.05) goes -= 0.02
    let set = goes
    while (set > actor.track[0][0] && speed(set) <= 0.05) set -= 0.02
    const last = actor.track.at(-1)[0]
    let farthest = 0
    let peakAt = goes
    let fastest = 0
    for (let t = goes; t <= last; t += 0.05) {
      const distance = gone(t)
      if (distance > farthest) {
        farthest = distance
        peakAt = t
      }
      fastest = Math.max(fastest, speed(t))
    }
    return {
      play, actor, from, line, along, inward: forward(line - Math.PI / 2), arrives, goes, set, last,
      gone, speed, farthest, peakAt, fastest, held: goes - set,
      stature: profile(actor).stature,
      pose: (t) => playerPose(play, actor, t, arrives, events, park.base),
      where: (t) => ' at ' + t.toFixed(2) + ' s, runner from ' + from + ', play ' + play.index + ' (' + play.summary + ')',
    }
  })
}).filter((lead) => lead.held > 0.3)

function some(found, what) {
  assert.ok(found.length, 'the sampled games have no ' + what)
  return found
}
// He did not go: the pitch was taken and he came back toward his base.
const takes = () => some(leads.filter((l) =>
  !l.play.pitch.swing && l.play.pitch.contact == null && l.fastest < 4.5 && l.gone(l.last) < l.farthest - 0.5),
  'runner who comes back to his base after a taken pitch')
const feet = (pose) => pose.legs.map((leg) => leg.ankle)

test('a runner holds his lead in a low wide stance with his arms hanging in front of him', () => {
  const height = [0, [], [], []]
  let settled = 0
  for (const lead of some(leads, 'runner holding a lead')) {
    const t = (lead.set + lead.goes) / 2
    const pose = lead.pose(t)
    const [left, right] = feet(pose)
    const facing = forward(pose.chest)
    assert.ok(left.distanceTo(right) > 0.62 * lead.stature, 'his feet are no wider than his shoulders' + lead.where(t))
    // The last step out to a lead he holds only for a moment is still landing.
    if (lead.held > 1) {
      for (const ankle of [left, right]) assert.ok(ankle.z < flat + 0.005, 'a foot is off the ground' + lead.where(t))
      settled++
    }
    // Nobody holds a man on third: on film he stands with his knees only a little bent.
    assert.ok(pose.pelvis.z < (lead.from === 3 ? 0.9 : 0.84) * lead.stature, 'he stands tall' + lead.where(t))
    assert.ok(facing.dot(lead.inward) > Math.cos(lead.from === 3 ? 0.7 : 0.5), 'his chest is not to the infield' + lead.where(t))
    assert.ok(right.clone().sub(left).dot(lead.along) > 0, 'the foot nearer the next base is not his right' + lead.where(t))
    for (const { hand, elbow } of pose.arms) {
      assert.ok(hand.z < pose.pelvis.z + 0.02 * lead.stature, 'a hand is above his belt' + lead.where(t))
      assert.ok(hand.z > 0.5 * lead.stature, 'a hand is down at his knee' + lead.where(t))
      assert.ok(hand.clone().sub(pose.pelvis).dot(facing) > 0.05, 'a hand is not in front of him' + lead.where(t))
      assert.ok(hand.clone().sub(elbow).dot(facing) > 0.02, 'an arm is locked straight down' + lead.where(t))
    }
    height[lead.from].push(pose.pelvis.z / lead.stature)
  }
  const mean = (list) => list.reduce((a, b) => a + b, 0) / list.length
  for (const from of [1, 2, 3]) assert.ok(height[from].length, 'no runner leads from base ' + from)
  assert.ok(settled, 'no runner holds his lead for more than a second')
  // Nobody holds the man on third, so he stands tallest. The pitcher has his
  // back to second, so that lead is loose too. The lead from first, with the
  // pickoff a step away, is the lowest.
  assert.ok(mean(height[3]) > mean(height[2]) + 0.01 && mean(height[2]) > mean(height[1]) + 0.01,
    'the three leads sit at the same height: ' + [1, 2, 3].map((k) => mean(height[k]).toFixed(3)))
})

test('every runner stays on his base until the pitcher has come set', (ctx) => {
  let least = Infinity
  for (const lead of some(leads, 'runner holding a lead')) {
    const pitcher = lead.play.actors.find((a) => a.fielding && (a.id & 127) === 1)
    const points = (t) => {
      const pose = playerPose(lead.play, pitcher, t, lead.arrives, [], park.base)
      return [...pose.arms.map((arm) => arm.hand), ...pose.legs.map((leg) => leg.ankle)]
    }
    const moved = (a, b) => Math.max(...points(a).map((v, i) => v.distanceTo(points(b)[i])))
    // When the pitcher stops moving, read back from just before his leg lift.
    const still = lead.play.deliveryCommit - 0.02
    let set = still
    while (set > playStart(lead.play) && moved(set - 0.02, still) < 0.004) set -= 0.02
    assert.ok(set > playStart(lead.play) + 0.5, 'the pitcher is set before the picture starts' + lead.where(set))
    // When the runner has gone 5 cm, or lifts a shoe.
    const feetAt = feet(lead.pose(playStart(lead.play)))
    let off = playStart(lead.play)
    while (lead.gone(off) < 0.05 && feet(lead.pose(off)).every((ankle, i) => ankle.distanceTo(feetAt[i]) < 0.02)) off += 0.02
    assert.ok(off > set, `he leaves ${(set - off).toFixed(2)} s before the pitcher is set` + lead.where(off))
    assert.ok(off < set + 0.6, 'he stays on the base' + lead.where(off))
    // He is out at his lead before the pitcher goes home, and then goes farther.
    assert.ok(lead.set < lead.play.deliveryCommit, 'he is still walking out' + lead.where(lead.set))
    // `goes` is found to 0.07 s.
    // Nobody holds the man on second, so one who steals third creeps off at a walk first.
    const creeps = lead.from === 2 && lead.speed(lead.play.deliveryCommit) < 1.15
    assert.ok(creeps || lead.goes > lead.play.deliveryCommit - 0.08, 'he goes before the pitcher does' + lead.where(lead.goes))
    least = Math.min(least, off - set)
  }
  ctx.diagnostic(leads.length + ' leads, the first shoe moves at least ' + least.toFixed(2) + ' s after the set')
})

test('leads differ from man to man, and the lead from third is in foul ground', () => {
  for (const from of [1, 2, 3]) {
    const sizes = new Set(leads.filter((l) => l.from === from).map((l) => l.gone(l.goes).toFixed(1)))
    assert.ok(sizes.size > 1, 'every lead from base ' + from + ' is ' + [...sizes] + ' m')
  }
  for (const lead of some(leads.filter((l) => l.from === 3), 'runner on third')) {
    for (let t = lead.set; t <= lead.arrives; t += 0.05) {
      for (const ankle of feet(lead.pose(t))) {
        const foul = -ankle.clone().sub({ x: bags[3][0], y: bags[3][1], z: 0 }).dot(lead.inward)
        // Half a shoe is 5 cm wide. One in the air can come over the edge of the line.
        assert.ok(foul > (ankle.z < 0.15 ? 0.05 : -0.05), `a shoe is ${foul.toFixed(2)} m from the foul line` + lead.where(t))
      }
    }
  }
})

test('nothing a runner does before the bat meets the ball tells that it will', () => {
  const hits = leads.filter((l) => l.play.pitch.call === 'InPlay' && l.speed(l.arrives) < 3.3)
  for (const lead of some(hits, 'runner off his base on a hit ball')) {
    // The same pitch, taken: he brakes after it arrives and walks back.
    const { actor, play, arrives } = lead
    const track = actor.track.filter(([t]) => t < arrives)
    const from = poseAt(actor.track, arrives).position
    const pace = lead.speed(arrives - 0.06)
    const back = lead.gone(arrives) - lead.gone(lead.goes)
    const add = (t, along) => track.push([arrives + t, from.clone().addScaledVector(lead.along, along).toArray(), 0])
    for (let t = 0; t <= 0.5; t += 0.05) add(t, pace * (t - t * t))
    for (let u = 0.1; u <= 1.001; u += 0.1) add(0.5 + 2 * u, (1 - u) * pace * 0.25 - u * back)
    const man = { ...actor, track }
    const taken = {
      ...play, actors: play.actors.map((a) => (a === actor ? man : a)), ball: play.ball.filter(([t]) => t <= arrives),
      catches: [], slides: [], pitch: { ...play.pitch, call: 'Ball', contact: null, fair: null, after: play.pitch.before },
    }
    // A foot in the air already heads for where it will land, so leave out the last step.
    for (let t = lead.goes; t < arrives - 0.2; t += 1 / 30) {
      const [a, b] = [lead.pose(t), playerPose(taken, man, t, arrives, [], park.base)]
      const apart = Math.max(a.neck.distanceTo(b.neck), ...a.legs.map((leg, i) => leg.ankle.distanceTo(b.legs[i].ankle)),
        ...a.arms.map((arm, i) => arm.hand.distanceTo(b.arms[i].hand)))
      assert.ok(apart < 0.06, `he is drawn ${apart.toFixed(2)} m from where a taken pitch has him` + lead.where(t))
    }
  }
})

test('a runner watches the pitcher, and from second he first looks for the shortstop', () => {
  let checked = 0
  for (const lead of some(leads, 'runner holding a lead')) {
    // Before he lets go the ball is in the pitcher's hand.
    const t = Math.min(lead.goes, -0.05)
    const pose = lead.pose(t)
    const hand = ballAt(lead.play.ball, lead.play.ball[0][0]).sub(pose.neck)
    assert.ok(Math.abs(wrap(angle(hand) - pose.head)) < 0.35, 'he is not looking at the pitcher' + lead.where(t))
    const shortstop = lead.play.actors.find((a) => a.fielding && (a.id & 127) === 6)
    let turned = 0
    let off = Infinity
    for (let at = lead.actor.track[0][0]; at < lead.goes; at += 0.05) {
      const p = lead.pose(at)
      turned = Math.max(turned, wrap(p.head - p.chest))
      const way = angle(poseAt(shortstop.track, at).position.sub(p.neck))
      off = Math.min(off, Math.abs(wrap(way - p.head)))
    }
    // Walking out for more than a second leaves time to look behind him.
    if (lead.from === 2 && lead.set - lead.actor.track[0][0] > 1.3) {
      // One who has come in stands less far round behind him.
      assert.ok(turned > 1 || (turned > 0.7 && off < 0.1), 'he never looks over his shoulder for the shortstop' + lead.where(lead.set))
      checked++
    }
    if (lead.from === 1) assert.ok(turned < 0.9, 'he takes his eyes off the pitcher' + lead.where(lead.set))
  }
  assert.ok(checked, 'no runner walks out to a lead from second')
})

test('the secondary lead is a level side shuffle, from third a walk, that lands wide as the pitch arrives', () => {
  for (const lead of some(leads.filter((l) => l.speed(l.arrives - 0.1) > 1 && l.fastest < 4.5), 'runner shuffling off as the pitch is thrown')) {
    let low = Infinity
    let high = 0
    for (let t = lead.goes; t <= lead.arrives; t += 1 / 120) {
      const pose = lead.pose(t)
      const [left, right] = feet(pose)
      low = Math.min(low, pose.pelvis.z)
      high = Math.max(high, pose.pelvis.z)
      assert.ok(forward(pose.chest).dot(lead.inward) > Math.cos(0.85), 'he turns up the line before the pitch arrives' + lead.where(t))
      if (lead.from < 3)
        assert.ok(right.clone().sub(left).dot(lead.along) > 0.12 * lead.stature, 'his feet come together or cross' + lead.where(t))
    }
    // From third he drops into his crouch as he lands.
    assert.ok(high - low < (lead.from === 3 ? 0.13 : 0.05) * lead.stature, 'his hips bounce ' + (high - low).toFixed(3) + ' m' + lead.where(lead.arrives))
    // The recording keeps him moving, so the trailing foot has to follow.
    // The foot nearer the next base is down, wide of it, as the pitch arrives.
    const [left, right] = feet(lead.pose(lead.arrives))
    assert.ok(right.z < flat + 0.005, 'his front foot is in the air as the pitch arrives' + lead.where(lead.arrives))
    assert.ok(feet(lead.pose(lead.arrives - 0.2))[1].z > flat + 0.01, 'his front foot does not land with the pitch' + lead.where(lead.arrives))
    assert.ok(left.distanceTo(right) > 0.5 * lead.stature, 'he lands with his feet together' + lead.where(lead.arrives))
  }
})

test('after a taken pitch he goes back without turning his back to the infield', () => {
  for (const lead of takes()) {
    let back = Infinity
    for (let t = lead.goes; t <= lead.last; t += 1 / 60) {
      const pose = lead.pose(t)
      assert.ok(pose.pelvis.clone().setZ(0).distanceTo(poseAt(lead.actor.track, t).position) < 1e-3, 'he leaves his recorded place' + lead.where(t))
      back = Math.min(back, forward(pose.chest).dot(lead.inward))
      assert.ok(back > Math.cos(0.85), 'he turns away from the infield' + lead.where(t))
      const [left, right] = feet(pose)
      if (lead.from < 3)
        assert.ok(right.clone().sub(left).dot(lead.along) > 0.12 * lead.stature, 'his feet come together or cross' + lead.where(t))
    }
  }
})

test('runners rise, look back and swing their arms on the way back from a secondary lead', (ctx) => {
  const returns = some(leads.filter((l) =>
    l.play.pitch.contact == null && l.fastest < 4.5 && l.gone(l.last) < l.farthest - 0.5),
    'return after a take or a miss')
  const paths = []
  const postures = []
  const range = (values) => Math.max(...values) - Math.min(...values)
  for (const l of returns) {
    const where = l.where(l.peakAt)
    const frames = []
    for (let t = l.peakAt; t < l.last; t += 1 / 30) frames.push(l.pose(t))
    const low = l.pose(l.arrives)
    const lean = (p) => p.neck.clone().sub(p.pelvis).setZ(0).length() / l.stature
    const upright = Math.min(...frames.map(lean))
    postures.push(upright)
    assert.ok(lean(low) - upright > 0.06, 'he stays bent forward' + where)
    assert.ok(Math.max(...frames.map(p => p.pelvis.z)) > low.pelvis.z + 0.03 * l.stature, 'he stays low' + where)
    assert.ok(range(frames.map(p => wrap(p.head - low.head))) > 0.13, 'his head stays still' + where)
    assert.ok(range(frames.map(p => wrap(p.chest - p.hips))) > 0.2, 'his waist stays rigid' + where)
    // Compare hand travel relative to each shoulder so simply standing
    // taller or turning the whole body cannot count as an arm swing.
    const swing = frames.map(p => {
      const [left, right] = p.arms.map(a => a.hand.clone().sub(a.shoulder).dot(forward(p.chest)))
      return left - right
    })
    assert.ok(Math.min(...swing) < -0.07 && Math.max(...swing) > 0.07, 'his arms do not alternate' + where)
    const mid = (l.peakAt + l.last) / 2
    const pose = l.pose(mid)
    // From first the recorded return is straight. Measure where he
    // steps across that line, allowing the two shoes their usual stagger.
    if (l.from === 1) {
      const [left, right] = feet(pose)
      const path = left.clone().lerp(right, 0.5).sub(pose.pelvis).dot(l.inward)
      assert.ok(Math.abs(path) < 0.18, 'he strays too far from his route' + where)
      paths.push(path)
    }
    assert.ok(Math.abs(l.pose(l.last).pelvis.z - low.pelvis.z) < 0.01, 'he never resets his stance' + where)
    assert.deepEqual(l.pose(mid), pose, 'rewinding changes the step' + where)
  }
  assert.ok(Math.min(...postures) < 0.05 && Math.max(...postures) > 0.1, 'he always rises the same amount')
  assert.ok(range(some(paths, 'return from first')) > 0.1, 'he always retraces the same steps')
  ctx.diagnostic(returns.length + ' returns after takes and misses')
})

test('a runner turns up the line only after the ball is hit, then runs facing where he goes', () => {
  const runs = some(leads.filter((l) => l.play.pitch.call === 'InPlay' && l.speed(l.arrives) < 3.3 && l.fastest > 6),
    'runner who breaks from his lead on a hit ball')
  for (const lead of runs) {
    assert.ok(forward(lead.pose(lead.arrives).chest).dot(lead.inward) > Math.cos(lead.from === 3 ? 0.7 : 0.5), 'he has turned before the ball is hit' + lead.where(lead.arrives))
    let t = lead.arrives
    while (lead.speed(t) < 6) t += 0.02
    const travel = poseAt(lead.actor.track, t + 0.05).position.sub(poseAt(lead.actor.track, t - 0.05).position).normalize()
    // His shoulders swing up to about 23 degrees either way as he runs.
    assert.ok(forward(lead.pose(t).chest).dot(travel) > 0.91, 'he sprints without facing where he goes' + lead.where(t))
  }
})

test('a runner who stops between the bases to watch a ball waits low with his feet apart', () => {
  const waits = []
  for (const lead of leads.filter((l) => l.play.pitch.call === 'InPlay')) {
    let from = null
    for (let t = lead.arrives + 0.5; t <= lead.last; t += 0.05) {
      const p = poseAt(lead.actor.track, t).position
      const off = Math.min(...bags.slice(1).map((bag) => apart([p.x, p.y], bag)))
      const still = lead.speed(t) < 0.02 && off > 2.5 && lead.fastest > 4.5
      if (still) from ??= t
      else {
        if (from != null && t - from > 2.5) waits.push({ lead, from, to: t })
        from = null
      }
    }
  }
  for (const { lead, from, to } of some(waits, 'runner who stops between the bases after the ball is hit')) {
    // He turns toward the ball, and away again to go, without snapping round.
    let before = lead.pose(from - 0.5).chest
    for (let t = from - 0.5; t <= Math.min(to + 0.5, lead.last); t += 1 / 60) {
      const { chest } = lead.pose(t)
      assert.ok(Math.abs(wrap(chest - before)) < 0.3, 'his chest jumps round in one frame' + lead.where(t))
      before = chest
    }
    // He turns his feet to go before the recording moves him.
    for (let t = from + 0.6; t <= to - 1; t += 0.1) {
      const pose = lead.pose(t)
      const [left, right] = feet(pose)
      assert.ok(left.distanceTo(right) > 0.42 * lead.stature, 'he waits with his feet together' + lead.where(t))
      assert.ok(pose.pelvis.z < 0.9 * lead.stature, 'he waits standing straight' + lead.where(t))
      for (const ankle of [left, right]) assert.ok(ankle.z < flat + 0.005, 'a foot is off the ground' + lead.where(t))
      assert.ok(pose.pelvis.clone().setZ(0).distanceTo(poseAt(lead.actor.track, t).position) < 1e-3, 'he leaves his recorded place' + lead.where(t))
    }
  }
})
