import { leaves } from './bat-drop.js'
import { buntTiming } from './bunt.js'
import { chaseAt } from './camera.js'
import { fieldingEvents } from './events.js'
import { playStart, swingTiming } from './swing.js'

// A bat at rest this soon after the moment it was timed to meet the ball was stopped, s.
export const STOPPED_S = 0.12

// Combine recorded play events with the animated setup and first step.
export function review(play) {
  const pitch = play.pitch
  const pickoff = pitch?.call === 'Pickoff'
  // A foul tip goes on into the mitt. To everyone but the umpire it is a missed swing.
  const timing = pitch && (pitch.contact == null || pitch.call === 'FoulTip') ? null : buntTiming(play) ?? swingTiming(play)
  if (timing) {
    timing.chaseAt = chaseAt(play, timing)
    // He tried to stop and met the ball all the same. After a foul his bat goes
    // back to his shoulder, as after any swing that he held up. With the ball
    // in play he lets it go there and runs (bat-drop.js).
    timing.stopped ??= timing.finish < timing.contact + STOPPED_S
    timing.checked ??= timing.stopped && pitch?.call === 'Foul'
    if (timing.checked) timing.goes = leaves(play.actors.find((a) => a.id === play.batter)?.track)
  }
  const events = timing || pitch || play.catches ? fieldingEvents(play, timing?.contact) : []
  const cues = [
    { t: playStart(play), name: 'Setup' },
    { t: 0, name: pickoff ? 'Step' : 'Release' },
  ]
  if (pickoff) cues.push({ t: play.ball[0][0], name: 'Throw' })
  const first = play.catches?.[0]
  let ballEnd = first?.receive && events.length ? events[0].at : Infinity
  if (pitch?.hitBatter || pitch?.call === 'HitByPitch') {
    // The free-flight track continues behind the plate. End the visible
    // pitch at the batter's depth, with no invented deflection or catch.
    const depth = play.actors.find((a) => a.id === play.batter).track[0][1][1]
    ballEnd = (play.ball.find(([, p]) => p[1] <= depth) ?? play.ball.at(-1))[0]
    // A steal track can replace the last pitch samples at plate crossing.
    // Never wait for the catcher's throw to cross the batter's depth.
    if (first?.throwAt != null) ballEnd = Math.min(ballEnd, first.at)
    cues.push({ t: ballEnd, name: pitch.call === 'HitByPitch' ? 'Hit by pitch' : 'Hit batter' })
  } else if (pitch?.call === 'Foul') {
    ballEnd = first?.at ?? play.ball.at(-1)[0]
  }
  if (pitch && !pickoff && !timing) {
    const t = pitch.swing?.[0] ?? pitch.bunt?.turns ?? pitch.decision
    cues.push({ t: Math.max(0, t), name: pitch.swing ? 'Swing' : pitch.bunt ? 'Bunt' : 'Take' })
  }
  if (timing) {
    cues.push({ t: timing.contact, name: 'Contact' })
    if (!pitch || (pitch.fair ?? pitch.call === 'InPlay'))
      cues.push({ t: timing.finish + 0.13, name: 'First step' })
  }
  // Pause on a readable gesture, before a second look can supersede it.
  const signs = play.homeDecisions ?? []
  for (const [i, sign] of signs.entries()) {
    const prev = signs[i - 1]
    if (prev && sign.runner === prev.runner && sign.go === prev.go &&
        sign.runnerGo === prev.runnerGo && sign.at - prev.at <= 1.1) continue
    const until = signs[i + 1]?.at ?? play.duration
    cues.push({ t: sign.at + Math.min(0.2, (until - sign.at) / 2), name: 'Coach' })
  }
  if (play.firstSign) {
    const { at } = play.firstSign
    cues.push({ t: at + Math.min(0.3, (play.duration - at) / 2), name: 'Coach at first' })
  }
  // Receive or Touch already marks the force. Slide shows the heel arriving.
  if (play.pivotSlide) cues.push({ t: play.pivotSlide.end, name: 'Slide' })
  for (const [i, e] of events.entries()) {
    const name = e.reachOnly ? 'Reach' : i ? 'Receive' : e.caughtInAir ? 'Catch' : 'Pickup'
    cues.push({ t: e.at, name })
    for (const touch of e.touches) cues.push({ t: touch.at, name: 'Touch' })
    for (const tag of e.tags) cues.push({ t: tag.at, name: 'Tag' })
    if (e.throwAt != null) cues.push({ t: e.throwAt, name: i ? 'Relay' : 'Throw' })
  }
  return {
    timing,
    ballEnd,
    fieldEnd: !events.length && first?.throwAt != null ? ballEnd : Infinity,
    // Use the recorded swing window for misses. On takes keep the hitter
    // in the load pose through the last bat sample, without a hip turn.
    batting: timing ?? (pitch && !pickoff && pitchTiming(play)),
    events,
    cues: cues.filter((c) => c.t <= play.duration).sort((a, b) => a.t - b.t),
  }
}

function pitchTiming(play) {
  const bunt = buntTiming(play)
  if (bunt) return { ...bunt, goes: leaves(play.actors.find((a) => a.id === play.batter)?.track) }
  const finish = play.bat.at(-1)[0]
  const [launch, contact] = play.pitch.swing ?? [finish + 0.15, finish + 0.2]
  // A pitch he never offered at has no swing to finish. Nor has one he
  // started at and stopped: the game slows his bat to rest, at the latest
  // as it comes round to where it would have met the ball, and its track ends
  // there. A whole swing goes on for a third of a second.
  const take = !play.pitch.swing
  const hitter = play.actors.find((a) => a.id === play.batter)
  return { launch, contact, finish, take, checked: !take && finish < contact + STOPPED_S, goes: leaves(hitter?.track) }
}
