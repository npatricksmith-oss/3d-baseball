import { Vector3 as V } from 'three'
import { shoulderCap } from './arms.js'
import { forward } from './axes.js'
import { swingArm } from './bat-arm.js'
import { DOWN, FRONT, STANCE, batHold, holdBat, inMirror } from './bat-hold.js'
import { CHECK_S, leaves, swingClock } from './bat-drop.js'
import { moverMotion, pathThrough, stairRoute, TURN_TIME } from './change-steps.js'
import { between, gazeAt, neckTurn } from './crew-look.js'
import { handOver } from './defense.js'
import { dugoutSpecs, onDeckCircle } from './dugouts.js'
import { goneBy } from './loose-pitch.js'
import { angle, clamp, ease, lerp, turn } from './motion.js'
import { profile } from './profiles.js'
import { RETURN } from './return-throw.js'
import { review } from './review.js'
import { doorwayPoint, sideChangePose, travelTime } from './side-change.js'
import { drawnBat } from './bat-look.js'
import { LONGEST_BACK, playStart, swingBat, swingPose } from './swing.js'
import { ballAt, batAt, poseAt } from './tracks.js'
import { umpireSignals, umpireSpot } from './umpires.js'

// A hitter with his bat when he is not hitting (#235): in the on-deck circle,
// on his way to the plate, as he gets into his stance, and on his slow way back
// after a strikeout. The recording has him only in the box, so all of this is
// the viewer's own. The times and speeds are estimates.
export const WALK_UP_MPS = 1.7
export const STRUCK_OUT_MPS = 1.35
// After the third out the other club waits for him.
const LAST_OUT_MPS = 1.9
// From his arrival at the box to his stance.
export const SETTLE_S = 1.55
// He has the barrel up before he is near the catcher.
const RAISE_S = 2.1
// Room to the catcher, the umpire and anyone else on his way, in metres.
export const WAY_ROOM_M = 0.95
// More for a man who walks to the plate with the bat ahead of him.
const BAT_ROOM_M = 0.4

const MOUND = new V(0, 18.44, 0)
const WATCH = new V(0, 18.44, 1.7)
const NECK = 1.1
const teamOf = (actor) => (actor.id >> 8) & 1
const sideOf = (actor) => Math.sign(actor.track[0][1][0]) || 1
const spotOf = (actor) => new V(...actor.track[0][1]).setZ(0)

// From one pose to another on the same side of the mirror, one foot after the
// other: the back foot first, as a hitter gets into the box.
function change(from, to, u) {
  if (u <= 0) return from
  if (u >= 1) return to
  const bare = (pose) => ({ ...pose, glove: { angle: 0 }, gloveArm: 0 })
  return { ...handOver(bare(from), bare(to), u, turn(0, to.hips - from.hips, 1)), glove: null, gloveArm: null }
}

// The hitter of a play as he stands when it starts, and how he brings his bat there.
const stances = new WeakMap()
export function stanceOf(play, base = 27.432) {
  if (!play?.bat?.length || !play.ball?.length || !play.actors) return null
  if (!stances.has(play)) {
    const hitter = play.actors.find((a) => a.id === play.batter && !a.fielding)
    const { batting } = review(play)
    const start = playStart(play)
    stances.set(play, hitter && batting ? stanceAt(play, hitter, start, batting, base) : null)
  }
  return stances.get(play)
}

function stanceAt(play, hitter, t, batting, base) {
  const pose = swingPose(play, hitter, t, batting, base)
  return { pose, hold: batHold(pose, swingBat(play, hitter, t), profile(hitter).stature) }
}

const standing = (actor, at, heading, t, specs) => sideChangePose(
  { actor, from: at, to: at, depart: 0, arrive: 0, speed: 1, finalFacing: heading, gloveArm: null }, t + 1000, { specs })

// ---------------------------------------------------------------- ways round the men at the plate

