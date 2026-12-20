// "Flag play": Nathan writes a note about the moment on screen. The launcher
// keeps the game and files a GitHub issue labelled play-report for the agents.
// Only pages served by the launcher can do this; a static Vite build cannot.

export function flagLink({ play, t, camera }) {
  return `#play=${play + 1}&t=${t.toFixed(3)}` + (camera ? `&view=${camera}` : '')
}

// Read a link made by flagLink. Returns null when the address names no play.
export function parseFlagLink(hash) {
  const fields = new URLSearchParams(String(hash || '').replace(/^#/, ''))
  const play = Number.parseInt(fields.get('play'), 10)
  if (!Number.isFinite(play) || play < 1) return null
  const t = Number.parseFloat(fields.get('t'))
  return { play: play - 1, t: Number.isFinite(t) ? t : null, camera: fields.get('view') || null }
}

function where(state) {
  return `${state.label} · ${state.t.toFixed(3)} s`
}

export function flagMenu(current, pause, snapshot) {
  const el = (id) => document.getElementById(id)
  const button = el('flag')
  const dialog = el('flag-dialog')
  const note = el('flag-note')
  const status = el('flag-status')
  const send = el('flag-send')
  if (location.hostname !== '127.0.0.1' || !import.meta.env.THREEJS_LAUNCHER) return
  button.hidden = false
  let state = null

  function open() {
    if (dialog.open) return
    pause()
    state = current()
    try {
      state.picture = snapshot?.()
    } catch {
      state.picture = null // A picture is a bonus; the report still goes.
    }
    el('flag-picture').disabled = !state.picture
    el('flag-where').textContent = where(state)
    status.textContent = ''
    send.disabled = false
    el('flag-cancel').textContent = 'Cancel'
    dialog.showModal()
    note.focus()
  }
  button.onclick = open
  el('flag-cancel').onclick = () => dialog.close()
  window.addEventListener('keydown', (event) => {
    if (event.altKey || event.metaKey || event.ctrlKey || event.repeat) return
    if (event.key !== 'f' && event.key !== 'F') return
    if (dialog.open || document.querySelector('dialog[open]')) return
    if (['INPUT', 'TEXTAREA', 'SELECT'].includes(event.target.tagName)) return
    event.preventDefault()
    open()
  })
  dialog.querySelector('form').onsubmit = async (event) => {
    event.preventDefault()
    if (!note.value.trim()) {
      status.textContent = 'Write a note first.'
      return
    }
    send.disabled = true
    status.textContent = 'Saving the play and sending it to GitHub…'
    try {
      const response = await fetch('/flag', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          ...state,
          time: state.t,
          note: note.value,
          picture: el('flag-picture').checked && state.picture ? state.picture : undefined,
        }),
      })
      if (!response.headers.get('content-type')?.includes('application/json'))
        throw new Error('Open a new game in the Three.js launcher to flag plays.')
      const result = await response.json()
      if (!response.ok) throw new Error(result.error || 'Could not keep the play report.')
      note.value = ''
      el('flag-cancel').textContent = 'Close'
      if (result.issue) {
        status.replaceChildren('Sent. ', Object.assign(document.createElement('a'), {
          href: result.issue, target: '_blank', rel: 'noopener', textContent: 'Open the GitHub issue',
        }))
      } else {
        status.textContent = `Saved on this laptop but not sent to GitHub. ${result.problem || ''} ` +
          'Run bin/threejs_launcher.py --send-reports later to send it.'
      }
    } catch (error) {
      status.textContent = error.message
      send.disabled = false
    }
  }
}
