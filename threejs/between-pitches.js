import { setsOff } from './at-ease.js'
import { handOver } from './defense.js'
import { backToHold, holdsRunner } from './hold-runner.js'
import { angle, turn } from './motion.js'
import { profile } from './profiles.js'
import { nextSetup } from './return-throw.js'
import { review } from './review.js'
import { playStart, swingBat, swingPose } from './swing.js'

// Throw-overs have no bat samples. Look through consecutive attempts for
// the same hitter's setup. In a live game try his preceding pitch instead.
function pitchAtPlate(play, next, plays) {
  if (next?.bat?.length) return next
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

// Same batter, same men on base. A new hitter, steal or change of sides
// has its own walk. In live play we only know the count and who stayed.
export function betweenPitches(play, next, { recorded, plays, base, bodyAt }) {
  const { before, after, call, hitBatter } = play.pitch ?? {}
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
  const start = play.toss ? play.toss.throwAt + 0.23
    : Math.max(0.85, Math.min((runner?.turnsBack ?? 1.6) - 0.35, end - 2.9))
  const ready = Math.min(end, Math.max(play.returnThrow?.end ?? 0, (runner?.backOn ?? end) + 0.25))
  const movers = new Map()
  const pitch = play.toss && pitchAtPlate(recorded, next, plays)
  const hitter = pitch && pitch.actors.find(a => a.id === play.batter)
  const batting = hitter && review(pitch).batting

  function reset(actor, pose, t) {
    if (batting && actor.id === play.batter && actor.playerId === hitter.playerId) {
      const at = playStart(pitch) + (t - play.duration)
      return { ...swingPose(pitch, hitter, at, batting, base), carriedBat: swingBat(pitch, hitter, at) }
    }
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
    const to = setup.pose(actor, base)
    if (t >= end) return to
    const gap = pose.pelvis.distanceTo(to.pelvis)
    if (first && !play.toss && gap > 1.4 && gap < 3) {
      if (t >= ready) return to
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
    return handOver(pose, to, (t - settle) / (end - settle), turn(0, to.hips - pose.hips, 1))
  }
  return { ...play, reset }
}
