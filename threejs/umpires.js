import { Vector3 as V } from 'three'
import { angle, clamp, ease, forward, joint, lerp, point, turn } from './motion.js'
import { HIP_HALF, legTarget } from './legs.js'
import { restMotion } from './locomotion.js'
import { profile } from './profiles.js'
import { ballAt, pitchEnd, poseAt } from './tracks.js'
import { between, gazeAt, partTurn } from './crew-look.js'
import { umpireBreakAt } from './umpire-break.js'
import { PLATE_ROOM_M, alongRoute, planUmpire } from './umpire-paths.js'

// Four-umpire crew in Three.js (player-visuals.md §12, #260, #465).
// All positions, movement and signals are pure functions of the play record
// and replay clock so forward and reverse seeks stay deterministic.
export const SIGNAL_DURATION = 1.5
export const COUNT_DURATION = 1.65
export const FAIR_NEAR_LINE_DEG = 4
export const UMPIRE_CALL_LAG = 0.15
// A runner tagged this long after he got to the base was safe already.
const LATE_TAG_S = 1
export const UMPIRE_ROLES = ['plate', 'first', 'second', 'third']
export const UMPIRE_TITLES = [
  'Plate umpire',
  'First-base umpire',
  'Second-base umpire',
  'Third-base umpire',
]

const SIGNAL_LABELS = {
  strike: 'Strike',
  foul: 'Foul',
  foulTip: 'Foul tip',
  fair: 'Fair',
  out: 'Out',
  safe: 'Safe',
  time: 'Time',
  infieldFly: 'Infield fly',
  homeRun: 'Home run',
}

const MOUND = new V(0, 18.44, 0)
const HOME = new V(0, 0, 0)

// Reserve non-roster IDs clear of both teams (0..127, 256..383) and coaches.
export function umpires() {
  return UMPIRE_ROLES.map((name, role) => ({
    id: 0x200 | role,
    fielding: false,
    umpire: true,
    umpireRole: role,
    umpireName: name,
  }))
}

function baseBags(base = 27.432) {
  const d = base / Math.SQRT2
  return [new V(0, 0, 0), new V(d, d, 0), new V(0, 2 * d, 0), new V(-d, d, 0), new V(0, 0, 0)]
}

function dist2D(a, b) {
  return Math.hypot(a.x - b.x, a.y - b.y)
}

function nearestUmpire(p, linesOnly = false) {
  const r = Math.hypot(p.x, p.y)
  if (r < 15 || p.y < 0) return 0
  if (p.x > 0.35 * r) return 1
  if (p.x < -0.35 * r) return 3
  return linesOnly ? 0 : 2
}

function nearestBase(p, bags) {
  let best = 1
  let bestDist = Infinity
  for (let b = 1; b <= 4; b++) {
    const d = dist2D(p, bags[b])
    if (d < bestDist) {
      bestDist = d
      best = b
    }
  }
  return { base: best, dist: bestDist }
}

function contactTime(play) {
  if (play.pitch?.contact != null) return play.pitch.contact
  if (play.pitch && play.pitch.contact == null) return null
  const ball = play.ball ?? []
  for (let i = 1; i < ball.length; i++) {
    if (ball[i][0] === ball[i - 1][0]) return ball[i][0]
  }
  return null
}

function trackReachesBase(track, bag, minTime = 0, radius = 0.55) {
  if (!track || track.length < 2) return null
  let left = false
  let prevPos = new V(...track[0][1])
  let prevT = track[0][0]
  if (dist2D(prevPos, bag) > 3.0) left = true
  for (let i = 1; i < track.length; i++) {
    const [t, xyz] = track[i]
    const pos = new V(...xyz)
    const d = dist2D(pos, bag)
    if (!left && d > 3.0) left = true
    if (left && t >= minTime && d <= radius) {
      const prevD = dist2D(prevPos, bag)
      if (prevD > radius && t > prevT) {
        const u = clamp((prevD - radius) / (prevD - d), 0, 1)
        return lerp(prevT, t, u)
      }
      return t
    }
    prevPos = pos
    prevT = t
  }
  return null
}

function runnerScored(actor, bags, minTime) {
  if (!actor?.track || actor.track.length < 2) return null
  let rounded = false
  const d = bags[1].x
  let prevPos = new V(...actor.track[0][1])
  let prevT = actor.track[0][0]
  for (let i = 1; i < actor.track.length; i++) {
    const [t, xyz] = actor.track[i]
    const pos = new V(...xyz)
    if (pos.y > d * 0.85) rounded = true
    if (rounded && t >= minTime) {
      const dist = dist2D(pos, bags[4])
      if (dist <= 0.55) {
        const prevD = dist2D(prevPos, bags[4])
        if (prevD > 0.55 && t > prevT) {
          const u = clamp((prevD - 0.55) / (prevD - dist), 0, 1)
          return lerp(prevT, t, u)
        }
        return t
      }
    }
    prevPos = pos
    prevT = t
  }
  return null
}

function fairNearLineSignal(play, events, contact, base) {
  const ball = play.ball
  if (!ball?.length || contact == null) return null
  const firstField = events.find((e) => !e.receive)
  if (firstField?.caughtInAir) return null

  const along = (p) => (Math.abs(p.x) + p.y) / Math.SQRT2
  const inside = (p) => (p.y - Math.abs(p.x)) / Math.SQRT2
  const end = Math.min(firstField?.at ?? ball.at(-1)[0], play.duration)

  let ground = false
  let decided = false
  let at = new V()
  let decidedAt = end
  let prev = ballAt(ball, contact)
  let slow = 0

  for (let tt = contact + 0.05; tt <= end + 1e-4 && !decided; tt += 0.02) {
    const t = Math.min(tt, end)
    const p = ballAt(ball, t)
    const landing = !ground && p.z < 0.12
    const passing = ground && along(prev) < base && along(p) >= base
    if (landing) ground = true
    if (ground) {
      slow = dist2D(p, prev) / 0.02 < 0.5 && p.z < 0.2 && t > contact + 0.3 ? slow + 0.02 : 0
    }
    prev = p
    at = p.clone().setZ(0)
    decidedAt = t
    if (firstField && t >= firstField.at - 1e-4) {
      decided = ground
      if (!ground) break
    } else if (landing && along(p) >= base) {
      decided = true
    } else if (passing || slow >= 0.1) {
      decided = true
    }
  }

  if (!decided && /\bhome run\b/i.test(play.summary ?? '')) {
    const last = ball.at(-1)
    at = new V(last[1][0], last[1][1], 0)
    decidedAt = last[0]
    decided = true
  }

  if (!decided) return null
  const insideDist = inside(at)
  const alongDist = along(at)
  const deg = (Math.atan2(insideDist, Math.max(alongDist, 1e-3)) * 180) / Math.PI
  if (insideDist < 0 || deg > FAIR_NEAR_LINE_DEG) return null

  const umpire = alongDist < base - 3.0 ? 0 : at.x >= 0 ? 1 : 3
  return {
    at: Math.min(decidedAt + UMPIRE_CALL_LAG, play.duration),
    duration: SIGNAL_DURATION,
    umpire,
    kind: 'fair',
    point: at,
    label: SIGNAL_LABELS.fair,
  }
}

function outsAddedFor(before, after, summary) {
  if (before && after) {
    return after.outs === 0 && (before.inning !== after.inning || before.top !== after.top || before.outs === 2)
      ? 3 - before.outs
      : Math.max(0, after.outs - before.outs)
  }
  return /\bout\b/i.test(summary) ? 1 : 0
}

function isOverFenceHomeRun(play) {
  if (play?.pitch?.homeRun === true || play?.pitch?.deadReason === 'HomeRun') return true
  const summary = play?.summary ?? ''
  return /\bhome run\b/i.test(summary) && !/inside-the-park/i.test(summary)
}

function isInfieldFlyRuling(play) {
  return Boolean(
    play?.pitch?.infieldFly ||
      play?.infieldFly ||
      play?.pitch?.call === 'InfieldFly' ||
      /\binfield fly\b/i.test(play?.summary ?? ''),
  )
}