// The first of these ways that keeps clear of everyone, or the clearest. `others` give a place or null at `t`.
export function clearWay(movers, others, room = WAY_ROOM_M) {
  let best = null
  for (const make of movers) {
    const mover = make()
    let near = Infinity
    for (let t = mover.depart; t <= mover.arrive; t += 0.15) {
      const at = moverMotion(mover, t).position
      for (const other of others) {
        const there = other(t)
        if (there) near = Math.min(near, Math.hypot(there.x - at.x, there.y - at.y))
      }
    }
    if (!best || near > best.near + 0.01) best = { mover, near }
    if (near >= room) break
  }
  return best
}

// Between the box and his own side of the field: straight, in front of the
// plate, or behind the umpire. `box` is the side of the plate he hits from.
export function waysPastPlate(box, side) {
  if (box === side) return [[], [new V(side * 2.6, 0.3, 0)], [new V(side * 2.4, -1.2, 0)]]
  return [
    [new V(box * 0.35, 1.35, 0), new V(side * 1.7, 0.7, 0)],
    [new V(box * 0.35, 2.4, 0), new V(side * 2.6, 1.2, 0)],
    [new V(box * 1.9, -2.6, 0), new V(box * 0.4, -4.7, 0), new V(side * 2.2, -5.2, 0)],
    [new V(box * 2.6, -3.4, 0), new V(box * 0.8, -6, 0), new V(side * 2.4, -6.2, 0)],
  ]
}

// Where everyone in a play is, and the plate umpire, on the play's own clock.
export function menOf(play, base, except = []) {
  const { events } = review(play)
  const signals = umpireSignals(play, events, base)
  return [
    ...play.actors.filter((a) => !except.includes(a.id)).map((a) => (t) => poseAt(a.track, t).position),
    (t) => umpireSpot(0, play, t, events, signals, base).position,
  ]
}

// ---------------------------------------------------------------- the on-deck circle

// The man who hits after the one on screen, or null if nobody can tell. The next
// pitches name him. In a live game, or at the end of a half, the batting order does.
export function onDeckMan(plays, index) {
  const play = plays[index]
  if (play?.batter == null || !play.pitch?.before) return null
  const top = play.pitch.before.top
  const hitting = (p) => p?.actors?.find((a) => a.id === p.batter && !a.fielding)
  const inHalf = (p) => p?.pitch?.before?.top === top && p.pitch.before.inning === play.pitch.before.inning
  for (let i = index + 1; inHalf(plays[i]); i++) {
    const same = hitting(plays[i])?.playerId === hitting(play)?.playerId && plays[i].batter === play.batter
    if (!same) return { actor: hitting(plays[i]), play: plays[i] }
  }
  const team = (play.batter >> 8) & 1
  const slot = (play.batter & 127) % 9 + 1
  const id = (team << 8) | slot
  const line = play.pitch.box?.teams?.[team]?.batters?.filter((b) => b.slot === slot).at(-1)
  if (line?.id == null) return null
  let known = null
  for (let i = index; i >= 0 && !known; i--) known = plays[i].actors.find((a) => a.playerId === line.id)
  for (let i = index + 1; i < plays.length && !known; i++) known = plays[i].actors.find((a) => a.playerId === line.id)
  if (!known || play.actors.some((a) => !a.fielding && (a.playerId === line.id || a.id === id))) return null
  // Where he hit from before, if he has been up.
  const before = plays.slice(0, index).findLast((p) => hitting(p)?.playerId === line.id)
  const { playerId, number, country, physique, throwingSide } = known
  const actor = { id, playerId, number, country, physique, fielding: false }
  return { actor, play: before ?? null, box: before ? sideOf(hitting(before)) : throwingSide < 0 ? 1 : -1 }
}

const DODGE_MPS = 3.4
const DODGE_ROOM_M = 2.2
const DODGE_S = 0.45

