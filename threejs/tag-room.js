import { Vector3 as V } from 'three'
import { segmentDistance } from './arms.js'
import { ease } from './axes.js'
import { asDrawn } from './bat-hold.js'
import { bodyCapsules } from './body-tag.js'
import { stealSlide } from './field-slide.js'
import { poseAt } from './tracks.js'

// A tag in the recording is the moment two men are near enough. It does not
// know how thick they are, so the runner then went on through the man who
// tagged him, or stopped inside him (#244). In the viewer's copy the fielder
// steps out of the runner's lane as he reaches for him. He is where the
// recording has him whenever he takes the ball, throws it or touches a base.
// Metres and seconds. The sizes are estimates by eye.
const CLEAR_M = 0.03 // between their bodies and legs; arms may touch at a tag
const REST_M = 0.2 // and this much once the tag is over
const MOST_M = 1
const STEP_M = 0.05
const WAYS = 16
const EARLY_S = 0.7 // he can start to move aside this long before the tag
const LATE_S = [-0.15, 0, 0.12, 0.25, 0.6] // when he is all the way aside, from the tag
const SIDE_MPS = 3.6 // the fastest he goes sideways on top of his own run
const WATCH_S = 2.4 // look this long after the tag
const OTHERS_M = 0.8
const DT = 0.06
const FINE_DT = 0.02 // as they go past each other
const PASSES = 3

const flat = (track, t) => poseAt(track, t).position.setZ(0)

// Trunk, head and legs of a man, without his arms.
const body = (pose) => bodyCapsules(asDrawn(pose)).filter((_, i) => i < 2 || i > 5)

function apart(a, b, off) {
  let room = Infinity
  const shift = ([p, q, r]) => [p.clone().add(off), q.clone().add(off), r]
  for (const [p, q, r] of a.map(shift))
    for (const [s, u, v] of b) room = Math.min(room, segmentDistance(p, q, s, u) - r - v)
  return room
}

// How good a gap is: less than nothing if they touch, or if they stand too near
// each other afterwards, which matters less.
const roomOf = (gap, rest) => Math.min(gap, 0.25 * (gap - rest))

// The tags to look at, each with the time the fielder is free to move in.
function tagsOf(play) {
  return (play.catches ?? []).flatMap((c) => (c.tags ?? []).flatMap((tag, i) => {
    const runner = play.actors.find((a) => a.id === tag.runner)
    const fielder = play.actors.find((a) => a.id === c.id)
    // On a steal he straddles the bag on purpose (steal-cover.js), and he
    // steps off by himself from a man who dived back (defense.js).
    if (!runner || !fielder || stealSlide(play, runner) ||
        [...(play.divesBack ?? []), ...(play.dive ? [play.dive] : [])].some((e) => e.runner === runner.id)) return []
    const pinned = play.catches.filter((e) => e.id === c.id)
      .flatMap((e) => [e.at, e.throwAt, ...(e.touches ?? []).map((touch) => touch.at)])
      .filter((t) => t != null)
    const [before, after] = [c.tags[i - 1], c.tags[i + 1]].map((other) => other && (other.at + tag.at) / 2)
    const from = Math.max(tag.at - EARLY_S, ...pinned.filter((t) => t <= tag.at), before ?? -Infinity)
    const to = Math.min(...pinned.filter((t) => t > tag.at), after ?? Infinity)
    const step = { tag, runner, fielder, from, to }
    // Right after the tag he can touch a base, with the runner still beside him. From there he
    // is free again, unless he throws or tags the next man.
    const then = Math.min(...pinned.filter((t) => t > to), Infinity)
    return to < tag.at + EARLY_S && !after && to !== c.throwAt ? [step, { ...step, from: to, to: then }] : [step]
  }))
}

// How far aside he is at time t, from 0 to 1.
const share = ({ from, full, leave, to }, t) => ease(t, from, full) * (1 - (to < Infinity ? ease(t, leave, to) : 0))