// When a hit ball first comes down to the ground. Null when it never does.
function ballDownAt(play, contact) {
  const last = play.ball.at(-1)[0]
  for (let t = (contact ?? play.ball[0][0]) + 0.08; t <= last; t += 0.02) {
    if (ballAt(play.ball, t).z < 0.12) return t
  }
  return null
}

function isExplicitTimeRuling(play) {
  return Boolean(
    play?.pitch?.deadBall ||
      play?.pitch?.time ||
      play?.pitch?.call === 'Time' ||
      play?.pitch?.call === 'Timeout' ||
      play?.pitch?.deadReason === 'GroundRuleDouble' ||
      play?.pitch?.deadReason === 'OutOfPlay' ||
      /\b(?:ground-rule double|throw out of play)\b/i.test(play?.summary ?? ''),
  )
}

function catcherReceiveAt(play, events) {
  const received = events.find((e) => e.receive) ?? events.find((e) => ((e.actor?.id ?? 0) & 127) === 2 && e.caughtInAir)
  if (received) return received.at
  const caught = play.catches?.find((c) => ((c.id ?? 0) & 127) === 2 && (c.receive || c.caughtInAir))
  return caught ? caught.at : null
}

function hbpCallAt(play, duration) {
  const batter = play.actors?.find((a) => !a.fielding && a.id === play.batter)
  const depth = batter?.track?.[0]?.[1]?.[1]
  const ball = play.ball
  let hitAt = null
  if (ball?.length) {
    const knot = depth != null ? ball.find(([, p]) => p[1] <= depth) ?? ball.at(-1) : ball.at(-1)
    hitAt = knot?.[0] ?? null
  }
  const baseAt = hitAt ?? play.pitch?.decision ?? duration
  return Math.min(baseAt + 0.08, duration)
}

const signalCache = new WeakMap()

// Compute every umpire signal on the play directly from the sim's recorded events.
export function umpireSignals(play, events = [], base = 27.432) {
  if (!play) return []
  const key = [
    events.length,
    base,
    play.duration,
    play.summary,
    play.infieldFly,
    play.pitch?.call,
    play.pitch?.fair,
    play.pitch?.hitBatter,
    play.pitch?.contact,
    play.pitch?.infieldFly,
    play.pitch?.deadBall,
    play.pitch?.deadReason,
    play.pitch?.homeRun,
    play.pitch?.time,
    play.pitch?.before?.outs,
    play.pitch?.before?.strikes,
    play.pitch?.after?.outs,
    play.pivotSlide?.at,
  ].join('|')
  const cached = signalCache.get(play)
  if (cached && cached.key === key) return cached.signals

  const signals = computeSignals(play, events, base)
  signalCache.set(play, { key, signals })
  return signals
}

