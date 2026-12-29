// Connects the viewer controls, audio mixer, and half-inning breaks to settings.js (#284).
import { post } from './launcher-link.js'
import { DEFAULT_SETTINGS, SPEED_OPTIONS, settingsDialog } from './settings.js'

export function isHalfInningBreak(sideChange) {
  return Boolean(sideChange && !sideChange.pitchers && !sideChange.walkUp)
}

function hasLauncher() {
  return (
    typeof location !== 'undefined' &&
    location.hostname === '127.0.0.1' &&
    Boolean(import.meta?.env?.THREEJS_LAUNCHER)
  )
}

export async function exhibitionRequest(action, fields = {}) {
  const response = await post('/exhibition', { action, ...fields })
  if (!response.headers.get('content-type')?.includes('application/json')) {
    throw new Error('Open a new game in the Three.js launcher to start custom-team exhibitions.')
  }
  const data = await response.json()
  if (!response.ok) {
    throw new Error(data.error || 'Could not start the exhibition game.')
  }
  return data
}

export async function discoverExhibitionTeams() {
  if (!hasLauncher()) return null
  try {
    const data = await exhibitionRequest('teams')
    return Array.isArray(data?.teams) && data.teams.length ? data.teams : null
  } catch {
    return null
  }
}

export async function startExhibitionGame({ away, home, seed } = {}) {
  const payload = { away, home }
  if (seed != null && String(seed).trim()) payload.seed = String(seed).trim()
  const data = await exhibitionRequest('start', payload)
  return data.recording
}

export function createCustomExhibitionStarter({
  canStart,
  startGame,
  validate,
  flagButton,
  onLoaded,
  refreshFlag,
}) {
  return async function startCustomExhibition({ awayTeam, homeTeam }) {
    if (canStart && !canStart()) {
      return { ok: false, error: 'Leave your live game first.' }
    }
    const recording = await startGame({ away: awayTeam, home: homeTeam })
    const check = await validate(recording)
    if (!check.ok) {
      return { ok: false, error: check.errors?.[0] || 'This exhibition recording cannot be played.' }
    }
    onLoaded(recording, check.warnings ?? [])
    if (flagButton) flagButton.disabled = false
    refreshFlag?.()
    return { ok: true }
  }
}

// Compute whether an animated half-inning side change should end now.
// Default (5 s) preserves the exact existing animation timing; 0 skips immediately;
// any other positive value counts real seconds while playing (paused stops the timer).
export function halfBreakAction({
  sideChange,
  elapsed,
  playDuration,
  maxTime,
  holdSeconds,
  breakRealS = 0,
  dtMs = 0,
  running = false,
}) {
  if (!isHalfInningBreak(sideChange) || holdSeconds === DEFAULT_SETTINGS.sideCardHoldS) {
    return { done: elapsed >= maxTime, breakRealS: 0, holdAtMax: false }
  }
  if (holdSeconds <= 0) {
    return { done: elapsed >= playDuration, breakRealS: 0, holdAtMax: false }
  }
  if (elapsed < playDuration) {
    return { done: false, breakRealS: 0, holdAtMax: false }
  }
  const nextBreakRealS = running ? breakRealS + Math.max(0, dtMs) / 1000 : breakRealS
  return {
    done: nextBreakRealS >= holdSeconds,
    breakRealS: nextBreakRealS,
    holdAtMax: elapsed >= maxTime && nextBreakRealS < holdSeconds,
  }
}

export function connectViewerSettings({
  dialog,
  button,
  store,
  sound,
  muteButton,
  volumeSlider,
  speedSelect,
  setSpeed,
  changeSpeed,
  pause,
  resume,
  teamNote,
  onStartGame,
}) {
  const controller = settingsDialog(dialog, store, { pause, resume, teamNote, onStartGame })
  let prev = store.get()
  let syncingFromViewer = false

  function syncSpeed(rate) {
    const n = Number(rate)
    if (!SPEED_OPTIONS.includes(n)) return
    syncingFromViewer = true
    try {
      store.update({ speed: n })
    } finally {
      syncingFromViewer = false
    }
  }

  function pushSound(next, activate) {
    if (volumeSlider) volumeSlider.value = String(next.volume)
    sound?.applySettings?.(
      {
        muted: next.muted,
        volume: next.volume,
        crowdVolume: next.crowdVolume,
        voices: next.voices,
      },
      { activate },
    )
  }

  // Initial sync: never create an AudioContext on load, and leave speed untouched when default.
  pushSound(prev, false)
  if (prev.speed !== DEFAULT_SETTINGS.speed) setSpeed?.(prev.speed)

  const unsubscribe = store.subscribe((next) => {
    const old = prev
    prev = next
    if (next.speed !== old.speed && !syncingFromViewer) {
      changeSpeed?.(next.speed)
    }
    if (
      next.muted !== old.muted ||
      next.volume !== old.volume ||
      next.crowdVolume !== old.crowdVolume ||
      next.voices !== old.voices
    ) {
      pushSound(next, old.muted && !next.muted)
    }
  })

  const onMuteClick = () => {
    const muted = muteButton?.getAttribute?.('aria-pressed') === 'true'
    store.update({ muted })
  }
  const onVolumeInput = () => {
    const value = Number(volumeSlider?.value)
    if (Number.isFinite(value)) store.update({ volume: value })
  }
  const onSpeedChange = () => {
    syncSpeed(speedSelect?.value)
  }

  muteButton?.addEventListener?.('click', onMuteClick)
  volumeSlider?.addEventListener?.('input', onVolumeInput)
  speedSelect?.addEventListener?.('change', onSpeedChange)
  if (button) button.onclick = () => controller.open()

  return {
    store,
    dialog: controller,
    holdSeconds: () => store.get().sideCardHoldS,
    syncSpeed,
    setTeams(clubs) {
      store.setTeams(clubs)
      controller.refresh()
    },
    setStartGame(fn, nextNote) {
      controller.setStartGame(fn, nextNote)
    },
    setTeamNote(note) {
      controller.setTeamNote(note)
    },
    destroy() {
      unsubscribe()
      muteButton?.removeEventListener?.('click', onMuteClick)
      volumeSlider?.removeEventListener?.('input', onVolumeInput)
      speedSelect?.removeEventListener?.('change', onSpeedChange)
      controller.destroy()
    },
  }
}
