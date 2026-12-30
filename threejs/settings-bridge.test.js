import assert from 'node:assert/strict'
import test from 'node:test'
import { DEFAULT_SETTINGS, STORAGE_KEY, createSettingsStore } from './settings.js'
import { connectViewerSettings, exhibitionSession, resumeGame, discoverExhibitionTeams, exhibitionRequest, halfBreakAction, isHalfInningBreak } from './settings-bridge.js'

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

test('a stalled start or cancel has a deadline even if the launcher never closes the connection', async t => {
  const controller = new AbortController()
  t.mock.method(AbortSignal, 'timeout', () => controller.signal)
  t.mock.method(globalThis, 'fetch', async (url, { signal }) => {
    assert.equal(signal, controller.signal)
    return new Promise((_, reject) => signal.addEventListener('abort', () => reject(signal.reason)))
  })
  const pending = ['start', 'cancel'].map(action => exhibitionRequest(action))
  controller.abort()
  for (const request of pending) await assert.rejects(request, error => error.cause === controller.signal.reason)
})

test('only the game that wrote a league or play position resumes it', () => {
  const hist = { state: { gameId: 'a', league: { name: 'Test', game: 3 } },
    replaceState(next, title, path) { this.state = next; this.path = path } }
  resumeGame('a', hist)
  assert.equal(hist.state.league.game, 3)
  resumeGame('b', hist)
  assert.deepEqual(hist.state, { gameId: 'b' })
  assert.equal(hist.path, '/')
  hist.state = { gameId: 'b' }
  hist.path = '/#play=7'
  resumeGame('c', hist)
  assert.equal(hist.path, '/')
})

test('a covered viewer admits one start and reconciles broken replies before releasing controls', async t => {
  const page = launcherPage(t)
  const { session, cover, button } = page
  page.pending = true
  const reply = Promise.withResolvers()
  globalThis.fetch = async url => url === '/control' ? Response.json(page.active) : reply.promise
  const start = await page.join()
  await assert.rejects(start({}), /live game/)
  page.pending = false
  page.note = true
  await assert.rejects(start({}), /dialog/)
  page.note = false
  const pending = start({})
  assert.ok(cover.open)
  await assert.rejects(start({}))
  page.active = { ...session, ticket: 'retry' }
  reply.resolve(new Response('{"game":', { headers: { 'content-type': 'application/json' } }))
  await pending
  assert.equal(cover.open, false)
  assert.equal(page.reloads, 0)
  page.active = { ...session, game: { id: 'retry' }, ticket: 'other' }
  start({})
  await new Promise(resolve => setImmediate(resolve))
  assert.equal(page.reloads, 1)
  assert.ok(cover.open)
  page.active = session
  const next = await exhibitionSession(session, () => false)
  globalThis.fetch = async () => { throw new TypeError('offline') }
  next({})
  await new Promise(resolve => setImmediate(resolve))
  assert.ok(cover.open)
  assert.equal(button.textContent, 'Try again')
  globalThis.fetch = async () => Response.json({ ...session, game: { id: 'another' } })
  await button.onclick()
  assert.equal(page.reloads, 2)
})

function launcherPage(t) {
  const cover = makeEl('dialog'), button = makeEl('button'), message = makeEl('p')
  cover.querySelector = sel => sel === 'button' ? button : message
  const choice = makeEl('dialog'), title = makeEl('h2'), take = makeEl('button'), watch = makeEl('button')
  choice.querySelector = sel => sel === 'h2' ? title : sel === 'button' ? watch : message
  const session = { window: 'one', owner: true, game: { id: 'old' }, starting: false, ticket: 'next' }
  const page = { session, active: session, cover, choice, title, take, watch, button, reloads: 0, note: false, pending: false }
  const globals = {
    window: Object.assign(new EventTarget(), { setInterval() {} }),
    document: Object.assign(new EventTarget(), {
      body: { classList: { toggle() {} } },
      getElementById: id => ({ 'window-choice': choice, 'take-over': take, 'starting-game': cover })[id] ?? makeEl("button"),
      querySelector: () => page.note || cover.open,
    }),
    history: { replaceState: (state, title, url) => assert.equal(url, '/') },
    location: { reload: () => page.reloads++ },
    fetch: async () => Response.json(page.active),
  }
  for (const [key, value] of Object.entries(globals)) {
    const prev = Object.getOwnPropertyDescriptor(globalThis, key)
    Object.defineProperty(globalThis, key, { configurable: true, writable: true, value })
    t.after(() => {
      if (prev) Object.defineProperty(globalThis, key, prev)
      else delete globalThis[key]
    })
  }
  page.join = () => exhibitionSession(session, () => page.pending, () => {})
  return page
}

async function focus() {
  window.dispatchEvent(new Event('focus'))
  await new Promise(resolve => setImmediate(resolve))
}

test('a different launcher at the same address never resets the play on focus', async t => {
  const page = launcherPage(t)
  await page.join()
  page.active = { ...page.session, window: 'two', owner: false, game: { id: 'other' } }
  await focus()
  assert.equal(page.reloads, 0)
  assert.equal(page.take.textContent, 'Reconnect')
  await page.watch.onclick()
  await focus()
  assert.equal(page.reloads, 0)
  await page.take.onclick()
  assert.equal(page.reloads, 1)
})

test('a second window watches or takes over, and losing control offers both choices again', async t => {
  const page = launcherPage(t)
  page.active = { ...page.session, owner: false }
  const start = await page.join()
  assert.ok(page.choice.open)
  await page.watch.onclick()
  await assert.rejects(start({}), /control/)
  page.active = page.session
  await page.take.onclick()
  assert.equal(page.choice.open, false)
  page.active = { ...page.session, owner: false }
  await focus()
  assert.ok(page.choice.open)
  assert.match(page.title.textContent, /took control/)
  assert.equal(page.take.textContent, 'Take back')
})

test('a lost Start uses the game returned by Cancel when it was too late', async t => {
  const page = launcherPage(t)
  const start = await page.join()
  const calls = []
  globalThis.fetch = async (_, opts) => {
    const { action } = JSON.parse(opts.body)
    calls.push(action)
    if (action === 'start') throw new Error('dropped')
    if (action === 'cancel') return Response.json({ ...page.session, canceled: false, game: { id: 'next' }, ticket: 'new' })
    return Response.json(page.session)
  }
  await start({})
  assert.equal(page.reloads, 1)
  assert.deepEqual(calls, ['start', 'check', 'cancel'])
})

test('Watch cannot race Take back while the live game is opening', async t => {
  const { control } = await import('./launcher-link.js')
  const page = launcherPage(t)
  await page.join()
  page.active = { ...page.session, owner: false }
  await focus()
  const opening = Promise.withResolvers()
  control.follow = () => opening.promise
  t.after(() => { delete control.follow })
  const watching = page.watch.onclick()
  assert.ok(page.choice.open)
  assert.ok(page.take.disabled)
  opening.resolve()
  await watching
  assert.equal(page.choice.open, false)
  assert.equal(page.take.disabled, false)
})

test('a lost league reply keeps takeover covered until Retry actually opens the game', async t => {
  const { control } = await import('./launcher-link.js')
  const page = launcherPage(t)
  page.active = { ...page.session, owner: false }
  await page.join()
  page.active = page.session
  let attempts = 0
  control.follow = async () => { if (!attempts++) throw new Error('offline') }
  t.after(() => { delete control.follow })
  await page.take.onclick()
  assert.ok(page.choice.open)
  assert.equal(page.take.textContent, 'Retry')
  await page.take.onclick()
  assert.equal(attempts, 2)
  assert.equal(page.choice.open, false)
})
