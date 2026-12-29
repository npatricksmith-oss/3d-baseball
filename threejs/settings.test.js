import assert from 'node:assert/strict'
import test from 'node:test'
import {
  DEFAULT_SETTINGS,
  SPEED_OPTIONS,
  STORAGE_KEY,
  createSettingsStore,
  loadSettings,
  normalizeSettings,
  renderSettingsForm,
  resolveTeamSelection,
  saveSettings,
  settingsDialog,
} from './settings.js'

const TEAMS = [
  { id: 0, name: 'Boston Lanterns' },
  { id: 1, name: 'New York Skyliners' },
  { id: 2, name: 'Toronto Northmen' },
]

function makeStorage(initial = {}, { throwOnGet = false, throwOnSet = false } = {}) {
  const data = new Map(Object.entries(initial))
  return {
    data,
    getItem(key) {
      if (throwOnGet) throw new Error('blocked')
      return data.has(key) ? data.get(key) : null
    },
    setItem(key, value) {
      if (throwOnSet) throw new Error('quota')
      data.set(key, String(value))
    },
  }
}

function makeEl(tag) {
  const children = []
  const attrs = {}
  const classes = new Set()
  return {
    tagName: tag.toUpperCase(),
    textContent: '',
    value: '',
    checked: false,
    hidden: false,
    open: false,
    selected: false,
    children,
    attrs,
    setAttribute: (k, v) => { attrs[k] = v },
    append(...items) {
      children.push(...items)
    },
    replaceChildren(...items) {
      children.length = 0
      children.push(...items)
    },
    showModal() {
      this.open = true
    },
    close() {
      this.open = false
    },
    get className() {
      return [...classes].join(' ')
    },
    set className(value) {
      classes.clear()
      for (const part of String(value || '').split(/\s+/).filter(Boolean)) classes.add(part)
    },
  }
}

function findByClass(node, className) {
  if (!node) return null
  if ((node.className ?? '').split(/\s+/).includes(className)) return node
  for (const child of node.children ?? []) {
    const found = findByClass(child, className)
    if (found) return found
  }
  return null
}

function withFakeDom(fn) {
  const previous = globalThis.document
  globalThis.document = { createElement: makeEl }
  try {
    return fn()
  } finally {
    globalThis.document = previous
  }
}

test('defaults match viewer values and normalizeSettings clamps invalid and corrupt fields', () => {
  assert.deepEqual(normalizeSettings(null), DEFAULT_SETTINGS)
  assert.deepEqual(normalizeSettings('bad'), DEFAULT_SETTINGS)
  assert.equal(DEFAULT_SETTINGS.sideCardHoldS, 5)
  assert.equal(DEFAULT_SETTINGS.volume, 0.55)
  assert.equal(DEFAULT_SETTINGS.speed, 1)
  assert.ok(SPEED_OPTIONS.includes(0.25) && SPEED_OPTIONS.includes(10))

  const normalized = normalizeSettings(
    {
      awayTeam: 0,
      homeTeam: 0,
      speed: 3.14,
      sideCardHoldS: 99,
      muted: 'yes',
      volume: -2,
      voices: 1,
      crowdVolume: 1.8,
    },
    TEAMS,
  )
  assert.deepEqual(normalized, {
    awayTeam: 0,
    homeTeam: 1, // collision resolved cleanly against catalog
    speed: 1,
    sideCardHoldS: 30,
    muted: false,
    volume: 0,
    voices: true,
    crowdVolume: 1,
  })

  // Unknown team IDs clear to null; 0 s break is allowed; NaN/empty fall back to defaults.
  assert.deepEqual(
    normalizeSettings(
      { awayTeam: 99, homeTeam: '', speed: '2', sideCardHoldS: 0, volume: NaN, crowdVolume: '' },
      TEAMS,
    ),
    {
      ...DEFAULT_SETTINGS,
      awayTeam: null,
      homeTeam: null,
      speed: 2,
      sideCardHoldS: 0,
    },
  )
})

test('resolveTeamSelection swaps away and home teams instead of colliding', () => {
  const base = { ...DEFAULT_SETTINGS, awayTeam: 0, homeTeam: 2 }
  assert.deepEqual(
    resolveTeamSelection(base, 'away', 2, TEAMS),
    { ...base, awayTeam: 2, homeTeam: 0 },
  )
  assert.deepEqual(
    resolveTeamSelection(base, 'home', 0, TEAMS),
    { ...base, awayTeam: 2, homeTeam: 0 },
  )
  assert.deepEqual(
    resolveTeamSelection(base, 'away', null, TEAMS),
    { ...base, awayTeam: null, homeTeam: 2 },
  )
})

