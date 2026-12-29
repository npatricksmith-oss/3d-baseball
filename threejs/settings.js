// Self-contained game settings module (#284, docs/hud.md §5, docs/sound.md §2–4).
// Manages team selection, playback speed, half-inning break duration, and sound controls
// with strict validation, safe storage persistence, subscriptions, and an accessible form controller.
export const STORAGE_KEY = '3d-baseball.settings.v1'
export const SPEED_OPTIONS = Object.freeze([0.25, 0.5, 1, 2, 4, 6, 10])
export const SPEED_LABELS = Object.freeze({
  0.25: '¼×',
  0.5: '½×',
  1: '1×',
  2: '2×',
  4: '4×',
  6: '6×',
  10: '10×',
})
export const MIN_BREAK_S = 0
export const MAX_BREAK_S = 30

export const DEFAULT_SETTINGS = Object.freeze({
  awayTeam: null,
  homeTeam: null,
  speed: 1,
  sideCardHoldS: 5,
  muted: false,
  volume: 0.55,
  voices: true,
  crowdVolume: 1,
})

function defaultStorage() {
  try {
    return globalThis.localStorage ?? null
  } catch {
    return null
  }
}

function teamEntry(team) {
  if (typeof team === 'string') {
    const clean = team.trim()
    return clean ? { id: clean, name: clean } : null
  }
  if (!team || typeof team !== 'object') return null
  const id = normalizeTeamId(team.id)
  if (id == null) return null
  const name = typeof team.name === 'string' && team.name.trim() ? team.name.trim() : String(id)
  return { id, name }
}

function normalizeTeamList(teams) {
  if (!Array.isArray(teams)) return []
  const seen = new Set()
  const out = []
  for (const raw of teams) {
    const entry = teamEntry(raw)
    if (!entry || seen.has(entry.id)) continue
    seen.add(entry.id)
    out.push(entry)
  }
  return out
}

function normalizeTeamId(value) {
  if (typeof value === 'number') return Number.isInteger(value) && value >= 0 ? value : null
  if (typeof value === 'string') {
    const clean = value.trim()
    return clean ? clean : null
  }
  return null
}

function coerceCatalogId(value, catalog) {
  const id = normalizeTeamId(value)
  if (id == null) return null
  if (!catalog.length) return id
  const match = catalog.find((t) => t.id === id || String(t.id) === String(id))
  return match ? match.id : null
}

function clampFinite(value, min, max, fallback, precision = 100) {
  if (value === null || value === undefined || value === '' || typeof value === 'boolean') return fallback
  const n = Number(value)
  if (!Number.isFinite(n)) return fallback
  const clamped = Math.min(max, Math.max(min, n))
  return Math.round(clamped * precision) / precision
}

function normalizeSpeed(value) {
  if (value === null || value === undefined || value === '' || typeof value === 'boolean') {
    return DEFAULT_SETTINGS.speed
  }
  const n = Number(value)
  return SPEED_OPTIONS.includes(n) ? n : DEFAULT_SETTINGS.speed
}

// Validate and clamp arbitrary input into a complete settings object.
// When `teams` is supplied, invalid IDs are cleared and away/home never collide.
export function normalizeSettings(raw, teams = null) {
  const input = raw && typeof raw === 'object' ? raw : {}
  const catalog = normalizeTeamList(teams)
  let awayTeam = coerceCatalogId(input.awayTeam, catalog)
  let homeTeam = coerceCatalogId(input.homeTeam, catalog)

  if (awayTeam != null && homeTeam != null && awayTeam === homeTeam) {
    if (catalog.length >= 2) {
      homeTeam = catalog.find((t) => t.id !== awayTeam)?.id ?? null
    } else {
      homeTeam = null
    }
  }

  return {
    awayTeam,
    homeTeam,
    speed: normalizeSpeed(input.speed),
    sideCardHoldS: clampFinite(input.sideCardHoldS, MIN_BREAK_S, MAX_BREAK_S, DEFAULT_SETTINGS.sideCardHoldS, 2),
    muted: typeof input.muted === 'boolean' ? input.muted : DEFAULT_SETTINGS.muted,
    volume: clampFinite(input.volume, 0, 1, DEFAULT_SETTINGS.volume, 100),
    voices: typeof input.voices === 'boolean' ? input.voices : DEFAULT_SETTINGS.voices,
    crowdVolume: clampFinite(input.crowdVolume, 0, 1, DEFAULT_SETTINGS.crowdVolume, 100),
  }
}

