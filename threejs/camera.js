import { PerspectiveCamera, Vector2 as V2, Vector3 as V } from 'three'
import { clamp, ease, lerp } from './motion.js'
import { standOutline } from './stands.js'
import { coachBox } from './third-coach.js'
import { approachTrack, ballAt, poseAt } from './tracks.js'

const boxAspect = 1.28

// Map older play-report / saved-link camera names onto the 4 core angles.
const LEGACY_VIEWS = {
  broadcast: 'broadcast',
  action: 'action',
  game: 'action',
  box: 'action',
  chase: 'action',
  plate: 'action',
  catcher: 'action',
  follow: 'action',
  'stands-lf': 'stands-lf',
  'stands-home': 'stands-home',
  'stands-rf': 'stands-rf',
  'birds-eye': 'birds-eye',
  field: 'birds-eye',
  duel: 'broadcast',
  side: 'broadcast',
  portrait: 'broadcast',
  runner: 'broadcast',
  pitcher: 'broadcast',
  fielder: 'broadcast',
  receiver: 'broadcast',
}

export function resolveView(name) {
  return LEGACY_VIEWS[name] ?? null
}

function actorRoot(play, actor, t, base) {
  return poseAt(actor.fielding ? actor.track : approachTrack(actor, base, play.pitch), t).position
}

function leadRunner(play) {
  return play.actors
    .filter((a) => !a.fielding && a.id !== play.batter)
    .sort((a, b) => a.track[0][1][0] - b.track[0][1][0])[0]
}

const runnerCameras = [null, [-4, 35, 6], [3, 14, 7], [3, 10, 6]]

// Keep one subject through the pitch, even while he breaks for the next
// base. Short highlight reels have tracks but no pre-pitch scorecard.
export function runnerInset(play, t, shot, base, width, height, scoreBottom = 0) {
  if (shot.mode !== 'broadcast-pitch') return null
  const bases = play.pitch?.before?.bases
  const id = bases?.findLast((id) => id != null)
  const runner = bases
    ? play.actors.find((a) => !a.fielding && a.id === id && a.id !== play.batter)
    : leadRunner(play)
  if (!runner) return null

  const d = base / Math.SQRT2
  const start = bases ? bases.indexOf(id) + 1 : clamp(2 - Math.round(runner.track[0][1][0] / d), 1, 3)
  const bag = new V((2 - start) * d, start === 2 ? 2 * d : d, 0)
  // Fixed elevated angles across each lead. Keep the bag in the shot for
  // a short lead, then pan with the runner instead of zooming out on a steal.
  const position = new V(...runnerCameras[start])
  const target = actorRoot(play, runner, t, base).setZ(0)
  const back = bag.sub(target).multiplyScalar(0.5).clampLength(0, 1.2)
  target.add(back).setZ(0.92)
  const fov = 2 * Math.atan(1.55 / position.distanceTo(target)) * 180 / Math.PI

  // First base sits to the pitcher's left, so put its inset on the left
  // below the scoreboard. Second and third stay on the right.
  const portrait = width < 560 && height > width
  const w = Math.floor(Math.min(340, width * (portrait ? 0.4 : 0.27), height * 0.52))
  const h = Math.round(w / 1.9)
  if (h < 32) return null
  const onLeft = start === 1
  const x = onLeft ? 12 : width - w - 12
  const topGap = onLeft ? (scoreBottom > 0 ? Math.ceil(scoreBottom) + 12 : 160) : 12
  const y = width < 560 ? 12 : Math.max(12, Math.round(height - h - topGap))
  return { position, target, fov, start, x, y, w, h }
}

// Smooth the tracked ball over a short symmetric window without bleeding
// across contact, keeping seeks deterministic in either direction.
function smoothBall(play, t, span = 0.22, minTime = -Infinity) {
  const track = play.ball
  const lo = Math.max(minTime, track[0][0])
  const hi = track.at(-1)[0]
  const out = new V()
  const samples = [
    [-span, 0.12],
    [-span * 0.5, 0.22],
    [0, 0.32],
    [span * 0.5, 0.22],
    [span, 0.12],
  ]
  for (const [dt, w] of samples) {
    out.addScaledVector(ballAt(track, clamp(t + dt, lo, hi)), w)
  }
  return out
}

// Today's track ends at the landing. Older home runs stop at the wall.
// Move both the aim and the point the lens must keep visible, so the dead
// ball no longer pulls the shot off the batter as he comes around third.
function followHomeRun(play, t, hitter, base, liveBall, smoothed) {
  const end = play.ball.at(-1)[0]
  // Let the trailing samples catch up with the last knot without a snap.
  smoothed.lerp(liveBall, ease(t - end, -0.24, 0))
  if (t <= end) return
  const trot = ease(t - end, 2.25, 3.6)
  const runner = actorRoot(play, hitter, t, base).setZ(1)
  liveBall.lerp(runner, trot)
  smoothed.copy(liveBall)
}

// Select the two men once, from the pickup. The closest man to the
// moving ball can change several times while it rolls through the gap.
function outfieldBackup(play, first, contact) {
  if (!first || first.caughtInAir || (first.actor.id & 127) < 7 || contact == null) return null
  const onGround = play.ball.some(([at, p]) => at > contact && at < first.at && p[2] < 0.18)
  if (!onGround) return null
  let backup = null
  let nearest = 27 // within about one base path of the pickup
  for (const a of play.actors) {
    if (!a.fielding || (a.id & 127) < 7 || a === first.actor) continue
    const distance = (t) => poseAt(a.track, t).position.distanceTo(first.point)
    const gap = distance(first.at)
    if (gap < nearest && gap < distance(contact)) {
      nearest = gap
      backup = a
    }
  }
  return backup
}

// Peak vertical angle (radians) between the calling fielder's feet and the
// airborne ball from the High Home press-box mount. When this exceeds what
// HIGH_FOV.max can frame comfortably, tilting up for the ball drops the
// fielder off the bottom of the screen, so Broadcast stays on the fielder.
const POPUP_SPAN_LIMIT = (32 * Math.PI) / 180
function popupMaxSpan(play, first, contact, camPos) {
  if (!first?.caughtInAir || contact == null || !play.ball?.length) return 0
  let maxSpan = 0
  for (let t = contact + 0.25; t < first.at; t += 0.1) {
    const b = ballAt(play.ball, t)
    if (b.z < 10) continue
    const f = poseAt(first.actor.track, t).position
    const bHoriz = Math.max(1, Math.hypot(b.x - camPos.x, b.y - camPos.y))
    const fHoriz = Math.max(1, Math.hypot(f.x - camPos.x, f.y - camPos.y))
    const span = Math.atan2(b.z - camPos.z, bHoriz) - Math.atan2(-camPos.z, fHoriz)
    if (span > maxSpan) maxSpan = span
  }
  return maxSpan
}