test('storage persistence handles missing, corrupt, and throwing storage safely', () => {
  assert.deepEqual(loadSettings(null, TEAMS), DEFAULT_SETTINGS)
  assert.deepEqual(saveSettings(DEFAULT_SETTINGS, null, TEAMS), { ok: false, settings: DEFAULT_SETTINGS })

  const corrupt = makeStorage({ [STORAGE_KEY]: '{broken json' })
  assert.deepEqual(loadSettings(corrupt, TEAMS), DEFAULT_SETTINGS)

  const throwingGet = makeStorage({}, { throwOnGet: true })
  assert.deepEqual(loadSettings(throwingGet, TEAMS), DEFAULT_SETTINGS)

  const throwingSet = makeStorage({}, { throwOnSet: true })
  const failed = saveSettings({ speed: 4, volume: 0.7 }, throwingSet, TEAMS)
  assert.equal(failed.ok, false)
  assert.equal(failed.settings.speed, 4)
  assert.equal(failed.settings.volume, 0.7)

  const storage = makeStorage()
  const saved = saveSettings({ awayTeam: 1, homeTeam: 2, speed: 6, sideCardHoldS: 2.5, muted: true, volume: 0.3, voices: false, crowdVolume: 0.4 }, storage, TEAMS)
  assert.equal(saved.ok, true)
  assert.deepEqual(loadSettings(storage, TEAMS), saved.settings)
})

test('createSettingsStore persists changes, notifies subscribers, updates teams, and resets', () => {
  const storage = makeStorage()
  const store = createSettingsStore({ storage, teams: TEAMS })
  const events = []
  const stop = store.subscribe((snap) => events.push(snap))

  store.update({ awayTeam: 0, homeTeam: 1 })
  assert.equal(events.length, 1)
  // Swapping home to away resolves cleanly.
  store.update({ homeTeam: 0 })
  assert.equal(store.get().awayTeam, 1)
  assert.equal(store.get().homeTeam, 0)
  // No-op update does not emit a duplicate notification.
  store.update({ awayTeam: 1 })
  assert.equal(events.length, 2)

  // Updating team list drops any team no longer present.
  store.setTeams([TEAMS[0], TEAMS[2]])
  assert.equal(store.get().awayTeam, null)
  assert.equal(store.get().homeTeam, 0)

  store.reset()
  assert.deepEqual(store.get(), DEFAULT_SETTINGS)
  stop()
  store.update({ speed: 2 })
  assert.equal(events.length, 4)
})

test('renderSettingsForm and settingsDialog handle team swap, sound/break/speed controls, Reset, and Escape', () => {
  withFakeDom(() => {
    const storage = makeStorage()
    const store = createSettingsStore({ storage, teams: TEAMS })
    const dialog = makeEl('dialog')
    const controller = settingsDialog(dialog, store, { teams: TEAMS })
    assert.equal(controller.visible, false)
    assert.equal(dialog.hidden, true)

    controller.open()
    assert.equal(controller.visible, true)
    assert.equal(dialog.open, true)
    assert.equal(dialog.hidden, false)

    const form = dialog.children[0]
    const away = findByClass(form, 'settings-away')
    const home = findByClass(form, 'settings-home')
    const speed = findByClass(form, 'settings-speed')
    const hold = findByClass(form, 'settings-break')
    const mute = findByClass(form, 'settings-mute')
    const volume = findByClass(form, 'settings-volume')
    const crowd = findByClass(form, 'settings-crowd-volume')
    const voices = findByClass(form, 'settings-voices')
    const reset = findByClass(form, 'settings-reset')
    const done = findByClass(form, 'settings-done')

    away.value = '0'
    away.onchange()
    home.value = '2'
    home.onchange()
    // Selecting the away team as home swaps cleanly.
    home.value = '0'
    home.onchange()
    assert.equal(store.get().awayTeam, 2)
    assert.equal(store.get().homeTeam, 0)

    speed.value = '4'
    speed.onchange()
    hold.value = '8.5'
    hold.onchange()
    mute.checked = true
    mute.onchange()
    volume.value = '0.25'
    volume.oninput()
    crowd.value = '0.5'
    crowd.oninput()
    voices.checked = false
    voices.onchange()
    assert.deepEqual(store.get(), {
      awayTeam: 2,
      homeTeam: 0,
      speed: 4,
      sideCardHoldS: 8.5,
      muted: true,
      volume: 0.25,
      voices: false,
      crowdVolume: 0.5,
    })

    // Audio warning displays above 2× speed.
    const speedNote = form.children[1].children[2]
    assert.equal(speedNote.hidden, false)
    assert.ok(speedNote.textContent.includes('Audio mutes above 2× speed.'))

    reset.onclick()
    assert.deepEqual(store.get(), DEFAULT_SETTINGS)

    let escaped = false
    assert.equal(controller.handleKey({ key: 'Escape', preventDefault: () => { escaped = true } }), true)
    assert.equal(escaped, true)
    assert.equal(controller.visible, false)
    assert.equal(dialog.open, false)
    assert.equal(dialog.hidden, true)

    controller.open()
    done.onclick()
    assert.equal(controller.visible, false)

    // Form without teams still renders cleanly with an informational note.
    const noTeamForm = renderSettingsForm(createSettingsStore({ storage: makeStorage() }))
    assert.ok(findByClass(noTeamForm, 'settings-note').textContent.includes('Team choices appear'))
    controller.destroy()
  })
})