// He waits in the circle. If the play comes his way he gets out of it.
export function onDeck(plays, index, play, park) {
  const man = onDeckMan(plays, index)
  if (!man?.actor) return null
  const { actor } = man
  const team = teamOf(actor)
  const specs = dugoutSpecs(park)
  const mirror = man.box ?? sideOf(actor)
  // Nobody bats while the pitcher throws to a base, so look on to the next pitch, or back.
  const around = [man.play, play, ...plays.slice(index + 1, index + 6), ...plays.slice(0, index).slice(-6).reverse()]
  let stance = null
  for (const other of around) if ((stance = stanceOf(other, park.base))) break
  if (!stance) return null
  const deck = { actor, team, specs, mirror, stance, play, spot: onDeckCircle(team, park), dodge: null }

  const { timing } = review(play)
  const tracks = play.actors.map((a) => a.track)
  const until = play.duration
  if (timing) {
    const from = timing.contact
    const near = (at, start) => {
      let gap = Infinity
      for (let t = start; t <= until; t += 0.1)
        for (const track of tracks) gap = Math.min(gap, poseAt(track, t).position.setZ(0).distanceTo(at))
      return gap
    }
    if (near(deck.spot, from) < DODGE_ROOM_M) {
      const { awayAlong, out } = specs[team]
      const spots = [3, 5, 7].flatMap((far) => [[1, 0], [0.7, 0.4], [-1, 0], [-0.7, 0.4], [0.7, -0.6], [-0.7, -0.6]].map(([a, o]) =>
        deck.spot.clone().addScaledVector(awayAlong, far * a).addScaledVector(out, Math.min(3.5, far * o))))
      const to = spots.map((at) => ({ at, gap: Math.min(DODGE_ROOM_M, near(at, from)) }))
        .reduce((a, b) => (b.gap > a.gap + 0.05 ? b : a)).at
      const depart = from + DODGE_S
      deck.dodge = { actor, from: deck.spot, to, depart, arrive: depart + travelTime(deck.spot.distanceTo(to), DODGE_MPS) + 0.4,
        speed: DODGE_MPS, finalFacing: angle(MOUND.clone().sub(to)), gloveArm: null }
    }
  }
  return deck
}

// His place when the play is over.
export const deckPlace = (deck) => (deck.dodge ? deck.dodge.to : deck.spot).clone()

// Loose on his feet, both hands on the bat in front of him, with his eyes on the ball.
const sway = (deck, t) => FRONT + 0.05 + 0.055 * Math.sin(1.7 * t + (deck.actor.playerId ?? deck.actor.id))
function deckBody(deck, t) {
  const { actor, dodge, mirror, specs, play } = deck
  let pose, at = deck.spot
  if (dodge && t > dodge.depart - 0.35) {
    const going = sideChangePose(dodge, t, { specs })
    pose = change(inMirror(standing(actor, deck.spot, angle(MOUND.clone().sub(deck.spot)), t, specs), mirror),
      inMirror(going, mirror), (t - dodge.depart + 0.35) / 0.5)
    at = moverMotion(dodge, t).position
  } else pose = inMirror(standing(actor, at, angle(MOUND.clone().sub(at)), t, specs), mirror)
  const look = gazeAt(play, play.reset ? t : Math.min(t, play.ball.at(-1)[0]), at, WATCH).heading
  const heading = mirror === 1 ? look : Math.PI - look
  return { ...pose, head: neckTurn(pose.chest, heading, NECK) }
}
export const deckPose = (deck, t) => holdBat(deckBody(deck, t), deck.stance.hold, sway(deck, t))

// ---------------------------------------------------------------- between the dugout, the circle and the plate

const facingMound = (at) => angle(MOUND.clone().sub(at))
const onWay = (m, t) => !(m.hideBeforeDepart && t < m.depart) && !(!m.stayAfterArrive && t >= m.arrive)
// Everyone in a break, as `others` for clearWay.
export const walkersOf = (movers) => movers.map((m) => (t) => (onWay(m, t) ? moverMotion(m, t).position : null))

const walker = (kind, actor, from, to, depart, speed, rest) => {
  const path = pathThrough([from, ...(rest.via ?? []), to])
  const entering = kind.startsWith('enter')
  const route = rest.dugout ? stairRoute(from, to, rest.dugout, speed, entering, path) : undefined
  return {
    key: `${kind}-${actor.id}-${actor.playerId ?? 'x'}`,
    kind, actor, team: teamOf(actor), from, to, path, route, depart, speed,
    arrive: depart + (route?.duration ?? travelTime(path.length, speed)),
    hideBeforeDepart: Boolean(entering && rest.dugout), stayAfterArrive: !kind.startsWith('exit'),
    finalFacing: rest.finalFacing, gloveArm: null, carryBat: true,
  }
}