function computeSignals(play, events, base) {
  const pitch = play.pitch
  const summary = play.summary ?? ''
  const bags = baseBags(base)
  const duration = play.duration ?? 0
  const contact = contactTime(play)
  const signals = []

  const add = (sig) => {
    const duplicate = signals.some(
      (s) => s.umpire === sig.umpire && s.kind === sig.kind && Math.abs(s.at - sig.at) < 0.4,
    )
    if (!duplicate) signals.push(sig)
  }

  // Hit-by-pitch is an immediate dead ball: signal Time, never a strike or steal.
  if (pitch?.hitBatter || pitch?.call === 'HitByPitch') {
    add({
      at: hbpCallAt(play, duration),
      duration: SIGNAL_DURATION,
      umpire: 0,
      kind: 'time',
      point: HOME.clone(),
      label: SIGNAL_LABELS.time,
    })
    return signals.sort((a, b) => a.at - b.at)
  }

  // Explicit timeout / dead-ball stop without a live play.
  if (pitch?.call === 'Time' || pitch?.call === 'Timeout') {
    add({
      at: Math.min(0.08, duration),
      duration: SIGNAL_DURATION,
      umpire: 0,
      kind: 'time',
      point: HOME.clone(),
      label: SIGNAL_LABELS.time,
    })
    return signals.sort((a, b) => a.at - b.at)
  }

  // 1. Pickoffs: base umpire at the bag calls out or safe at the recorded touch/tag.
  if (pitch?.call === 'Pickoff') {
    const before = pitch.before?.bases ?? [null, null, null]
    const outsAdded = outsAddedFor(pitch.before, pitch.after, summary)
    const tag = events.flatMap((e) => e.tags ?? [])[0]
    const runnerId = play.dive?.runner ?? tag?.runner ?? before.find((id) => id != null)
    const startIdx = runnerId != null ? before.indexOf(runnerId) : -1
    const runner = play.actors?.find((a) => !a.fielding && a.id === runnerId)
    const pickBase =
      startIdx >= 0
        ? startIdx + 1
        : runner?.track?.length
          ? nearestBase(new V(...runner.track[0][1]), bags).base
          : 1
    const bag = bags[pickBase]
    const umpire = pickBase === 4 ? 0 : pickBase
    if (outsAdded > 0) {
      const at = Math.min(tag?.at ?? events[0]?.at ?? duration, duration)
      add({ at, duration: SIGNAL_DURATION, umpire, kind: 'out', point: bag.clone(), base: pickBase, label: 'Out' })
    } else if (events.length || play.dive) {
      const touchAt = play.dive?.touch ?? tag?.at ?? events[0]?.at ?? duration
      const at = Math.min(touchAt, duration)
      add({ at, duration: SIGNAL_DURATION, umpire, kind: 'safe', point: bag.clone(), base: pickBase, label: 'Safe' })
    }
    return signals.sort((a, b) => a.at - b.at)
  }

  const before = pitch?.before
  const after = pitch?.after
  const rawOutsAdded = outsAddedFor(before, after, summary)

  // Distinguish genuine foul tips from plain misses (never trigger foul tip on a whiff).
  const isFoulTipCall = Boolean(
    pitch &&
      !pitch.hitBatter &&
      (pitch.call === 'FoulTip' || (pitch.call === 'SwingingStrike' && pitch.contact != null)),
  )
  const foulTipReceive = isFoulTipCall ? catcherReceiveAt(play, events) : null
  const isCaughtFoulTip = isFoulTipCall && foulTipReceive != null

  // 2. Strike (called, swinging, or caught foul tip; balls have no signal, as in life).
  const isStrike = pitch
    ? pitch.call === 'CalledStrike' || pitch.call === 'SwingingStrike' || isCaughtFoulTip
    : /\bstrike/i.test(summary)
  const isFoul = pitch
    ? pitch.call === 'Foul' || (isFoulTipCall && !isCaughtFoulTip)
    : /\bfoul\b/i.test(summary) && !/\bout\b/i.test(summary)
  const isInPlay = pitch
    ? pitch.call === 'InPlay' || pitch.call === 'InfieldFly'
    : contact != null && !isFoul && !isStrike && !/\b(?:ball|walk)\b/i.test(summary)
  const homeRun = isInPlay && pitch?.fair !== false && isOverFenceHomeRun(play)
  const firstField = events.find((e) => !e.receive)

  if (isStrike) {
    const receive = foulTipReceive ?? events.find((e) => e.receive)?.at ?? pitchEnd(play, events)
    let callBase = receive
    if (callBase == null && play.ball?.length) {
      const crossing = play.ball.find(([, p]) => p[1] <= -0.35)
      callBase = crossing ? crossing[0] : play.ball.at(-1)[0]
    }
    callBase ??= pitch?.swing?.[1] ?? pitch?.decision ?? 0.45
    const strikeThree = Boolean(
      (before?.strikes === 2 && rawOutsAdded > 0) ||
        /\bstrikeout\b/i.test(summary),
    )
    const called = pitch?.call === 'CalledStrike'
    if (isCaughtFoulTip) {
      const tipAt = Math.min(foulTipReceive + 0.04, Math.max(0, duration - 0.14))
      const strikeAt = Math.min(tipAt + 0.42, Math.max(tipAt + 0.08, duration - 0.05), duration)
      add({
        at: tipAt,
        duration: 0.45,
        umpire: 0,
        kind: 'foulTip',
        point: MOUND.clone(),
        label: SIGNAL_LABELS.foulTip,
      })
      add({
        at: strikeAt,
        duration: SIGNAL_DURATION,
        umpire: 0,
        kind: 'strike',
        point: MOUND.clone(),
        strikeThree,
        called: false,
        foulTip: true,
        label: strikeThree ? 'Strike three' : 'Strike',
      })
    } else {
      const lag = called ? 0.06 : 0.04
      const at = Math.min(callBase + lag, Math.max(callBase, duration - 0.05))
      add({
        at,
        duration: SIGNAL_DURATION,
        umpire: 0,
        kind: 'strike',
        point: MOUND.clone(),
        strikeThree,
        called,
        label: strikeThree ? 'Strike three' : 'Strike',
      })
    }
  } else if (isFoul && (contact != null || isFoulTipCall) && play.ball?.length) {
    // 3. Uncaught foul ball (including an uncaught foul tip): called when the ball comes down or leaves the field.
    const lastBall = play.ball.at(-1)[0]
    const landAt = ballDownAt(play, contact) ?? play.catches?.[0]?.at ?? lastBall
    const pos = ballAt(play.ball, Math.min(landAt, lastBall)).setZ(0)
    add({
      at: Math.min(landAt + UMPIRE_CALL_LAG, duration),
      // He keeps his arms up while everyone eases to a stop (7855/3).
      duration: Math.max(SIGNAL_DURATION, duration - landAt),
      umpire: nearestUmpire(pos, true),
      kind: 'foul',
      point: pos,
      label: 'Foul',
    })
    return signals.sort((a, b) => a.at - b.at)
  } else if (isInPlay && pitch?.fair !== false) {
    // 4. Fair ball near the foul line (OBR Fair Ball within 4° of the line).
    const fairSig = fairNearLineSignal(play, events, contact, base)
    if (fairSig) add(fairSig)

    // 4a. Over-the-fence home run signal once the ball leaves the yard (never inside-the-park).
    if (homeRun && play.ball?.length) {
      const last = play.ball.at(-1)
      const hrPoint = new V(last[1][0], last[1][1], 0)
      const hrUmpire = nearestUmpire(hrPoint, false)
      const fairDelay = fairSig && fairSig.umpire === hrUmpire ? fairSig.at + 0.5 : 0
      const hrAt = Math.min(Math.max(last[0] + UMPIRE_CALL_LAG, fairDelay), duration)
      add({
        at: hrAt,
        duration: SIGNAL_DURATION,
        umpire: hrUmpire,
        kind: 'homeRun',
        point: hrPoint,
        label: SIGNAL_LABELS.homeRun,
      })
    } else if (isInfieldFlyRuling(play)) {
      // 4b. Infield fly ruling: only when the game makes one. The game records
      // the time of the call. The top of the flight stands in for it on a play
      // that has the ruling but no time.
      const ballEnd = firstField?.at ?? play.ball?.at(-1)?.[0] ?? duration
      let apexAt = Math.min((contact ?? 0) + 0.45, ballEnd)
      let apexZ = -Infinity
      if (play.ball?.length) {
        for (const [bt, bp] of play.ball) {
          if (bt < (contact ?? 0)) continue
          if (bt > ballEnd) break
          if (bp[2] > apexZ) {
            apexZ = bp[2]
            apexAt = bt
          }
        }
      }
      const called = pitch?.infieldFly
      const flyAt = typeof called === 'number'
        ? called
        : firstField
        ? Math.min(Math.max(apexAt, (contact ?? 0) + 0.2), Math.max(0, firstField.at - 0.12))
        : Math.min(Math.max(apexAt, (contact ?? 0) + 0.2), duration)
      const flyPos = firstField
        ? firstField.point.clone().setZ(0)
        : play.ball?.length
          ? ballAt(play.ball, Math.min(flyAt, play.ball.at(-1)[0])).setZ(0)
          : MOUND.clone()
      add({
        at: Math.min(flyAt, duration),
        duration: SIGNAL_DURATION,
        umpire: nearestUmpire(flyPos, false),
        kind: 'infieldFly',
        point: flyPos,
        label: SIGNAL_LABELS.infieldFly,
      })
    }
  }

  // 5. Outs and close safe calls on balls in play and steals.
  const beforeBases = before?.bases ?? [null, null, null]
  const afterBases = after?.bases ?? [null, null, null]
  const afterSet = new Set(afterBases.filter((id) => id != null))
  const battingSide = before ? (before.top ? 0 : 1) : 0
  const runsScored = before && after ? Math.max(0, after.score[battingSide] - before.score[battingSide]) : 0
  const strikeoutOut = isStrike && rawOutsAdded > 0 && (before?.strikes === 2 || /\bstrikeout\b/i.test(summary)) ? 1 : 0
  const fieldingOuts = Math.max(0, rawOutsAdded - strikeoutOut)

  const retiredRunners = new Set()
  const safeCalled = new Set() // `${runnerId}:${base}`
  let outsRecorded = 0
  const runners = (play.actors ?? []).filter((a) => !a.fielding)
  const runnerById = new Map(runners.map((a) => [a.id, a]))

  // 5a. Caught fly / popup / line drive / caught foul fly.
  if (firstField?.caughtInAir && (isInPlay || (!pitch && /\b(?:fly|pop|line) out|sacrifice fly\b/i.test(summary)))) {
    const pos = firstField.point.clone().setZ(0)
    add({
      at: Math.min(firstField.at + 0.08, duration),
      duration: SIGNAL_DURATION,
      umpire: nearestUmpire(pos, false),
      kind: 'out',
      point: pos,
      label: 'Out',
    })
    if (play.batter != null) retiredRunners.add(play.batter)
    outsRecorded++
  } else if (isInPlay && isInfieldFlyRuling(play) && fieldingOuts > 0 && play.ball?.length) {
    // The batter is out on an infield fly that nobody catches (OBR 5.09(a)(5)).
    const downAt = ballDownAt(play, contact) ?? firstField?.at ?? play.ball.at(-1)[0]
    const pos = ballAt(play.ball, downAt).setZ(0)
    add({
      at: Math.min(downAt + UMPIRE_CALL_LAG, duration),
      duration: SIGNAL_DURATION,
      umpire: nearestUmpire(pos, false),
      kind: 'out',
      point: pos,
      label: 'Out',
    })
    if (play.batter != null) retiredRunners.add(play.batter)
    outsRecorded++
  }

  // Precompute which runners reached home plate (and when).
  const homeCrossings = new Map()
  for (const r of runners) {
    const at = runnerScored(r, bags, contact ?? 0)
    if (at != null) homeCrossings.set(r.id, at)
  }

  // 5b. Tag contests (steals, tags at bases, plays at home).
  for (const ev of events) {
    if (ev.receive) continue
    for (const tag of ev.tags ?? []) {
      const r = runnerById.get(tag.runner)
      const pos = r?.track?.length ? poseAt(r.track, tag.at).position : ev.point
      const { base: b } = nearestBase(pos, bags)
      const bag = bags[b]
      const umpire = b === 4 ? 0 : b
      const seen = b === 4 ? 0 : UMPIRE_CALL_LAG
      const endedOnBase = afterSet.has(tag.runner)
      const homeAt = homeCrossings.get(tag.runner)
      let isOut = false
      if (pitch?.after) {
        if (endedOnBase || fieldingOuts <= 0) {
          isOut = false
        } else if (b === 4) {
          // At home plate: if runner reached home clearly before the tag and a run scored, safe.
          isOut = !(homeAt != null && homeAt < tag.at - 0.01 && runsScored > 0)
        } else {
          // Away from home: if runner never scored and isn't on base after, he was tagged out.
          isOut = !(homeAt != null && homeAt > tag.at + 0.5 && runsScored > 0)
        }
      } else {
        isOut = /\b(?:out|caught stealing)\b/i.test(summary)
      }

      if (isOut && outsRecorded < Math.max(fieldingOuts, 1)) {
        add({
          at: Math.min(tag.at + seen, duration),
          duration: SIGNAL_DURATION,
          umpire,
          kind: 'out',
          point: bag.clone(),
          base: b,
          label: 'Out',
        })
        retiredRunners.add(tag.runner)
        outsRecorded++
      } else {
        const touchAt =
          b === 4
            ? homeAt ?? tag.at
            : (r ? trackReachesBase(r.track, bag, contact ?? 0) : null) ?? tag.at
        // With the ball there he waits for the tag before he calls it (#243).
        const madeAt = b < 4 && tag.at - touchAt < LATE_TAG_S ? Math.max(touchAt, tag.at) : touchAt
        add({
          at: Math.min(madeAt + seen, duration),
          duration: SIGNAL_DURATION,
          umpire,
          kind: 'safe',
          point: bag.clone(),
          base: b,
          label: 'Safe',
        })
        safeCalled.add(`${tag.runner}:${b}`)
      }
    }
  }

  // 5c. Force outs and base-touch outs (including double-play pivot slides and groundouts).
  const baseTouches = []
  if (play.pivotSlide) {
    baseTouches.push({ at: play.pivotSlide.at, base: 2, runnerHint: play.pivotSlide.runner })
  }
  for (const ev of events) {
    if (ev.receive) continue
    // Making room beside a runner clears the bag marker for the pose.
    // It cannot undo the recorded force used by the umpire and crowd.
    const recorded = ev.base == null && ev.actor?.beside && fieldingOuts > 0
      ? play.source?.catches?.find(c => c.id === ev.actor.id && c.at === ev.at) : null
    const bag = ev.base ?? recorded?.base
    if (bag >= 1 && bag <= 4) baseTouches.push({ at: ev.at, base: bag })
    for (const touch of ev.touches ?? []) {
      if (touch.base >= 1 && touch.base <= 4) baseTouches.push({ at: touch.at, base: touch.base })
    }
  }
  baseTouches.sort((a, b) => a.at - b.at)

  for (const touch of baseTouches) {
    if (pitch?.after && outsRecorded >= fieldingOuts) break
    const b = touch.base
    const bag = bags[b]
    const umpire = b === 4 ? 0 : b

    // Find a runner who could have been forced/retired on this base touch.
    const candidate = runners.find((r) => {
      if (retiredRunners.has(r.id)) return false
      if (touch.runnerHint != null && r.id === touch.runnerHint) return true
      if (pitch?.after) {
        if (afterSet.has(r.id)) return false
        if (homeCrossings.has(r.id) && runsScored > 0 && b !== 4) return false
      } else {
        if (b === 1 && r.id === play.batter && /\bground out\b/i.test(summary)) return true
        return false
      }
      const isBatter = r.id === play.batter
      const startBase = isBatter ? 0 : beforeBases.indexOf(r.id) + 1
      if (startBase < 0) return false
      // A batter is always forced to 1st; a base runner is forced to b if every prior base was occupied.
      const forcedToB =
        (isBatter && b === 1) ||
        (!isBatter &&
          startBase === b - 1 &&
          (startBase === 1 || (startBase === 2 && beforeBases[0] != null) || (startBase === 3 && beforeBases[0] != null && beforeBases[1] != null)))
      if (forcedToB) return true
      // Unforced base touch (appeal / double-up returning to startBase, or rare unforced touch):
      const lastT = r.track?.at(-1)?.[0] ?? -Infinity
      const nearEnd = touch.at >= lastT - 0.12 && touch.at <= lastT + 0.15
      const posAtTouch = r.track?.length ? poseAt(r.track, touch.at).position : null
      const closeToBag = posAtTouch ? dist2D(posAtTouch, bag) < 12 : false
      return (startBase === b - 1 && (nearEnd || closeToBag)) || (startBase === b && (nearEnd || closeToBag))
    })

    if (candidate) {
      add({
        at: Math.min(touch.at, duration),
        duration: SIGNAL_DURATION,
        umpire,
        kind: 'out',
        point: bag.clone(),
        base: b,
        label: 'Out',
      })
      retiredRunners.add(candidate.id)
      outsRecorded++
    }
  }

  // 5d. Safe calls on close plays at 1B, 2B, 3B, and Home (including safe at home at exact touch).
  const fieldEvents = events.filter((e) => !e.receive)
  if (fieldEvents.length) {
    for (const r of runners) {
      if (retiredRunners.has(r.id)) continue
      const isBatter = r.id === play.batter
      if (isBatter && !isInPlay) continue
      const startBase = isBatter ? 0 : beforeBases.indexOf(r.id) + 1

      for (let b = 1; b <= 4; b++) {
        if (b === startBase) continue
        if (safeCalled.has(`${r.id}:${b}`)) continue
        const bag = bags[b]
        const touchAt =
          b === 4
            ? homeCrossings.get(r.id) ?? null
            : trackReachesBase(r.track, bag, contact ?? 0)
        if (touchAt == null) continue

        // Require an actual defensive play at this bag around the runner's arrival.
        const playHere = fieldEvents.some((ev, idx) => {
          // A routine ground-ball pickup near a bag is not a play on the runner
          // unless a throw is received there, the fielder touches the bag, or a tag happens.
          const isThrowOrBagPlay =
            idx > 0 ||
            ev.base === b ||
            (ev.touches ?? []).some((t) => t.base === b) ||
            (ev.tags ?? []).some((t) => t.runner === r.id)
          if (!isThrowOrBagPlay) return false
          const nearBag = ev.base === b || dist2D(ev.point, bag) < 3.5
          return nearBag && Math.abs(ev.at - touchAt) <= 1.5
        })
        if (!playHere) continue

        const umpire = b === 4 ? 0 : b
        const outHere = signals.some(
          (s) => s.umpire === umpire && s.kind === 'out' && Math.abs(s.at - touchAt) < 0.8,
        )
        if (outHere) continue

        // Start home-plate safe calls on the exact instant the runner touches home;
        // first-base safe calls use a tiny reaction beat so the foot touch reads cleanly.
        const delay = b === 1 ? 0.06 : 0
        add({
          at: Math.min(touchAt + delay, duration),
          duration: SIGNAL_DURATION,
          umpire,
          kind: 'safe',
          point: bag.clone(),
          base: b,
          label: 'Safe',
        })
        safeCalled.add(`${r.id}:${b}`)
      }
    }
  }

  // 5e. Dead-ball Time call on explicit non-home-run dead balls (ground-rule double, throw out of play).
  if (isInPlay && !homeRun && isExplicitTimeRuling(play)) {
    const last = play.ball?.at(-1)
    const deadPoint = last ? new V(last[1][0], last[1][1], 0) : HOME.clone()
    const isGroundRule =
      pitch?.deadReason === 'GroundRuleDouble' || /\bground-rule double\b/i.test(summary)
    const deadUmpire = isGroundRule ? nearestUmpire(deadPoint, false) : 0
    const prevAt = signals
      .filter((s) => s.umpire === deadUmpire)
      .reduce((max, s) => Math.max(max, s.at), -Infinity)
    const baseAt = last ? last[0] + UMPIRE_CALL_LAG : duration
    const timeAt = Math.min(
      Number.isFinite(prevAt) ? Math.max(baseAt, prevAt + 0.45) : baseAt,
      duration,
    )
    add({
      at: timeAt,
      duration: SIGNAL_DURATION,
      umpire: deadUmpire,
      kind: 'time',
      point: deadPoint,
      label: SIGNAL_LABELS.time,
    })
  }

  return signals.sort((a, b) => a.at - b.at)
}