// Precompute invariant play shape traits once per play (pure from tracks/events).
const playInfoCache = new WeakMap()
function analyzePlay(play, events, camPos = { x: 0, y: -27.288, z: 19.8 }) {
  let cached = playInfoCache.get(play)
  if (cached && cached.eventCount === events.length && cached.camY === camPos.y) return cached
  const track = play.ball
  const summary = play.summary || ''
  let contact = null
  if (play.pitch?.contact != null) contact = play.pitch.contact
  else if (track?.length > 1) {
    for (let i = 1; i < track.length; i++) {
      if (track[i][0] === track[i - 1][0]) {
        contact = track[i][0]
        break
      }
    }
  }
  let peakZ = 0
  let maxRange = 0
  let firstBounceAt = Infinity
  if (track?.length && contact != null) {
    let sawHigh = false
    for (const [at, p] of track) {
      if (at < contact) continue
      if (p[2] > peakZ) peakZ = p[2]
      const r = Math.hypot(p[0], p[1])
      if (r > maxRange) maxRange = r
      if (p[2] > 1.8) sawHigh = true
      if (sawHigh && p[2] <= 0.18 && at > contact + 0.25 && firstBounceAt === Infinity) {
        firstBounceAt = at
      }
    }
  }
  const firstEvent = events[0] ?? null
  const isFoul =
    play.pitch?.call === 'Foul' ||
    (play.pitch?.fair === false && !events.length) ||
    /\bfoul\b/i.test(summary)
  // A wall carom or inside-the-park homer stays live. Only infer a
  // fence clearance from distance when the recording lacks a result.
  const isHomeRun =
    contact != null && !isFoul && !events.length &&
    ((/\bhome run\b/i.test(summary) && !/inside-the-park/i.test(summary)) ||
      (!summary && maxRange > 96 && peakZ > 4 &&
        (!play.pitch || play.pitch.call === 'InPlay' || play.pitch.fair)))
  const isFly = !!(firstEvent?.caughtInAir || (peakZ > 4.2 && !isHomeRun))
  const beforeOuts = play.pitch?.before?.outs
  const afterOuts = play.pitch?.after?.outs
  const recordedHit =
    /\b(?:single|double|triple|home run)\b/i.test(summary) ||
    (beforeOuts != null && afterOuts != null && afterOuts === beforeOuts && play.pitch?.call === 'InPlay')
  const firstDist = firstEvent ? Math.hypot(firstEvent.point.x, firstEvent.point.y) : maxRange
  const isHit =
    contact != null &&
    !isFoul &&
    !firstEvent?.caughtInAir &&
    (isHomeRun || recordedHit || (!events.length && maxRange > 35) || firstDist > 45)
  const popupSpan = popupMaxSpan(play, firstEvent, contact, camPos)
  cached = {
    eventCount: events.length,
    camY: camPos.y,
    backup: outfieldBackup(play, firstEvent, contact),
    isHighPopup: popupSpan > POPUP_SPAN_LIMIT,
    contact,
    peakZ,
    maxRange,
    firstBounceAt,
    isHomeRun,
    isFoul,
    isFly,
    isHit,
  }
  playInfoCache.set(play, cached)
  return cached
}

// Park geometry helpers so Stands and Birds-eye adapt to all 30 club parks + Cedar Hollow.
function parkMetrics(park, base = 27.432) {
  const rubber = park?.rubber ?? 18.44
  const fence = park?.fence
  const cf = fence?.length ? Math.max(...fence.map(([, y]) => y)) : 121.92
  const maxWidth = fence?.length ? Math.max(...fence.map(([x]) => Math.abs(x))) : 71.1
  const backY = park?.foulWalls?.length
    ? Math.min(...park.foulWalls.flatMap((w) => [w.from[1], w.to[1]]))
    : -18.288
  let lfWall = { from: [-32.3, 10.8], to: [-71.1, 71.1] }
  let rfWall = { from: [32.3, 10.8], to: [71.1, 71.1] }
  if (park?.foulWalls?.length && fence?.length) {
    // foulWalls runs clockwise: RF pole -> 1B dugout -> backstop -> 3B dugout -> LF pole.
    const first = park.foulWalls[0]
    const last = park.foulWalls.at(-1)
    if (first) rfWall = { from: first.to, to: first.from }
    if (last) lfWall = { from: last.from, to: last.to }
  }
  return { base, rubber, cf, maxWidth, backY, lfWall, rfWall }
}

// Compute an unobstructed lower-bowl seat position inside the stands for any park.
function standSeat(park, side) {
  const m = parkMetrics(park)
  if (side === 'home') {
    // Lower-bowl seats behind the backstop (3.8 m behind the 1.0 m-setback rim),
    // elevated cleanly above the 3.2 m padded wall and in front of the canopy.
    return new V(0, m.backY - 4.8, 8.0)
  }
  const wall = side === 'lf' ? m.lfWall : m.rfWall
  // About 28% down the foul wall past the dugout toward the foul pole:
  // prime lower-level seats along the left-field or right-field side.
  const u = 0.28
  const wx = lerp(wall.from[0], wall.to[0], u)
  const wy = lerp(wall.from[1], wall.to[1], u)
  // Push outward along the same stand normal used by stands.js (6 m to rim + ~4.8 m into lower bowl).
  const out = new V2(wx, wy - m.rubber).normalize()
  let x = wx + out.x * 10.8
  let y = wy + out.y * 10.8
  // Ensure the seat sits cleanly outside standOutline if the park has custom geometry.
  if (park?.fence && park?.foulWalls) {
    const outline = standOutline(park)
    const nearest = outline.reduce(
      (best, pt) => {
        const d = Math.hypot(pt[0] - wx, pt[1] - wy)
        return d < best.d ? { d, pt } : best
      },
      { d: Infinity, pt: [wx, wy] },
    ).pt
    const rimOut = new V2(nearest[0], nearest[1] - m.rubber).normalize()
    x = nearest[0] + rimOut.x * 4.8
    y = nearest[1] + rimOut.y * 4.8
  }
  return new V(x, y, 8.0)
}

