// Compare the last picture before advancePitch (or the end of the break)
// with the first picture of the next pitch, on the viewer's clock.
import { inMirror } from './bat-hold.js'
import { tagsShown } from './body-tag.js'
import { catcherDone } from './catcher.js'
import { deckPose, onDeck } from './hitter-walk.js'
import { breakLength } from './inning.js'
import { momentAt, stagedPlay } from './moment.js'
import { fitMound } from './mound.js'
import { fitToBase, turn } from './motion.js'
import { breakAfter } from './pitching-change.js'
import { review } from './review.js'
import { scorersDone } from './scorer-finish.js'
import { breakPose, sideChangeState } from './side-change.js'
import { playStart } from './swing.js'
import { coachPose, firstCoach, thirdCoach } from './third-coach.js'
import { umpirePose, umpireSignals, umpires } from './umpires.js'

function picture({ play, info, park, change, deck }, t, running) {
  const { events, timing } = info
  const people = new Map()
  const elapsed = t - play.duration
  const changing = change && elapsed > 0
  const frame = momentAt(play, t, info, park, changing, running)
  function add(actor, pose) {
    const role = actor.umpire ? 'U' + actor.umpireRole : actor.coach ? 'C' + actor.coachBase
      : actor.fielding ? 'F' + (actor.id & 127) : actor === deck?.actor ? 'deck' : actor.id === play.batter ? 'bat' : 'run'
    const id = actor.umpire || actor.coach ? role + '-' + actor.id : actor.playerId ?? actor.id
    fitMound(pose, park, frame.playTime)
    for (const leg of pose.legs) fitToBase(leg, park.base)
    people.set(id, { role, pose: inMirror(pose, 1) })
  }
  for (const actor of umpires()) add(actor, umpirePose(play, actor, changing ? t : frame.playTime, events, park.base, timing, changing ? change.umpires : undefined))
  if (changing) {
    for (const mover of sideChangeState(change, elapsed).active)
      add(mover.actor, breakPose(mover, elapsed, change))
  } else {
    const signals = umpireSignals(play, events, park.base)
    for (const actor of [firstCoach(play), thirdCoach(play)])
      add(actor, coachPose(play, actor, frame.playTime, park.base, events, signals))
    if (deck) add(deck.actor, change?.walkUp?.depart < 0 && change.walkUp.pose ? change.walkUp.pose(elapsed) : deckPose(deck, t))
    for (const actor of play.actors) {
      const mover = actor.fielding && change?.movers.find(m => m.leaves < elapsed && m.actor.id === actor.id && m.actor.playerId === actor.playerId)
      add(actor, mover ? mover.pose(elapsed) : frame.poseOf(actor))
    }
  }
  return people
}

export function differences(a, b) {
  const joints = p => [p.neck, ...p.arms.flatMap(l => [l.shoulder, l.elbow, l.hand]), ...p.legs.flatMap(l => [l.hip, l.knee, l.ankle])]
    .map(v => v.clone().sub(p.pelvis))
  const other = joints(b)
  return [
    a.pelvis.distanceTo(b.pelvis),
    Math.max(...joints(a).map((v, i) => v.distanceTo(other[i]))),
    Math.max(...['hips', 'chest', 'head'].map(k => Math.abs(turn(0, a[k] - b[k], 1)) * 180 / Math.PI)),
  ]
}

export function* boundaries({ plays, park }, rates = [1, 2, 0], include = () => true) {
  function stage(i) {
    const play = stagedPlay(plays[i], park, plays[i + 1], plays)
    const change = plays[i + 1] && breakAfter(plays, i, play, park, { hitters: true })
    return { index: i, play, park, change, info: review(play), deck: onDeck(plays, i, play, park) }
  }
  let previous
  for (let i = 0; i + 1 < plays.length; i++) {
    if (!include(plays[i], plays[i + 1])) continue
    const current = previous?.index === i ? previous : stage(i)
    const next = stage(i + 1)
    previous = next
    const { play, info, change } = current
    const max = change ? play.duration + change.duration
      : Math.max(play.duration, catcherDone(play, info.events[0]), scorersDone(play), tagsShown(info.events))
    const end = change ? max : Math.max(plays[i].duration + breakLength(plays, i), play.returnThrow?.end ?? 0, play.walkedBack ?? 0)
    const start = playStart(play)
    for (const rate of rates) {
      const dt = rate / 60
      const at = rate ? Math.min(max, start + (Math.ceil((end - start) / dt) - 1) * dt) : max
      const before = picture(current, at, !!rate)
      const after = picture(next, playStart(next.play), !!rate)
      const changes = []
      for (const [id, { role, pose }] of after) {
        const old = before.get(id)
        changes.push([role, ...(old ? differences(old.pose, pose) : [])])
      }
      yield { i, rate, call: play.pitch.call, kind: change ? change.pitchers ? 'relief' : change.walkUp ? 'hitter' : 'sides' : 'pitch',
        at, max, reset: !!play.reset, ordinary: !!play.returnThrow && !play.toss, changes, left: [...before.keys()].filter(id => !after.has(id)).length }
    }
  }
}