// Every call an umpire still has up at `t`, the newest last.
function callsUp(signals, role, t) {
  return signals
    .filter((s) => s.umpire === role && s.at <= t && t - s.at < s.duration)
    .map((s) => ({ ...s, elapsed: t - s.at }))
}

export function activeSignal(signals, role, t) {
  return callsUp(signals, role, t).at(-1) ?? null
}

const COUNT_PITCH_CALLS = new Set(['Ball', 'CalledStrike', 'SwingingStrike', 'FoulTip', 'Foul'])
const COUNT_EXCLUDED_SIGNALS = new Set(['out', 'safe', 'time', 'fair', 'homeRun', 'infieldFly'])
const COUNT_SPLAY = [
  [],
  [0],
  [0.16, -0.14],
  [0.2, 0, -0.2],
]
const CURLED_SPLAY = [0, -0.06, 0.06, 0.16, 0.28]

// Per-digit targets [thumb, index, middle, ring, pinky] for holding up `count` (0..3) fingers.
// The thumb stays folded across the palm so it never reads as an extra finger.
function countFingers(count) {
  const splay = COUNT_SPLAY[count] ?? []
  return [
    { open: 0, fist: 1, splay: 0 },
    ...[1, 2, 3, 4].map((i) =>
      i <= count
        ? { open: 1, fist: 0, splay: splay[i - 1] ?? 0 }
        : { open: 0, fist: 1, splay: CURLED_SPLAY[i] },
    ),
  ]
}

