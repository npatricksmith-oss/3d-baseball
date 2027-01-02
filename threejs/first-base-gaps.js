// node first-base-gaps.js /path/to/games/{0..23}.json
// Whole-game --physical-first-base exports. Count each play once per
// category. The 13 rounded parts exclude cleats and mitts.
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { Vector3 } from 'three'
import { segmentDistance } from './arms.js'
import { physicalModel } from './physical-model.js'
import { evidence, physicalAt } from './physical-play.js'

// Use the viewer's actual endpoints and each player's recorded radii.
// Rust lists paired parts throwing side first, regardless of handedness.
function parts(role, body, profile) {
  return body.limbs.map(({ a, b }, i) => {
    const [name, radius] = profile.capsules[i]
    const gloveSide = profile.capsules[i - 1]?.[0] === name
    const paired = gloveSide || profile.capsules[i + 1]?.[0] === name
    const side = (profile.throws === 'Right') !== gloveSide ? 'right' : 'left'
    return {
      a: a.position, b: b.position, name, radius, gloveSide,
      label: [role, paired && side, name.toLowerCase()].filter(Boolean).join(' '),
      prevA: new Vector3(), prevB: new Vector3(),
    }
  })
}

// Joint endpoints follow straight chords between exported frames. If
// even the sum of both parts' maximum endpoint travel cannot close the
// gap, skip the interval. Otherwise check inside it every 0.2 ms or less.
// A shorter crossing may still be missed.
function check(row, p, q, frame, previous) {
  if (p.a.distanceToSquared(q.a) > (p.reach + q.reach) ** 2) return
  const radius = p.radius + q.radius
  const depth = radius - segmentDistance(p.a, p.b, q.a, q.b)
  function note(t, d) {
    if (d > (row.worst?.depth ?? 0)) row.worst = { t, depth: d, parts: [p.label, q.label] }
  }
  if (depth > 0 && !frame.cut) {
    note(frame.t, depth)
    if (frame.tick && row.last !== frame.t) {
      row.last = frame.t
      row.overlapTicks++
    }
  }
  if (previous == null || depth + p.travel + q.travel <= 0) return
  const dt = frame.t - previous, n = Math.ceil(dt / 0.0002)
  const a = new Vector3(), b = new Vector3(), c = new Vector3(), d = new Vector3()
  for (let i = 1; i < n; i++) {
    const u = i / n
    note(previous + dt * u, radius - segmentDistance(
      a.lerpVectors(p.prevA, p.a, u), b.lerpVectors(p.prevB, p.b, u),
      c.lerpVectors(q.prevA, q.a, u), d.lerpVectors(q.prevB, q.b, u)))
  }
}