// The way through the dugout door is straight for the last two metres.
const inFront = (dugout, door) => door.clone().addScaledVector(dugout.out, -door.clone().sub(dugout.mid).dot(dugout.out) - 2)

// The next hitter goes to the plate: from the circle, or out of his dugout by
// way of the circle. `movers` are the others, on the clock of the break, and
// `ahead` is the time of the play when that clock starts.
export function sendToPlate({ actor, next, deck, movers, depart, ahead, park, fromDugout = false, speed = WALK_UP_MPS }) {
  const base = park?.base ?? 27.432
  const specs = dugoutSpecs(park)
  const dugout = specs[teamOf(actor)]
  const mirror = sideOf(actor)
  const to = spotOf(actor)
  const circle = onDeckCircle(teamOf(actor), park)
  const doors = fromDugout ? [0, 1.4, -1.4].map((spread) => doorwayPoint(dugout, circle, spread)) : [null]
  const makes = [0, 1, 2, 3.5].flatMap((wait) => waysPastPlate(mirror, dugout.side).flatMap((ways) => doors.map((door) => () =>
    walker('enter-batter', actor, door ?? (deck ? deckPlace(deck) : circle), to, depart + wait, speed, {
      dugout: door && dugout, via: [...(door ? [inFront(dugout, door), circle] : []), ...ways.slice().reverse()],
      finalFacing: mirror === 1 ? 0 : Math.PI,
    }))))
  const { mover } = clearWay(makes, walkersOf(movers), WAY_ROOM_M + BAT_ROOM_M)
  const own = stanceOf(next, base)
  const stance = own ?? deck?.stance
  if (stance) {
    const pose = carrying(mover, { deck: fromDugout ? null : deck, stance, settled: own, ahead, specs })
    mover.pose = pose
  }
  return mover
}

// The man after him comes out of the dugout to the circle.
export function sendToCircle({ deck, movers, depart, park }) {
  const { actor, specs, team, spot } = deck
  const dugout = specs[team]
  const makes = [0, 1.4, -1.4].map((spread) => () => {
    const door = doorwayPoint(dugout, spot, spread)
    return walker('enter-deck', actor, door, spot, depart, WALK_UP_MPS,
      { dugout, via: [inFront(dugout, door)], finalFacing: facingMound(spot) })
  })
  const { mover } = clearWay(makes, walkersOf(movers))
  const bare = { ...mover }
  const body = (t) => inMirror(sideChangePose(bare, t, { specs }), deck.mirror)
  mover.pose = (t) => holdBat(body(t), deck.stance.hold,
    lerp(DOWN, sway(deck, t - mover.arrive), ease(t, mover.arrive - 0.9, mover.arrive + 0.3)))
  return mover
}

// The half is over, or another man hits: he takes his bat back to the dugout.
export function sendBack({ deck, movers, depart, ahead, park, speed = LAST_OUT_MPS }) {
  const { actor, specs, team } = deck
  const dugout = specs[team]
  const from = deckPlace(deck)
  const makes = [0, 1, 2, 3, 4.5, 6].flatMap((wait) => [0, 1.4, -1.4].map((spread) => () => {
    const door = doorwayPoint(dugout, from, spread)
    return walker('exit-runner', actor, from, door, depart + wait, speed,
      { dugout, via: [inFront(dugout, door)], finalFacing: dugout.faceHeading })
  }))
  const { mover } = clearWay(makes, walkersOf(movers))
  mover.pose = carrying(mover, { deck, stance: deck.stance, settled: null, ahead, specs, raise: false })
  return mover
}