// Plate umpire count indication after a ball, non-strikeout strike, or foul that leaves a live count.
// Kept separate from umpireSignals() so ruling-call consumers (sound, scoreboard, captions) stay unchanged.
export function countSignal(play, events = [], signals = null) {
  const pitch = play?.pitch
  const before = pitch?.before
  const after = pitch?.after
  if (!before || !after || !COUNT_PITCH_CALLS.has(pitch.call)) return null
  if (after.inning !== before.inning || after.top !== before.top || after.outs !== before.outs) return null
  const { balls, strikes } = after
  if (
    !Number.isInteger(balls) ||
    !Number.isInteger(strikes) ||
    balls < 0 ||
    balls > 3 ||
    strikes < 0 ||
    strikes > 2 ||
    (balls === 0 && strikes === 0)
  ) {
    return null
  }
  if (pitch.hitBatter || pitch.loose != null || pitch.deadBall) return null
  if (events.some((e) => !e.receive)) return null
  const sigs = signals ?? umpireSignals(play, events)
  if (sigs.some((s) => COUNT_EXCLUDED_SIGNALS.has(s.kind) || (s.kind === 'strike' && s.strikeThree))) {
    return null
  }

  let at
  const strikeSig = sigs.find((s) => s.umpire === 0 && s.kind === 'strike')
  const foulSig = sigs.find((s) => s.kind === 'foul')
  if (strikeSig) {
    at = strikeSig.at + 0.65
  } else if (foulSig) {
    at = foulSig.at + 1.15
  } else {
    const receive = events.find((e) => e.receive)?.at ?? pitchEnd(play, events) ?? pitch.decision ?? 0.45
    at = receive + 0.45
  }

  const remaining = (play.duration ?? 0) - at
  if (remaining < 0.6) return null
  return {
    at,
    duration: Math.min(COUNT_DURATION, remaining),
    umpire: 0,
    kind: 'count',
    balls,
    strikes,
    point: MOUND.clone(),
    label: `Count ${balls}-${strikes}`,
  }
}

// How far his arms have come up into a call, and later down again.
function callWeight({ kind, elapsed, duration }) {
  const [up, down] = kind === 'foulTip' ? [0.08, 0.12] : kind === 'count' ? [0.24, 0.3] : [0.14, 0.32]
  return ease(elapsed, 0, up) * (1 - ease(elapsed, duration - down, duration))
}

export function activeCall(signals, t) {
  let latest = null
  for (const s of signals) {
    if (s.at <= t && t - s.at < s.duration) {
      if (!latest || s.at >= latest.at) latest = s
    }
  }
  return latest
}

// A spot beside first or third: `out` metres past the bag toward the
// outfield (toward home when negative), `fair` metres into fair ground.
function beside(bag, out, fair) {
  const side = Math.sign(bag.x)
  return new V(bag.x + (side * (out - fair)) / Math.SQRT2, bag.y + (out + fair) / Math.SQRT2, 0)
}

const CALL_M = 4.6 // fifteen feet

// Where the first-base umpire likes to be for a throw: square to its path,
// fifteen feet from the bag and in fair ground, or foul when a fielder
// needs that ground (Baseball Canada, two-umpire manual, 2M-2 and 2M-3).
function firstBaseSpots(bag, thrower) {
  const spots = []
  if (thrower) {
    const path = bag.clone().sub(thrower).setZ(0).normalize()
    const square = new V(-path.y, path.x, 0)
    if (square.y < 0) square.negate()
    const out = (square.x + square.y) / Math.SQRT2
    const fair = (square.y - square.x) / Math.SQRT2
    const lean = clamp(Math.atan2(fair, out), 0.25, 2.2)
    for (const turn of [0, 0.3, -0.3, 0.6, -0.6, 0.9]) {
      const a = lean + turn
      if (a > 0.2 && a < 2.4) spots.push(beside(bag, CALL_M * Math.cos(a), CALL_M * Math.sin(a)))
    }
  }
  // Inside the diamond, off the runner's turn, or back in foul ground.
  spots.push(beside(bag, -3, 4), beside(bag, 1.5, 5.5), beside(bag, 5, 2.5), beside(bag, 3.5, -2.6), beside(bag, 6, -2))
  return spots
}

// The third-base umpire moves toward the coach's box on a steal or an
// infield grounder (OHSAA four-umpire mechanics, U3), which squares him to a
// slide from second. Then inside the diamond, then up the line in foul ground.
function thirdBaseSpots(bag, play) {
  const inside = [beside(bag, -3.4, 3), beside(bag, -4.5, 3.5)]
  const upLine = [beside(bag, 3.5, -2), beside(bag, 5, -1.5), beside(bag, 5.5, -3)]
  return play
    ? [beside(bag, -3.8, -1.2), ...inside, ...upLine]
    : [...upLine, ...inside]
}

// The second-base umpire stays on his own side of the bag, as far off it.
function secondBaseSpots(bag, start) {
  const deep = start.y > bag.y
  const side = Math.sign(start.x) || 1
  const spots = []
  for (const r of [CALL_M, 6, 7.4])
    for (const a of [0.55, 0.9, -0.55, 0.2, -0.9])
      spots.push(new V(bag.x + side * r * Math.sin(a), bag.y + (deep ? 1 : -1) * r * Math.cos(a), 0))
  return spots
}