// When to leave a Broadcast base/event cut so follow-through stays readable
// while giving the next receiver at least half the throw flight.
function cutAt(events, i) {
  const e = events[i]
  if (e.throwAt == null)
    return Math.max(e.riseAt ?? e.at, e.touches.at(-1)?.at ?? e.at, e.tags?.at(-1)?.at ?? e.at) + 0.85
  const arrival = events[i + 1]?.at ?? Infinity
  return Math.min(e.throwAt + 0.16, (e.throwAt + arrival) / 2)
}

// Earliest moment after contact that the Action cam should start gliding out
// from behind the catcher so a steep pop-up or sharp foul never exits frame.
export function chaseAt(play, { contact, finish }) {
  const { position, target, fov } = framing(play, contact, { mode: 'action-pitch' }, boxAspect, [])
  const camera = new PerspectiveCamera(fov, boxAspect)
  camera.up.set(0, 0, 1)
  camera.position.copy(position)
  camera.lookAt(target)
  camera.updateMatrixWorld()

  const start = ballAt(play.ball, contact)
  const step = 1 / 120
  for (let t = contact; t < finish; t += step) {
    const ball = ballAt(play.ball, t + step)
    if (ball.distanceTo(start) >= 3.5) return t
    const { x, y } = ball.project(camera)
    if (Math.max(Math.abs(x), Math.abs(y)) >= 0.76) return t
  }
  return finish
}

// Measure how much meaningful baserunning or throwing action is happening away
// from `focus` at time `t` (0 = isolated play, 1 = active runners/throws elsewhere).
// Uses smooth ramps everywhere so Action cam never jumps between adjacent frames.
function actionElsewhereWeight(play, t, focus, events, base) {
  let weight = 0
  // Take the smooth max over all coach signs so a newer sign replacing an
  // active one never drops the weight from 0.9 to 0 in a single frame (#431).
  for (const sign of play.homeDecisions ?? []) {
    const s = ease(t - sign.at, 0, 0.3) * (1 - ease(t - sign.at, 1.05, 1.4))
    weight = Math.max(weight, 0.9 * s)
  }
  // Active throw in flight covering substantial distance across the field.
  for (let i = 0; i < events.length - 1; i++) {
    const from = events[i]
    const to = events[i + 1]
    if (from.throwAt != null) {
      const span = Math.hypot(to.point.x - from.point.x, to.point.y - from.point.y)
      const w =
        ease(span, 12, 20) *
        ease(t, from.throwAt - 0.35, from.throwAt) *
        (1 - ease(t, to.at + 0.1, to.at + 0.5))
      weight = Math.max(weight, 0.85 * w)
    }
  }
  const focusDist = Math.hypot(focus.x, focus.y)
  for (const actor of play.actors) {
    if (actor.fielding) continue
    const track = approachTrack(actor, base, play.pitch)
    const pos = poseAt(track, t).position
    const prev = poseAt(track, t - 0.25).position
    const next = poseAt(track, t + 0.35).position
    const speed = prev.distanceTo(next) / 0.6
    const sep = Math.hypot(pos.x - focus.x, pos.y - focus.y)
    if (actor.id !== play.batter) {
      const active = Math.max(ease(speed, 0.4, 4.2), ease(focusDist, 38, 52))
      const w = active * ease(sep, 12, 28)
      weight = Math.max(weight, w)
    } else if (!events[0]?.caughtInAir) {
      // On a fly out or pop out (fair or foul), the batter jogging to first
      // and braking is not separate baserunning action; pulling toward him
      // drags the camera off the fielder and snaps back when he stops (#431).
      const w = ease(pos.y, 14, 24) * ease(speed, 1.0, 4.2) * ease(sep, 16, 32)
      weight = Math.max(weight, 0.9 * w)
    }
  }
  return clamp(weight, 0, 1)
}

// Smoothly blended secondary point of interest (active throw target or advancing runners).
function secondaryFocus(play, t, focus, events, base) {
  const sum = new V()
  let total = 0
  for (let i = 0; i < events.length - 1; i++) {
    const from = events[i]
    const to = events[i + 1]
    if (from.throwAt != null) {
      const w =
        2.5 *
        ease(t, from.throwAt - 0.35, from.throwAt) *
        (1 - ease(t, to.at + 0.1, to.at + 0.5))
      if (w > 1e-4) {
        sum.addScaledVector((to.bag ?? to.point).clone().setZ(1.0), w)
        total += w
      }
    }
  }
  for (const r of play.actors) {
    if (r.fielding) continue
    const pos = actorRoot(play, r, t, base)
    const prev = actorRoot(play, r, t - 0.25, base)
    const next = actorRoot(play, r, t + 0.35, base)
    const speed = prev.distanceTo(next) / 0.6
    const sep = Math.hypot(pos.x - focus.x, pos.y - focus.y)
    const baseWeight = r.id !== play.batter ? 1 : ease(pos.y, 12, 22)
    const w = baseWeight * ease(sep, 10, 22) * (0.4 + ease(speed, 0.4, 4.2))
    if (w > 1e-4) {
      sum.addScaledVector(pos.clone().setZ(1.0), w)
      total += w
    }
  }
  return total > 1e-4 ? sum.divideScalar(total) : null
}

// True when any runner is close to the receiving bag or actively closing on it
// as the throw arrives (so Broadcast skips throws into an empty base).
function runnerAtBag(play, event) {
  const bag = event.bag
  if (!bag || !play?.actors?.length) return false
  for (const r of play.actors) {
    if (r.fielding) continue
    const p = poseAt(r.track, event.at).position.setZ(0)
    const toBag = bag.clone().setZ(0).sub(p)
    const d = toBag.length()
    if (d <= 3.0) return true
    const p0 = poseAt(r.track, event.at - 0.25).position.setZ(0)
    const closing = d > 1e-3 ? p.clone().sub(p0).divideScalar(0.25).dot(toBag) / d : 0
    if (d <= 18 && closing >= 2.0) return true
  }
  return false
}

// Choose a shot purely from the play clock so forward/reverse seeks are identical.
// Broadcast cameras for the change of sides, one after another: high behind home,
// third-base side, center field, first-base side.
export const CHANGE_CAMERAS = Object.freeze(['home', 'lf', 'center', 'rf'])

