import { batterChanged } from './batter-pa.js'
import { nextShown } from './pacing.js'

// A change of sides or pitchers still happens in condensed playback.
// Keep the intermission, but only introduce the man walking to the plate
// if we will actually see him bat. Skipping his first few pitches is fine.
export function breakSound(plays, index, change, every) {
  if (every || !change || !change.walkUp && change.walkUpAt == null) return change
  const shown = nextShown(plays, index, false)
  if (shown != null && !batterChanged(plays[index + 1], plays[shown])) return change
  if (change.walkUp && !change.pitchers) return null
  return { ...change, walkUp: null, walkUpAt: null }
}
