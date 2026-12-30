// Connects the viewer controls, audio mixer, and half-inning breaks to settings.js (#284).
import { control, rememberPage, post, windowRequest } from './launcher-link.js'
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
  if (hist.state?.gameId || hist.state?.league) rememberPage({ gameId }, '/', hist)
  else rememberPage({ gameId }, undefined, hist)
}

function reloadGame() {
  rememberPage(null, '/')
  location.reload() // Changing only the hash would leave the old page running.
}

// Reconcile only with the launcher that supplied this recording. The page
// never infers ownership from another tab, a timer or the game ID.
export async function exhibitionSession(session, busy, pause) {
  const cover = document.getElementById('starting-game')
  const button = cover.querySelector('button')
  const message = cover.querySelector('p')
  const choice = document.getElementById('window-choice')
  const watch = choice.querySelector('button')
  const take = document.getElementById('take-over')
  const later = document.getElementById('take-control')
  control.archived = session.archived
  let ticket, checking, cancel, replaced, ready = false
  function role(state) {
    control.owner = state.owner
    document.body.classList.toggle('watching', !state.owner)
    later.hidden = state.owner
  }
  for (const dialog of [cover, choice]) {
    dialog.oncancel = event => event.preventDefault()
    dialog.onkeydown = event => event.stopPropagation()
  }
  function offer(lost, restart) {
    if (ready) pause()
    replaced = restart
    watch.hidden = false
    take.onclick = takeControl
    cover.close()
    choice.querySelector('h2').textContent = restart ? 'The launcher restarted'
      : lost ? 'Another window took control' : 'Game open in another window'
    choice.querySelector('p').textContent = restart ? 'Keep watching here or open the new game.'
      : 'Watch here, or take over to make changes.'
    watch.textContent = restart ? 'Keep watching' : 'Watch'
    take.textContent = later.textContent = restart ? 'Reconnect' : lost ? 'Take back' : 'Take over'
    if (!choice.open) choice.showModal()
  }
  function retry(task) {
    choice.querySelector('h2').textContent = 'Could not open the game'
    choice.querySelector('p').textContent = 'Check the connection and try again.'
    watch.hidden = true
    take.textContent = 'Retry'
    take.onclick = task
    if (!choice.open) choice.showModal()
  }
  control.retry = () => retry(follow)

  function opening() {
    watch.hidden = true
    take.disabled = later.disabled = true
    choice.querySelector('h2').textContent = 'Opening the game…'
    choice.querySelector('p').textContent = 'Checking the latest pitch.'
    if (!choice.open) choice.showModal()
  }
  // Don't uncover stale controls between receiving the key and loading the game.
  async function follow() {
    if (replaced) return choice.close()
    opening()
    try {
      if (!session.archived) await control.follow?.()
      if (control.owner) {
        // The first draw can keep the browser busy longer than a heartbeat.
        const state = await windowRequest('check', session, 30000)
        if (!state.owner) {
          role(state)
          return offer(true, state.window !== session.window && state)
        }
      }
      choice.close()
    } catch {
      retry(follow)
    } finally {
      take.disabled = later.disabled = false
    }
  }
  watch.onclick = follow
  async function takeControl() {
    if (!replaced) {
      opening()
      return check('take').finally(() => { take.disabled = later.disabled = false })
    }
    if (control.pending?.()) {
      // A report may exist only in memory. Give its original tab a key
      // on the new launcher to send the original play before discarding it.
      try {
        const state = await windowRequest('take', replaced)
        replaced = state
        if (!state.owner) throw new Error()
        await control.flush()
        if (control.pending()) {
          choice.close()
          return
        }
      } catch {
        return retry(takeControl)
      }
    }
    reloadGame()
  }
  take.onclick = later.onclick = takeControl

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

  async function check(action = 'check', attempt) {
    if (action === 'check' && !attempt && (checking || cover.open || choice.open || replaced)) return
    const request = windowRequest(action, session)
    checking = request
    try {
      let state = await request
      if (request !== checking) return
      const lost = ready && control.owner
      role(state)
      if (state.window !== session.window) return offer(lost, state)
      if (!state.owner && (lost || action === 'join')) return offer(lost, false)
      if (state.owner && action !== 'take') choice.close()
      // Withdraw a lost Start before a delayed request can change the game.
      if (attempt && attempt === state.ticket && !state.starting && state.owner && state.game.id === session.game.id) {
        // Cancel also returns the current game if publication won the race.
        state = { ...await exhibitionRequest('cancel', { ticket: attempt }), owner: true }
      }
      ticket = state.ticket
      if (state.starting && state.owner) {
        block()
        setTimeout(() => check('check', ticket), 250)
        return
      }
      if (action === 'take') control.flush?.()
      if (session.game.id !== state.game.id && !control.pending?.()) {
        block()
        return reloadGame()
      }
      cover.close()
      if (action === 'take') await follow()
      else if (!state.owner) await control.observe?.(state.pitch)
    } catch {
      if (request !== checking || (ready && !attempt && action === 'check')) return
      if (action === 'take') return retry(takeControl)
      if (!cover.open) cover.showModal()
      message.textContent = 'Could not reach the launcher.'
      button.disabled = false
      button.textContent = 'Try again'
      button.onclick = () => check(action, attempt)
    } finally {
      if (checking === request) checking = null
    }
  }
  window.addEventListener('pagehide', () => windowRequest('leave', replaced || session).catch(() => {}))
  await check('join')
  ready = true
  const refresh = () => check()
  window.addEventListener('focus', refresh)
  window.addEventListener('pageshow', event => event.persisted ? check('join') : refresh())
  document.addEventListener('visibilitychange', refresh)
  window.setInterval(refresh, 1500)
  if (session.archived) return null

  return async ({ awayTeam, homeTeam }) => {
    if (!control.owner) throw new Error('Take control first.')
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
    await check('check', ticket)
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