// How he carries his bat on his way. `deck` is where he waited. `settled` is the
// stance he gets into when he is there.
function carrying(mover, { deck, stance, settled, ahead, specs, raise = true }) {
  const { actor, depart, arrive } = mover
  const mirror = settled?.pose.mirror ?? deck?.mirror ?? sideOf(actor)
  const bare = { ...mover }
  const body = (t) => inMirror(sideChangePose(bare, t, { specs }), mirror)
  const waiting = deck && { ...deck, stance, mirror }
  const first = deck && turnOver(deckPlace(deck), actor, facingMound(deckPlace(deck)), moverMotion(mover, depart).course, depart, mirror, specs)
  return (t) => {
    let pose = body(t)
    let k = DOWN
    if (first && t < depart) {
      if (t <= first.from) return deckPose(waiting, t + ahead)
      pose = first.pose(deckBody(waiting, t + ahead), pose, t)
    }
    if (deck) k = lerp(sway(deck, Math.min(t, depart) + ahead), DOWN, ease(t, depart - 0.1, depart + 1.9))
    if (raise) k = Math.max(k, FRONT * ease(t, arrive - RAISE_S, arrive - RAISE_S + 1.1))
    if (settled && t > arrive) {
      pose = change(pose, settled.pose, (t - arrive - 0.4) / 1.05)
      k = lerp(k, STANCE, ease(t, arrive + 0.45, arrive + 1.4))
    }
    return holdBat(pose, stance.hold, k)
  }
}

const turnTime = (far) => lerp(0.4, 1.1, clamp(Math.abs(far) / Math.PI, 0, 1))

// He turns to go in one step with each foot, or in two for a long way round.
function turnOver(at, actor, facing, course, depart, mirror, specs) {
  const far = turn(facing, course, 1) - facing
  const time = turnTime(far)
  const from = depart - time
  const half = (t) => inMirror(standing(actor, at, facing + far / 2, t, specs), mirror)
  return {
    from,
    pose(start, end, t) {
      const u = (t - from) / time
      if (Math.abs(far) < 1.3) return change(start, end, u)
      return u < 0.5 ? change(start, half(t), 2 * u) : change(half(t), end, 2 * u - 1)
    },
  }
}

// ---------------------------------------------------------------- back after a strikeout

export function struckOut(play) {
  const { pitch } = play
  if (!pitch?.before || !pitch.after || pitch.before.strikes !== 2 || pitch.hitBatter) return null
  if (!['SwingingStrike', 'CalledStrike', 'FoulTip'].includes(pitch.call)) return null
  const { before, after } = pitch
  if (after.outs <= before.outs && after.inning === before.inning && after.top === before.top) return null
  const hitter = play.actors?.find((a) => a.id === play.batter && !a.fielding)
  // He runs when the catcher has not caught it.
  return hitter && play.bat?.length && play.ball?.length && leaves(hitter.track) == null ? hitter : null
}

// After strike three he has time to bring the bat back. He goes the way he came,
// but slower through the middle, where his swing was fast. `start` is where the
// bat left his stance.
const UP = new V(0, 0, 1)
const BACK_S = 1.75
const BACK_STEPS = 120
const BODY_SHARE = 12 // m of the bat's way for each second of the swing
function bringBack(play, finish, time = BACK_S, start = 0) {
  const tip = (t) => {
    const { position, rotation } = batAt(drawnBat(play), t)
    return new V(0.86, 0, 0).applyQuaternion(rotation).add(position)
  }
  const marks = [{ t: finish, way: 0 }]
  let last = tip(finish)
  for (let i = 1; i <= BACK_STEPS; i++) {
    const t = lerp(finish, start, i / BACK_STEPS)
    const next = tip(t)
    marks.push({ t, way: marks[i - 1].way + next.distanceTo(last) + BODY_SHARE * (finish - start) / BACK_STEPS })
    last = next
  }
  return (t) => {
    const from = finish + RETURN.follow
    const way = ease(t, from, from + time) * marks.at(-1).way
    const i = Math.max(1, marks.findIndex((m) => m.way >= way))
    const [a, b] = [marks[i - 1], marks[i]]
    return lerp(a.t, b.t, (way - a.way) / (b.way - a.way))
  }
}

