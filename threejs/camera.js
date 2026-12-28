import { PerspectiveCamera, Vector2 as V2, Vector3 as V } from 'three'
import { moverMotion } from './change-steps.js'
import { crest, glide, PATH_STEP, planPath, planSteps } from './camera-path.js'
import { CLOSE_VIEW, closeFrame } from './close-play.js'
import { flyCallAt } from './events.js'
import { FIELDER_VIEW, fielderFrame, fielderShot } from './fielder-camera.js'
import { HIGH_PLATE_MOUNT, HIGH_PLATE_VIEW, highPlateStartFrame } from './high-plate.js'
import { clamp, ease, lerp } from './motion.js'
import { overheadFrame } from './overhead.js'
import { plateTimes, runnerWatch, watchRows } from './runner-watch.js'
import { standOutline } from './stands.js'
import { coachBox } from './third-coach.js'
import { approachTrack, ballAt, pitchEnd, poseAt } from './tracks.js'

const boxAspect = 1.28

// Map older play-report / saved-link camera names onto the core angles.
const LEGACY_VIEWS = {
  broadcast: 'broadcast',
  'broadcast-panels': 'broadcast-panels',
  'high-plate': HIGH_PLATE_VIEW,
  'high-behind-plate': HIGH_PLATE_VIEW,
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
  overhead: 'overhead',
  field: 'birds-eye',
  duel: 'broadcast',
  side: 'broadcast',
  portrait: 'broadcast',
  runner: 'broadcast',
  pitcher: 'broadcast',
  receiver: 'broadcast',
}

export function resolveView(name) {
  return FIELDER_VIEW.test(name) || CLOSE_VIEW.test(name) ? name : LEGACY_VIEWS[name] ?? null
}

// A man who has scored leaves the shot at the plate: follow him only as far
// as the simulator recorded him, not on his way to the dugout.
function runnerTrack(play, { id, track, recorded }, base) {
  return approachTrack({ id, track: recorded ?? track }, base, play.pitch)
}

function actorRoot(play, actor, t, base) {
  return poseAt(actor.fielding ? actor.track : runnerTrack(play, actor, base), t).position
}

function leadRunner(play) {
  return play.actors
    .filter((a) => !a.fielding && a.id !== play.batter)
    .sort((a, b) => a.track[0][1][0] - b.track[0][1][0])[0]
}

const runnerCameras = [null, [-4, 35, 6], [3, 14, 7], [3, 10, 6]]