// Where an umpire starts, where he would like to be, and by when.
function umpirePlan(role, play, events, signals, base) {
  const bags = baseBags(base)
  const contact = contactTime(play)
  const mySignal = signals.find((s) => s.umpire === role) ?? null
  const start = umpireStart(role, play, base)
  const isInPlay = play?.pitch ? play.pitch.call === 'InPlay' : contact != null
  const lineCall = mySignal && (mySignal.kind === 'fair' || mySignal.kind === 'foul')
  const baseCall = mySignal && (mySignal.kind === 'out' || mySignal.kind === 'safe') ? mySignal.base : null
  const begin = contact != null ? contact + 0.15 : 0.1
  let from = begin
  let by = from + 1
  let spots = [start]

  if (role === 0) {
    if (baseCall === 4) {
      // Clear into the 3B-line extended wedge for a clean angle at home plate.
      spots = [new V(-1.65, -1.7, 0)]
      by = Math.max(begin + 0.5, mySignal.at - 0.22)
      from = Math.max(contact ?? 0.1, by - 1.1)
    } else if (lineCall) {
      const side = Math.sign(mySignal.point.x) || 1
      spots = [new V(side * 1.1, -0.95, 0)]
      by = Math.max(begin + 0.45, mySignal.at - 0.12)
      from = Math.max(contact ?? 0.1, by - 0.85)
    } else if (isInPlay) {
      // Step out from behind the catcher toward the 3B side to track the ball.
      spots = [new V(-1.05, -1.45, 0)]
      from = (contact ?? 0.2) + 0.2
      by = from + 0.9
    }
    // Or farther off the plate, never on the far side: scoring runners run through there.
    if (spots[0] !== start) spots.push(new V(-2.6, -2.6, 0), new V(-3.4, -1.7, 0), new V(-1.6, -3.6, 0))
    // He starts right behind the catcher and hitter, and leaves them the
    // plate. The ball comes to them, so he is not asked to dodge it.
    const needs = (who, t) => {
      if (!who || who === play.ball) return 0
      const near = who.id === play.batter || (who.fielding && (who.id & 127) === 2)
      return near && t < (contact ?? 0) + 1 ? 0 : PLATE_ROOM_M
    }
    return { start, spots, from, by, contact, needs }
  }

  // The throw or the man that brings a play to his base. A ball picked up
  // or hit there is only a play at second, where he may be in its way.
  const bag = bags[role]
  const arrives = events.findIndex((e, i) =>
    !e.receive && (i > 0 || role === 2) && (e.base === role || dist2D(e.point, bag) < 3.5))
  if (lineCall && role !== 2) {
    // Step squarely onto the foul line to judge fair or foul.
    spots = [beside(bag, 3.46, 0), beside(bag, 5, 0), beside(bag, 5, -1.5), start]
    by = Math.max(begin + 0.4, mySignal.at - 0.12)
  } else if (baseCall === role || arrives >= 0) {
    const thrower = arrives > 0 ? events[arrives - 1].point : null
    spots = role === 1 ? firstBaseSpots(bag, thrower)
      : role === 2 ? secondBaseSpots(bag, start)
        : thirdBaseSpots(bag, true)
    by = Math.max(begin + 0.55, (baseCall === role ? mySignal.at : events[arrives]?.at ?? begin + 1.3) - 0.2)
    from = Math.max(contact ?? 0.05, by - 1.3)
  } else if (role === 2) {
    if (mySignal?.kind === 'out') {
      // Drift toward an outfield fly catch while staying well clear of the fielder.
      const toCatch = mySignal.point.clone().sub(start).setZ(0)
      const len = toCatch.length()
      if (len > 7) spots = [start.clone().addScaledVector(toCatch.normalize(), Math.min(4.2, len - 6)), start]
      by = Math.max(begin + 0.6, mySignal.at - 0.2)
      from = Math.max(contact ?? 0.2, by - 1.2)
    }
  } else if (isInPlay) {
    // Watch the runners touch his bag from out of their way.
    spots = role === 1 ? firstBaseSpots(bag, null) : thirdBaseSpots(bag, false)
    from = (contact ?? 0.2) + 0.25
    by = from + 1.4
  }
  return { start, spots, from, by, contact }
}

// Pre-pitch starting positions (4-umpire mechanics, player-visuals.md §12).
function umpireStart(role, play, base) {
  const d = base / Math.SQRT2
  if (role === 0) {
    const catcher = play?.actors?.find((a) => a.fielding && (a.id & 127) === 2)
    const batter = play?.actors?.find((a) => !a.fielding && a.id === play?.batter)
    const cPos = catcher?.track?.[0]?.[1] ?? [0, -1.2, 0]
    const bX = batter?.track?.[0]?.[1]?.[0] ?? -0.8
    const slot = bX > 0.05 ? 0.25 : bX < -0.05 ? -0.25 : 0
    return new V(cPos[0] + slot, cPos[1] - 1.15, 0)
  }
  if (role !== 2) return beside(new V(role === 1 ? d : -d, d, 0), 3.5, -0.8)
  // Standard 4-umpire mechanics: deep behind 2B with bases empty, inside the
  // infield grass working area (~3.5 m inside the baseline, ~10 m from 2B)
  // with runners on 1st or 2nd, staying clear of leads and the CF pitch lens.
  const [on1, on2] = play?.pitch?.before?.bases ?? []
  if (on1 != null) return new V(4.8, 29.0, 0)
  if (on2 != null) return new V(-4.8, 29.0, 0)
  return new V(-2.5, 2 * d + 5.5, 0)
}

const routes = new WeakMap()
const NONE = []

// An umpire's pre-pitch position and his route once the play develops.
export function umpireSpot(role, play, t, events = NONE, signals = NONE, base = 27.432) {
  let byRole = play && routes.get(play)
  if (play && !byRole) routes.set(play, (byRole = []))
  let route = byRole?.[role]
  if (!route || route.events !== events || route.signals !== signals || route.base !== base) {
    const plan = umpirePlan(role, play, events, signals, base)
    const waits = role === 0 && plan.spots[0] === plan.start
    const legs = play && !waits ? planUmpire(play, plan, baseBags(base), base) : []
    // When the runner dives back safely the ball goes back to the mound.
    // Walk out of the call position while the first baseman throws it.
    if (role === 1 && play?.reset && play.toss && legs.length) {
      const depart = Math.max(legs.at(-1).arrive, play.toss.from + 0.45)
      const arrive = play.duration - 0.15
      if (arrive - depart > 1) legs.push({ depart, arrive, to: plan.start })
    }
    route = { events, signals, base, start: plan.start, legs }
    if (byRole) byRole[role] = route
  }
  const { start, legs } = route
  const { position, velocity, distance } = alongRoute(start, legs, t)
  return { position, velocity, distance, moving: velocity.length() > 0.12, target: legs.at(-1)?.to ?? start }
}