// At the end of a long swing his hands are so far round that they pull his shoulders
// out. He is there for only a moment if he runs. If he stays, his chest turns a little and
// leans after them (upper-body.test.js).
const PULLED = 0.045 // of his size: the pull that he leaves in his shoulders
const HALF_CHEST = 0.2 // m
function easeShoulders(pose, stature, share) {
  if (share <= 0) return pose
  const caps = pose.arms.map((own, i) => {
    const cap = shoulderCap(pose, own)
    // A hand that is off the bat already pulls at nothing.
    if (own.grip || own.finishGrip) swingArm(pose, { ...own }, cap, i ? 1 : -1, stature)
    return cap
  })
  let eased = pose
  for (let i = 0; i < 4; i++) {
    const [left, right] = caps.map((cap, side) => {
      const pull = cap.clone().sub(shoulderCap(eased, eased.arms[side]))
      return pull.setLength(Math.max(0, pull.length() - PULLED * stature))
    })
    const lean = left.clone().add(right).multiplyScalar(0.5)
    const twist = left.sub(right).dot(forward(eased.chest)) / (2 * HALF_CHEST)
    eased = moveChest(eased, lean, twist)
  }
  const { chest } = eased
  // His back stays its own length (swing.js).
  const back = eased.neck.clone().sub(pose.pelvis)
  const neck = back.clampLength(0, Math.max(LONGEST_BACK * stature, pose.neck.distanceTo(pose.pelvis))).add(pose.pelvis)
  return moveChest(pose, neck.clone().sub(pose.neck).multiplyScalar(share), (chest - pose.chest) * share)
}

function moveChest(pose, lean, twist) {
  const neck = pose.neck.clone().add(lean)
  const arms = pose.arms.map((arm) => ({
    ...arm, shoulder: arm.shoulder.clone().sub(pose.neck).applyAxisAngle(UP, -twist).add(neck),
  }))
  return { ...pose, neck, chest: pose.chest + twist, arms }
}

// He brings the bat back, stands a moment, takes it in one hand and walks to
// his dugout. The clock is the play's, and it goes on after the recording ends.
const exits = new WeakMap()
export function strikeoutWalk(play, park) {
  if (!exits.has(play)) exits.set(play, planExit(play, park))
  return exits.get(play)
}

function planExit(play, park) {
  const actor = struckOut(play)
  const { batting } = actor ? review(play) : {}
  if (!batting) return null
  const base = park?.base ?? 27.432
  const specs = dugoutSpecs(park)
  const team = teamOf(actor)
  const dugout = specs[team]
  if (!dugout) return null
  const mirror = sideOf(actor)
  const { finish, checked } = batting
  // A hitter who held up his swing brings his bat back by himself.
  const home = finish + (checked ? CHECK_S : RETURN.follow + BACK_S)
  const back = checked ? null : bringBack(play, finish)
  const clock = (t) => (checked || t <= finish ? t : back(t))
  const heldBat = (t) => swingBat(play, actor, checked ? swingClock(batting, t) : clock(t))
  const swinging = (t) => {
    const pose = swingPose(play, actor, clock(t), batting, base, !checked && t > finish)
    return checked ? pose : easeShoulders(pose, profile(actor).stature, ease(t, finish, finish + 0.2))
  }
  const up = swinging(home)
  const hold = batHold(up, heldBat(home), profile(actor).stature)

  const from = spotOf(actor)
  const speed = play.pitch.after.outs >= 3 || play.pitch.after.top !== play.pitch.before.top ? LAST_OUT_MPS : STRUCK_OUT_MPS
  const to = doorwayPoint(dugout, from, -1.8)
  const before = inFront(dugout, to)
  const facing = mirror === 1 ? 0 : Math.PI
  const ways = waysPastPlate(mirror, dugout.side).map((via) => () => {
    const path = pathThrough([from, ...via, before, to])
    const depart = home + 0.3 + turnTime(turn(facing, path.at(0.1).course, 1) - facing)
    const route = stairRoute(from, to, dugout, speed, false, path)
    return { actor, team, from, to, path, route, speed, depart,
      arrive: depart + (route?.duration ?? travelTime(path.length, speed)), finalFacing: dugout.faceHeading, gloveArm: null }
  })
  const { mover } = clearWay(ways, menOf(play, base, [actor.id]))
  const { depart } = mover
  const turning = turnOver(from, actor, facing, moverMotion(mover, depart).course, depart, mirror, specs)

  function pose(t) {
    if (t < home) return { ...swinging(t), carriedBat: heldBat(t) }
    const walk = inMirror(sideChangePose(mover, t, { specs }), mirror)
    const body = t < depart ? turning.pose(up, walk, t) : walk
    const k = lerp(lerp(STANCE, FRONT, ease(t, home, home + 0.6)), DOWN, ease(t, depart - 0.1, depart + 1.9))
    return holdBat(body, hold, k)
  }
  return { actor, team, mover, from: finish, home, pose }
}