// Keep one subject through the pitch, even while he breaks for the next
// base. Short highlight reels have tracks but no pre-pitch scorecard.
// `panels` are the boxes that lie over the picture ({ left, right, top, bottom }, down from its top).
export function runnerInset(play, t, shot, base, width, height, scoreBottom = 0, panels = []) {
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
  const top = (left) => {
    const gap = left ? (scoreBottom > 0 ? Math.ceil(scoreBottom) + 12 : 160) : 12
    return width < 560 ? 12 : Math.max(12, Math.round(height - h - gap))
  }
  const place = (left, y) => ({ x: left ? 12 : width - w - 12, y })
  const onLeft = start === 1
  const usual = place(onLeft, top(onLeft))
  // A note or a panel can lie there (#214). Then take the next corner that is free.
  const free = ({ x, y }) => !panels.some((p) =>
    p.left < x + w && p.right > x && p.top < height - y && p.bottom > height - y - h)
  const { x, y } = [usual, place(onLeft, 12), place(!onLeft, top(!onLeft)), place(!onLeft, 12)].find(free) ?? usual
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
    callAt: flyCallAt(firstEvent, contact),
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
    const track = runnerTrack(play, actor, base)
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

// How far the shot has moved from the ball onto the man about to make the first
// play (0 to 1), closing on him as the ball arrives.
function fielderPull(first, { contact }, t) {
  if (!first) return 0
  const from = Math.max((contact ?? first.at - 1.6) + 0.1, first.at - 1.9)
  return 0.8 * ease(t, from, Math.max(from + 0.4, first.at - 0.2))
}

// The same for a man who called for the ball: he has the shot by the time he calls.
function callerPull(first, { contact, callAt, isHighPopup }, t) {
  if (!first || contact == null) return 0
  const start = contact + 0.1
  if (isHighPopup) return ease(t, start, start + 0.85)
  return callAt == null ? 0 : ease(t, Math.max(start, callAt - 1.4), callAt)
}

// The one man or spot the shot is about: the ball, then the man making the
// play, then each man the ball goes to. The shot passes between two men over
// the whole flight of the throw. It never jumps to the next play or turns back.
function playSubject(play, t, events, pull, start, base) {
  const point = start.clone()
  for (const [i, event] of events.entries()) {
    const man = actorRoot(play, event.actor, t, base).setZ(1)
    if (!i) {
      point.lerp(man, pull)
      continue
    }
    const leave = events[i - 1].throwAt ?? events[i - 1].at
    point.lerp(man, ease(t, leave, Math.max(event.at, leave + 0.6)))
  }
  const loose = looseThrow(events, t)
  return loose > 0 ? point.lerp(ballAt(play.ball, t), loose) : point
}

// True when any runner is close to the receiving bag or actively closing on it
// as the throw arrives (so Broadcast skips throws into an empty base).
function runnerAtBag(play, event) {
  const bag = event.bag
  if (!bag || !play?.actors?.length) return false
  for (const r of play.actors) {
    if (r.fielding) continue
    const p = poseAt(r.recorded ?? r.track, event.at).position.setZ(0)
    const toBag = bag.clone().setZ(0).sub(p)
    const d = toBag.length()
    if (d <= 3.0) return true
    const p0 = poseAt(r.recorded ?? r.track, event.at - 0.25).position.setZ(0)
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

// With a new pitcher Broadcast shows the old one from beside his dugout, then from behind
// home the new one as the bullpen gate opens. It goes back to see the old one leave the field.
const GATE_CUT_S = 0.6
const LAST_LOOK_S = 4
function pitcherShot({ pitchers: { old, relief }, specs }, since) {
  const cut = relief.depart - GATE_CUT_S
  const index = since < cut || since >= old.arrive - LAST_LOOK_S && since < old.arrive ? 0 : 1
  return {
    mode: 'broadcast-pitcher', index, dugout: specs[old.team],
    at: moverMotion(index ? relief : old, since).position,
  }
}

// After strike three, shoot the retiring hitter from his own dugout. The
// next man can still be waiting across the field. Cut to the other camera
// once he's walking instead of sweeping a tight lens through empty grass.
function batterShot({ walkUp, struck, specs }, since) {
  const shot = (man, side, index) => ({
    mode: 'broadcast-batter', index, dugout: specs[side], afterStrikeout: !!struck,
    at: moverMotion(man, since).position,
  })
  if (!struck) return shot(walkUp, walkUp.to.x < 0 ? 1 : 0, 0)
  // With a man on base he is on his way before this break starts. He still has his moment.
  const cut = Math.min(struck.arrive, Math.max(1.2, struck.depart + 1.6, walkUp.depart + .35))
  return since < cut ? shot(struck, struck.team, 0) : shot(walkUp, 1 - struck.team, 1)
}

// Stay on a man this long after he crosses the plate before a cut to a base.
const PLATE_HOLD_S = 0.35

export function shotAt(view, t, timing, events, play, sideChange = null) {
  const resolved = resolveView(view) ?? 'broadcast'
  if (FIELDER_VIEW.test(resolved)) {
    const shot = fielderShot(resolved, play, t, events, sideChange, cutAt)
    if (shot) return shot
  }
  if (resolved === 'birds-eye' || resolved === 'overhead') return { mode: resolved, index: 0 }
  if (resolved === 'stands-lf' || resolved === 'stands-home' || resolved === 'stands-rf')
    return { mode: resolved, index: 0 }
  if (resolved === 'action') return { mode: 'action', index: 0 }
  if (resolved === HIGH_PLATE_VIEW) return { mode: HIGH_PLATE_VIEW, index: 0 }
  if (sideChange && play && t > play.duration)
    return sideChange.walkUp && !sideChange.pitchers ? batterShot(sideChange, t - play.duration)
      : sideChange.pitchers ? pitcherShot(sideChange, t - play.duration)
      : { mode: 'broadcast-change', index: changeCamera(play) }

  // Broadcast: dynamic MLB TV director switching between real ballpark camera positions.
  // 1. Pickoff attempt: cut straight to the base camera framing pitcher, runner and bag.
  if (play?.pitch?.call === 'Pickoff') {
    const idx = events.length ? 0 : -1
    return { mode: 'broadcast-base', index: idx, pickoff: true }
  }

  // 2. Steal / pickoff tag play on a non-batted pitch: stay on Center Field until the
  //    pitch arrives, then show the throw and cut to the receiving base for the tag.
  //    When the pitch gets away from the catcher, the high camera shows him go after it.
  const away = play?.pitch?.loose?.at
  const stealPlay = !timing && (events[0]?.throwAt != null || events[0]?.tags?.length > 0)
  if (stealPlay || (away && events.length)) {
    if (t < (away ? Math.min(away + 1, events[0].at) : events[0].at)) return { mode: 'broadcast-pitch', index: 0 }
    if (away && t < events[0].at) return { mode: 'broadcast-high', index: 0 }
    if (events.length === 1) return { mode: stealPlay ? 'broadcast-base' : 'broadcast-high', index: 0 }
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
  //    When consecutive base plays are linked by a throw (e.g. a double play),
  //    cut straight from the first base camera to the next without flashing High Home.
  const isBasePlay = (i) => {
    const e = events[i]
    if (!e) return false
    const prev = i > 0 ? events[i - 1] : null
    return !!(
      e.tags?.length > 0 ||
      (play?.pivotSlide && e.actor.id === play.pivotSlide.fielder) ||
      (e.bag && prev?.throwAt != null && runnerAtBag(play, e))
    )
  }
  const nobodyOut = play?.pitch?.after?.outs != null && play.pitch.after.outs === play.pitch.before?.outs
  for (let i = 0; i < events.length; i++) {
    if (!isBasePlay(i)) continue
    const e = events[i]
    const prev = i > 0 ? events[i - 1] : null
    const chainedPrev = prev?.throwAt != null && isBasePlay(i - 1)
    const chainedToNextBag = e.throwAt != null && isBasePlay(i + 1) && !!events[i + 1].bag
    const isPivot = !!(
      play?.pivotSlide &&
      e.actor.id === play.pivotSlide.fielder &&
      e.at <= play.pivotSlide.at &&
      (e.throwAt ?? Infinity) >= play.pivotSlide.at
    )
    let startCut = chainedPrev
      ? cutAt(events, i - 1)
      : prev?.throwAt != null
        ? Math.max(Math.min(prev.throwAt + 0.16, (prev.throwAt + e.at) / 2), e.at - 0.56)
        : Math.max(timing.contact + 0.45, e.at - 0.52)
    const endCut = cutAt(events, i)
    // Let a man cross the plate before a cut to a base where nobody is put
    // out (#718). If the ball gets there first, the cut has nothing to show.
    if (nobodyOut && e.base !== 4 && !e.tags?.length) {
      for (const at of plateTimes(play, events[0].caughtInAir ? events[0].at : timing.contact))
        if (at + PLATE_HOLD_S > startCut && at <= endCut) startCut = at + PLATE_HOLD_S
      if (startCut > e.at) continue
    }
    if (t >= startCut && t <= endCut) {
      // If the receiver leaves the bag carrying the ball elsewhere (without tagging,
      // pivoting a double play, or throwing straight to another base), return to High Home.
      if (!isPivot && !chainedToNextBag && e.bag && !e.tags?.length && t > e.at + 0.25 &&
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
// A foul ball is followed into the side seats (Nathan 2026-12-23).
export const FOUL_PAN_LIMIT = (65 * Math.PI) / 180

// The limit for a window shape. A narrow window (a phone held upright) sees
// less to each side, so it turns farther to show the same corner of the field.
export function cornerLimit(aspect) {
  const reach = (shape) => {
    const fov = Math.min(HIGH_FOV.max, 20 * Math.max(1, boxAspect / shape))
    return Math.atan(Math.tan((fov * Math.PI) / 360) * shape)
  }
  return PAN_LIMIT + Math.max(0, reach(16 / 9) - reach(aspect))
}

// When a throw gets away from everyone, and how far the shot has gone over to
// the loose ball (0 to 1).
function looseThrow(events, t) {
  const at = events.at(-1)?.throwAt
  return at == null ? 0 : ease(t, at, at + 1)
}

// Smooth, monotonic limit on the pan bearing: unchanged inside the knee,
// easing into the limit and never past it.
export function panLimit(bearing, limit = PAN_LIMIT) {
  const a = Math.abs(bearing)
  if (a <= PAN_KNEE) return bearing
  const room = limit - PAN_KNEE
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

// --- Moving cameras: work out the whole move once, then read it at any time ---
const movingPlans = new WeakMap()
function movingPlan(play, events, mode, aspect, base, metrics, build) {
  const key = [mode, aspect, base, metrics.backY, events.length].join()
  let plans = movingPlans.get(play)
  if (!plans) movingPlans.set(play, (plans = {}))
  // One plan a camera is enough: a new window shape or park replaces it.
  if (plans[mode]?.key !== key) plans[mode] = { key, frame: build(play, events, aspect, base, metrics) }
  return plans[mode].frame
}

// How far (seconds, either way) the camera's hand smooths the aim, the lens
// and the tilt. Longer is calmer. Shorter follows a sharp turn more closely.
const PAN_REACH = 0.85
const ZOOM_REACH = 0.8
const TILT_REACH = 0.6
const LENS_LEAD = 0.45

// How far (seconds, either way) a turn to the runners is smoothed. It is a
// quicker move than the pans that follow the ball.
const WATCH_REACH = 0.6
// Never so close that the base he runs to is out of the picture.
const WATCH_MIN_FOV = 19
// The widest lens, for a narrow window such as a phone held upright.
const WATCH_MAX_FOV = 70
// The same for the wide shot as the ball comes in.
const STILL_MAX_FOV = 56

// The shot from the press box that holds the lead runner and the ball (#216):
// weight, bearing, tilt and lens, or null when no runner is on his way.
function watchHigh(play, events, analysis, aspect, base, mount, limitAt) {
  const watch = runnerWatch(play, events, analysis, base)
  if (!watch) return null
  const from = analysis.contact
  // Half the lens that puts an angle `off` the axis at `edge` of the frame.
  const half = (off, edge, shape = 1) => Math.atan(Math.tan(Math.min(1.2, off)) / edge / shape)
  // A narrow window needs a taller lens for the same width of field.
  const most = (Math.min(WATCH_MAX_FOV, HIGH_FOV.max * Math.max(1, 1.6 / aspect)) * Math.PI) / 360
  const bearing = (p) => Math.atan2(p.x - mount.x, p.y - mount.y)
  const tilt = (p) => Math.atan2(p.z - mount.z, Math.hypot(p.x - mount.x, p.y - mount.y))
  const fit = (points, limit) => {
    const middle = (of) => (Math.min(...points.map(of)) + Math.max(...points.map(of))) / 2
    const reach = (of, at) => Math.max(...points.map((p) => Math.abs(of(p) - at)))
    const pan = panLimit(middle(bearing), limit)
    const nod = middle(tilt)
    const lens = Math.max(half(reach(bearing, pan), 0.84, aspect), half(reach(tilt, nod), 0.8),
      (WATCH_MIN_FOV * Math.PI) / 360)
    return { pan, nod, lens }
  }
  // As an outfielder throws, pull back to one still shot of all the men on
  // their way, the batter too, and the ball (#218), unless they are too far apart.
  const degrees = (lens) => (lens * 360) / Math.PI
  const wide = watch.wide && fit(watch.wide.points, limitAt(play.duration))
  const still = wide && degrees(wide.lens) <= Math.min(STILL_MAX_FOV, degrees(most))
    ? [wide.pan, wide.nod, degrees(wide.lens)] : null
  const values = watchRows(watch, planSteps(from, play.duration), ({ runner, points }, t) => {
    let { pan, nod, lens } = fit(points, limitAt(t))
    if (lens > most) {
      // Too far apart for the widest lens, as on a phone held upright. Keep the runner,
      // or the ball once a throw has got past everyone.
      const side = 0.84 * Math.atan(Math.tan(most) * aspect)
      const kept = lerp(bearing(runner), bearing(ballAt(play.ball, t)), looseThrow(events, t))
      pan = clamp(pan, kept - side, kept + side)
      // The near ground at the bottom is stretched, so look a little lower than the middle.
      const high = 0.9 * most
      nod = clamp(nod - 0.05 * most, tilt(runner) - high, tilt(runner) + high)
    }
    return [pan, nod, degrees(Math.min(lens, most))]
  }, still)
  if (!values) return null
  const path = { from, values }
  const lens = crest({ from, values: values.map((v) => [v[3]]) }, 0.3)
  return (t) => {
    const [weight, bearing, tilt] = glide(path, t, WATCH_REACH)
    return { weight, bearing, tilt, fov: glide(lens, t, WATCH_REACH)[0] }
  }
}

// How far in front of the High Home camera a foul ball is last followed, in metres.
export const PRESS_BOX_M = 8

function planHigh(play, events, aspect, base, metrics) {
  const fit = Math.max(1, boxAspect / aspect)
  // Fixed press-box camera mount centered high behind home plate.
  const mount = new V(0, metrics.backY - 9.0, 19.8)
  const hitter = play.actors.find((a) => a.id === play.batter)
  const analysis = analyzePlay(play, events, mount)
  const first = events[0]
  const contact = analysis.contact ?? first?.at ?? 0
  const release = first?.throwAt ?? Infinity
  const bearingOf = (p) => Math.atan2(p.x - mount.x, p.y - mount.y)
  const rangeOf = (p) => Math.max(8, Math.hypot(p.x - mount.x, p.y - mount.y))
  // A foul that goes back over the press box is out of sight. Look on at where it was last seen.
  let gone = Infinity
  if (analysis.isFoul)
    for (let t = contact; t < play.duration && gone === Infinity; t += 1 / 30)
      if (ballAt(play.ball, t).y < mount.y + PRESS_BOX_M) gone = t
  const balls = (now) => {
    const t = Math.min(now, gone)
    const live = ballAt(play.ball, Math.max(t, contact))
    const smooth = smoothBall(play, Math.max(t, contact), 0.24, contact)
    // Come down with it as it falls behind the camera.
    if (now > gone) live.z = smooth.z = Math.min(live.z, ballAt(play.ball, now).z)
    if (analysis.isHomeRun) followHomeRun(play, t, hitter, base, live, smooth)
    return { live, smooth }
  }
  // On a high fair or foul pop fly, stay on the fielder who called for it
  // instead of tilting into empty sky and dropping him out the bottom (#569).
  const popupAt = (t) => analysis.isHighPopup
    ? ease(t, contact + 0.1, contact + 0.95) * (1 - ease(t, release - 0.35, release + 0.25)) : 0
  // On a gap hit hold both routes as the ball leaves the infield, then ease
  // onto the glove. Reopen for the return as the ball leaves his hand.
  const chaseAt = (t) => analysis.backup
    ? ease(t, contact + 0.4, contact + 1.15) * (1 - ease(t, release - 0.55, release + 0.1)) : 0
  const tightenAt = (t) => ease(t, (first?.at ?? 0) - 1.5, first?.at ?? 0)

  const pullAt = (t) => Math.max(fielderPull(first, analysis, t), callerPull(first, analysis, t))

  const corner = cornerLimit(aspect)
  const limitAt = (t) => analysis.isFoul ? FOUL_PAN_LIMIT : lerp(corner, FOUL_PAN_LIMIT, looseThrow(events, t))

  // 1. Where to aim along the ground, and what else is going on.
  const aims = planPath(contact, play.duration, (t) => {
    const { smooth } = balls(t)
    const popup = popupAt(t)
    const chase = chaseAt(t)
    const pull = pullAt(t)
    const ground = playSubject(play, t, events, pull, smooth, base)
    if (chase > 0) {
      const middle = actorRoot(play, first.actor, t, base).lerp(actorRoot(play, analysis.backup, t, base), 0.5)
      ground.lerp(middle, 0.48 * chase * (1 - tightenAt(t)))
    }
    const elsewhere = analysis.isHomeRun ? 0 : actionElsewhereWeight(play, t, ground, events, base)
    const secondary = elsewhere > 0 ? secondaryFocus(play, t, ground, events, base) : null
    // Lean toward the runners only while nobody has the play in hand.
    if (secondary) ground.lerp(secondary, 0.16 * elsewhere * (1 - chase) * (1 - popup) * (1 - 0.6 * pull))
    const lean = 0.3 * (1 - popup)
    return [ground.x, ground.y, lerp(ground.x, smooth.x, lean), lerp(ground.y, smooth.y, lean), elsewhere]
  })
  const aimAt = (t) => {
    const [gx, gy, ax, ay, elsewhere] = glide(aims, t, PAN_REACH)
    const ground = new V(gx, gy, 0.9)
    const aim = new V(ax, ay, 0.9)
    // Stop the pan at a fixed bearing toward each corner (Nathan 2026-12-21).
    // Past that point the ball and fielder move across the frame instead of the
    // camera turning to keep them centered, so it never swings into the side stands.
    // Only a foul ball or a throw that gets away is followed there.
    const bearing = panLimit(bearingOf(aim), limitAt(t))
    return { ground, range: rangeOf(ground), distance: rangeOf(aim), bearing, elsewhere }
  }
  // Vertical angles from the mount to the turf, the men and the ball.
  const angles = (live, range) => {
    const feet = Math.atan2(-mount.z, range)
    const head = Math.atan2(2.1 - mount.z, range)
    const ball = Math.atan2(live.z - mount.z, rangeOf(live))
    return { feet, head, ball }
  }

  // 2. The lens. It starts close right after contact (Nathan 2026-12-21: "zoom
  // in after ball is hit"), tightens on outfield catches and opens a little for
  // hits and runners. It opens further only to hold the ball and the fielders.
  const lens = planPath(contact, play.duration, (t) => {
    const { live } = balls(t)
    const { ground, range, bearing, elsewhere } = aimAt(t)
    const popup = popupAt(t)
    const chase = chaseAt(t)
    const settle = ease(t, contact + 0.22, contact + 1.35)
    const catching = first?.caughtInAir
      ? Math.max(ease(t, first.at - 1.3, first.at - 0.05), 0.65 * popup) *
        (1 - ease(t, release - 0.25, release + 0.3))
      : 0
    let style = lerp(HIGH_FOV.contact, HIGH_FOV.tight, settle * (0.4 + 0.4 * ease(range, 36, 128) + 0.2 * catching))
    if (analysis.isHomeRun) style = lerp(style, HIGH_FOV.tight, settle)
    else style = lerp(style, HIGH_FOV.open,
      Math.max(analysis.isHit ? 0.55 : 0, elsewhere * 0.78 * ease(elsewhere, 0.1, 0.4)))
    style = lerp(style, HIGH_FOV.tight, chase * tightenAt(t))

    const { feet, head, ball } = angles(live, range)
    const span = Math.max(0, lerp(Math.max(head, ball), head, popup) - feet)
    const tall = (((span + 0.085) * 180) / Math.PI) / 0.72
    let off = Math.max(Math.abs(bearingOf(ground) - bearing), (1 - popup) * Math.abs(bearingOf(live) - bearing))
    const men = chase > 0 ? [first.actor, analysis.backup] : []
    for (const man of men) off = Math.max(off, chase * Math.abs(bearingOf(actorRoot(play, man, t, base)) - bearing))
    if (first) {
      const pull = pullAt(t) * (1 - ease(t, release, release + 0.4))
      off = Math.max(off, pull * Math.abs(bearingOf(actorRoot(play, first.actor, t, base)) - bearing))
    }
    const across = (2 * Math.atan(Math.tan(Math.min(0.8, off / 0.82 + 0.03)) / Math.max(0.6, aspect)) * 180) / Math.PI
    return [clamp(Math.max(style * fit, tall, across), HIGH_FOV.tight - 1.5, HIGH_FOV.max)]
  })
  const held = crest(lens, LENS_LEAD)
  // Come up from the pitch on the close lens, then let it open for what is ahead.
  const lensAt = (t) => {
    const [fov] = glide(held, t, ZOOM_REACH)
    const early = Math.max(0, fov - HIGH_FOV.contact * fit)
    return fov - early * (1 - ease(t, contact + 0.25, contact + 1.1))
  }

  // 3. The tilt: down toward the field, raised only as much as needed to keep a
  // high fly inside the upper part of the frame. On a high pop fly it settles on
  // the calling fielder instead.
  const tilts = planPath(contact, play.duration, (t) => {
    const { live } = balls(t)
    const { range, bearing } = aimAt(t)
    const popup = popupAt(t)
    const half = (lensAt(t) * Math.PI) / 360
    const { feet, head, ball } = angles(live, range)
    const span = Math.max(0, lerp(Math.max(head, ball), head, popup) - feet)
    // A high popup can pass above the press box. Account for the fixed pan
    // when computing its vertical angle in the camera plane.
    const depth = rangeOf(live) * Math.cos(bearingOf(live) - bearing)
    const elevation = live.z > mount.z ? Math.atan2(live.z - mount.z, Math.max(1, depth)) : ball
    const field = feet + 0.35 * Math.min(span, half * 0.9)
    const man = Math.atan2(1.1 - mount.z, range)
    return [clamp(lerp(Math.max(field, elevation - half * 0.76), man, popup), -0.95, 1.25)]
  })

  const watching = watchHigh(play, events, analysis, aspect, base, mount, limitAt)
  return (t) => {
    let { bearing, distance } = aimAt(t)
    const [tilt] = glide(tilts, t, TILT_REACH)
    let height = Math.max(0, mount.z + distance * Math.tan(tilt))
    let fov = lensAt(t)
    // Turn to the runners and the throw. Both shots hold the ball, so every
    // step between them does too.
    const seen = watching?.(t)
    if (seen?.weight > 0) {
      const slope = lerp(Math.atan2(height - mount.z, distance), seen.tilt, seen.weight)
      bearing = lerp(bearing, seen.bearing, seen.weight)
      fov = lerp(fov, seen.fov, seen.weight)
      if (slope < 0) distance = Math.min(distance, mount.z / Math.tan(-slope))
      height = mount.z + distance * Math.tan(slope)
    }
    const target = new V(
      mount.x + distance * Math.sin(bearing),
      mount.y + distance * Math.cos(bearing),
      height,
    )
    return { position: mount.clone(), target, fov }
  }
}

const ACTION_REACH = 0.85
const ACTION_FOV = 62 // the widest lens, in degrees
const ACTION_TURN = 0.7
const CALLER_TURN = 0.35
const SAVE_REACH = 0.4

// The same for the Action cam: from the home side, just far enough back for
// the lead runner, the ball and the man with it.
const WATCH_FOV = 46
// A runner near the camera moves fast across the frame, so stand a little farther back.
const WATCH_ROOM = 4
const WATCH_DIP = Math.atan(0.42)
// Metres that the camera flies to this shot or back for each second of smoothing
// either way, at most. At 60 pictures a second it then moves about 1.4 m a picture.
const WATCH_PACE = 75
function watchAction(play, events, analysis, aspect, base, metrics, placeAt) {
  const watch = runnerWatch(play, events, analysis, base)
  if (!watch) return null
  const from = analysis.contact
  const up = Math.tan((WATCH_FOV * Math.PI) / 360) * 0.8
  const across = Math.tan((WATCH_FOV * Math.PI) / 360) * Math.min(1.6, aspect) * 0.84
  const frame = (points) => {
    const middle = points.reduce((sum, p) => sum.add(p), new V()).divideScalar(points.length)
    const flat = new V(middle.x * 0.6, Math.max(12, middle.y + 30), 0).normalize()
    const look = flat.clone().multiplyScalar(Math.cos(WATCH_DIP)).setZ(-Math.sin(WATCH_DIP))
    const right = new V(flat.y, -flat.x, 0)
    const top = right.clone().cross(look)
    // Move back along the line of sight until each point is inside the frame.
    const fit = (axis, room) => {
      const plus = Math.max(...points.map((p) => p.dot(axis) - room * p.dot(look)))
      const minus = Math.max(...points.map((p) => -p.dot(axis) - room * p.dot(look)))
      return { at: (plus - minus) / 2, depth: -(plus + minus) / (2 * room) }
    }
    const h = fit(right, across), v = fit(top, up)
    const depth = Math.min(h.depth, v.depth, middle.dot(look) - 19) - WATCH_ROOM
    const place = right.clone().multiplyScalar(h.at).addScaledVector(top, v.at).addScaledVector(look, depth)
    // Stay in front of the stands behind home, and open the lens instead.
    const y = Math.max(place.y, metrics.backY + 1.6)
    place.y = y
    place.z = clamp(place.z, 7, 34)
    const aim = right.clone().multiplyScalar(h.at).addScaledVector(top, v.at).addScaledVector(look, middle.dot(look))
    // Too close now for a high throw and the man at the plate: that takes a wider lens.
    const ahead = aim.clone().sub(place).normalize()
    const over = right.clone().cross(ahead)
    const wide = Math.max(...points.map((p) => {
      const to = p.clone().sub(place)
      const deep = Math.max(1, to.dot(ahead))
      return Math.max(Math.abs(to.dot(over)) / (0.8 * deep), Math.abs(to.dot(right)) / (0.84 * Math.min(1.6, aspect) * deep))
    }))
    const lens = Math.max(WATCH_FOV, Math.min(62, (Math.atan(wide) * 360) / Math.PI))
    return [...place.toArray(), ...aim.toArray(), lens * Math.max(1, boxAspect / aspect)]
  }
  // Behind a lead runner this camera follows him, not the batter. In a narrow
  // window the still shot must at least hold the ball.
  const holds = ([x, y, z, ax, ay, az, fov]) => {
    const camera = new PerspectiveCamera(Math.min(62, fov), aspect)
    camera.up.set(0, 0, 1)
    camera.position.set(x, y, z)
    camera.lookAt(ax, ay, az)
    camera.updateMatrixWorld()
    return watch.wide.ball.every((p) => {
      const at = p.clone().project(camera)
      return at.z < 1 && Math.max(Math.abs(at.x), Math.abs(at.y)) < 0.95
    })
  }
  const shot = watch.wide?.trailing && frame(watch.wide.points)
  const still = shot && holds(shot) ? shot : null
  const values = watchRows(watch, planSteps(from, play.duration), ({ points }) => frame(points), still)
  if (!values) return null
  // How far he has to fly to this shot or back: a long way takes more time.
  const far = Math.max(0, ...values.map(([weight, x, y, z], i) => {
    if (!i || weight === values[i - 1][0]) return 0
    return new V(x, y, z).distanceTo(placeAt(from + i * PATH_STEP))
  }))
  const reach = Math.max(ACTION_REACH, far / WATCH_PACE)
  const weights = { from, values: values.map(([weight]) => [weight]) }
  return (t) => [glide(weights, t, reach)[0], ...glide({ from, values }, t, ACTION_REACH).slice(1)]
}

function planAction(play, events, aspect, base, metrics) {
  const fit = Math.max(1, boxAspect / aspect)
  const hitter = play.actors.find((a) => a.id === play.batter)
  const side = Math.sign(hitter.track[0][1][0]) || 1
  const start = actionStartFrame(side, aspect, metrics)
  const analysis = analyzePlay(play, events)
  const first = events[0]
  const steal = analysis.contact == null
  const from = steal ? first.at : analysis.contact
  const balls = (t) => {
    const live = ballAt(play.ball, t)
    const smooth = smoothBall(play, t, 0.22, from)
    if (analysis.isHomeRun) followHomeRun(play, t, hitter, base, live, smooth)
    return { live, smooth }
  }

  // 1. The place, aim and lens the play asks for, moment by moment.
  const moves = planPath(from, play.duration, (t) => {
    const { live, smooth } = balls(t)
    // Leave from behind the catcher after contact (or the steal throw).
    const away = ease(t, from + (steal ? 0 : 0.04), from + (steal ? 0.6 : 0.85))
    const turn = ease(t, from + (steal ? 0 : 0.04), from + (steal ? 0.45 : 0.45))

    // This camera is close to the play, so it travels with the ball. Running
    // ahead to the fielder would leave a fly behind the lens.
    const pull = fielderPull(first, analysis, t)
    const focus = playSubject(play, t, events, 0.9 * pull, smooth, base)

    // Detect action elsewhere (advancing runners, throws, coach signs) and hits.
    const elsewhere = actionElsewhereWeight(play, t, focus, events, base)
    const hit = analysis.isHit ? ease(t, from + 0.25, from + 1.25) : 0
    const wide = clamp(Math.max(hit, elsewhere, steal ? 0.65 : 0), 0, 1)

    // Zoom in closer when a fielder is attempting to catch a fly ball (and action isn't elsewhere).
    // Wait until a high enough flight develops so low line drives don't zoom past the ball (#431).
    let fly = 0
    if (first && analysis.peakZ > 4.2 && (first.caughtInAir || !analysis.isHit)) {
      const arrive = Math.max(first.at - 1.75, from + 0.55)
      const leave = first.throwAt == null ? 0 : ease(t, first.throwAt - 0.3, first.throwAt + 0.35)
      fly = ease(t, arrive, Math.max(first.at - 0.12, arrive + 0.45)) * (1 - leave) * (1 - 0.75 * elsewhere)
    } else if (analysis.isFly && !analysis.isHomeRun) {
      // Uncaught fly ball before it drops: zoom in on the attempted catch, then pull back on bounce.
      const beforeDrop = 1 - ease(t, analysis.firstBounceAt - 0.35, analysis.firstBounceAt + 0.2)
      fly = 0.65 * ease(t, from + 0.7, from + 2.0) * beforeDrop * (1 - 0.75 * elsewhere)
    }

    // Lean toward the runners only while nobody has the play in hand.
    const secondary = analysis.isHomeRun ? null : secondaryFocus(play, t, focus, events, base)
    if (secondary) {
      const lean = 0.16 * elsewhere * (1 - 0.6 * pull)
      focus.x = lerp(focus.x, secondary.x, lean)
      focus.y = lerp(focus.y, secondary.y, lean)
    }

    // Aim below high flies so turf and fielder stay anchored, but track high
    // enough that steep pop-ups never exit the top edge.
    const height = Math.max(0, smooth.z)
    const aim = new V(focus.x, focus.y, 0.85 + height - 9.0 * Math.tanh((0.36 * height) / 9.0))
    // Always look out along the field from home plate (never flips near home).
    const dir = new V2(focus.x, Math.max(4.0, focus.y + 10.0)).normalize()
    const back = lerp(lerp(18.5, 27.5, wide), 9.2, fly) * fit
    const up = lerp(lerp(9.8, 15.2, wide), 4.6, fly) + height * (0.28 - 0.08 * fly)
    // Behind the play along the field line, biased slightly toward the middle of the diamond.
    const place = new V(
      aim.x - dir.x * back - focus.x * 0.14 * (1 - 0.4 * fly),
      aim.y - dir.y * back,
      Math.max(2.2, aim.z + up),
    )
    // Turn, without traveling, toward a man who has called for it.
    const called = CALLER_TURN * callerPull(first, analysis, t) * (1 - ease(t, first?.at ?? 0, (first?.at ?? 0) + 0.5))
    if (called > 0) {
      const man = actorRoot(play, first.actor, t, base)
      aim.x = lerp(aim.x, man.x, called)
      aim.y = lerp(aim.y, man.y, called)
    }
    const position = start.position.clone().lerp(place, away)
    const target = start.target.clone().lerp(aim, turn)
    const lens = lerp(lerp(41, 46, wide), 31, fly) + 6 * ease(live.z, 6, 22)
    return [...position.toArray(), ...target.toArray(), lerp(start.fov, lens, away)]
  })
  const watching = steal ? null : watchAction(play, events, analysis, aspect, base, metrics,
    (t) => new V(...glide(moves, t, ACTION_REACH, true)))
  const moveAt = (t) => {
    let v = glide(moves, t, ACTION_REACH, true)
    const [weight, ...seen] = watching?.(t) ?? [0]
    if (weight > 0) v = v.map((x, i) => lerp(x, seen[i], weight))
    return { position: new V(v[0], v[1], v[2]), target: new V(v[3], v[4], v[5]), fov: v[6] }
  }

  // 2. Turn the smoothed shot toward a ball that would leave it, and open the
  // lens, so even sharp foul pop-ups on narrow portrait viewports stay inside.
  // Turn by angle: pulling the aim point toward a ball beside the camera spins it.
  const saves = planPath(from, play.duration, (t) => {
    const { live } = balls(t)
    const { position, target, fov } = moveAt(t)
    const look = target.clone().sub(position).normalize()
    const ball = live.clone().sub(position)
    const distance = ball.length()
    const off = look.angleTo(ball)
    const lens = Math.min(ACTION_FOV, fov) // as it is drawn
    const over = Math.max(0, off - (lens * Math.PI / 180) * 0.34 * Math.min(1, aspect)) *
      ease(distance, 1, 6)
    // The lens opens only to ACTION_FOV: turn by all that it cannot take in.
    const room = 0.5 * (ACTION_FOV - lens) * (Math.PI / 180) * Math.min(1, aspect)
    if (over > 0) look.applyAxisAngle(look.clone().cross(ball).normalize(), Math.max(ACTION_TURN * over, over - room))
    // Under a high pop-up, open far enough for the man who called for it too.
    const call = callerPull(first, analysis, t) * (1 - ease(t, first?.at ?? 0, (first?.at ?? 0) + 0.5))
    let man = 0
    if (call > 0) {
      const body = actorRoot(play, first.actor, t, base).setZ(1).sub(position)
      man = call * Math.max(0, 2 * look.angleTo(body) / 0.8 - (fov * Math.PI) / 180)
    }
    return [look.x, look.y, look.z, (Math.max(over, man) * 180) / Math.PI]
  })
  const opens = crest({ from, values: saves.values.map((v) => [v[3]]) }, 0.2)
  return (t) => {
    const { position, target, fov } = moveAt(t)
    const [x, y, z] = glide(saves, t, SAVE_REACH)
    const [open] = glide(opens, t, SAVE_REACH)
    // Both look ahead, so let them in gently as the camera leaves the catcher.
    const begin = ease(t, from, from + SAVE_REACH)
    const look = target.clone().sub(position)
    const distance = look.length()
    look.divideScalar(distance).lerp(new V(x, y, z).normalize(), begin).normalize()
    return { position, target: position.clone().addScaledVector(look, distance), fov: Math.min(ACTION_FOV, fov + begin * open) }
  }
}

// High Behind Plate center panel after contact or steal throw: stays on the
// safe behind-home-plate vertical axis (never crossing the backstop or netting),
// rises gently for a tabletop view of deeper plays, and smoothly pans/tilts/zooms
// to follow the batted ball, fielders, throws, and runners inside the center panel.
function planHighPlate(play, events, aspect, base, metrics) {
  const start = highPlateStartFrame(aspect, metrics)
  const mountBase = start.position.clone()
  const hitter = play.actors.find((a) => a.id === play.batter)
  const analysis = analyzePlay(play, events, mountBase)
  const first = events[0]
  const steal = analysis.contact == null
  const from = steal ? (pitchEnd(play, events) ?? first?.at ?? 0) : analysis.contact
  const release = first?.throwAt ?? Infinity
  const safeAspect = Math.max(0.45, aspect)

  // Stop chasing a foul that goes back past the behind-home perch.
  let gone = Infinity
  if (analysis.isFoul) {
    for (let t = from; t < play.duration && gone === Infinity; t += 1 / 30) {
      if (ballAt(play.ball, t).y < mountBase.y + 4) gone = t
    }
  }
  const balls = (now) => {
    const t = Math.min(now, gone)
    const live = ballAt(play.ball, Math.max(t, from))
    const smooth = smoothBall(play, Math.max(t, from), 0.24, from)
    if (now > gone) live.z = smooth.z = Math.min(live.z, ballAt(play.ball, now).z)
    if (analysis.isHomeRun) followHomeRun(play, t, hitter, base, live, smooth)
    return { live, smooth }
  }

  const popupAt = (t) =>
    analysis.isHighPopup
      ? ease(t, from + 0.12, from + 0.9) * (1 - ease(t, release - 0.35, release + 0.25))
      : 0
  const pullAt = (t) => Math.max(fielderPull(first, analysis, t), callerPull(first, analysis, t))
  const startLook = start.target.clone().sub(start.position)
  const startRange = Math.hypot(startLook.x, startLook.y)
  const startTilt = Math.atan2(startLook.z, startRange)
  const corner = cornerLimit(safeAspect)
  const limitAt = (t) => (analysis.isFoul ? FOUL_PAN_LIMIT : lerp(corner, FOUL_PAN_LIMIT, looseThrow(events, t)))

  const moves = planPath(from, play.duration, (t) => {
    const { live, smooth } = balls(t)
    const popup = popupAt(t)
    const pull = pullAt(t)
    const ground = playSubject(play, t, events, pull, smooth, base)
    const elsewhere = analysis.isHomeRun ? 0 : actionElsewhereWeight(play, t, ground, events, base)
    const secondary = elsewhere > 0 ? secondaryFocus(play, t, ground, events, base) : null
    if (secondary) ground.lerp(secondary, 0.16 * elsewhere * (1 - popup) * (1 - 0.6 * pull))

    const lean = 0.28 * (1 - popup)
    const ax = lerp(ground.x, smooth.x, lean)
    const ay = lerp(ground.y, smooth.y, lean)
    const range = Math.max(8, Math.hypot(ax - mountBase.x, ay - mountBase.y))
    // Lift gently as the play deepens into the outfield while staying inside foul territory.
    const lift = ease(t, from + 0.12, from + 1.1) * ease(range, 20, 56)
    const camZ = lerp(start.position.z, HIGH_PLATE_MOUNT.postHeight, lift)
    const bearing = panLimit(Math.atan2(ax - mountBase.x, ay - mountBase.y), limitAt(t))

    const liveRange = Math.max(6, Math.hypot(live.x - mountBase.x, live.y - mountBase.y))
    const feet = Math.atan2(-camZ, range)
    const head = Math.atan2(2.1 - camZ, range)
    const ballElev = Math.atan2(live.z - camZ, liveRange)
    const span = Math.max(0, lerp(Math.max(head, ballElev), head, popup) - feet)

    const settle = ease(t, from + 0.15, from + 1.25)
    const baseStyle = lerp(start.fov, analysis.isHit || elsewhere > 0.35 ? 36 : 28, settle * ease(range, 24, 95))
    const tall = (((span + 0.09) * 180) / Math.PI) / 0.74
    const off = Math.max(
      Math.abs(Math.atan2(ground.x - mountBase.x, ground.y - mountBase.y) - bearing),
      (1 - popup) * Math.abs(Math.atan2(live.x - mountBase.x, live.y - mountBase.y) - bearing),
    )
    const across = (2 * Math.atan(Math.tan(Math.min(0.85, off / 0.8 + 0.03)) / safeAspect) * 180) / Math.PI
    const fov = clamp(Math.max(baseStyle, tall, across), 22, 56)

    const half = (fov * Math.PI) / 360
    const field = feet + 0.36 * Math.min(span, half * 0.9)
    const man = Math.atan2(1.1 - camZ, range)
    const tilt = clamp(lerp(Math.max(field, ballElev - half * 0.74), man, popup), -0.88, 1.15)
    return [camZ, bearing, tilt, range, fov]
  })
  const heldFov = crest({ from, values: moves.values.map((v) => [v[4]]) }, 0.35)

  return (t) => {
    const [camZ, bearing, tilt, range] = glide(moves, t, PAN_REACH)
    const [fov] = glide(heldFov, t, ZOOM_REACH)
    const begin = ease(t, from, from + (steal ? 0.45 : 0.6))
    const z = lerp(start.position.z, camZ, begin)
    const b = lerp(0, bearing, begin)
    const p = lerp(startTilt, tilt, begin)
    const d = lerp(startRange, range, begin)
    const position = new V(mountBase.x, mountBase.y, z)
    const target = new V(mountBase.x + d * Math.sin(b), mountBase.y + d * Math.cos(b), Math.max(0, z + d * Math.tan(p)))
    return { position, target, fov: lerp(start.fov, fov, begin) }
  }
}

// Compute camera framing (position, target, fov) in simulation coordinates (+X RF, +Y CF, +Z up).
export function framing(play, t, shot, aspect, events, { base = 27.432, park, orbit } = {}) {
  const { mode, index } = shot
  if (mode === 'fielder') return fielderFrame(shot, aspect, park, orbit)
  if (mode === 'close') return closeFrame(shot.angle, t, aspect)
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
    // A taller phone view must not look below the grass at the near plane.
    fov = Math.min(PITCH_FOV * fit, 3)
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

  // --- 1A''. Broadcast: the old pitcher on his way out, then the new one on his way in ---
  if (mode === 'broadcast-pitcher') {
    const { at, dugout } = shot
    if (index) position.set(0, metrics.backY - 8.5, 16.5)
    else position.copy(dugout.mid).addScaledVector(dugout.awayAlong, dugout.length / 2 + 2)
      .addScaledVector(dugout.face, 2.5).setZ(2.4)
    // The banner covers the bottom of the picture.
    target.copy(at).setZ(0.75)
    const height = index ? 5.5 : 4.2
    const wide = 2 * Math.atan(height / 2 / position.distanceTo(target)) * 180 / Math.PI
    return { position, target, fov: Math.min(50, wide * fit) }
  }

  // --- 1A'''. Broadcast: the next hitter walks to the plate ---
  if (mode === 'broadcast-batter') {
    const { at, dugout } = shot
    position.copy(dugout.mid).addScaledVector(dugout.awayAlong, dugout.length / 2 + 2)
      .addScaledVector(dugout.face, 2.5).setZ(2.6)
    // Give the helmet and carried bat room on the walk off and the cut back.
    target.copy(at).setZ(shot.afterStrikeout ? 1.1 : 0.95)
    const height = shot.afterStrikeout ? 2.65 : 2.1
    const wide = 2 * Math.atan(height / position.distanceTo(target)) * 180 / Math.PI
    return { position, target, fov: Math.min(50, wide * fit) }
  }

  // --- 1B. Broadcast: High Home tripod pan & zoom camera (Camera 2) ---
  if (mode === 'broadcast-high')
    return movingPlan(play, events, mode, aspect, base, metrics, planHigh)(t)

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
        // Pick the side once, from where he takes the ball. Reading it every
        // frame threw the camera across the infield as he crossed the bag.
        const camSide = event.actor && actorRoot(play, event.actor, event.at, base).x >= 0 ? -1 : 1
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
      analysis.contact == null &&
      (events[0]?.throwAt != null || events[0]?.tags?.length > 0 || play.pitch?.loose != null)

    // Before contact on batted balls, or on ordinary pitches with no steal: hold behind catcher.
    if (analysis.contact == null && !stealPlay) return start
    const moveStart = stealPlay ? pitchEnd(play, events) : analysis.contact
    if (t <= moveStart) return start

    return movingPlan(play, events, 'action', aspect, base, metrics, planAction)(t)
  }

  // --- 2B. High Behind Plate: classic three-panel central behind-home-plate camera ---
  if (mode === HIGH_PLATE_VIEW) {
    const start = highPlateStartFrame(aspect, metrics)
    if (!play.ball?.length) return start

    const analysis = analyzePlay(play, events, start.position)
    const stealPlay =
      analysis.contact == null &&
      (events[0]?.throwAt != null || events[0]?.tags?.length > 0 || play.pitch?.loose != null)

    if (analysis.contact == null && !stealPlay) return start
    const moveStart = stealPlay ? pitchEnd(play, events) : analysis.contact
    if (moveStart == null || t <= moveStart) return start

    return movingPlan(play, events, HIGH_PLATE_VIEW, aspect, base, metrics, planHighPlate)(t)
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
      analysis.contact ??
      (events[0]?.throwAt != null || play.pitch?.loose ? pitchEnd(play, events) : null)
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

  // --- 4A. Straight down on the field, to check routes ---
  if (mode === 'overhead')
    return overheadFrame(play, t, events, analyzePlay(play, events).contact, aspect, { base, park })

  // --- 4B. Birds-eye view: static zoomed-out whole-field overview ---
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