// Compute a full anatomical pose for one of the four umpires at replay time `t`.
// Past the end of the play, `breakPlan` (umpire-break.js) carries him through the change of sides.
export function umpirePose(play, actor, t, events = [], base = 27.432, timing = null, breakPlan = null) {
  const role = actor.umpireRole ?? (actor.id & 3)
  const isPlate = role === 0
  const { stature, build } = profile(actor)
  const signals = umpireSignals(play, events, base)
  const count = isPlate ? countSignal(play, events, signals) : null
  const poseSignals = count
    ? [
        ...signals.map((s) =>
          s.umpire === 0 && s.at < count.at
            ? { ...s, duration: Math.min(s.duration, Math.max(0.1, count.at + 0.3 - s.at)) }
            : s,
        ),
        count,
      ]
    : signals
  // A second call soon after the first, such as fair and then out at first,
  // starts from the pose of the first: his arms do not drop in between.
  const calls = callsUp(poseSignals, role, t).map((call) => ({
    ...call,
    weight: callWeight(call),
    // Two-phase progress: wind-up (0) into decisive extension (1).
    go: ease(call.elapsed, 0.1, 0.3),
  }))
  // What is left of each call under the newer ones.
  for (const [i, call] of calls.entries())
    call.shown = calls.slice(i + 1).reduce((w, newer) => w * (1 - newer.weight), call.weight)
  const showing = (kind, amount) => calls.reduce((sum, c) => sum + (c.kind === kind ? c.shown * amount(c) : 0), 0)
  const sig = callsUp(signals, role, t).at(-1) ?? null
  let spotInfo = umpireSpot(role, play, t, events, signals, base)
  const defaultLook = isPlate ? MOUND : HOME

  const contact = timing?.contact ?? contactTime(play)
  const ballExists = play?.ball?.length > 0 && t >= play.ball[0][0]
  const readyLook = isPlate ? new V(0, 18.44, 1.7) : new V(0, 0.3, 0.9)
  const ballPos = ballExists
    ? ballAt(play.ball, Math.min(t, play.ball.at(-1)[0]))
    : readyLook.clone()
  let watched = null
  if (breakPlan && t > play.duration) {
    // He turns away from where the ball ended up, once his last steps are done.
    const plan = breakPlan[role]
    const end = plan.out.from
    watched = umpireBreakAt(plan, t - play.duration, angle(ballPos.clone().sub(end)))
    if (t - play.duration >= plan.done) spotInfo = watched
    ballPos.lerp(readyLook, watched.settled)
  }
  const spot = spotInfo.position
  const speed = spotInfo.velocity.length()
  const turning = watched?.turning ?? 0
  const moveWeight = Math.max(ease(speed, 0.08, 0.85), 0.4 * turning)
  const rest = restMotion(actor.id, t)
  const easy = (watched?.ease ?? 0) * (1 - moveWeight)

  // Pitch set crouch: umpires go down with hands on knees as the pitch is thrown,
  // then rise once the ball is hit, caught, or a signal begins.
  const pickoff = play?.pitch?.call === 'Pickoff'
  const firstReceive = events.find((e) => e.receive)?.at ?? pitchEnd(play, events)
  // He stays down a moment longer, and looks, when the pitch gets away from the catcher.
  const away = !contact && play?.pitch?.loose != null
  const setEnd = (contact ?? firstReceive ?? 0.55) + (away ? 0.2 : 0)
  const rawSet = pickoff ? 0 : ease(t, -0.38, -0.06) * (1 - ease(t, setEnd + 0.02, setEnd + (away ? 0.6 : 0.28)))
  const setWeight = calls.reduce((w, c) => w * (1 - c.weight), rawSet) * (1 - moveWeight)

  // Determine where the umpire faces:
  // - Pre-pitch: plate umpire faces the mound; base umpires face home plate.
  // - Ball in play: turn smoothly to watch the ball.
  // - Calling a signal: face the call spot (except strike / foul tip, which face the mound).
  // - Pickoff: the ball is in play from the moment the pitcher throws it.
  const live = Math.max(contact ?? 0, play?.ball?.[0]?.[0] ?? 0)
  const watchWeight = ease(t, live + 0.04, live + 0.32)
  const defaultHeading = angle(defaultLook.clone().sub(spot))
  // A ball hit over his head must not spin him round in one frame.
  const headingAt = (at) => isPlate || !ballExists
    ? angle((at === t || !ballExists ? ballPos : ballAt(play.ball, Math.min(at, play.ball.at(-1)[0]))).clone().sub(spot))
    : gazeAt(play, at, spot, readyLook).heading
  const ballHeading = headingAt(t)
  let targetHeading = watched?.settled > 0 ? watched.heading : turn(defaultHeading, ballHeading, watchWeight)

  // He comes back to the ball as his arms come down, not in one instant.
  const plateFacesMound = isPlate && (sig?.kind === 'strike' || sig?.kind === 'foulTip' || calls.at(-1)?.kind === 'count')
  for (const { kind, point: spotCalled, elapsed, duration } of calls) {
    const release = 1 - ease(elapsed, duration - 0.55, duration)
    if (isPlate && (kind === 'strike' || kind === 'foulTip' || kind === 'count')) {
      targetHeading = turn(targetHeading, defaultHeading, ease(elapsed, 0, kind === 'count' ? 0.35 : 0.12) * release)
      continue
    }
    const toCall = spotCalled.clone().sub(spot).setZ(0)
    if (toCall.lengthSq() > 0.01) {
      const called = angle(toCall)
      // He turns back to where the ball will be once his arms are down. A ball
      // that passes behind him on the way must not spin him round.
      const next = elapsed < duration / 2 ? t - elapsed : t - elapsed + duration
      const way = watched?.settled > 0 ? 0 : between(called, headingAt(next))
      const off = way + between(called + way, targetHeading)
      targetHeading = called + off * (1 - ease(elapsed, 0, 0.16) * release)
    }
  }

  // After the return throw he is watching his starting point again.
  // Behind a block he can straighten earlier as the runner walks back.
  if (play.reset) {
    const resetTime = isPlate && !play.returnThrow ? 2.1 : 0.85
    targetHeading = turn(targetHeading, defaultHeading, ease(t, play.duration - resetTime, play.duration - 0.06))
  }

  // While hustling to a call angle, hips lean toward the path of travel while head tracks the play.
  const travelHeading = speed > 0.12 ? angle(spotInfo.velocity) : targetHeading
  const hips = partTurn(targetHeading, travelHeading, 0.55 * moveWeight)
  let chest = turn(hips, targetHeading, 0.65) - 0.05 * rest.shift * easy
  // Waiting between halves he looks around the field.
  const head = turn(hips, targetHeading, 0.92) + 0.5 * Math.sin(0.55 * t + actor.id) * easy

  // Turn chest to the right (+heading turns clockwise/right) when punching strike.
  chest += showing('strike', (c) => (c.strikeThree && c.called ? 0.38 : 0.32) * c.go)
  chest -= showing('out', (c) => 0.16 * c.go)
  const safe = showing('safe', () => 1)

  // Torso height and lean: plate umpire crouches lower and stays more upright over the catcher.
  // He keeps his eyes over the catcher's helmet, so he goes down only as far as that allows.
  const crouchDrop = (isPlate ? 0.18 : 0.12) * stature * setWeight
  const safeDrop = 0.055 * stature * safe
  // Off duty between halves he straightens up out of the ready bend in his knees.
  const tall = (watched?.ease ?? 0) * lerp(0.042, 0.018, moveWeight) * stature
  const pelvisZ = (0.908 - 0.015 * moveWeight) * stature - crouchDrop - safeDrop + tall
  const pelvisBack = (isPlate ? -0.11 : -0.14) * setWeight
  const pelvis = point(spot, hips, 0.03 * rest.shift * easy, pelvisBack, pelvisZ)

  const torsoFwd =
    0.055 +
    (isPlate ? 0.19 : 0.24) * setWeight +
    0.06 * moveWeight +
    showing('out', (c) => 0.07 * c.go) +
    0.08 * safe
  const torsoH = (0.496 - (isPlate ? 0.05 : 0.075) * setWeight) * stature
  const neck = point(pelvis, chest, -0.014 * rest.shift * easy, torsoFwd, torsoH + 0.005 * rest.breath * easy)
  const hipPitch = (isPlate ? 0.26 : 0.34) * setWeight + 0.12 * moveWeight + 0.14 * safe

  // Head pitch tracks ball elevation or base level.
  const eyeZ = neck.z + 0.16
  const lookTarget = sig && !plateFacesMound ? sig.point : ballPos
  const lookDist = Math.max(1.2, dist2D(lookTarget, spot))
  const look = clamp(Math.atan2(lookTarget.z - eyeZ, lookDist), -0.42, 0.65)

  // Legs: wide planted stance in set/safe, natural alternating stride while moving.
  const stanceWidth =
    lerp(0.18, isPlate ? 0.28 : 0.25, setWeight) +
    0.07 * safe
  const strideCycle = (spotInfo.distance / 0.62 + 2 * (watched?.turned ?? 0)) * Math.PI
  const strideLen = 0.28 * moveWeight
  const strideLift = 0.065 * moveWeight

  const legs = [-1, 1].map((side) => {
    const hip = point(pelvis, hips, side * HIP_HALF * build, 0, 0)
    const phase = strideCycle + (side > 0 ? Math.PI : 0)
    const stepFwd = Math.sin(phase) * strideLen
    const stepUp = Math.max(0, Math.cos(phase)) * strideLift
    const footSide = side * lerp(stanceWidth, 0.065, moveWeight)
    const toe = hips + side * lerp(0.18, 0.26, setWeight) * (1 - moveWeight)
    const heel = stepUp > 0.005 ? -0.14 * (stepUp / Math.max(strideLift, 0.01)) : 0
    return legTarget(
      hip,
      point(spot, hips, footSide, stepFwd, 0.092 + stepUp),
      toe,
      heel,
      hips,
      0.443 * stature,
      side * lerp(0.12, 0.04, moveWeight),
    )
  })

  // Precompute infield-side direction for a fair-near-line point signal.
  let fairDir = null
  let fairArmSide = 1
  const fair = calls.find((c) => c.kind === 'fair')
  if (fair) {
    const toFair = new V(fair.point.x >= 0 ? -1 : 1, 1, 0).normalize()
    const rightAxis = new V(Math.sin(chest), Math.cos(chest), 0)
    const fwdAxis = forward(chest)
    const lat = toFair.dot(rightAxis)
    const fwd = toFair.dot(fwdAxis)
    // Pick the arm once, from where he stood at the call. He keeps it up as he turns.
    const from = umpireSpot(role, play, fair.at, events, signals, base).position
    const facing = angle(fair.point.clone().sub(from).setZ(0))
    fairArmSide = toFair.x * Math.sin(facing) + toFair.y * Math.cos(facing) >= 0 ? 1 : -1
    fairDir = { lat, fwd }
  }

  // Arms: relaxed at sides -> hands on knees when set -> crisp signal gestures.
  const arms = [-1, 1].map((side) => {
    const shoulder = point(neck, chest, side * (isPlate ? 0.214 : 0.194) * build, 0, -0.047)
    const aim = (x, y, z) => point(shoulder, chest, side * x, y, z)
    // Standing easy, with gentle arm swing while moving.
    const swingFwd = Math.sin(strideCycle + (side > 0 ? 0 : Math.PI)) * 0.18 * moveWeight
    // Let the hands hang near the trouser seams. A high hand with
    // an outward elbow guide made the resting arms stand like wings.
    const hang = aim(0.059, 0.031 + swingFwd, -(isPlate ? 0.56 : 0.63) * stature)
    const poleEasy = point(new V(), chest, side * 0.18, -0.82, -0.65)

    // Set stance: hands braced above/on the knees.
    const kneeAnchor = legs[side < 0 ? 0 : 1].knee
    const setHand = kneeAnchor
      .clone()
      .addScaledVector(forward(hips), isPlate ? 0.04 : 0.02)
      .add(new V(0, 0, isPlate ? 0.04 : 0.06))
    const hand = hang.clone().lerp(setHand, setWeight)
    const pole = poleEasy.clone().lerp(point(new V(), chest, side * (isPlate ? 0.78 : 0.38), -0.68, -0.35), setWeight)

    let open = lerp(0.35, 0.55, setWeight)
    let roll = 0
    let hinge = 0
    let fingers = null

    for (const sig of calls) {
      const { weight, go } = sig
      if (weight <= 1e-4) continue
      let a = aim(0.08, 0.06, -0.48 * stature)
      let b = a.clone()
      let sigPole = point(new V(), chest, side * 0.8, -0.35, -0.65)
      let sigOpen = 0.45
      let sigRoll = 0
      let sigHinge = 0

      if (sig.kind === 'strike') {
        if (side > 0) {
          // Right arm snaps out to the right side; strike three punches with a closed fist,
          // and a called strike three cocks high by the ear before ringing the batter up.
          if (sig.strikeThree && sig.called) {
            a = aim(0.18, 0.1, 0.36)
            b = aim(0.46, 0.32, 0.28)
            sigPole = point(new V(), chest, 0.4, -0.35, -0.85)
            sigOpen = 0.02
          } else {
            a = aim(0.2, 0.16, 0.08)
            b = sig.strikeThree ? aim(0.46, 0.3, 0.16) : aim(0.54, 0.14, 0.04)
            sigPole = point(new V(), chest, 0.4, -0.35, -0.85)
            sigOpen = sig.strikeThree ? 0.04 : 0.2
          }
        } else {
          a = aim(0.08, 0.08, -0.48 * stature)
          b = a.clone()
        }
      } else if (sig.kind === 'foulTip') {
        if (side > 0) {
          // Right hand brushes sharply forward across the open left hand in front of the chest.
          a = aim(-0.02, 0.2, 0.06)
          b = aim(-0.14, 0.44, -0.02)
          sigPole = point(new V(), chest, 0.4, -0.35, -0.82)
          sigOpen = 0.85
          sigRoll = 0.3
        } else {
          a = aim(-0.08, 0.34, -0.06)
          b = aim(-0.08, 0.32, -0.06)
          sigPole = point(new V(), chest, -0.4, -0.35, -0.82)
          sigOpen = 0.9
          sigRoll = 0.6
        }
      } else if (sig.kind === 'out') {
        if (side > 0) {
          // Fist up beside head, then punched forward decisively.
          a = aim(0.18, 0.12, 0.34)
          b = aim(0.08, 0.46, 0.12)
          sigPole = point(new V(), chest, 0.36, -0.25, -0.87)
          sigOpen = 0.02
        } else {
          // Keep the free elbow beside the ribs during the punch.
          a = aim(0.064, 0.04, -0.59 * stature)
          b = aim(0.068, -0.055, -0.57 * stature)
          sigPole = poleEasy
          sigOpen = 0.2
        }
      } else if (sig.kind === 'safe') {
        // Arms crossed in front of chest, then swept wide and flat to both sides.
        a = aim(-0.14, 0.32, -0.06)
        b = aim(0.54, 0.12, -0.02)
        sigPole = point(new V(), chest, side * 0.25, -0.45, -0.85)
        sigOpen = 0.96
        sigRoll = 0.65
      } else if (sig.kind === 'foul') {
        // Both arms raised high and out overhead.
        a = aim(0.22, 0.14, 0.2)
        b = aim(0.28, 0.06, 0.5)
        sigPole = point(new V(), chest, side * 0.9, -0.35, -0.2)
        sigOpen = 0.92
      } else if (sig.kind === 'time') {
        // Both arms raised straight overhead with open palms for dead-ball Time.
        a = aim(0.16, 0.16, 0.24)
        b = aim(0.14, 0.08, 0.56)
        sigPole = point(new V(), chest, side * 0.65, -0.35, -0.45)
        sigOpen = 0.95
      } else if (sig.kind === 'infieldFly') {
        if (side > 0) {
          // Right arm raised straight overhead pointing up.
          a = aim(0.14, 0.1, 0.28)
          b = aim(0.08, 0.06, 0.58)
          sigPole = point(new V(), chest, 0.55, -0.35, -0.55)
          sigOpen = 0.25
        } else {
          a = aim(0.064, 0.04, -0.59 * stature)
          b = a.clone()
          sigPole = poleEasy
          sigOpen = 0.25
        }
      } else if (sig.kind === 'homeRun') {
        if (side > 0) {
          // Right arm raised overhead circling deterministically in sig.elapsed.
          const phase = Math.max(0, sig.elapsed - 0.1) * Math.PI * 3.4
          a = aim(0.14, 0.1, 0.3)
          b = aim(0.14 + 0.11 * Math.cos(phase), 0.1 + 0.11 * Math.sin(phase), 0.54)
          sigPole = point(new V(), chest, 0.6, -0.35, -0.5)
          sigOpen = 0.2
        } else {
          a = aim(0.064, 0.04, -0.59 * stature)
          b = a.clone()
          sigPole = poleEasy
          sigOpen = 0.25
        }
      } else if (sig.kind === 'fair' && fairDir) {
        if (side === fairArmSide) {
          a = aim(0.2, 0.16, 0.08)
          b = point(shoulder, chest, fairDir.lat * 0.55, fairDir.fwd * 0.55 + 0.08, 0.04)
          sigPole = point(new V(), chest, side * 0.35, -0.35, -0.85)
          sigOpen = 0.85
        } else {
          a = aim(0.08, 0.06, -0.48 * stature)
          b = a.clone()
        }
      } else if (sig.kind === 'count') {
        // Both hands held beside the mask facing the mound: left hand balls, right hand strikes.
        const n = side < 0 ? sig.balls : sig.strikes
        a = aim(0.14, 0.22, 0.12)
        b = aim(0.16, 0.3, 0.28)
        sigPole = point(new V(), chest, side * 0.18, 0.05, -0.98)
        sigOpen = n > 0 ? 0.9 : 0.05
        sigRoll = 0.95
        sigHinge = 0.22
        const targetFingers = countFingers(n)
        fingers = targetFingers.map((tf, di) => ({
          open: lerp(fingers ? fingers[di].open : open, tf.open, weight),
          fist: lerp(fingers ? fingers[di].fist : 0, tf.fist, weight),
          splay: lerp(fingers ? fingers[di].splay : 0, tf.splay, weight),
        }))
      }

      const sigHand = a.lerp(b, go)
      hand.lerp(sigHand, weight)
      pole.lerp(sigPole, weight)
      open = lerp(open, sigOpen, weight)
      roll = lerp(roll, sigRoll, weight)
      hinge = lerp(hinge, sigHinge, weight)
    }

    const elbow = joint(shoulder, hand, pole.normalize(), 0.33 * stature)
    return { shoulder, hand, elbow, open, roll, ...(hinge ? { hinge } : {}), ...(fingers ? { fingers } : {}) }
  })

  return {
    mirror: 1,
    hips,
    hipPitch,
    chest,
    head,
    look,
    pelvis,
    neck,
    arms,
    legs,
    signal: sig,
  }
}
