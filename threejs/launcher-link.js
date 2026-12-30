// Requests from the page to the launcher that serves it.
export const NO_LAUNCHER = 'This page cannot reach the 3D Baseball launcher. It was probably closed.'

// The browser itself only says "Failed to fetch". `unreachable` marks an error where no answer came.
export async function post(path, body, signal) {
  try {
    return await fetch(path, {
      method: 'POST', signal,
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    })
  } catch (error) {
    throw Object.assign(new Error(`${NO_LAUNCHER} Open the launcher and start a game.`, { cause: error }), {
      unreachable: true,
    })
  }
}
