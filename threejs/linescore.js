// The line score card shown between halves (#281, docs/hud.md step 4).
// Every figure is the sim's box score as exported on the play that ends a half
// (`pitch.lineScore`): runs by inning, the totals, hits and errors. Nothing is counted here.
export const CARD_SECONDS = 5

const ordinal = (n) => n + (['th', 'st', 'nd', 'rd'][n % 100 > 10 && n % 100 < 14 ? 0 : n % 10] ?? 'th')

// The play at `i` shows a card when it ends a half or the game.
export const cardFor = (plays, i) => plays[i]?.pitch?.lineScore ?? null

// Where Enter on the card of play `i` goes: the next play (the first of the next half), or
// nowhere on the final card, which Enter only closes.
export function nextAfterCard(plays, i) {
  const card = cardFor(plays, i)
  return card && !card.final && plays[i + 1] ? i + 1 : null
}

export function cardTitle(play) {
  const { before, lineScore } = play.pitch
  if (lineScore.final) {
    const innings = lineScore.runs[0].length
    return innings === 9 ? 'Final' : `Final · ${innings} innings`
  }
  return `${before.top ? 'Middle' : 'End'} of the ${ordinal(before.inning)}`
}

// Rows for the table: nine columns at least, more in extra innings. An inning not batted
// yet is empty; the home half of the last inning is X when the game ended without it.
export function cardRows(play, codes = ['Away', 'Home']) {
  const { lineScore } = play.pitch
  const columns = Math.max(9, lineScore.runs[0].length, lineScore.runs[1].length)
  const rows = [0, 1].map((side) => ({
    code: codes[side],
    cells: Array.from({ length: columns }, (_, n) => {
      const runs = lineScore.runs[side][n]
      if (runs != null) return String(runs)
      const unplayed = side === 1 && lineScore.final && n === lineScore.runs[0].length - 1
      return unplayed ? 'X' : ''
    }),
    r: String(lineScore.total[side]),
    h: String(lineScore.hits[side]),
    e: String(lineScore.errors[side]),
  }))
  return { columns, rows }
}

// Real seconds left on the card. It counts only while the replay runs: Pause holds it,
// and the speed setting does not change it.
export const holdLeft = (left, dt, running) => (running ? Math.max(0, left - dt / 1000) : left)

export function lineScoreCard(root) {
  let open = null
  const cell = (tag, text, className) => {
    const node = document.createElement(tag)
    node.textContent = text
    if (className) node.className = className
    return node
  }
  function note() {
    const { running, left, final } = open
    if (!running) return `Paused · Space to resume · Enter to ${final ? 'close' : 'continue'}`
    const seconds = Math.ceil(left)
    return final
      ? `Closing in ${seconds} s · Enter to close · Space to pause`
      : `Next half in ${seconds} s · Enter to continue · Space to pause`
  }
  return {
    get visible() {
      return open != null
    },
    show(play, codes, running, holdSeconds = CARD_SECONDS) {
      const { columns, rows } = cardRows(play, codes)
      const table = document.createElement('table')
      const head = table.createTHead().insertRow()
      head.append(
        cell('th', ''),
        ...Array.from({ length: columns }, (_, n) => cell('th', String(n + 1))),
        cell('th', 'R', 'total'),
        cell('th', 'H'),
        cell('th', 'E'),
      )
      const body = table.createTBody()
      for (const row of rows) {
        body.insertRow().append(
          cell('th', row.code),
          ...row.cells.map((c) => cell('td', c, c === 'X' ? 'unplayed' : '')),
          cell('td', row.r, 'total'),
          cell('td', row.h),
          cell('td', row.e),
        )
      }
      const title = cell('strong', cardTitle(play))
      const line = cell('div', '', 'note')
      root.replaceChildren(title, table, line)
      root.hidden = false
      const left = Math.max(0, Number.isFinite(holdSeconds) ? holdSeconds : CARD_SECONDS)
      open = { left, running, line, final: play.pitch.lineScore.final }
      line.textContent = note()
    },
    // Counts down; true once the five seconds are used up.
    tick(dt, running) {
      if (!open) return false
      open.left = holdLeft(open.left, dt, running)
      open.running = running
      open.line.textContent = note()
      return open.left <= 0
    },
    hide() {
      open = null
      root.hidden = true
    },
  }
}
