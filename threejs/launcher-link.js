// Requests from the page to the launcher that serves it.
export const NO_LAUNCHER = 'This page cannot reach the 3D Baseball launcher. It was probably closed.'

// Only this document knows its key. A copied URL or duplicated tab gets a new one.
export const control = {}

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