// Counted by half inning, so a seek or a second look shows the same camera.
function changeCamera(play) {
  const before = play.pitch?.before
  return before ? (2 * (before.inning - 1) + (before.top ? 0 : 1)) % CHANGE_CAMERAS.length : 0
}

export function shotAt(view, t, timing, events, play, sideChange = null) {
  const resolved = resolveView(view) ?? 'broadcast'
  if (resolved === 'birds-eye') return { mode: 'birds-eye', index: 0 }
  if (resolved === 'stands-lf' || resolved === 'stands-home' || resolved === 'stands-rf')
    return { mode: resolved, index: 0 }
  if (resolved === 'action') return { mode: 'action', index: 0 }
  if (sideChange && play && t > play.duration) return { mode: 'broadcast-change', index: changeCamera(play) }

  // Broadcast: dynamic MLB TV director switching between real ballpark camera positions.
  // 1. Pickoff attempt: cut straight to the base camera framing pitcher, runner and bag.
  if (play?.pitch?.call === 'Pickoff') {
    const idx = events.length ? 0 : -1
    return { mode: 'broadcast-base', index: idx, pickoff: true }
  }

  // 2. Steal / pickoff tag play on a non-batted pitch: stay on Center Field until the
  //    pitch arrives, then show the throw and cut to the receiving base for the tag.
  const stealPlay = !timing && (events[0]?.throwAt != null || events[0]?.tags?.length > 0)
  if (stealPlay) {
    if (t < events[0].at) return { mode: 'broadcast-pitch', index: 0 }
    if (events.length === 1) return { mode: 'broadcast-base', index: 0 }
    const next = events.findIndex((_, i) => i > 0 && t <= cutAt(events, i))
    const idx = next < 0 ? events.length - 1 : next
    const prev = events[idx - 1]
    const arrival = events[idx].at
    const throwAt = prev?.throwAt ?? prev?.at ?? events[0].at
    const cutTime = Math.max(Math.min(throwAt + 0.15, (throwAt + arrival) / 2), arrival - 0.55)
    if (idx === 1 && t < cutTime) return { mode: 'broadcast-high', index: 0 }
    return { mode: 'broadcast-base', index: idx }
  }

  // 3. Pre-pitch, delivery, takes, strikeouts, walks, HBP, and the beat right at contact:
  //    Center Field ("Camera 4") pitcher-vs-batter broadcast lens.
  if (!timing || t < timing.contact + 0.22) return { mode: 'broadcast-pitch', index: 0 }

  // 4. Decisive throw or close play at a base (force at 1st, DP pivot at 2nd, tag at 2nd/3rd/home,
  //    or tag between bases): cut from High Home to the Broadcast Base camera.
  //    Skip throws into an empty base when no runner is close or approaching that bag.
  for (let i = 0; i < events.length; i++) {
    const e = events[i]
    const prev = i > 0 ? events[i - 1] : null
    const isBasePlay =
      e.tags?.length > 0 ||
      (play?.pivotSlide && e.actor.id === play.pivotSlide.fielder) ||
      (e.bag && prev?.throwAt != null && runnerAtBag(play, e))
    if (!isBasePlay) continue
    const startCut = prev?.throwAt != null
      ? Math.max(Math.min(prev.throwAt + 0.16, (prev.throwAt + e.at) / 2), e.at - 0.56)
      : Math.max(timing.contact + 0.45, e.at - 0.52)
    const endCut = cutAt(events, i)
    if (t >= startCut && t <= endCut) {
      // If the receiver leaves the bag carrying the ball elsewhere (without tagging), return to High Home.
      if (e.bag && !e.tags?.length && t > e.at + 0.25 &&
          poseAt(e.actor.track, t).position.distanceTo(e.bag) > 2.2) {
        continue
      }
      return { mode: 'broadcast-base', index: i }
    }
  }

  // 5. Default live batted-ball coverage: Camera 2 (High Home) smoothly panning & zooming
  //    across the field to follow the ball, fielders, throws, and runners.
  //    Do not cut to a runner/coach close-up unless there is an active play on the runner (#470).
  return { mode: 'broadcast-high', index: 0 }
}

// Broadcast center-field pitch camera (Camera 4), laid out on a World Baseball
// Classic picture Nathan sent (2026-12-22). Solving that picture for the plate,
// batter's boxes and rubber puts its camera about 130 m from home, 11.7 m up
// and 5 m to the left-field side, on a 2.1 degree lens. From there the batter,
// catcher and umpire stand nearly as large as the pitcher. It replaced
// (3.5, 45, 3.6) at 8 degrees, which changed sides with the batter. Like the
// real camera this one stays put, so a left-handed hitter stands just above the
// pitcher's cap.
export const PITCH_CAM = Object.freeze({ x: -5.26, y: 130, z: 11.66 })
export const PITCH_AIM = Object.freeze({ x: -0.17, y: 9, z: 0.82 })
export const PITCH_FOV = 2.09
// The camera is beyond most center-field fences. Start drawing this far in front
// of it: past the wall and the stands, and past the men around second base, whose
// caps would otherwise poke up along the bottom edge. The mound is 9 m farther on.
export const PITCH_NEAR = 100
const CHANGE_CENTER_NEAR = 25

// Broadcast High Home lens after contact (vertical degrees). It was 34 at
// contact, 15.5 tightest and 31 open for hits, up to 58.
export const HIGH_FOV = Object.freeze({ contact: 25, tight: 13.5, open: 23, max: 40 })

// The High Home camera stops turning this far (radians) either side of the
// line to second base; PAN_KNEE is where it starts to slow.
export const PAN_LIMIT = (20 * Math.PI) / 180
const PAN_KNEE = (12 * Math.PI) / 180

// Smooth, monotonic limit on the pan bearing: unchanged inside the knee,
// easing into PAN_LIMIT and never past it.
export function panLimit(bearing) {
  const a = Math.abs(bearing)
  if (a <= PAN_KNEE) return bearing
  const room = PAN_LIMIT - PAN_KNEE
  return Math.sign(bearing) * (PAN_KNEE + room * Math.tanh((a - PAN_KNEE) / room))
}

// Action cam before contact: a raised, longer lens from behind home plate.
// The lens is only as wide as needed for both corner bags to fit across the
// frame, and the view tilts down so second base sits near the top edge and the
// outfield stays out of the picture. The camera always stays in front of the
// backstop.
const ACTION_HEIGHT = 4.0
const ACTION_BACK = 12
const ACTION_SECOND_BASE_ROW = 0.74

