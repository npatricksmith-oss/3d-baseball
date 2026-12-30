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

async function activeGame() {
  const response = await fetch('/flag', { cache: 'no-store', signal: AbortSignal.timeout(5000) })
  const state = await response.json()
  if (!response.ok || !state?.game?.id || !state.ticket || typeof state.starting !== 'boolean')
    throw new Error('No game information from the launcher.')
  return state
}

// Playing tabs share one lock. Queue the exclusive request first, then ask
// the other tabs to cover and rejoin behind it. A busy tab keeps its lock.
export async function exhibitionSession(session, busy, pause) {
  const cover = document.getElementById('starting-game')
  const button = cover.querySelector('button')
  const message = cover.querySelector('p')
  const lock = 'exhibition-' + session.window
  let locks, channel
  try {
    channel = new BroadcastChannel(lock)
    locks = navigator.locks
  } catch {
    // Storage may be blocked. The launcher's one-use ticket still guards Start.
  }
  let release, cancel, ticket = session.ticket
  cover.oncancel = (event) => event.preventDefault()
  cover.onkeydown = (event) => event.stopPropagation()

  function block() {
    if (!cover.open) cover.showModal()
    button.disabled = false
    button.onclick = async () => {
      button.disabled = true
      const canceled = ticket
      const finish = cancel
      const result = await exhibitionRequest('cancel', { ticket }).catch(() => null)
      finish?.(result)
      channel?.postMessage({ canceled })
    }
  }

  // Every entry, including a reload during export, checks the launcher's
  // current game. Never uncover a stale page or guess after a lost reply.
  async function join(attempt, state) {
    if (locks && !release) {
      try {
        await new Promise((acquired, failed) => {
          locks.request(lock, { mode: 'shared' }, () => new Promise(done => {
            release = done
            acquired()
          })).catch(failed)
        })
      } catch {
        locks = null // Some browsers expose Web Locks but deny every request.
      }
    }
    try {
      state ??= await activeGame()
      // Withdraw a lost Start before a delayed request can change the game.
      if (attempt === state.ticket && !state.starting)
        state = await exhibitionRequest('cancel', { ticket: attempt })
      while (state.starting) {
        ticket = state.ticket
        block()
        await new Promise(resolve => setTimeout(resolve, 250))
        state = await activeGame()
      }
      if (state.game.id !== session.game.id) return reloadGame()
      ticket = state.ticket
      cover.close()
      return true
    } catch {
      message.textContent = 'Could not confirm which game is open. Reconnect to the launcher and reload.'
      button.disabled = false
      button.textContent = 'Reload'
      button.onclick = reloadGame
    }
  }

  const blocked = () => busy() || document.querySelector('dialog[open]:not(#settings-dialog)')
  if (channel) channel.onmessage = ({ data }) => {
    if (data.canceled === ticket) cancel?.()
    if (!data.start || !release || cover.open || blocked()) return
    ticket = data.start
    pause()
    block()
    release()
    release = null
    join()
  }
  block()
  if (!await join()) return null

  // Web Locks and broadcasts stop at the profile boundary. An open note
  // still belongs to the old game, so let its writer finish before reloading.
  let checking = false
  async function check() {
    if (checking || cover.open || document.hidden) return
    checking = true
    const state = await activeGame().catch(() => null)
    checking = false
    if (!state || cover.open || blocked()) return
    if (state.game.id !== session.game.id || state.starting) {
      pause()
      block()
      await join(null, state)
    } else ticket = state.ticket
  }
  window.addEventListener('focus', check)
  window.addEventListener('pageshow', check)
  document.addEventListener('visibilitychange', check)
  window.setInterval(check, 3000)

  return async ({ awayTeam, homeTeam }) => {
    if (cover.open || blocked()) throw new Error('Finish your live game, report or other open dialog first.')
    block()
    message.textContent = ''
    const canceled = new Promise(resolve => { cancel = resolve })
    let attempt
    const start = () => {
      attempt = ticket
      return Promise.race([canceled, exhibitionRequest('start', { ticket, away: awayTeam, home: homeTeam })])
    }
    try {
      const launch = locks ? locks.request(lock, { signal: AbortSignal.timeout(5000) }, start) : start()
      channel?.postMessage({ start: ticket })
      release?.()
      release = null
      const result = await launch
      if (result?.game?.id === ticket) return reloadGame()
      message.textContent = ''
    } catch (error) {
      message.textContent = !attempt && error.name === 'TimeoutError'
        ? 'Close the dialog or finish the game in the other tab first.'
        : error.message
    } finally {
      cancel = null
    }
    await join(attempt)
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