// Change either team slot while keeping away and home distinct (swapping when both are set).
export function resolveTeamSelection(settings, side, nextValue, teams = null) {
  const current = normalizeSettings(settings, teams)
  const catalog = normalizeTeamList(teams)
  const nextId = coerceCatalogId(nextValue, catalog)
  if (side !== 'away' && side !== 'home') return current
  const otherSide = side === 'away' ? 'homeTeam' : 'awayTeam'
  const thisSide = side === 'away' ? 'awayTeam' : 'homeTeam'
  if (nextId == null) {
    return { ...current, [thisSide]: null }
  }
  if (current[otherSide] === nextId) {
    return {
      ...current,
      [thisSide]: nextId,
      [otherSide]: current[thisSide],
    }
  }
  return { ...current, [thisSide]: nextId }
}

export function loadSettings(storage = defaultStorage(), teams = null) {
  if (!storage?.getItem) return normalizeSettings(DEFAULT_SETTINGS, teams)
  try {
    const raw = storage.getItem(STORAGE_KEY)
    if (!raw) return normalizeSettings(DEFAULT_SETTINGS, teams)
    return normalizeSettings(JSON.parse(raw), teams)
  } catch {
    return normalizeSettings(DEFAULT_SETTINGS, teams)
  }
}

export function saveSettings(settings, storage = defaultStorage(), teams = null) {
  const normalized = normalizeSettings(settings, teams)
  if (!storage?.setItem) return { ok: false, settings: normalized }
  try {
    storage.setItem(STORAGE_KEY, JSON.stringify(normalized))
    return { ok: true, settings: normalized }
  } catch {
    return { ok: false, settings: normalized }
  }
}

function sameSettings(a, b) {
  return (
    a.awayTeam === b.awayTeam &&
    a.homeTeam === b.homeTeam &&
    a.speed === b.speed &&
    a.sideCardHoldS === b.sideCardHoldS &&
    a.muted === b.muted &&
    a.volume === b.volume &&
    a.voices === b.voices &&
    a.crowdVolume === b.crowdVolume
  )
}

