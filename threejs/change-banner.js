// The TV-style banner across the bottom of the picture while the teams change
// sides (#571). It takes the place of the score box, which main.js hides, and
// of the line-score card, whose figures it shows (linescore.js).
import { cardFor, cardRows, cardTitle } from './linescore.js'

// Who bats in the half about to start, the next three hitters and the pitcher they face.
// They are read from the pitches that follow, so a short recording may know fewer.
export function dueUp(plays, i, count = 3) {
  const side = plays[i + 1]?.pitch?.before?.top ? 0 : 1
  const names = []
  const seen = new Set()
  for (let j = i + 1; j < plays.length && names.length < count; j++) {
    const { pitch, batter } = plays[j]
    if ((pitch.before.top ? 0 : 1) !== side || !pitch.batter || seen.has(batter)) continue
    seen.add(batter)
    names.push(pitch.batter)
  }
  return { side, names, pitcher: plays[i + 1]?.pitch?.pitcher ?? '' }
}

// Everything on the banner after play `i`, or null when it ends no half
// (or the game, which keeps its own card) or the recording has no line score.
export function bannerFor(plays, i, codes = ['Away', 'Home']) {
  const score = cardFor(plays, i)
  if (!score || score.final || !plays[i + 1]) return null
  const { columns, rows } = cardRows(plays[i], codes)
  return { title: cardTitle(plays[i]), columns, rows, ...dueUp(plays, i) }
}

export function changeBanner(root) {
  let shown = null
  const el = (tag, className, ...children) => {
    const node = document.createElement(tag)
    if (className) node.className = className
    node.append(...children)
    return node
  }
  return {
    // Call every frame: `banner` is one object per break, null for none.
    show(banner, colors) {
      if (banner === shown) return
      shown = banner
      root.hidden = !banner
      if (!banner) return root.replaceChildren()
      const table = el('table')
      const head = table.createTHead().insertRow()
      head.append(
        el('th'),
        ...Array.from({ length: banner.columns }, (_, n) => el('th', 'inning', String(n + 1))),
        ...['R', 'H', 'E'].map((name) => el('th', 'total', name)),
      )
      const body = table.createTBody()
      banner.rows.forEach((row, k) => {
        const tr = body.insertRow()
        const name = el('th', 'club', row.code)
        name.style.setProperty('--club', colors[k].color)
        name.style.setProperty('--club-text', colors[k].text)
        if (k === banner.side) tr.className = 'batting'
        tr.append(
          name,
          ...row.cells.map((c) => el('td', 'inning', c)),
          el('td', 'total runs', row.r),
          el('td', 'total', row.h),
          el('td', 'total', row.e),
        )
      })
      const next = el(
        'div',
        'due-up',
        el('strong', '', 'Due up · ' + banner.rows[banner.side].code),
        el('ol', '', ...banner.names.map((name) => el('li', '', name))),
      )
      if (banner.pitcher) next.append(el('span', 'pitching', 'Pitching: ' + banner.pitcher))
      root.replaceChildren(el('div', 'half', banner.title), table, next)
    },
  }
}
