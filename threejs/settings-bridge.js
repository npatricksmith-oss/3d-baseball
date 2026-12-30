// Connects the viewer controls, audio mixer, and half-inning breaks to settings.js (#284).
import { control, post, windowRequest } from './launcher-link.js'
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
  // A stalled socket must also lead back to the launcher status check.
  const signal = action === 'teams' ? undefined : AbortSignal.timeout(10000)
  const response = await post('/exhibition', { action, ...fields }, signal)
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

// A bookmark can name a moment. A reload can only resume the game that wrote it.
export function resumeGame(gameId, hist = history) {
  if (hist.state?.gameId === gameId) return
  if (hist.state?.gameId || hist.state?.league) hist.replaceState({ gameId }, '', '/')
  else hist.replaceState({ gameId }, '')
}

function reloadGame() {
  history.replaceState(null, '', '/')
  location.reload() // Changing only the hash would leave the old page running.
}

function coverWindow(title, label, action, warn = false) {
  const dialog = document.getElementById('window-choice')
  const button = document.getElementById('take-over')
  dialog.oncancel = event => event.preventDefault()
  dialog.onkeydown = event => event.stopPropagation()
  dialog.querySelector('h2').textContent = title
  document.getElementById('window-warning').hidden = !warn
  button.textContent = label
  button.disabled = !action
  button.onclick = action
  if (!dialog.open) dialog.showModal()
}

// Wait here before loading a recording, creating audio or starting a frame loop.
// A replaced page is unloaded, so Take back starts from the same place as Take over.
export async function openWindow(start) {
  if (!hasLauncher()) return start()
  try {
    const lost = history.state?.lost
    if (history.state?.opening) coverWindow('Opening the game…', '', null)
    let state = await windowRequest(lost ? 'check' : 'join', {})
    if (state.archived) {
      control.archived = true
      return start()
    }
    window.addEventListener('pagehide', () => windowRequest('leave', state).catch(() => {}))
    if (lost && state.window !== lost) {
      await new Promise(resolve => coverWindow('The launcher restarted', 'Open game', resolve))
      coverWindow('Opening the game…', '', null)
      state = await windowRequest('join', {})
    }
    while (!state.owner) {
      await new Promise(resolve =>
        coverWindow('Game is open in another window', lost ? 'Take back' : 'Take over', resolve, true))
      coverWindow('Opening the game…', '', null)
      history.replaceState(null, '')
      state = await windowRequest('take', state)
    }
    while (state.starting) {
      await new Promise(done => setTimeout(done, 250))
      state = await windowRequest('check', state)
      if (!state.owner) return location.reload()
    }
    const draw = await start()
    await control.ready
    const current = await windowRequest('check', state, 30000)
    if (!current.owner || current.game.id !== state.game.id) return location.reload()
    control.opened = true
    document.getElementById('window-choice').close()
    return draw
  } catch {
    coverWindow('Could not open the game', 'Retry', () => {
      history.replaceState({ opening: true }, '')
      location.reload()
    })
  }
}

export async function exhibitionSession(session, busy, pause, resume) {
  const cover = document.getElementById('starting-game')
  const button = cover.querySelector('button')
  const message = cover.querySelector('p')
  let ticket = session.ticket, checking, cancel
  let misses = 0, wasPlaying = false
  cover.oncancel = event => event.preventDefault()
  cover.onkeydown = event => event.stopPropagation()
  function block() {
    if (!cover.open) cover.showModal()
    button.disabled = false
    button.textContent = 'Cancel'
    button.onclick = async () => {
      button.disabled = true
      const result = await exhibitionRequest('cancel', { ticket }).catch(() => null)
      cancel?.(result)
    }
  }

  async function check(attempt) {
    if (!attempt && (checking || cover.open)) return
    const request = checking = windowRequest('check', session)
    try {
      let state = await request
      if (request !== checking) return
      if (!state.owner || state.window !== session.window) {
        pause()
        coverWindow('Checking the game…', '', null)
        history.replaceState({ lost: session.window }, '', '/')
        return location.reload()
      }
      if (misses >= 3) {
        document.getElementById('window-choice').close()
        if (wasPlaying && state.game.id === session.game.id && !state.starting) resume()
      }
      misses = 0
      // Withdraw a lost Start before a delayed request can change the game.
      if (attempt && attempt === state.ticket && !state.starting && state.game.id === session.game.id)
        state = await exhibitionRequest('cancel', { ticket: attempt })
      ticket = state.ticket
      if (state.starting) {
        block()
        setTimeout(() => check(ticket), 250)
        return
      }
      if (session.game.id !== state.game.id) return reloadGame()
      cover.close()
    } catch {
      if (request !== checking) return
      if (!attempt) {
        // Until the first draw is ready, only openWindow can dismiss Retry.
        if (control.opened && ++misses === 3) {
          wasPlaying = pause()
          coverWindow('Lost connection to the launcher', 'Try again', refresh)
        }
        return
      }
      message.textContent = 'Could not reach the launcher.'
      button.disabled = false
      button.textContent = 'Try again'
      button.onclick = () => check(attempt)
    } finally {
      if (checking === request) checking = null
    }
  }
  const refresh = () => check()
  window.addEventListener('focus', refresh)
  window.addEventListener('pageshow', event => { if (event.persisted) location.reload() })
  document.addEventListener('visibilitychange', refresh)
  window.setInterval(refresh, 1000)

  return async ({ awayTeam, homeTeam }) => {
    if (control.loading?.()) throw new Error('Still loading the league. Try again in a moment.')
    if (cover.open || busy() || document.querySelector('dialog[open]:not(#settings-dialog)'))
      throw new Error('Finish your live game, report or other open dialog first.')
    checking = null
    block()
    message.textContent = ''
    const canceled = new Promise(resolve => { cancel = resolve })
    try {
      await Promise.race([canceled, exhibitionRequest('start', { ticket, away: awayTeam, home: homeTeam })])
    } catch (error) {
      message.textContent = error.message
    } finally {
      cancel = null
    }
    await check(ticket)
    return message.textContent || 'Start canceled.'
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
    destroy() {
      unsubscribe()
      muteButton?.removeEventListener?.('click', onMuteClick)
      volumeSlider?.removeEventListener?.('input', onVolumeInput)
      speedSelect?.removeEventListener?.('change', onSpeedChange)
      controller.destroy()
    },
  }
}
