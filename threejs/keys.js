// Keyboard rules for the viewer's own shortcuts (#432).

// Input types that take typed text. In these, Space types a space.
const TEXT_INPUTS = new Set([
  'text', 'search', 'email', 'url', 'tel', 'password', 'number',
  'date', 'datetime-local', 'month', 'time', 'week',
])

// True when the focused element takes typed text, so a key belongs to it.
export function typesText(target) {
  if (!target) return false
  if (target.isContentEditable) return true
  if (target.tagName === 'TEXTAREA') return true
  if (target.tagName === 'INPUT') return TEXT_INPUTS.has(String(target.type || 'text').toLowerCase())
  return false
}

function plainKey(event, code) {
  return (
    event.code === code &&
    !event.altKey &&
    !event.metaKey &&
    !event.ctrlKey &&
    !event.shiftKey &&
    !typesText(event.target)
  )
}

// Space plays and pauses the replay wherever the focus is, except in a text
// box. A focused button, camera list or slider does not take the key: the
// browser would click that button or open that list, and the replay would not pause.
export function spaceToggles(event) {
  return (
    event.code === 'Space' &&
    !event.altKey &&
    !event.metaKey &&
    !event.ctrlKey &&
    !typesText(event.target)
  )
}

// C toggles the fielder close-up when focus is not in a text input.
export function closeupToggles(event) {
  return plainKey(event, 'KeyC')
}

// Z toggles the strike-zone border overlay when focus is not in a text input.
export function zoneToggles(event) {
  return plainKey(event, 'KeyZ')
}

// R shows or hides the players' ratings when focus is not in a text input.
export function ratingsToggles(event) {
  return plainKey(event, 'KeyR')
}

// S shows or hides the Tracking view when focus is not in a text input.
export function trackingToggles(event) {
  return plainKey(event, 'KeyS')
}

// H opens the highlights when focus is not in a text input.
export function highlightsOpen(event) {
  return plainKey(event, 'KeyH')
}

// A shows the last close play again when focus is not in a text input.
export function closePlayShows(event) {
  return plainKey(event, 'KeyA')
}

// B opens the statistics screen (the box score) when focus is not in a text input.
export function statsOpens(event) {
  return plainKey(event, 'KeyB')
}

// Comma opens the game settings screen when focus is not in a text input.
export function settingsOpens(event) {
  return plainKey(event, 'Comma')
}