function planFor(play, { tag, runner, fielder, from, to }, poses, margin) {
  const until = Math.min(to, Math.max(play.duration, tag.at) + 1, tag.at + WATCH_S)
  const still = new V()
  const moments = []
  for (let t = from; t <= until; t += Math.abs(t - tag.at) < 0.35 ? FINE_DT : DT) {
    const at = flat(fielder.track, t)
    if (at.distanceTo(flat(runner.track, t)) > MOST_M + 1.6) continue
    const pose = poses(t)
    const [me, him] = [body(pose(fielder)), body(pose(runner))]
    const rest = REST_M * ease(t, tag.at + 0.3, tag.at + 0.9)
    moments.push({
      t, at, me, him, rest, now: roomOf(apart(me, him, still), rest),
      others: play.actors.filter((a) => a.fielding && a !== fielder).map((a) => flat(a.track, t)).filter((p) => p.distanceTo(at) < OTHERS_M + MOST_M),
    })
  }
  // The tightest first, so that a poor route is given up soon.
  moments.sort((a, b) => a.now - b.now)
  const now = moments[0]?.now ?? Infinity
  if (now >= 0) return { now, plan: null }
  let best = { room: now, plan: null }
  for (let far = STEP_M; far <= MOST_M + 1e-6; far += STEP_M) {
    for (const late of LATE_S) {
      const full = tag.at + late
      if (full - from < Math.max(0.12, (1.5 * far) / SIDE_MPS)) continue
      // He is back in time for his next throw or catch.
      const back = Math.max(0.12, (1.5 * far) / SIDE_MPS)
      if (to < Infinity && to - back < full) continue
      const plan = { from, full, leave: to - Math.max(back, Math.min(0.35, to - full)), to }
      for (let k = 0; k < WAYS; k++) {
        const angle = (2 * Math.PI * k) / WAYS
        const off = new V(Math.cos(angle), Math.sin(angle), 0).multiplyScalar(far)
        let room = Infinity
        for (const { t, at, me, him, rest, others } of moments) {
          const step = off.clone().multiplyScalar(share(plan, t))
          const spot = at.clone().add(step)
          if (others.some((p) => p.distanceTo(spot) < Math.min(OTHERS_M, p.distanceTo(at)))) room = -Infinity
          else room = Math.min(room, roomOf(apart(me, him, step) - margin, rest))
          if (room <= best.room) break
        }
        if (room > best.room) best = { room, plan: { ...plan, off } }
      }
    }
    if (best.room >= 0) break
  }
  return { now, plan: best.plan }
}

function aside(track, plan) {
  const { from, full, leave, to, off } = plan
  const times = new Set(track.map(([t]) => t))
  for (const [a, b] of [[from, full], ...(to < Infinity ? [[leave, to]] : [])])
    for (let i = 0; i <= 12; i++) times.add(a + ((b - a) * i) / 12)
  return [...times].sort((a, b) => a - b).filter((t, i, all) => !i || t - all[i - 1] > 1e-4).map((t) => {
    const { position, yaw } = poseAt(track, t)
    return [t, position.addScaledVector(off, share(plan, t)).toArray(), yaw]
  })
}

// `posesOf(play)` gives, for a time, the body of each man as he is drawn. A man
// who steps aside gets `asideFrom`, the first moment he is off his recorded path,
// and `own`, the path he left, so that the ball he holds goes with him (defense.js).
export function leaveLane(play, posesOf) {
  if (!play.pitch || !play.actors) return play
  for (let i = 0; i < tagsOf(play).length; i++) {
    let margin = CLEAR_M
    let least = -Infinity
    let kept = play
    // His steps change with his route, so look again at how he is drawn then.
    let tried = play
    for (let pass = 0; pass <= PASSES; pass++) {
      const { now, plan } = planFor(tried, tagsOf(tried)[i], posesOf(tried), margin)
      if (now > least) [least, kept] = [now, tried]
      if (!plan || pass === PASSES) break
      const { fielder } = tagsOf(tried)[i]
      tried = { ...tried, actors: tried.actors.map((a) => (a === fielder ? { ...a, track: aside(a.track, plan), own: a.own ?? a.track, asideFrom: Math.min(a.asideFrom ?? Infinity, plan.from) } : a)) }
      margin = CLEAR_M + 0.02 * (pass + 1)
    }
    play = kept
  }
  return play
}