export function createSettingsStore({ storage = defaultStorage(), teams = null } = {}) {
  let catalog = normalizeTeamList(teams)
  let state = loadSettings(storage, catalog)
  const listeners = new Set()

  function notify() {
    const snap = Object.freeze({ ...state })
    for (const listener of listeners) listener(snap)
  }

  return {
    get() {
      return Object.freeze({ ...state })
    },
    getTeams() {
      return catalog.slice()
    },
    setTeams(nextTeams) {
      catalog = normalizeTeamList(nextTeams)
      const next = normalizeSettings(state, catalog)
      if (!sameSettings(state, next)) {
        state = next
        saveSettings(state, storage, catalog)
        notify()
      }
      return this.get()
    },
    update(patch) {
      if (!patch || typeof patch !== 'object') return this.get()
      let candidate = { ...state }
      if ('awayTeam' in patch && !('homeTeam' in patch)) {
        candidate = resolveTeamSelection(candidate, 'away', patch.awayTeam, catalog)
      } else if ('homeTeam' in patch && !('awayTeam' in patch)) {
        candidate = resolveTeamSelection(candidate, 'home', patch.homeTeam, catalog)
      }
      const merged = normalizeSettings({ ...candidate, ...patch, ...(
        ('awayTeam' in patch) !== ('homeTeam' in patch)
          ? { awayTeam: candidate.awayTeam, homeTeam: candidate.homeTeam }
          : {}
      ) }, catalog)
      if (!sameSettings(state, merged)) {
        state = merged
        saveSettings(state, storage, catalog)
        notify()
      }
      return this.get()
    },
    reset() {
      const next = normalizeSettings(DEFAULT_SETTINGS, catalog)
      const changed = !sameSettings(state, next)
      state = next
      saveSettings(state, storage, catalog)
      if (changed) notify()
      return this.get()
    },
    subscribe(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
}

function el(tag, text, className) {
  const node = document.createElement(tag)
  if (text != null) node.textContent = text
  if (className) node.className = className
  return node
}

function makeOption(label, value, selected) {
  const opt = el('option', label)
  opt.value = value
  opt.selected = Boolean(selected)
  return opt
}

function pctText(value) {
  return `${Math.round(value * 100)}%`
}

// Build an accessible settings form bound to `store`. Uses standard DOM elements and
// `textContent` only so it works cleanly in browsers and headless DOM tests alike.
export function renderSettingsForm(store, { teams, onClose, teamNote, onStartGame } = {}) {
  const catalog = normalizeTeamList(teams ?? store.getTeams())
  const current = store.get()
  const form = el('form', null, 'settings-form')
  form.setAttribute?.('aria-label', 'Game settings')
  form.onsubmit = (event) => {
    event?.preventDefault?.()
    onClose?.()
  }

  // Team selection section.
  const teamSection = el('fieldset', null, 'settings-group')
  teamSection.append(el('legend', 'Teams'))
  const awaySelect = el('select', null, 'settings-away')
  const homeSelect = el('select', null, 'settings-home')
  let startBtn = null
  let startStatus = null
  let starting = false
  if (catalog.length) {
    for (const [select, side, labelText] of [
      [awaySelect, 'away', 'Away team'],
      [homeSelect, 'home', 'Home team'],
    ]) {
      const field = el('label', labelText, 'settings-field')
      select.setAttribute?.('aria-label', labelText)
      select.onchange = () => {
        const value = select.value === '' ? null : select.value
        const matched = catalog.find((t) => String(t.id) === String(value))
        store.update(side === 'away' ? { awayTeam: matched ? matched.id : null } : { homeTeam: matched ? matched.id : null })
        sync()
      }
      field.append(select)
      teamSection.append(field)
    }
    if (onStartGame) {
      const startRow = el('div', null, 'settings-start-row')
      startBtn = el('button', 'Start new game', 'settings-start')
      startBtn.type = 'button'
      startStatus = el('div', '', 'settings-status')
      startStatus.setAttribute?.('role', 'status')
      startBtn.onclick = async () => {
        const s = store.get()
        if (starting || s.awayTeam == null || s.homeTeam == null || s.awayTeam === s.homeTeam) return
        const away = catalog.find((t) => t.id === s.awayTeam)
        const home = catalog.find((t) => t.id === s.homeTeam)
        starting = true
        sync()
        startBtn.textContent = 'Starting game…'
        startStatus.textContent = away && home
          ? `Simulating ${away.name} at ${home.name}…`
          : 'Simulating new exhibition game…'
        try {
          const result = await onStartGame({ awayTeam: s.awayTeam, homeTeam: s.homeTeam })
          if (result && result.ok === false) {
            starting = false
            startBtn.textContent = 'Start new game'
            startStatus.textContent = result.error || 'Could not start the new game.'
            sync()
            return
          }
          starting = false
          onClose?.({ resume: false })
        } catch (error) {
          starting = false
          startBtn.textContent = 'Start new game'
          startStatus.textContent = error?.message || 'Could not start the new game.'
          sync()
        }
      }
      startRow.append(startBtn, startStatus)
      teamSection.append(startRow)
    }
    if (teamNote) teamSection.append(el('div', teamNote, 'settings-note'))
  } else {
    teamSection.append(el('div', 'Team choices appear when a league or exhibition roster is loaded.', 'settings-note'))
  }
  form.append(teamSection)

  // Playback section.
  const playbackSection = el('fieldset', null, 'settings-group')
  playbackSection.append(el('legend', 'Playback'))
  const speedField = el('label', 'Playback speed', 'settings-field')
  const speedSelect = el('select', null, 'settings-speed')
  speedSelect.setAttribute?.('aria-label', 'Playback speed')
  for (const value of SPEED_OPTIONS) {
    speedSelect.append(makeOption(SPEED_LABELS[value] ?? `${value}×`, String(value), value === current.speed))
  }
  const speedNote = el('div', '', 'settings-note')
  speedSelect.onchange = () => {
    store.update({ speed: Number(speedSelect.value) })
    sync()
  }
  speedField.append(speedSelect)
  playbackSection.append(speedField, speedNote)

  const breakField = el('label', 'Break between halves (seconds)', 'settings-field')
  const breakInput = el('input', null, 'settings-break')
  breakInput.type = 'number'
  breakInput.min = String(MIN_BREAK_S)
  breakInput.max = String(MAX_BREAK_S)
  breakInput.step = '0.5'
  breakInput.inputMode = 'decimal'
  breakInput.setAttribute?.('aria-label', 'Break between halves (seconds)')
  breakInput.onchange = () => {
    store.update({ sideCardHoldS: breakInput.value })
    sync()
  }
  breakField.append(breakInput)
  playbackSection.append(breakField, el('div', 'Set to 0 to skip waiting between half-innings.', 'settings-note'))
  form.append(playbackSection)

  // Sound section.
  const soundSection = el('fieldset', null, 'settings-group')
  soundSection.append(el('legend', 'Sound'))

  const muteField = el('label', null, 'settings-check')
  const muteInput = el('input', null, 'settings-mute')
  muteInput.type = 'checkbox'
  muteInput.onchange = () => {
    store.update({ muted: Boolean(muteInput.checked) })
    sync()
  }
  muteField.append(muteInput, el('span', 'Mute all sound'))
  soundSection.append(muteField)

  const volumeField = el('label', 'Master volume', 'settings-field')
  const volumeInput = el('input', null, 'settings-volume')
  volumeInput.type = 'range'
  volumeInput.min = '0'
  volumeInput.max = '1'
  volumeInput.step = '0.01'
  const volumeOut = el('output', pctText(current.volume), 'settings-output')
  volumeInput.oninput = () => {
    store.update({ volume: Number(volumeInput.value) })
    sync()
  }
  volumeField.append(volumeInput, volumeOut)
  soundSection.append(volumeField)

  const crowdField = el('label', 'Crowd volume', 'settings-field')
  const crowdInput = el('input', null, 'settings-crowd-volume')
  crowdInput.type = 'range'
  crowdInput.min = '0'
  crowdInput.max = '1'
  crowdInput.step = '0.01'
  const crowdOut = el('output', pctText(current.crowdVolume), 'settings-output')
  crowdInput.oninput = () => {
    store.update({ crowdVolume: Number(crowdInput.value) })
    sync()
  }
  crowdField.append(crowdInput, crowdOut)
  soundSection.append(crowdField)

  const voicesField = el('label', null, 'settings-check')
  const voicesInput = el('input', null, 'settings-voices')
  voicesInput.type = 'checkbox'
  voicesInput.onchange = () => {
    store.update({ voices: Boolean(voicesInput.checked) })
    sync()
  }
  voicesField.append(voicesInput, el('span', 'Umpire and fielder voice calls'))
  soundSection.append(voicesField)
  form.append(soundSection)

  // Actions.
  const actions = el('div', null, 'settings-actions')
  const resetBtn = el('button', 'Reset defaults', 'settings-reset')
  resetBtn.type = 'button'
  resetBtn.onclick = () => {
    store.reset()
    sync()
  }
  const doneBtn = el('button', 'Done', 'settings-done')
  doneBtn.type = 'button'
  doneBtn.onclick = () => onClose?.()
  actions.append(resetBtn, doneBtn)
  form.append(actions)

  function syncSelect(select, selectedId) {
    const opts = [makeOption('Default', '', selectedId == null)]
    for (const team of catalog) {
      opts.push(makeOption(team.name, String(team.id), team.id === selectedId))
    }
    select.replaceChildren(...opts)
    select.value = selectedId == null ? '' : String(selectedId)
  }

  function sync() {
    const s = store.get()
    if (catalog.length) {
      syncSelect(awaySelect, s.awayTeam)
      syncSelect(homeSelect, s.homeTeam)
      awaySelect.disabled = starting
      homeSelect.disabled = starting
      if (startBtn) {
        const ready = s.awayTeam != null && s.homeTeam != null && s.awayTeam !== s.homeTeam
        startBtn.disabled = starting || !ready
        if (!starting && startStatus && !startStatus.textContent) {
          startStatus.textContent = ready ? '' : 'Pick both an away and home team to start a new exhibition game.'
        } else if (!starting && startStatus && ready && startStatus.textContent.startsWith('Pick both')) {
          startStatus.textContent = ''
        }
      }
    }
    speedSelect.value = String(s.speed)
    for (const opt of speedSelect.children ?? []) {
      opt.selected = opt.value === String(s.speed)
    }
    speedNote.textContent = s.speed > 2 ? 'Audio mutes above 2× speed.' : ''
    speedNote.hidden = s.speed <= 2
    breakInput.value = String(s.sideCardHoldS)
    muteInput.checked = s.muted
    volumeInput.value = String(s.volume)
    volumeOut.textContent = pctText(s.volume)
    crowdInput.value = String(s.crowdVolume)
    crowdOut.textContent = pctText(s.crowdVolume)
    voicesInput.checked = s.voices
  }

  sync()
  form._cleanup = store.subscribe(sync)
  return form
}

export function settingsDialog(dialog, store, { teams, pause, resume, teamNote, onStartGame } = {}) {
  const mount = dialog?.querySelector?.('#settings-body') ?? dialog
  const closeBtn = dialog?.querySelector?.('#settings-close') ?? null
  let open = false
  let wasRunning = false
  let cleanupForm = null
  let currentNote = teamNote
  let currentStartGame = onStartGame

  function mountForm() {
    cleanupForm?.()
    const form = renderSettingsForm(store, {
      teams,
      onClose: hide,
      teamNote: currentNote,
      onStartGame: currentStartGame,
    })
    cleanupForm = form._cleanup ?? null
    mount?.replaceChildren?.(form)
  }

  function finishClose(shouldResume = true) {
    cleanupForm?.()
    cleanupForm = null
    open = false
    if (dialog) {
      dialog.hidden = true
      dialog.setAttribute?.('aria-hidden', 'true')
    }
    const resumeNow = wasRunning && shouldResume
    wasRunning = false
    if (resumeNow) resume?.()
  }

  function show() {
    if (!open) wasRunning = Boolean(pause?.())
    open = true
    if (dialog) {
      dialog.hidden = false
      dialog.setAttribute?.('aria-hidden', 'false')
      mountForm()
      if (typeof dialog.showModal === 'function') {
        if (!dialog.open) dialog.showModal()
      } else dialog.open = true
      dialog.querySelector?.('#settings-close, select, input, button')?.focus?.()
    }
  }

  function hide({ resume: shouldResume = true } = {}) {
    if (!open && !dialog?.open) return
    if (!shouldResume) wasRunning = false
    if (dialog) {
      if (typeof dialog.close === 'function' && dialog.open) {
        dialog.close()
        // Fake DOMs in tests do not fire a native 'close' event.
        if (open) finishClose(shouldResume)
        return
      }
      dialog.open = false
    }
    finishClose(shouldResume)
  }

  const onClose = () => {
    if (open || (dialog && !dialog.hidden)) finishClose(true)
  }
  const onBackdropClick = (event) => {
    if (event?.target === dialog) hide()
  }

  if (dialog) {
    dialog.hidden = true
    dialog.setAttribute?.('aria-hidden', 'true')
    dialog.addEventListener?.('close', onClose)
    dialog.addEventListener?.('click', onBackdropClick)
  }
  if (closeBtn) closeBtn.onclick = () => hide()

  return {
    get visible() {
      return open
    },
    open: show,
    close: hide,
    toggle() {
      if (open) hide()
      else show()
    },
    setStartGame(fn, nextNote) {
      currentStartGame = fn
      if (nextNote !== undefined) currentNote = nextNote
      if (open && mount) mountForm()
    },
    setTeamNote(note) {
      currentNote = note
      if (open && mount) mountForm()
    },
    refresh() {
      if (open && mount) mountForm()
    },
    handleKey(event) {
      if (event?.key === 'Escape' && open) {
        event.preventDefault?.()
        hide()
        return true
      }
      return false
    },
    destroy() {
      dialog?.removeEventListener?.('close', onClose)
      dialog?.removeEventListener?.('click', onBackdropClick)
      if (closeBtn) closeBtn.onclick = null
      wasRunning = false
      hide()
      cleanupForm?.()
      cleanupForm = null
      mount?.replaceChildren?.()
    },
  }
}