const empty = () => ({ ticks: 0, overlapTicks: 0 })
export function raceGaps(r, model) {
  const receiver = parts('receiver', model.receiver, r.receiver)
  const runner = parts('runner', model.runner, r.runner)
  const all = [...receiver, ...runner]
  const arm = receiver.find(p => p.name === 'Forearm' && p.gloveSide)
  const legs = receiver.filter(p => p.name === 'Thigh' || p.name === 'Lower leg')
  const pumping = runner.filter(p => p.name === 'Forearm' || p.name === 'Upper arm')
  const rising = runner.filter(p => p.name === 'Thigh' || p.name === 'Lower leg')
  const until = r.control ?? r.hit?.t ?? r.missed
  const out = r.call === 'Out at first'
  const decision = out ? r.receiverTouch ?? r.tag : r.runnerTouch
  const rows = {}
  if (pumping.length && rising.length) rows.runnerArms = empty()
  if (until != null) rows.forearm = empty()
  if (decision != null) {
    rows.playersThroughCall = empty()
    rows.torsosThroughCall = empty()
    if (decision < Math.min(r.frames.at(-1).t, r.nextRelease ?? Infinity)) {
      if (out) {
        rows.playersAfterOut = empty()
        rows.torsosAfterOut = empty()
      } else {
        rows.playersAfterSafe = empty()
        rows.torsosAfterSafe = empty()
      }
    }
  }
  const afterPlayers = out ? rows.playersAfterOut : rows.playersAfterSafe
  const afterTorsos = out ? rows.torsosAfterOut : rows.torsosAfterSafe
  let previous
  for (const f of r.frames) {
    if (f.t < r.release) continue
    if (r.nextRelease != null && f.t > r.nextRelease) break
    // Use the next release to interpolate the final interval only.
    const frame = f.t === r.nextRelease ? { ...f, cut: true, tick: false } : f
    // Each event has its own exported frame. Interior samples belong
    // to the same phase as the right endpoint, including the decision.
    const before = frame.t <= decision
    const players = before ? rows.playersThroughCall : afterPlayers
    const torsos = before ? rows.torsosThroughCall : afterTorsos
    const reaching = rows.forearm && frame.t <= until
    if (!players && !reaching && !rows.runnerArms) break
    for (const role of ['receiver', 'runner']) model[role].move(frame[role])
    for (const p of all) {
      p.travel = previous == null ? 0 : Math.max(p.prevA.distanceTo(p.a), p.prevB.distanceTo(p.b))
      // Sphere about the first endpoint covering this entire interval.
      p.reach = p.radius + p.a.distanceTo(p.b) + p.travel
    }
    if (rows.runnerArms) {
      if (frame.tick) rows.runnerArms.ticks++
      for (const a of pumping) for (const b of rising) check(rows.runnerArms, a, b, frame, previous)
    }
    if (reaching) {
      if (frame.tick) rows.forearm.ticks++
      for (const leg of legs) check(rows.forearm, arm, leg, frame, previous)
    }
    if (players) {
      if (frame.tick) {
        players.ticks++
        torsos.ticks++
      }
      for (const a of runner) for (const b of receiver) {
        check(players, a, b, frame, previous)
        if (a.name === 'Torso' && b.name === 'Torso') check(torsos, a, b, frame, previous)
      }
    }
    for (const p of all) {
      p.prevA.copy(p.a)
      p.prevB.copy(p.b)
    }
    previous = frame.t
  }
  // Classify by the bounce the ball actually took. A catch can hide
  // an arm passing through the leg well before the ball hits dirt.
  if (r.hop != null && rows.forearm) {
    const caught = r.control != null
    const { worst } = rows.forearm
    rows.forearmOnHop = {
      ...rows.forearm, hop: r.hop, caught,
      caughtWithOverlap: caught && !!worst, peakBeforeHop: worst?.t < r.hop,
    }
  }
  return rows
}

function report(files) {
  const totals = {}
  let races = 0
  for (const file of files) {
    const { seed, plays } = JSON.parse(readFileSync(file, 'utf8'))
    for (const play of plays) {
      if (!play.physicalFirst) continue
      const r = evidence(play)
      if (!r) throw Error('Missing physical evidence in ' + file + ' at play ' + play.index)
      const model = physicalModel(physicalAt(play, r.release))
      const rows = raceGaps(r, model)
      model.dispose()
      races++
      for (const [key, row] of Object.entries(rows)) {
        const total = totals[key] ??= {
          plays: 0, ticks: 0, overlapTicks: 0, playsOnTicks: 0, overlapPlays: 0, over5cm: 0, worst: [],
        }
        total.plays++
        total.ticks += row.ticks
        total.overlapTicks += row.overlapTicks
        if (row.overlapTicks) total.playsOnTicks++
        if (row.hop != null) {
          total.catches = (total.catches ?? 0) + Number(row.caught)
          total.catchesWithOverlap = (total.catchesWithOverlap ?? 0) + Number(row.caughtWithOverlap)
          total.peakBeforeHop = (total.peakBeforeHop ?? 0) + Number(row.peakBeforeHop)
        }
        if (!row.worst) continue
        const { t, depth, parts } = row.worst
        total.overlapPlays++
        if (depth > 0.05) total.over5cm++
        total.worst.push({
          game: seed, pitch: r.pitch + 1, parts, t: +t.toFixed(6), depthMm: +(depth * 1000).toFixed(3),
          ...(row.hop == null ? {} : { msFromHop: +((t - row.hop) * 1000).toFixed(3), caught: row.caught }),
        })
        total.worst.sort((a, b) => b.depthMm - a.depthMm)
        total.worst.length = Math.min(5, total.worst.length)
      }
    }
  }
  if (!races) throw Error('Pass whole-game JSON files exported with --physical-first-base')
  return { games: files.length, races, ...totals }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  console.log(JSON.stringify(report(process.argv.slice(2)), null, 2))
}