test('settingsDialog mounts into #settings-body, pauses/resumes, closes on backdrop or native close, shows teamNote, and syncs live updates', () => {
  withFakeDom(() => {
    const storage = makeStorage()
    const store = createSettingsStore({ storage, teams: TEAMS })
    const body = makeEl('div')
    const closeBtn = makeEl('button')
    const listeners = new Map()
    let focused = false
    closeBtn.focus = () => { focused = true }
    const dialog = makeEl('dialog')
    dialog.querySelector = (sel) => {
      if (sel === '#settings-body') return body
      if (sel === '#settings-close') return closeBtn
      if (sel.includes('#settings-close')) return closeBtn
      return null
    }
    dialog.addEventListener = (type, fn) => {
      if (!listeners.has(type)) listeners.set(type, new Set())
      listeners.get(type).add(fn)
    }
    dialog.removeEventListener = (type, fn) => listeners.get(type)?.delete(fn)
    const emit = (type, event = {}) => {
      for (const fn of listeners.get(type) ?? []) fn(event)
    }

    let paused = 0, resumed = 0
    const controller = settingsDialog(dialog, store, {
      teams: TEAMS,
      teamNote: 'Saved for later.',
      pause: () => { paused++; return true },
      resume: () => { resumed++ },
    })

    controller.open()
    assert.equal(paused, 1)
    assert.equal(focused, true)
    assert.equal(body.children.length, 1)
    const form = body.children[0]
    assert.ok(findByClass(form.children[0], 'settings-note').textContent.includes('Saved for later.'))

    // External store updates sync immediately into the open form.
    store.update({ muted: true, volume: 0.42, speed: 6 })
    assert.equal(findByClass(form, 'settings-mute').checked, true)
    assert.equal(findByClass(form, 'settings-volume').value, '0.42')
    assert.equal(findByClass(form, 'settings-speed').value, '6')

    // Native Escape 'close' event cleans up subscription and resumes playback.
    dialog.open = false
    emit('close')
    assert.equal(controller.visible, false)
    assert.equal(dialog.hidden, true)
    assert.equal(resumed, 1)

    // Backdrop click closes modal and resumes.
    controller.open()
    assert.equal(paused, 2)
    emit('click', { target: form })
    assert.equal(controller.visible, true)
    emit('click', { target: dialog })
    assert.equal(controller.visible, false)
    assert.equal(resumed, 2)

    // #settings-close closes modal and resumes.
    controller.open()
    closeBtn.onclick()
    assert.equal(controller.visible, false)
    assert.equal(resumed, 3)

    controller.destroy()
    assert.equal(listeners.get('close').size, 0)
    assert.equal(listeners.get('click').size, 0)
  })
})

test('settingsDialog Start new game stays disabled until both teams are picked, handles errors, and skips resuming on launch', async () => {
  const previous = globalThis.document
  globalThis.document = { createElement: makeEl }
  try {
    const store = createSettingsStore({ storage: makeStorage(), teams: TEAMS })
    const body = makeEl('div')
    const dialog = makeEl('dialog')
    dialog.querySelector = (sel) => (sel === '#settings-body' ? body : null)
    let paused = 0, resumed = 0, failNext = true
    let resolveStart
    const calls = []
    const controller = settingsDialog(dialog, store, {
      pause: () => { paused++; return true },
      resume: () => { resumed++ },
    })

    controller.open()
    assert.equal(findByClass(body, 'settings-start'), null)

    controller.setStartGame(async (matchup) => {
      calls.push(matchup)
      if (failNext) return { ok: false, error: 'Simulator busy.' }
      return new Promise((resolve) => { resolveStart = resolve })
    })
    const form = body.children[0]
    const btn = findByClass(form, 'settings-start')
    const status = findByClass(form, 'settings-status')
    assert.ok(btn && status)
    assert.equal(btn.disabled, true)
    assert.ok(status.textContent.includes('Pick both'))

    store.update({ awayTeam: 0 })
    assert.equal(btn.disabled, true)
    store.update({ homeTeam: 2 })
    assert.equal(btn.disabled, false)

    // Failure re-enables and displays message without closing.
    await btn.onclick()
    assert.deepEqual(calls, [{ awayTeam: 0, homeTeam: 2 }])
    assert.equal(controller.visible, true)
    assert.equal(btn.disabled, false)
    assert.equal(status.textContent, 'Simulator busy.')

    // Success shows busy state and closes without resuming the old game.
    failNext = false
    const pending = btn.onclick()
    assert.equal(btn.disabled, true)
    assert.equal(btn.textContent, 'Starting game…')
    assert.ok(status.textContent.includes('Boston Lanterns at Toronto Northmen'))
    resolveStart({ ok: true })
    await pending
    assert.equal(controller.visible, false)
    assert.equal(dialog.hidden, true)
    assert.equal(paused, 1)
    assert.equal(resumed, 0)
    controller.destroy()
  } finally {
    globalThis.document = previous
  }
})