// ---------------------------------------------------------------- at the plate after a clear foul

// He watches the ball, and is in his stance again as the next pitch begins.
const GET_SET_S = 1.6
// It is worth standing up for this long, in seconds.
const STAND_S = 0.5
const EYES_M = 1.7

// A hitter who sees that he has hit a clear foul does not run (foul-read.js, #248).
// He brings the bat back, and if the ball is up long enough he turns to it with
// the bat down in one hand. Null when he runs.
const waits = new WeakMap()
export function foulWait(play, base = 27.432) {
  if (play.foulStay == null) return null
  if (!waits.has(play)) waits.set(play, planWait(play, base))
  return waits.get(play)
}

function planWait(play, base) {
  const actor = play.actors.find((a) => a.id === play.foulStay)
  const { batting } = review(play)
  if (!actor || !batting || !play.bat?.length) return null
  const mirror = sideOf(actor)
  const { contact, finish } = batting
  const home = finish + RETURN.follow + BACK_S
  // He squares round to bunt while the pitcher still has the ball.
  const clock = bringBack(play, finish, BACK_S, batting.bunt ? batting.launch : 0)
  const heldBat = (t) => swingBat(play, actor, clock(t))
  const swinging = (t) =>
    easeShoulders(swingPose(play, actor, clock(t), batting, base, !batting.bunt), profile(actor).stature, ease(t, finish, finish + 0.2))
  const up = swinging(home)
  const spot = spotOf(actor)
  // Where the ball is, also after the recording has let go of it.
  const flight = play.followed ?? play
  const ballEnd = flight.ball.at(-1)[0]
  const facing = mirror === 1 ? 0 : Math.PI
  const down = Math.min(play.recordedEnd ?? play.duration, ballEnd)
  const toBall = angle(ballAt(flight.ball, down).setZ(0).sub(spot))
  const set = play.duration - GET_SET_S
  const depart = home + 0.1 + turnTime(turn(facing, toBall, 1) - facing)
  const stands = set - depart >= STAND_S
  const hold = stands ? batHold(up, heldBat(home), profile(actor).stature) : null
  const turning = stands ? turnOver(spot, actor, facing, toBall, depart, mirror, []) : null
  const back = stands ? turnOver(spot, actor, toBall, facing, play.duration - 0.1, mirror, []) : null

  function body(t) {
    if (!stands || t < home) return { ...swinging(Math.min(t, home)), carriedBat: heldBat(Math.min(t, home)) }
    const relaxed = inMirror(standing(actor, spot, toBall, t, []), mirror)
    const pose = t < depart ? turning.pose(up, relaxed, t) : t < back.from ? relaxed : back.pose(relaxed, up, t)
    const lowered = lerp(lerp(STANCE, FRONT, ease(t, home, home + 0.6)), DOWN, ease(t, depart - 0.1, depart + 1.9))
    const raised = lerp(FRONT * ease(t, set, set + 0.85), STANCE, ease(t, set + 0.7, play.duration - 0.05))
    return holdBat(pose, hold, t < set ? lowered : Math.max(lowered, raised))
  }
  // His eyes are on the ball from the moment he looks up until he gets set again.
  function pose(t) {
    const man = body(t)
    const watching = ease(t, contact + 0.2, contact + 0.55) * (1 - ease(t, play.duration - 1, play.duration - 0.3))
    if (!watching) return man
    const { heading, point } = gazeAt(flight, Math.min(t, ballEnd), spot, WATCH)
    const way = neckTurn(man.chest, mirror === 1 ? heading : Math.PI - heading, NECK)
    const up = Math.atan2(point.z - EYES_M, Math.max(1.45, Math.hypot(point.x - spot.x, point.y - spot.y)))
    return { ...man, head: man.head + watching * between(man.head, way), look: lerp(man.look ?? 0, clamp(up, -0.5, 0.8), watching) }
  }
  return { actor, from: finish, home, stands, turnAt: depart, pose }
}

