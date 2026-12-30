// Requests from the page to the launcher that serves it.
export const NO_LAUNCHER = 'This page cannot reach the 3D Baseball launcher. It was probably closed.'

// Only this document knows its key. A copied URL or duplicated tab gets a new one.
export const control = { owner: true }

export async function windowRequest(action, session, timeout = 5000) {
  if (!control.key || action === 'take') control.key = crypto.randomUUID()
  const response = await post('/control', { action, window: session.window }, AbortSignal.timeout(timeout))
  const state = await response.json()
  if (!response.ok || !state.game?.id || typeof state.owner !== 'boolean')
    throw new Error('Could not check who has control.')
  return state
}

// The browser itself only says "Failed to fetch". `unreachable` marks an error where no answer came.
export async function post(path, body, signal) {
  try {
    return await fetch(path, {
      method: 'POST', signal, keepalive: path === '/control' && body.action === 'leave',
      headers: { 'Content-Type': 'application/json', ...(control.key && { 'X-Game-Window': control.key }) },
      body: JSON.stringify(body),
    })
  } catch (error) {
    throw Object.assign(new Error(`${NO_LAUNCHER} Open the launcher and start a game.`, { cause: error }), {
      unreachable: true,
    })
  }
}

// Drafts belong to this tab, even if it changes games. If site storage is
// blocked, keep them in this history entry across a refresh.
const drafts = new Map(Object.entries(globalThis.history?.state?.drafts ?? {}))
export function rememberPage(state, path, hist = history) {
  hist.replaceState(drafts.size ? { ...state, drafts: Object.fromEntries(drafts) } : state, '', path)
}

export function draft(key, value) {
  if (value === undefined) {
    if (drafts.has(key)) return drafts.get(key)
    try { return JSON.parse(sessionStorage.getItem(key)) } catch { return null }
  }
  try {
    if (value === null) sessionStorage.removeItem(key)
    else sessionStorage.setItem(key, JSON.stringify(value))
    if (!drafts.delete(key)) return
  } catch {
    if (value === null) drafts.delete(key)
    else drafts.set(key, value)
  }
  // A reload can capture history before pagehide runs.
  try {
    const { drafts: previous, ...page } = history.state ?? {}
    rememberPage(page)
  } catch { /* Even history can be unavailable. Keep the text in this page. */ }
}
