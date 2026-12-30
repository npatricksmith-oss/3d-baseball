// The Reports window: the play reports on GitHub (issues labelled play-report),
// with an editor for the note, pictures, comments and closing. The launcher
// does the GitHub work (POST /reports); a static Vite build has no Reports.
import { parseFlagLink } from './flag.js'
import { draft, post } from './launcher-link.js'

// "Inning 1 · Pitch 7/307 · Logan Marshall (entry 7 in the viewer's play list)" → the list's name.
export function playName(play) {
  return String(play || '').replace(/ \(entry \d+ in the viewer's play list\)$/, '')
}

// Whether a report was flagged in the game on screen, so its moment can be shown here.
export function sameGame(report, game) {
  if (!report || !game || game.league || /^(League|Practice)/.test(report.game)) return false
  return report.seed === game.seed && report.away === game.away && report.home === game.home &&
    !!parseFlagLink(report.link)
}

function day(stamp) {
  const when = new Date(stamp)
  return Number.isNaN(when.valueOf())
    ? ''
    : when.toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' })
}

function make(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props)
  node.append(...children.filter((c) => c != null && c !== false))
  return node
}

// A file the person picked or pasted, as a JPEG no wider than 1920 pixels.
async function pictureFromFile(file) {
  const image = await createImageBitmap(file)
  const scale = Math.min(1, 1920 / image.width)
  const canvas = make('canvas', { width: Math.round(image.width * scale), height: Math.round(image.height * scale) })
  canvas.getContext('2d').drawImage(image, 0, 0, canvas.width, canvas.height)
  image.close?.()
  return canvas.toDataURL('image/jpeg', 0.85)
}

export function reportsMenu({ game, goTo, snapshot, pause }) {
  const el = (id) => document.getElementById(id)
  const open = el('reports')
  const dialog = el('reports-dialog')
  const body = el('reports-body')
  const status = el('reports-status')
  const bar = el('shot-bar')
  if (location.hostname !== '127.0.0.1' || !import.meta.env.THREEJS_LAUNCHER) return
  open.hidden = false
  let filter = 'open'
  let current = null // The report in the editor.
  let busy = false

  async function call(action, fields = {}) {
    const response = await post('/reports', { action, ...fields })
    if (!response.headers.get('content-type')?.includes('application/json'))
      throw new Error('Open a new game in the Three.js launcher to see play reports.')
    const data = await response.json()
    if (!response.ok) throw new Error(data.error || 'GitHub could not be reached.')
    return data
  }

  // Run one request, with words while it waits. Returns null on failure.
  async function work(words, action, fields) {
    if (busy) return null
    busy = true
    status.textContent = words
    dialog.classList.add('busy')
    try {
      const result = await call(action, fields)
      status.textContent = ''
      return result
    } catch (error) {
      status.textContent = error.message
      return null
    } finally {
      busy = false
      dialog.classList.remove('busy')
    }
  }

  async function showList() {
    current = null
    const tabs = make(
      'div',
      { className: 'reports-tabs', role: 'group', ariaLabel: 'Which reports' },
      ...['open', 'closed'].map((name) =>
        make('button', {
          type: 'button',
          textContent: name === 'open' ? 'Open' : 'Closed',
          ariaPressed: String(filter === name),
          onclick: () => {
            filter = name
            showList()
          },
        }),
      ),
    )
    body.replaceChildren(tabs)
    const result = await work('Loading the reports from GitHub…', 'list', { state: filter })
    if (!result || current) return
    const here = game()
    const rows = result.reports.map((report) =>
      make(
        'button',
        { type: 'button', className: 'report-row', onclick: () => showReport(report.number) },
        make('strong', { textContent: `#${report.number} · ${report.title.replace(/^Play report: /, '')}` }),
        sameGame(report, here) && make('span', { className: 'badge', textContent: 'This game' }),
        make('small', {
          textContent: [
            `Seed ${report.seed || '?'}`,
            playName(report.play),
            report.moment.replace(' on the replay clock', ''),
            day(report.created),
            report.pictures.length && `${report.pictures.length} picture${report.pictures.length > 1 ? 's' : ''}`,
            report.comments && `${report.comments} comment${report.comments > 1 ? 's' : ''}`,
          ]
            .filter(Boolean)
            .join(' · '),
        }),
      ),
    )
    body.append(
      rows.length
        ? make('div', { className: 'report-list' }, ...rows)
        : make('div', {
            className: 'reports-empty',
            textContent: filter === 'open' ? 'No open reports. Use Flag play to add one.' : 'No closed reports.',
          }),
    )
  }

  async function showReport(number, words = 'Opening the report…') {
    const report = await work(words, 'view', { number })
    if (report) draw(report)
  }

  function draw(report) {
    current = report
    const here = game()
    const link = parseFlagLink(report.link)
    const local = sameGame(report, here)
    const title = make('input', { id: 'report-title', value: report.title, maxLength: 200 })
    const note = make('textarea', { id: 'report-note', rows: 5, maxLength: 4000, value: report.note })
    const caption = make('input', { id: 'report-caption', maxLength: 200, placeholder: 'Optional caption' })
    const comment = make('textarea', { id: 'report-comment', rows: 3, maxLength: 8000 })
    const key = field => field.id + '-' + report.number
    // A comment can reach GitHub even when the reply is lost. Only
    // restore text absent from the freshly read thread, including in a copied tab.
    const pending = draft(key(comment))
    if (pending?.text && report.comments.slice(pending.since).some(c => c.body.trim() === pending.text.trim()))
      draft(key(comment), null)
    else comment.value = pending?.text ?? pending ?? ''
    comment.oninput = () => draft(key(comment), comment.value ? { text: comment.value, since: report.comments.length } : null)
    for (const field of [title, note, caption]) {
      const original = field.value
      field.value = draft(key(field)) ?? original
      field.oninput = () => draft(key(field), field.value === original ? null : field.value)
    }
    const file = make('input', { type: 'file', accept: 'image/png,image/jpeg,image/webp', hidden: true })
    const update = async (words, action, fields) => {
      const next = await work(words, action, { number: report.number, ...fields })
      if (next) {
        const saved = { update: [title, note], comment: [comment], picture: [caption] }
        for (const field of saved[action] ?? []) draft(key(field), null)
        draw(next)
      }
      return next
    }
    const addPicture = (picture) =>
      update('Adding the picture to GitHub…', 'picture', { picture, caption: caption.value })
    file.onchange = async () => {
      const [chosen] = file.files
      file.value = ''
      if (chosen) addPicture(await pictureFromFile(chosen))
    }

    body.replaceChildren(
      make(
        'div',
        { className: 'reports-bar' },
        make('button', { type: 'button', textContent: '‹ All reports', onclick: showList }),
        make('a', { href: report.url, target: '_blank', rel: 'noopener', textContent: `#${report.number} on GitHub` }),
        make('span', { className: 'badge', textContent: report.state === 'closed' ? 'Closed' : 'Open' }),
      ),
      make(
        'section',
        { className: 'report-moment' },
        make('div', {
          textContent: [
            `Seed ${report.seed}`,
            // "Inning 2" is already the start of the play's name.
            !playName(report.play).startsWith(report.game) && report.game,
            playName(report.play),
            report.moment.replace(' on the replay clock', ''),
          ]
            .filter(Boolean)
            .join(' · '),
        }),
        local
          ? make('button', {
              type: 'button',
              textContent: 'Go to this moment',
              onclick: () => {
                if (goTo(link, playName(report.play))) dialog.close()
                else status.textContent = 'That play is not in the game on screen.'
              },
            })
          : make('small', {
              textContent:
                'This report is from another game. Open it from the launcher with Open a saved game…, ' +
                'then come back here.',
            }),
      ),
      make(
        'form',
        {
          className: 'report-form',
          onsubmit: (event) => {
            event.preventDefault()
            update('Saving your changes on GitHub…', 'update', { title: title.value, note: note.value })
          },
        },
        make('label', { htmlFor: 'report-title', textContent: 'Title' }),
        title,
        make('label', { htmlFor: 'report-note', textContent: 'Note' }),
        note,
        make('div', { className: 'report-actions' }, make('button', { type: 'submit', textContent: 'Save changes' })),
      ),
      make(
        'section',
        {},
        make('h3', { textContent: 'Pictures' }),
        report.pictures.length
          ? make(
              'div',
              { className: 'report-pictures' },
              ...report.pictures.map(({ url, caption: words }) =>
                make(
                  'figure',
                  {},
                  make('a', { href: url, target: '_blank', rel: 'noopener' }, make('img', { src: url, alt: words })),
                  words && words !== 'Picture' && make('figcaption', { textContent: words }),
                ),
              ),
            )
          : make('small', { textContent: 'No pictures yet. You can also paste one here.' }),
        caption,
        make(
          'div',
          { className: 'report-actions' },
          make('button', {
            type: 'button',
            textContent: 'Take a picture from the game',
            onclick: () => takePicture(addPicture),
          }),
          make('button', { type: 'button', textContent: 'Add a picture file…', onclick: () => file.click() }),
          file,
        ),
      ),
      make(
        'section',
        {},
        make('h3', { textContent: 'Comments' }),
        ...report.comments.map((c) =>
          make(
            'article',
            { className: 'report-comment' },
            make('small', { textContent: `${c.author} · ${day(c.created)}` }),
            make('div', { textContent: c.body }),
          ),
        ),
        make('label', { htmlFor: 'report-comment', textContent: 'Add a comment' }),
        comment,
        make(
          'div',
          { className: 'report-actions' },
          make('button', {
            type: 'button',
            textContent: 'Add comment',
            onclick: async () => {
              if (!comment.value.trim()) return void (status.textContent = 'Write the comment first.')
              if (!await update('Adding your comment…', 'comment', { text: comment.value })) {
                body.replaceChildren()
                await showReport(report.number, 'Checking the report…')
              }
            },
          }),
        ),
      ),
      make(
        'div',
        { className: 'report-actions report-end' },
        make('button', {
          type: 'button',
          textContent: report.state === 'closed' ? 'Reopen report' : 'Close report',
          onclick: () =>
            update(
              report.state === 'closed' ? 'Reopening…' : 'Closing…',
              report.state === 'closed' ? 'reopen' : 'close',
            ),
        }),
      ),
    )
  }

  // Close the window, let the person pick a moment and camera, then come back.
  function takePicture(done) {
    dialog.close()
    bar.hidden = false
    const finish = (picture) => {
      bar.hidden = true
      dialog.showModal()
      if (picture) done(picture)
    }
    el('shot-take').onclick = () => {
      let picture = null
      try {
        picture = snapshot()
      } catch {
        status.textContent = 'The picture could not be taken.'
      }
      finish(picture)
    }
    el('shot-cancel').onclick = () => finish(null)
  }

  dialog.addEventListener('paste', async (event) => {
    if (!current) return
    const item = [...(event.clipboardData?.items || [])].find((i) => i.type.startsWith('image/'))
    if (!item) return
    event.preventDefault()
    const picture = await pictureFromFile(item.getAsFile())
    const next = await work('Adding the picture to GitHub…', 'picture', {
      number: current.number,
      picture,
      caption: el('report-caption')?.value || '',
    })
    if (next) {
      draft('report-caption-' + next.number, null)
      draw(next)
    }
  })
  open.onclick = () => {
    pause()
    status.textContent = ''
    dialog.showModal()
    if (current) showReport(current.number, 'Refreshing…')
    else showList()
  }
  el('reports-close').onclick = () => dialog.close()
}
