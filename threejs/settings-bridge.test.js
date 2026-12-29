import assert from 'node:assert/strict'
import test from 'node:test'
import { DEFAULT_SETTINGS, STORAGE_KEY, createSettingsStore } from './settings.js'
import { connectViewerSettings, createCustomExhibitionStarter, discoverExhibitionTeams, exhibitionRequest, halfBreakAction, isHalfInningBreak } from './settings-bridge.js'

function makeStorage(initial = {}) {
  const data = new Map(Object.entries(initial))
  return {
    data,
    getItem: (k) => (data.has(k) ? data.get(k) : null),
    setItem: (k, v) => { data.set(k, String(v)) },
  }
}

function makeControl(props = {}) {
  const listeners = new Map()
  const attrs = {}
  return {
    ...props,
    attrs,
    setAttribute(k, v) { attrs[k] = String(v) },
    getAttribute(k) { return attrs[k] ?? null },
    addEventListener(type, fn) {
      if (!listeners.has(type)) listeners.set(type, new Set())
      listeners.get(type).add(fn)
    },
    removeEventListener(type, fn) {
      listeners.get(type)?.delete(fn)
    },
    emit(type, event = {}) {
      for (const fn of listeners.get(type) ?? []) fn(event)
    },
  }
}

function makeEl(tag) {
  const children = []
  const attrs = {}
  return {
    tagName: tag.toUpperCase(),
    textContent: '',
    value: '',
    checked: false,
    hidden: false,
    open: false,
    children,
    attrs,
    setAttribute: (k, v) => { attrs[k] = String(v) },
    append(...items) { children.push(...items) },
    replaceChildren(...items) { children.length = 0; children.push(...items) },
    addEventListener() {},
    removeEventListener() {},
    showModal() { this.open = true },
    close() { this.open = false },
  }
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

test('halfBreakAction preserves default timing, supports 0 s skip and custom real-time holds, and ignores pitcher/walk-up breaks', () => {
  const half = { duration: 18 }
  const pitching = { duration: 18, pitchers: { old: {}, relief: {} } }
  const walkUp = { duration: 8, walkUp: {} }

  assert.equal(isHalfInningBreak(half), true)
  assert.equal(isHalfInningBreak(pitching), false)
  assert.equal(isHalfInningBreak(walkUp), false)

  // Default 5 s preserves exact existing maxTime behavior.
  assert.deepEqual(
    halfBreakAction({ sideChange: half, elapsed: 20, playDuration: 4, maxTime: 22, holdSeconds: 5, breakRealS: 9, dtMs: 500, running: true }),
    { done: false, breakRealS: 0, holdAtMax: false },
  )
  assert.equal(
    halfBreakAction({ sideChange: half, elapsed: 22, playDuration: 4, maxTime: 22, holdSeconds: 5, dtMs: 500, running: true }).done,
    true,
  )

  // 0 s skips immediately at playDuration.
  assert.equal(
    halfBreakAction({ sideChange: half, elapsed: 3.9, playDuration: 4, maxTime: 22, holdSeconds: 0, running: true }).done,
    false,
  )
  assert.equal(
    halfBreakAction({ sideChange: half, elapsed: 4, playDuration: 4, maxTime: 22, holdSeconds: 0, running: true }).done,
    true,
  )

  // Custom shorter hold (2 s) counts real seconds past playDuration and pauses when !running.
  let state = halfBreakAction({ sideChange: half, elapsed: 4.1, playDuration: 4, maxTime: 22, holdSeconds: 2, breakRealS: 0, dtMs: 1200, running: true })
  assert.equal(state.done, false)
  assert.equal(state.breakRealS, 1.2)
  state = halfBreakAction({ sideChange: half, elapsed: 4.1, playDuration: 4, maxTime: 22, holdSeconds: 2, breakRealS: state.breakRealS, dtMs: 5000, running: false })
  assert.equal(state.done, false)
  assert.equal(state.breakRealS, 1.2)
  state = halfBreakAction({ sideChange: half, elapsed: 4.1, playDuration: 4, maxTime: 22, holdSeconds: 2, breakRealS: state.breakRealS, dtMs: 900, running: true })
  assert.equal(state.done, true)

  // Custom longer hold (12 s) waits past maxTime until 12 real seconds finish.
  const waiting = halfBreakAction({ sideChange: half, elapsed: 25, playDuration: 4, maxTime: 22, holdSeconds: 12, breakRealS: 10, dtMs: 500, running: true })
  assert.equal(waiting.done, false)
  assert.equal(waiting.holdAtMax, true)

  // Pitching changes and walk-ups are never altered even with 0 s break.
  assert.equal(
    halfBreakAction({ sideChange: pitching, elapsed: 4, playDuration: 4, maxTime: 22, holdSeconds: 0, running: true }).done,
    false,
  )
  assert.equal(
    halfBreakAction({ sideChange: walkUp, elapsed: 4, playDuration: 4, maxTime: 12, holdSeconds: 0, running: true }).done,
    false,
  )
})

test('connectViewerSettings leaves defaults untouched on load and restores saved preferences on reload', () => {
  withFakeDom(() => {
    const applied = []
    const speeds = []
    const sound = { applySettings: (s, opts) => applied.push({ s, opts }) }
    const slider = makeControl({ value: '0.55' })
    const mute = makeControl()
    const speedSel = makeControl({ value: '1' })
    const defaultBridge = connectViewerSettings({
      dialog: makeEl('dialog'),
      button: makeControl(),
      store: createSettingsStore({ storage: makeStorage() }),
      sound,
      muteButton: mute,
      volumeSlider: slider,
      speedSelect: speedSel,
      setSpeed: (r) => speeds.push(['set', r]),
      changeSpeed: (r) => speeds.push(['change', r]),
    })
    assert.deepEqual(speeds, [])
    assert.equal(applied.length, 1)
    assert.equal(applied[0].opts.activate, false)
    assert.deepEqual(applied[0].s, { muted: false, volume: 0.55, crowdVolume: 1, voices: true })
    defaultBridge.destroy()

    // Reload with saved non-default settings restores speed and sound without activating audio early.
    const saved = { ...DEFAULT_SETTINGS, speed: 4, sideCardHoldS: 0, muted: true, volume: 0.25, crowdVolume: 0.4, voices: false, awayTeam: 1, homeTeam: 2 }
    const storage = makeStorage({ [STORAGE_KEY]: JSON.stringify(saved) })
    const appliedReload = []
    const speedsReload = []
    const reloadBridge = connectViewerSettings({
      dialog: makeEl('dialog'),
      button: makeControl(),
      store: createSettingsStore({ storage }),
      sound: { applySettings: (s, opts) => appliedReload.push({ s, opts }) },
      muteButton: makeControl(),
      volumeSlider: makeControl({ value: '0.55' }),
      speedSelect: makeControl({ value: '1' }),
      setSpeed: (r) => speedsReload.push(['set', r]),
      changeSpeed: (r) => speedsReload.push(['change', r]),
    })
    assert.deepEqual(speedsReload, [['set', 4]])
    assert.equal(reloadBridge.holdSeconds(), 0)
    assert.equal(appliedReload[0].opts.activate, false)
    assert.deepEqual(appliedReload[0].s, { muted: true, volume: 0.25, crowdVolume: 0.4, voices: false })
    reloadBridge.destroy()
  })
})

test('connectViewerSettings syncs speed, mute, volume, and teams two-way while leaving special speeds untouched', () => {
  withFakeDom(() => {
    const storage = makeStorage()
    const store = createSettingsStore({ storage })
    const applied = []
    const changes = []
    const mute = makeControl()
    const slider = makeControl({ value: '0.55' })
    const speedSel = makeControl({ value: '1' })
    const openBtn = makeControl()
    const dialog = makeEl('dialog')
    const bridge = connectViewerSettings({
      dialog,
      button: openBtn,
      store,
      sound: { applySettings: (s, opts) => applied.push({ s, opts }) },
      muteButton: mute,
      volumeSlider: slider,
      speedSelect: speedSel,
      setSpeed: () => {},
      changeSpeed: (r) => changes.push(r),
    })

    // Settings -> viewer controls.
    store.update({ speed: 2, muted: true, volume: 0.8, crowdVolume: 0.3, voices: false })
    assert.deepEqual(changes, [2])
    assert.equal(slider.value, '0.8')
    assert.deepEqual(applied.at(-1), {
      s: { muted: true, volume: 0.8, crowdVolume: 0.3, voices: false },
      opts: { activate: false },
    })

    // Unmuting via settings passes activate: true.
    store.update({ muted: false })
    assert.equal(applied.at(-1).opts.activate, true)

    // Viewer controls -> settings (no redundant changeSpeed call).
    mute.setAttribute('aria-pressed', 'true')
    mute.emit('click')
    assert.equal(store.get().muted, true)

    slider.value = '0.33'
    slider.emit('input')
    assert.equal(store.get().volume, 0.33)

    speedSel.value = '6'
    speedSel.emit('change')
    assert.equal(store.get().speed, 6)
    assert.deepEqual(changes, [2])

    // Special viewer speeds like 1/16× Spin (0.0625) and 1.25 do not overwrite saved catalog speed.
    bridge.syncSpeed(0.0625)
    bridge.syncSpeed(1.25)
    assert.equal(store.get().speed, 6)

    // Open button opens dialog and setTeams updates catalog & refreshes open dialog.
    openBtn.onclick()
    assert.equal(bridge.dialog.visible, true)
    bridge.setTeams([{ id: 0, name: 'Club A' }, { id: 1, name: 'Club B' }])
    assert.equal(store.getTeams().length, 2)

    bridge.setStartGame(async () => ({ ok: true }), 'Ready to start.')
    assert.equal(dialog.children[0].children[0].children.at(-1).textContent, 'Ready to start.')

    bridge.destroy()
  })
})

test('discoverExhibitionTeams returns null outside the launcher and exhibitionRequest propagates errors', async (t) => {
  assert.equal(await discoverExhibitionTeams(), null)
  const prevFetch = globalThis.fetch
  t.after(() => { globalThis.fetch = prevFetch })
  globalThis.fetch = async () => ({
    ok: false,
    headers: { get: () => 'application/json' },
    json: async () => ({ error: 'Bad matchup.' }),
  })
  await assert.rejects(() => exhibitionRequest('start', { away: 0, home: 0 }), /Bad matchup\./)
})

test('createCustomExhibitionStarter restores Flag play and refreshes /flag only after loading succeeds', async () => {
  const flagButton = { disabled: true }
  const loaded = []
  let refreshes = 0
  let canStart = false
  let validateResult = { ok: false, errors: ['Broken replay.'] }
  const recording = { seed: '777', plays: [{ index: 0 }] }

  const start = createCustomExhibitionStarter({
    canStart: () => canStart,
    startGame: async () => recording,
    validate: async () => validateResult,
    flagButton,
    onLoaded: (rec, warnings) => loaded.push({ rec, warnings }),
    refreshFlag: () => { refreshes++ },
  })

  // Guarded when live game is active.
  assert.deepEqual(await start({ awayTeam: 0, homeTeam: 27 }), { ok: false, error: 'Leave your live game first.' })
  assert.equal(flagButton.disabled, true)
  assert.equal(loaded.length, 0)
  assert.equal(refreshes, 0)

  // Guarded when validation fails.
  canStart = true
  assert.deepEqual(await start({ awayTeam: 0, homeTeam: 27 }), { ok: false, error: 'Broken replay.' })
  assert.equal(flagButton.disabled, true)
  assert.equal(loaded.length, 0)
  assert.equal(refreshes, 0)

  // Guarded when starting throws.
  const failingStart = createCustomExhibitionStarter({
    canStart: () => true,
    startGame: async () => { throw new Error('Simulator failed.') },
    validate: async () => ({ ok: true, warnings: [] }),
    flagButton,
    onLoaded: (rec, warnings) => loaded.push({ rec, warnings }),
    refreshFlag: () => { refreshes++ },
  })
  await assert.rejects(() => failingStart({ awayTeam: 0, homeTeam: 27 }), /Simulator failed\./)
  assert.equal(flagButton.disabled, true)
  assert.equal(loaded.length, 0)
  assert.equal(refreshes, 0)

  // Restores Flag play, loads recording, and refreshes /flag when valid.
  validateResult = { ok: true, warnings: ['Heads up'] }
  assert.deepEqual(await start({ awayTeam: 0, homeTeam: 27 }), { ok: true })
  assert.equal(flagButton.disabled, false)
  assert.deepEqual(loaded, [{ rec: recording, warnings: ['Heads up'] }])
  assert.equal(refreshes, 1)
})

test('createCustomExhibitionStarter stages, cancels on live switch/navigation/validation failure, and reconciles lost commit response', async () => {
  const recording = { seed: '777', plays: [{ index: 0 }] }
  const committedGame = { id: 'abc12345', seed: '777', mode: 'whole', away: 0, home: 27 }

  // 1. Entering a live game while start is pending cancels instead of closing live mode.
  let canStart = true
  let version = 1
  const canceled = []
  const committed = []
  const loaded = []
  let releaseStart
  const startLiveGuard = createCustomExhibitionStarter({
    canStart: () => canStart,
    getVersion: () => version,
    startGame: () => new Promise((resolve) => {
      releaseStart = () => resolve({ id: 'abc12345', game: committedGame, recording })
    }),
    commitGame: async (id) => { committed.push(id); return { game: committedGame } },
    cancelGame: async (id) => { canceled.push(id) },
    validate: async () => ({ ok: true, warnings: [] }),
    flagButton: { disabled: true },
    onLoaded: (rec, _w, game) => loaded.push({ rec, game }),
  })
  const pending = startLiveGuard({ awayTeam: 0, homeTeam: 27 })
  canStart = false
  releaseStart()
  assert.equal((await pending).ok, false)
  assert.deepEqual(canceled, ['abc12345'])
  assert.deepEqual(committed, [])
  assert.deepEqual(loaded, [])

  // 2. Navigating to another recording while validate is pending also cancels.
  canStart = true
  let releaseValidate
  const validatePromise = new Promise((resolve) => { releaseValidate = () => resolve({ ok: true, warnings: [] }) })
  const startNavGuard = createCustomExhibitionStarter({
    canStart: () => canStart,
    getVersion: () => version,
    startGame: async () => ({ id: 'def67890', game: committedGame, recording }),
    commitGame: async (id) => { committed.push(id); return { game: committedGame } },
    cancelGame: async (id) => { canceled.push(id) },
    validate: () => validatePromise,
    flagButton: { disabled: true },
    onLoaded: (rec, _w, game) => loaded.push({ rec, game }),
  })
  const pendingNav = startNavGuard({ awayTeam: 0, homeTeam: 27 })
  version++
  releaseValidate()
  assert.equal((await pendingNav).ok, false)
  assert.deepEqual(canceled, ['abc12345', 'def67890'])
  assert.deepEqual(committed, [])
  assert.deepEqual(loaded, [])

  // 3. Dropped commit response reconciles when server did commit the staged id.
  const flagButton = { disabled: true }
  const startReconcileHit = createCustomExhibitionStarter({
    canStart: () => true,
    getVersion: () => version,
    startGame: async () => ({ id: 'aaa11111', game: { ...committedGame, id: 'aaa11111' }, recording }),
    commitGame: async () => { throw Object.assign(new Error('lost'), { unreachable: true }) },
    cancelGame: async (id) => { canceled.push(id) },
    checkFlag: async () => ({ game: { ...committedGame, id: 'aaa11111' } }),
    validate: async () => ({ ok: true, warnings: [] }),
    flagButton,
    onLoaded: (rec, _w, game) => loaded.push({ rec, game }),
  })
  assert.deepEqual(await startReconcileHit({ awayTeam: 0, homeTeam: 27 }), { ok: true })
  assert.equal(flagButton.disabled, false)
  assert.equal(loaded.length, 1)
  assert.equal(loaded[0].game.id, 'aaa11111')

  // 4. Dropped commit response keeps old game and cancels when server did not commit.
  const startReconcileMiss = createCustomExhibitionStarter({
    canStart: () => true,
    getVersion: () => version,
    startGame: async () => ({ id: 'bbb22222', game: { ...committedGame, id: 'bbb22222' }, recording }),
    commitGame: async () => { throw Object.assign(new Error('lost'), { unreachable: true }) },
    cancelGame: async (id) => { canceled.push(id) },
    checkFlag: async () => ({ game: { id: 'old-game', seed: '42' } }),
    validate: async () => ({ ok: true, warnings: [] }),
    flagButton: { disabled: true },
    onLoaded: (rec, _w, game) => loaded.push({ rec, game }),
  })
  assert.equal((await startReconcileMiss({ awayTeam: 0, homeTeam: 27 })).ok, false)
  assert.equal(canceled.at(-1), 'bbb22222')
  assert.equal(loaded.length, 1)
})