// ---------------------------------------------------------------- out of the way when the pitch gets away

// When the pitch gets away from the catcher the hitter backs out of the box with his bat,
// to his own side of the plate, and watches (MLB clips, 2024).
const ASIDE_MPS = 2.6
const asides = new WeakMap()
export function stepAside(play, base = 27.432) {
  if (!play.pitch?.loose) return null
  if (!asides.has(play)) asides.set(play, planAside(play, base))
  return asides.get(play)
}

function planAside(play, base) {
  const actor = play.actors.find((a) => a.id === play.batter && !a.fielding)
  const { batting } = review(play)
  if (!actor || !batting || !play.bat?.length || leaves(actor.track) != null) return null
  const mirror = sideOf(actor)
  const { finish, checked } = batting
  const swung = play.pitch.swing && !checked
  // He stands still for a catcher who runs past him, and goes after that.
  const ready = Math.max(play.pitch.loose.at + 0.05, (goneBy(play) ?? 0) + 0.2)
  const home = Math.max(ready, swung ? finish + RETURN.follow + 0.6 : checked ? finish + CHECK_S : 0)
  const back = swung ? bringBack(play, finish, 0.6) : null
  const clock = (t) => (back && t > finish ? back(t) : swung || checked ? t : Math.min(t, finish))
  const heldBat = (t) => swingBat(play, actor, checked ? swingClock(batting, t) : clock(t))
  const swinging = (t) => {
    const pose = swingPose(play, actor, clock(t), batting, base, Boolean(back) && t > finish)
    return back ? easeShoulders(pose, profile(actor).stature, ease(t, finish, finish + 0.2)) : pose
  }
  const up = swinging(home)
  const hold = batHold(up, heldBat(home), profile(actor).stature)
  const from = spotOf(actor)
  const facing = mirror === 1 ? 0 : Math.PI
  const ways = [[2.7, -1.7], [3.1, -0.9], [2.2, -2.8]].map(([out, y]) => () => {
    const to = new V(mirror * out, y, 0)
    const course = angle(to.clone().sub(from))
    const depart = home + turnTime(turn(facing, course, 1) - facing)
    return { actor, from, to, speed: ASIDE_MPS, depart, arrive: depart + travelTime(to.distanceTo(from), ASIDE_MPS),
      // He turns round to the man on his way in from third.
      finalFacing: angle(new V(-4, 4, 0).sub(to)), gloveArm: null }
  })
  const { mover } = clearWay(ways, menOf(play, base, [actor.id]), 0.8)
  const { depart } = mover
  const turning = turnOver(from, actor, facing, moverMotion(mover, depart).course, depart, mirror, [])
  function pose(t) {
    if (t < home) return { ...swinging(t), carriedBat: heldBat(t) }
    const walk = inMirror(sideChangePose(mover, t, { specs: [] }), mirror)
    const body = t < depart ? turning.pose(up, walk, t) : walk
    return holdBat(body, hold, lerp(STANCE, DOWN, ease(t, home, depart + 0.6)))
  }
  return { actor, from: swung ? finish : home - 0.001, home, mover, pose }
}

// When the next hitter can go: at once after a strikeout or ball four, when the
// last man has left the box. On the clock of the break, so usually before zero.
export function boxClear(play, park) {
  const walk = strikeoutWalk(play, park)
  if (walk) return walk.mover.depart + 0.8 - play.duration
  const hitter = play.actors.find((a) => a.id === play.batter && !a.fielding)
  const free = play.pitch?.hitBatter || play.pitch?.call === 'Ball'
  const went = free && play.bat?.length ? leaves(hitter.track) : null
  return went == null ? Infinity : went + 1.5 - play.duration
}

// The same walk on the clock of the break after the play.
export function strikeoutMover(play, park) {
  const walk = strikeoutWalk(play, park)
  if (!walk) return null
  const { mover, actor } = walk
  return {
    ...mover, key: `exit-r-${actor.id}-${actor.playerId ?? 'x'}`, kind: 'exit-runner',
    depart: mover.depart - play.duration, arrive: mover.arrive - play.duration,
    hideBeforeDepart: false, stayAfterArrive: false, pose: (t) => walk.pose(t + play.duration),
  }
}
