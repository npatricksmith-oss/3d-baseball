// Single-play review comments saved through the Three.js launcher.
// Standalone Vite builds and archived replays stay read-only.

export function parseReplayTarget(search, options) {
  const params = new URLSearchParams(search)
  const rawTime = params.get('t')
  const parsedTime = rawTime != null && rawTime.trim() !== '' ? Number(rawTime) : null
  const t = Number.isFinite(parsedTime) ? parsedTime : null
  const rawView = params.get('view')
  const allowed = new Set([...options].map((option) => option.value))
  const view = rawView && allowed.has(rawView) ? rawView : null
  return { t, view }
}

export function buildCommentPayload(snapshot, comment, imageDataUrl = null) {
  const { recording, play, t, camera, speed, codes, uniforms, league } = snapshot
  const replay = {}
  for (const [key, value] of Object.entries(recording)) {
    if (key !== 'plays') replay[key] = value
  }
  replay.plays = [play]
  if (codes?.length === 2) replay.codes = [...codes]
  if (uniforms?.length === 2) replay.uniforms = uniforms
  const leagueMeta = league
    ? {
        ...(league.name ? { name: league.name } : {}),
        ...(recording.day != null ? { day: recording.day } : {}),
        ...(recording.game != null ? { game: recording.game } : {}),
        ...(recording.away != null ? { away: recording.away } : {}),
        ...(recording.home != null ? { home: recording.home } : {}),
        ...(codes?.length === 2 ? { codes: [...codes] } : {}),
      }
    : null
  return {
    action: 'save',
    comment,
    time: t,
    camera,
    speed: String(speed),
    replay,
    ...(leagueMeta ? { league: leagueMeta } : {}),
    ...(imageDataUrl ? { snapshot: imageDataUrl } : {}),
  }
}

export function describeContext(snapshot) {
  const { recording, play, t, cameraLabel, codes } = snapshot
  const head = codes?.length === 2 && recording.day != null
    ? `Day ${recording.day} · ${codes.join(' @ ')}`
    : recording.seed != null
      ? `Seed ${recording.seed}`
      : 'Replay'
  return `${head} · Play #${play.index} (${play.summary}) · ${t.toFixed(3)} s · ${cameraLabel}`
}

async function request(body) {
  const response = await fetch('/comment', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  })
  if (!response.headers.get('content-type')?.includes('application/json')) return null
  const data = await response.json()
  if (!response.ok) {
    const error = new Error(data.error || 'Could not save the play comment.')
    error.status = response.status
    throw error
  }
  return data
}

export function commentMenu(getSnapshot, pause, captureFrame) {
  const openButton = document.getElementById('comment')
  const dialog = document.getElementById('comment-dialog')
  const meta = document.getElementById('comment-meta')
  const text = document.getElementById('comment-text')
  const status = document.getElementById('comment-status')
  const saveButton = document.getElementById('comment-save')
  const cancelButton = document.getElementById('comment-cancel')
  const form = document.getElementById('comment-form')
  if (!openButton || !dialog || !form) return
  if (location.hostname !== '127.0.0.1' || !import.meta.env.THREEJS_LAUNCHER) return

  let active = null
  let framePromise = null
  let saving = false

  request({ action: 'status' })
    .then((result) => {
      if (result?.ok) openButton.hidden = false
    })
    .catch(() => {})

  openButton.onclick = () => {
    pause()
    active = getSnapshot()
    framePromise = Promise.resolve()
      .then(() => captureFrame?.())
      .catch(() => null)
    meta.textContent = describeContext(active)
    status.textContent = 'Saves this play recording, clock time, camera, and a snapshot.'
    status.dataset.state = ''
    text.value = ''
    saveButton.disabled = false
    saveButton.textContent = 'Save comment'
    dialog.showModal()
    text.focus()
  }

  cancelButton.onclick = () => {
    if (!saving) dialog.close()
  }

  dialog.addEventListener('cancel', (event) => {
    if (saving) event.preventDefault()
  })

  form.onsubmit = async (event) => {
    event.preventDefault()
    if (!active || saving) return
    const note = text.value.trim()
    if (!note) {
      status.textContent = 'Write a short comment before saving.'
      status.dataset.state = 'error'
      text.focus()
      return
    }
    saving = true
    saveButton.disabled = true
    cancelButton.disabled = true
    saveButton.textContent = 'Saving…'
    status.textContent = 'Saving play recording and comment…'
    status.dataset.state = ''
    try {
      const image = await framePromise
      const payload = buildCommentPayload(active, note, image)
      const saved = await request(payload)
      if (!saved?.ok) throw new Error('Could not save the play comment.')
      status.textContent = `Saved as ${saved.id}.`
      status.dataset.state = 'saved'
      text.value = ''
      saveButton.textContent = 'Saved'
      setTimeout(() => {
        if (dialog.open && status.dataset.state === 'saved') dialog.close()
      }, 900)
    } catch (error) {
      status.textContent = error.message || 'Could not save the play comment.'
      status.dataset.state = 'error'
      saveButton.disabled = false
      saveButton.textContent = 'Save comment'
    } finally {
      saving = false
      cancelButton.disabled = false
    }
  }
}
