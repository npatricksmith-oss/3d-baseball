import { Quaternion, Vector3 as V } from 'three'
import { setsOff } from './at-ease.js'
import { handOver } from './defense.js'
import { afterThrowBack, backToHold, holdsRunner, kickingFoot } from './hold-runner.js'
import { angle, turn } from './motion.js'
import { profile } from './profiles.js'
import { nextSetup } from './return-throw.js'
import { review } from './review.js'
import { playStart, swingBat, swingPose } from './swing.js'

// Throw-overs have no bat samples. Look through consecutive attempts for
// the same hitter's setup. In a live game try his preceding pitch instead.
function pitchAtPlate(play, next, plays) {
  if (next?.batter === play.batter && next.bat?.length) return next
  if (!plays) return null
  const index = plays.indexOf(play)
  if (index < 0) return null
  for (const step of [1, -1]) {
    for (let i = index + step; plays[i]?.batter === play.batter; i += step) {
      if (plays[i].bat?.length) return plays[i]
      if (plays[i].pitch.call !== 'Pickoff') break
    }
  }
  return null
}

// There may be no pitch for this man yet, or only the throw-over in
// the viewer. Use the default stance in swing.rs, mirrored about home
// and scaled to his frame. A stationary bat supports the normal
// pre-pitch waggle, including the hand positions and the bat itself.
function waitingHitter(play, pitch, base) {
  const hitter = play.actors.find(a => a.id === play.batter)
  if (!hitter) return null
  const match = pitch?.actors.find(a => a.id === hitter.id && a.playerId === hitter.playerId)
  let batting = match && review(pitch).batting
  if (!batting) {
    const [x, y] = hitter.track[0][1]
    const side = Math.sign(x) || 1
    const knob = [x - side * 0.27, y - 0.24, 0.74 * 1.82 * profile(hitter).stature]
    const axis = new V(side * 0.527, 0.055, 0.848).normalize()
    const rotation = new Quaternion().setFromUnitVectors(new V(1, 0, 0), axis)
    pitch = { ...play, bat: [0, 0.4].map(t => [t, knob, rotation.toArray()]) }
    batting = { take: true, launch: 0.5, contact: 0.55, finish: 0.4 }
  }
  const start = playStart(pitch)
  return t => {
    const at = start + (t - play.duration)
    return { ...swingPose(pitch, hitter, at, batting, base), carriedBat: swingBat(pitch, hitter, at) }
  }
}

// Same batter, same men on base. A new hitter, steal or change of sides
// has its own walk. In live play we only know the count and who stayed.
export function betweenPitches(play, next, { recorded, plays, base, bodyAt }) {
  const { before, after, call, hitBatter } = play.pitch ?? {}
  // He needs his bat even if an out ends the play before a throw back.
  if (call === 'Pickoff' && !play.bat?.length) {
    play = { ...play, waitingHitter: waitingHitter(play, pitchAtPlate(recorded, next, plays), base) }
  }
  if ((!play.walkedBack && !play.returnThrow) || !after || !before || hitBatter ||
      after.outs !== before.outs || play.pitch.lineScore || next && next.batter !== play.batter ||
      !['Ball', 'CalledStrike', 'SwingingStrike', 'FoulTip', 'Pickoff'].includes(call) ||
      before.bases.some((id, i) => id !== after.bases[i])) return play

  const setup = play.returnThrow?.next ?? nextSetup(play, next)
  const runner = play.actors.find(a => a.id === before.bases[0])
  const man = play.actors.find(a => a.fielding && (a.id & 127) === 3)
  const holding = man && runner && holdsRunner(play, man, base)
  // Leave more than one frame at double speed. Follow the runner's turn
  // but allow time to step across even on the shortest walk back. On a
  // pickoff he must finish his throw first.
  const end = play.duration - 0.05
  const start = play.toss ? play.toss.throwAt + 0.15
    : Math.max(0.85, Math.min((runner?.turnsBack ?? 1.6) - 0.35, end - 2.9))
  const ready = Math.min(end, Math.max(play.returnThrow?.end ?? 0, (runner?.backOn ?? end) + 0.25))
  const movers = new Map()
  const targets = new Map()
  let followThrough

  function reset(actor, pose, t) {
    const role = actor.fielding ? actor.id & 127 : 0
    if (role === 1 || role === 2) {
      // The throw can be over while the runner is still walking back.
      // The catcher checks first a little ahead of the pitcher.
      const watch = (play.returnThrow?.end ?? 1.45) + (role === 1 ? 0.15 : 0)
      if (!runner || end - watch <= 0.85 || t <= watch || t >= end) return pose
      const d = base / Math.SQRT2
      const toward = angle({ x: d - pose.neck.x, y: d - pose.neck.y })
      const glance = Math.sin(Math.PI * (t - watch) / (end - watch))
      return { ...pose, head: turn(pose.head, toward, 0.42 * glance * glance) }
    }
    if (!role && !before.bases.includes(actor.id)) return pose
    const first = actor === man && holding
    const from = first || (role && play.pitch.bunt) ? start
      : role ? end - 1.1 : Math.max(actor.backOn ?? 0, end - 0.75)
    if (t <= from) return pose
    // The target is fixed. The renderer fits the arms to the glove
    // and the legs to the bag. Keep those edits out of later seeks.
    if (!targets.has(actor)) targets.set(actor, setup.pose(actor, base))
    const to = targets.get(actor)
    const settled = () => ({
      ...to, glove: { ...to.glove }, arms: to.arms.map(arm => ({ ...arm })),
      legs: to.legs.map(leg => ({ ...leg, ankle: leg.ankle.clone(), knee: leg.knee.clone() })),
    })
    if (t >= end) return settled()
    const gap = pose.pelvis.distanceTo(to.pelvis)
    if (first && !play.toss && gap > 1.4 && gap < 3) {
      if (t >= ready) return settled()
      return backToHold(pose, to, (t - from) / (ready - from), profile(actor), handOver)
    }

    // A corner who charged a bunt can be several metres in. Use the
    // between-batter jog, planned from a fixed instant even on a seek.
    let settle = from
    if (role && gap > 1.4) {
      if (!movers.has(actor)) {
        const last = bodyAt(actor, from)
        const depart = from + 0.9, arrive = end - 0.85
        const mover = {
          actor, from: last.pelvis.clone().setZ(0), to: to.pelvis.clone().setZ(0),
          depart, arrive, speed: last.pelvis.distanceTo(to.pelvis) / Math.max(0.5, arrive - depart),
          finalFacing: to.hips, gloveArm: last.gloveArm,
        }
        movers.set(actor, setsOff(mover, () => last, []))
      }
      pose = movers.get(actor).pose(t)
      settle = end - 0.65
      if (t <= settle) return pose
    }
    const u = (t - settle) / (end - settle)
    const body = handOver(pose, to, u, turn(0, to.hips - pose.hips, 1))
    if (!first || !play.toss) return body
    // Keep his planted foot and the top of the kick fixed on a seek.
    if (!followThrough) {
      const release = bodyAt(actor, play.toss.throwAt)
      const kick = bodyAt(actor, from)
      followThrough = { kick, free: kickingFoot(release, kick, actor.throwingSide) }
    }
    return afterThrowBack(followThrough.kick, to, body, u, followThrough.free)
  }
  return { ...play, reset }
}
