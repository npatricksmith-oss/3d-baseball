import { fieldingEvents } from './events.js'
import { setupStart, swingTiming } from './swing.js'

// Combine recorded play events with the animated setup and first step.
export function review(play) {
  const timing = swingTiming(play)
  const events = timing ? fieldingEvents(play, timing.contact) : []
  const cues = [
    { t: setupStart, name: 'Setup' },
    { t: 0, name: 'Release' },
  ]
  if (timing) {
    cues.push({ t: timing.contact, name: 'Contact' })
    cues.push({ t: timing.finish + 0.13, name: 'First step' })
  }
  for (const [i, e] of events.entries()) {
    const name = e.reachOnly ? 'Reach' : i ? 'Receive' : e.caughtInAir ? 'Catch' : 'Pickup'
    cues.push({ t: e.at, name })
    for (const touch of e.touches) cues.push({ t: touch.at, name: 'Touch' })
    if (e.throwAt != null) cues.push({ t: e.throwAt, name: i ? 'Relay' : 'Throw' })
  }
  return {
    timing,
    events,
    cues: cues.filter((c) => c.t <= play.duration).sort((a, b) => a.t - b.t),
  }
}