function actionStartFrame(side, aspect, { base, backY }) {
  const d = base / Math.SQRT2
  const y = Math.max(-ACTION_BACK, backY + 1.6)
  const position = new V(-0.3 * side, y, ACTION_HEIGHT)
  // Half-width tangent that puts first and third base at 90% of the frame.
  const across = d / (d - y) / 0.9
  const fov = clamp((2 * Math.atan(across / aspect) * 180) / Math.PI, 24, 62)
  const half = (fov * Math.PI) / 360
  const second = Math.atan2(ACTION_HEIGHT, 2 * d - y)
  const pitch = second + Math.atan(ACTION_SECOND_BASE_ROW * Math.tan(half))
  const target = new V(0, y + 30 * Math.cos(pitch), ACTION_HEIGHT - 30 * Math.sin(pitch))
  return { position, target, fov }
}

// Compute camera framing (position, target, fov) in simulation coordinates (+X RF, +Y CF, +Z up).
export function framing(play, t, shot, aspect, events, { base = 27.432, ball, park } = {}) {
  const { mode, index } = shot
  const hitter = play.actors.find((a) => a.id === play.batter)
  const side = Math.sign(hitter.track[0][1][0]) || 1
  const fit = Math.max(1, boxAspect / aspect)
  const metrics = parkMetrics(park, base)
  const position = new V()
  const target = new V()
  let fov = 40

  // --- 1A. Broadcast: Center Field pitch camera (Camera 4) ---
  if (mode === 'broadcast-pitch') {
    position.set(PITCH_CAM.x, PITCH_CAM.y, PITCH_CAM.z)
    target.set(PITCH_AIM.x, PITCH_AIM.y, PITCH_AIM.z)
    fov = PITCH_FOV * fit
    return { position, target, fov, near: PITCH_NEAR }
  }

  // --- 1A'. Broadcast: Half-inning side-change wide infield views ---
  if (mode === 'broadcast-change') {
    const from = CHANGE_CAMERAS[index]
    if (from === 'center') {
      // The pitch camera's place with a wider lens. Start drawing past the wall.
      position.set(PITCH_CAM.x, PITCH_CAM.y, PITCH_CAM.z)
      target.set(0, 14.0, 0.5)
      return { position, target, fov: clamp(18 * fit, 18, 30), near: CHANGE_CENTER_NEAR }
    }
    if (from === 'lf' || from === 'rf') {
      position.copy(standSeat(park, from))
      target.set(0, 17, 0.5)
      return { position, target, fov: clamp(46 * fit, 36, 62) }
    }
    position.set(0, metrics.backY - 8.5, 16.5)
    target.set(0, 14.0, 0.5)
    fov = clamp(46 * fit, 36, 62)
    return { position, target, fov }
  }

  // --- 1B. Broadcast: High Home tripod pan & zoom camera (Camera 2) ---
  if (mode === 'broadcast-high') {
    // Fixed press-box camera mount centered high behind home plate.
    position.set(0, metrics.backY - 9.0, 19.8)

    const analysis = analyzePlay(play, events, position)
    const contact = analysis.contact ?? 0
    const liveBall = (ball ?? ballAt(play.ball, t)).clone()
    const sb = smoothBall(play, t, 0.24, contact)
    if (analysis.isHomeRun) followHomeRun(play, t, hitter, base, liveBall, sb)

    // Determine primary ground anchor (fielder converging on ball, or ball's ground projection).
    const activeIdx = events.findIndex((e, i) => t <= cutAt(events, i))
    const activeEvent = activeIdx >= 0 ? events[activeIdx] : events.at(-1)
    const ground = new V(sb.x, sb.y, 0.9)

    const pickup = events[0]
    // On a high fair or foul pop fly, stay on the fielder who called for it
    // instead of tilting into empty sky and dropping him out the bottom (#569).
    const popupRelease = pickup?.throwAt ?? Infinity
    const popup =
      analysis.isHighPopup && activeEvent === pickup
        ? ease(t, contact + 0.22, contact + 1.05) * (1 - ease(t, popupRelease - 0.35, popupRelease + 0.15))
        : 0
    let chase = 0
    let tighten = 0
    let pair = []
    if (analysis.backup) {
      // Hold both routes as the ball leaves the infield. Ease onto the
      // glove, then reopen for the return before the ball leaves his hand.
      const release = pickup.throwAt ?? Infinity
      chase = ease(t, contact + 0.4, contact + 1.15) * (1 - ease(t, release - 0.55, release + 0.1))
      tighten = chase * ease(t, pickup.at - 1.5, pickup.at)
      if (chase > 0) {
        const primary = actorRoot(play, pickup.actor, t, base).setZ(1)
        const other = actorRoot(play, analysis.backup, t, base).setZ(1)
        pair = [primary, other]
        const middle = primary.clone().lerp(other, 0.5)
        ground.lerp(middle, 0.48 * chase).lerp(primary, tighten)
      }
    }

    // On a gap hit the pair already guides the shot through release.
    // Let secondaryFocus lead the throw and ease in the receiver after
    // the handoff. Switching directly to his position snaps the pan.
    if (activeEvent && t >= contact + 0.15 && !(analysis.backup && activeEvent === pickup)) {
      const fielderPos = actorRoot(play, activeEvent.actor, t, base).setZ(1.05)
      let approach = Math.max(ease(t, activeEvent.at - 1.5, activeEvent.at - 0.1), popup)
      if (analysis.backup && activeIdx === 1) {
        const handoff = cutAt(events, 0)
        approach *= ease(t, handoff, handoff + 0.35)
      }
      const afterThrow =
        activeEvent.throwAt == null ? 0 : ease(t, activeEvent.throwAt - 0.15, activeEvent.throwAt + 0.35)
      // Pull ground anchor smoothly onto the converging fielder before the catch/pickup.
      ground.lerp(fielderPos, lerp(0.65, 1.0, popup) * approach * (1 - afterThrow))
      // If throwing to a next receiver, pan smoothly ahead along the throw.
      if (activeEvent.throwAt != null && events[activeIdx + 1]) {
        const nextPos = (events[activeIdx + 1].bag ?? events[activeIdx + 1].point).clone().setZ(1.0)
        ground.lerp(nextPos, 0.55 * afterThrow)
      }
    }

    // If it's a hit or there's runner action elsewhere, blend gently toward the active runner/base.
    const elsewhere = analysis.isHomeRun ? 0 : actionElsewhereWeight(play, t, ground, events, base)
    const secondary = elsewhere > 0.15 ? secondaryFocus(play, t, ground, events, base) : null
    if (secondary) {
      ground.lerp(secondary, 0.26 * elsewhere * (1 - chase) * (1 - popup))
    }

    // Compute downward-biased pitch and zoom so BOTH the players on the turf AND
    // the airborne ball stay cleanly in frame without tilting up into empty sky.
    const gHoriz = Math.max(8, Math.hypot(ground.x - position.x, ground.y - position.y))
    const bHoriz = Math.max(8, Math.hypot(liveBall.x - position.x, liveBall.y - position.y))
    const feetAngle = Math.atan2(0 - position.z, gHoriz)
    const headAngle = Math.atan2(2.1 - position.z, gHoriz)
    const ballAngle = Math.atan2(liveBall.z - position.z, bHoriz)

    // Base broadcast zoom: starts close right after contact (Nathan 2026-12-21:
    // "zoom in after ball is hit"), tightens further like an MLB broadcast
    // telephoto on outfield catches, and opens up a little for hits/runners.
    const postContact = ease(t, contact + 0.22, contact + 1.35)
    const distZoom = ease(gHoriz, 36, 128)
    const catchTighten =
      activeEvent?.caughtInAir
        ? Math.max(ease(t, activeEvent.at - 1.3, activeEvent.at - 0.05), 0.65 * popup) *
          (1 - (activeEvent.throwAt == null ? 0 : ease(t, activeEvent.throwAt - 0.25, activeEvent.throwAt + 0.3)))
        : 0
    let baseFov = lerp(HIGH_FOV.contact, HIGH_FOV.tight, postContact * (0.4 + 0.4 * distZoom + 0.2 * catchTighten))
    if (analysis.isHomeRun) {
      baseFov = lerp(baseFov, HIGH_FOV.tight, postContact)
    } else if (analysis.isHit || elsewhere > 0.2) {
      baseFov = lerp(baseFov, HIGH_FOV.open, Math.max(analysis.isHit ? 0.55 : 0, elsewhere * 0.78))
    }

    baseFov = lerp(baseFov, HIGH_FOV.tight, tighten)

    // Check vertical spread between the live ball and the ground anchor.
    const lowAngle = feetAngle
    const highAngle = lerp(Math.max(headAngle, ballAngle), headAngle, popup)
    const vSpan = Math.max(0, highAngle - lowAngle)
    const neededVertFov = ((vSpan + 0.085) * 180) / Math.PI / 0.72

    // Aim horizontally between ground anchor and ball, but stop the pan at a
    // fixed bearing toward each corner (Nathan 2026-12-21). Past that point the
    // ball and fielder move across the frame instead of the camera turning to
    // keep them centered, so the shot never swings round into the side stands.
    const aimHoriz = ground.clone().lerp(new V(liveBall.x, liveBall.y, 0.9), 0.32 * (1 - popup))
    const bearingOf = (p) => Math.atan2(p.x - position.x, p.y - position.y)
    const aimBearing = panLimit(bearingOf(aimHoriz))
    const aimDist = Math.max(8, Math.hypot(aimHoriz.x - position.x, aimHoriz.y - position.y))
    aimHoriz.set(
      position.x + aimDist * Math.sin(aimBearing),
      position.y + aimDist * Math.cos(aimBearing),
      0.9,
    )

    // Open the lens only as far as needed to hold the fielder and the ball once
    // the pan has stopped; past HIGH_FOV.max the ball may leave the frame edge.
    let hDiff = Math.max(
      Math.abs(bearingOf(ground) - aimBearing),
      (1 - popup) * Math.abs(bearingOf(liveBall) - aimBearing),
    )
    for (const fielder of pair) {
      hDiff = Math.max(hDiff, chase * Math.abs(bearingOf(fielder) - aimBearing))
    }
    const neededHorizFov =
      (2 * Math.atan(Math.tan(Math.min(0.8, hDiff / 0.82 + 0.03)) / Math.max(0.6, aspect)) * 180) /
      Math.PI

    fov = clamp(Math.max(baseFov * fit, neededVertFov, neededHorizFov), HIGH_FOV.tight - 1.5, HIGH_FOV.max)

    // Anchor pitch downward toward the field; only raise as much as needed to keep
    // a high fly ball cleanly inside the upper third of the frame. On a high
    // pop fly, ease smoothly onto the calling fielder instead.
    const halfFovRad = (fov * Math.PI) / 360
    // A high popup can pass above the press box. Account for the fixed pan
    // when computing its vertical angle in the camera plane.
    const depth = bHoriz * Math.cos(bearingOf(liveBall) - aimBearing)
    const elevation = liveBall.z > position.z ? Math.atan2(liveBall.z - position.z, Math.max(1, depth)) : ballAngle
    const minCenterForBall = elevation - halfFovRad * 0.76
    const idealFieldPitch = feetAngle + 0.35 * Math.min(vSpan, halfFovRad * 0.9)
    const fielderPitch = Math.atan2(1.1 - position.z, gHoriz)
    const centerPitch = clamp(lerp(Math.max(idealFieldPitch, minCenterForBall), fielderPitch, popup), -0.95, 1.25)
    target.set(aimHoriz.x, aimHoriz.y, Math.max(0, position.z + aimDist * Math.tan(centerPitch)))
    return { position, target, fov }
  }

  // --- 1C. Broadcast: Base / Close-Play camera (High First / High Third / Low First) ---
  if (mode === 'broadcast-base') {
    const event = events[index]
    const d = base / Math.SQRT2
    const firstBag = new V(d, d, 0)
    const secondBag = new V(0, 2 * d, 0)

    // Pickoff without a recorded catch event yet: frame pitcher, runner, and 1st base.
    if (shot.pickoff && !event) {
      const runner = leadRunner(play)
      const bag = runner ? poseAt(runner.track, 0).position.clone().setZ(0) : firstBag
      const pitcher = play.actors.find((a) => a.fielding && (a.id & 127) === 1)
      const pPos = pitcher ? actorRoot(play, pitcher, t, base) : new V(0, metrics.rubber, 0)
      target.copy(bag).lerp(pPos, 0.35).setZ(1.0)
      position.set(-18, -4, 7.5)
      fov = 30 * fit
      return { position, target, fov }
    }

    // Double-play pivot at second base: look across the baseline so the pivot man
    // never blocks the sliding runner's feet.
    if (
      event &&
      play.pivotSlide &&
      event.actor.id === play.pivotSlide.fielder &&
      event.at <= play.pivotSlide.at &&
      (event.throwAt ?? Infinity) >= play.pivotSlide.at
    ) {
      target.copy(actorRoot(play, event.actor, t, base)).lerp(secondBag, 0.5).setZ(0.95)
      target.addScaledVector(new V(1, -1, 0), 0.55)
      const exit = poseAt(event.actor.track, play.pivotSlide.end).position.sub(secondBag)
      const lane = exit.x + exit.y > 0 ? 1 : -1
      const crowded = play.actors.some(
        (a) =>
          a.fielding &&
          a.id !== event.actor.id &&
          poseAt(a.track, play.pivotSlide.at).position.distanceTo(secondBag) < 3,
      )
      // Stay on the home side looking across the baseline (+Y) so the shot never flips 180°.
      const offset = crowded ? new V(-lane * 1.4, -6.0, 2.3) : new V(-5.2, -4.0, 2.0)
      position.copy(target).addScaledVector(offset, fit)
      fov = 34
      return { position, target, fov }
    }

    if (event) {
      const bag = event.bag ?? event.point.clone().setZ(0)
      const early = 1 - ease(t, event.at - 0.56, event.at + 0.14)
      const feed = ballAt(play.ball, Math.min(t, event.at)).sub(event.point)
      target.copy(bag).lerp(event.point, 0.42).setZ(1.04)
      target.addScaledVector(feed, 0.42 * early)
      const room = 1 + 1.45 * early

      if (event.base === 4) {
        // Play at home plate: MLB Camera 5 (Low First) from the home side looking across the plate.
        position.copy(target).addScaledVector(new V(9.5, -4.2, 2.4 + early * 1.0), Math.max(1, 1.35 / aspect) * room)
      } else if (event.base === 2 || (!event.base && Math.abs(bag.x) < 6 && bag.y > 24)) {
        // Play at 2nd base (steal, force, tag): high infield angle from 1st/3rd side.
        const camSide = event.actor && actorRoot(play, event.actor, t, base).x >= 0 ? -1 : 1
        position
          .copy(target)
          .addScaledVector(new V(camSide * 8.2, -5.8, 3.1 + early * 1.1), Math.max(1, 1.35 / aspect) * room)
      } else if (event.base === 1 || (!event.base && bag.x > 6 && bag.y > 10)) {
        // Play at 1st base: MLB Camera 1 (Low Third) from the third-base dugout
        // side looking across the diamond so the first baseman's front/glove,
        // the incoming throw, the bag and the runner stay clear of the
        // first-base coach (#547).
        position.set(-0.825 * d, 0.31 * d, 2.8)
        fov = (14.5 + 11 * early) * Math.max(1, 1.45 / aspect)
        return { position, target, fov }
      } else {
        // Play at 3rd base (or off-bag tag): broadcast foul-line angle from the
        // home side showing stretch/tag and runner without flipping behind the bag (#466, #472).
        const bSide = Math.sign(bag.x) || 1
        position
          .copy(target)
          .addScaledVector(new V(bSide * 7.2, -4.6, 2.3 + early * 1.2), Math.max(1, 1.4 / aspect) * room)
      }
      fov = 32
      return { position, target, fov }
    }
  }

  // --- 1D. Broadcast: Third-base coach signal + approaching runner ---
  if (mode === 'broadcast-coach') {
    const coach = coachBox(base)
    const runner = actorRoot(play, play.actors.find((a) => a.id === shot.runner), t, base)
    target.copy(coach).lerp(runner, 0.5).setZ(1.06)
    const distance = Math.max(8, (coach.distanceTo(runner) + 3) / (0.61 * aspect))
    position.copy(target).addScaledVector(new V(0.96, -0.19, 0.28), distance)
    fov = 39
    return { position, target, fov }
  }

  // --- 2. Action cam: behind catcher slightly above -> smooth dynamic field follow ---
  if (mode === 'action-pitch' || mode === 'action') {
    const start = actionStartFrame(side, aspect, metrics)
    if (mode === 'action-pitch' || !play.ball?.length) return start

    const analysis = analyzePlay(play, events)
    const stealPlay =
      analysis.contact == null && (events[0]?.throwAt != null || events[0]?.tags?.length > 0)

    // Before contact on batted balls, or on ordinary pitches with no steal: hold behind catcher.
    if (analysis.contact == null && !stealPlay) return start
    const moveStart = stealPlay ? events[0].at : analysis.contact
    if (t <= moveStart) return start

    const liveBall = (ball ?? ballAt(play.ball, t)).clone()
    const sb = smoothBall(play, t, 0.22, moveStart)
    if (analysis.isHomeRun) followHomeRun(play, t, hitter, base, liveBall, sb)

    // Smoothly blend out from behind-the-catcher after contact (or steal throw) — no hard cut.
    const blendStart = stealPlay ? events[0].at : analysis.contact + 0.04
    const blendEnd = blendStart + (stealPlay ? 0.55 : 0.62)
    const u = ease(t, blendStart, blendEnd)

    // Smoothly blend toward the active fielder(s) making the play without any discrete switch.
    const focus = sb.clone()
    let fx = 0
    let fy = 0
    let fWeight = 0
    for (const e of events) {
      const arrive = ease(t, e.at - 1.5, e.at - 0.1)
      const leave =
        e.throwAt == null ? 0 : ease(t, e.throwAt - 0.25, e.throwAt + 0.35)
      const w = arrive * (1 - leave)
      if (w > 1e-4) {
        const p = actorRoot(play, e.actor, t, base)
        fx += p.x * w
        fy += p.y * w
        fWeight += w
      }
    }
    if (fWeight > 1e-4) {
      const pull = 0.72 * Math.min(1, fWeight)
      focus.x = lerp(focus.x, fx / fWeight, pull)
      focus.y = lerp(focus.y, fy / fWeight, pull)
    }

    // Detect action elsewhere (advancing runners, throws, coach signs) and hits.
    const elsewhere = actionElsewhereWeight(play, t, focus, events, base)
    const hitRamp = analysis.isHit ? ease(t, moveStart + 0.25, moveStart + 1.25) : 0
    const wide = clamp(Math.max(hitRamp, elsewhere, stealPlay ? 0.65 : 0), 0, 1)

    // Zoom in closer when a fielder is attempting to catch a fly ball (and action isn't elsewhere).
    // Wait until a high enough flight develops so low line drives don't zoom past the ball (#431).
    const first = events[0]
    let flyZoom = 0
    if (first && analysis.peakZ > 4.2 && (first.caughtInAir || !analysis.isHit)) {
      const arriveStart = Math.max(first.at - 1.75, moveStart + 0.55)
      const arriveEnd = Math.max(first.at - 0.12, arriveStart + 0.45)
      const arrive = ease(t, arriveStart, arriveEnd)
      const afterThrow =
        first.throwAt == null ? 0 : ease(t, first.throwAt - 0.3, first.throwAt + 0.35)
      flyZoom = arrive * (1 - afterThrow) * (1 - 0.75 * elsewhere)
    } else if (analysis.isFly && !analysis.isHomeRun) {
      // Uncaught fly ball before it drops: zoom in on the attempted catch, then pull back on bounce.
      const beforeDrop = 1 - ease(t, analysis.firstBounceAt - 0.35, analysis.firstBounceAt + 0.2)
      const midFlight = ease(t, moveStart + 0.7, moveStart + 2.0)
      flyZoom = 0.65 * midFlight * beforeDrop * (1 - 0.75 * elsewhere)
    }

    // If there is action elsewhere, bias aim smoothly toward the secondary runner/target base.
    const secondary = analysis.isHomeRun ? null : secondaryFocus(play, t, focus, events, base)
    if (secondary) {
      focus.x = lerp(focus.x, secondary.x, 0.24 * elsewhere)
      focus.y = lerp(focus.y, secondary.y, 0.24 * elsewhere)
    }

    // Compute follow target height: aim below high flies so turf & fielder stay anchored,
    // but track high enough that steep pop-ups never exit the top edge.
    const ballHeight = Math.max(0, liveBall.z)
    const smoothHeight = Math.max(0, sb.z)
    const drop = 9.0 * Math.tanh((0.36 * smoothHeight) / 9.0)
    const chaseTarget = new V(focus.x, focus.y, 0.85 + smoothHeight - drop)

    // Always-smooth camera direction out along the field from home plate (never flips near home).
    const dir = new V2(focus.x, Math.max(4.0, focus.y + 10.0)).normalize()

    // Distance, height and FOV respond cleanly to fly-catch zoom vs hit / action elsewhere.
    const back = lerp(lerp(18.5, 27.5, wide), 9.2, flyZoom) * fit
    const up = lerp(lerp(9.8, 15.2, wide), 4.6, flyZoom) + smoothHeight * (0.28 - 0.08 * flyZoom)
    let chaseFov = lerp(lerp(41, 46, wide), 31, flyZoom) + 6 * ease(ballHeight, 6, 22)

    // Position behind the play along the field line, biased slightly toward center of the diamond.
    const chasePos = new V(
      chaseTarget.x - dir.x * back - focus.x * 0.14 * (1 - 0.4 * flyZoom),
      chaseTarget.y - dir.y * back,
      Math.max(2.2, chaseTarget.z + up),
    )

    position.copy(start.position).lerp(chasePos, u)
    const uTarget = ease(t, blendStart, blendStart + (stealPlay ? 0.42 : 0.36))
    target.copy(start.target).lerp(chaseTarget, uTarget)
    fov = lerp(start.fov, chaseFov, u)

    // Final frustum safety on the blended pose so even sharp foul pop-ups on narrow
    // portrait viewports stay cleanly inside the frame at 60 Hz.
    const toBall = liveBall.clone().sub(position)
    const toTarget = target.clone().sub(position)
    const ballDist = toBall.length()
    const targetDist = toTarget.length()
    if (ballDist > 0.5 && targetDist > 0.5) {
      const cosAng = clamp(toBall.dot(toTarget) / (ballDist * targetDist), -1, 1)
      const angDeg = (Math.acos(cosAng) * 180) / Math.PI
      const limit = fov * 0.34 * Math.min(1, aspect)
      if (angDeg > limit) {
        const excess = clamp((angDeg - limit) / 18, 0, 1)
        target.lerp(liveBall, 0.55 * excess)
        fov = Math.min(62, fov + (angDeg - limit) * 1.4)
      }
    }
    return { position, target, fov }
  }

  // --- 3. Stands (3 spectator sub-angles: LF side, behind home, RF side) ---
  if (mode === 'stands-lf' || mode === 'stands-home' || mode === 'stands-rf') {
    const which = mode === 'stands-lf' ? 'lf' : mode === 'stands-rf' ? 'rf' : 'home'
    position.copy(standSeat(park, which))
    // Fixed natural spectator field of view from a real seat in the stands.
    fov = 48 * Math.max(1, 1.15 / aspect)

    // Base gaze during the pitch: look across the diamond taking in batter, catcher & pitcher.
    const baseLook =
      which === 'home' ? new V(0, 22, 1.1) : new V(which === 'lf' ? 2 : -2, 17, 1.1)

    const analysis = analyzePlay(play, events)
    const moveStart =
      analysis.contact ?? (events[0]?.throwAt != null ? events[0].at : null)
    if (play.ball?.length && moveStart != null && t > moveStart) {
      // Spectator stays in their seat and naturally turns their head to watch the play.
      const sb = smoothBall(play, t, 0.28, moveStart)
      const turnWeight = ease(t, moveStart + 0.08, moveStart + 0.85)
      // Cap gaze height so the spectator keeps the field & players anchored in view.
      const playLook = new V(sb.x, sb.y, clamp(0.9 + sb.z * 0.32, 0.9, 8.5))
      const panFactor = which === 'home' ? 0.58 : 0.66
      target.copy(baseLook).lerp(playLook, panFactor * turnWeight)
    } else {
      target.copy(baseLook)
    }
    return { position, target, fov }
  }

  // --- 4. Birds-eye view: static zoomed-out whole-field overview ---
  // Lower POV and slightly raised tilt vs the old high overhead so the entire field
  // (catcher through outfield wall + partial centerfield bleachers) fills the frame cleanly.
  const extentScale = Math.max(metrics.cf / 121.92, metrics.maxWidth / 71.1)
  const wide = Math.max(1, 1.66 / aspect)
  const targetY = 41 * extentScale
  position.set(0, targetY - 86 * extentScale * wide, 50 * extentScale * wide)
  target.set(0, targetY, 0)
  fov = 40
  return { position, target, fov }
}
