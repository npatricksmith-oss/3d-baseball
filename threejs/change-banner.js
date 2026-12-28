// The TV-style banner across the bottom of the picture while the teams change
// sides (#571). It takes the place of the score box, which main.js hides, and
// of the line-score card, whose figures it shows (linescore.js).
import { cardFor, cardRows, cardTitle } from './linescore.js'
import { average, startsGame } from './scoreboard.js'

// Time between plays, seconds [E]: the elapsed game time of data-formats.md §2.2.
// The recording holds only the plays, so the gaps are fixed, not measured.
export const PITCH_GAP_S = 20
export const HALF_GAP_S = 120

// Game time at a moment of play `i` (default: its end), or null in a partial
// recording. Walk-ups and any extra animation after a play add no game time.
export function elapsedGameTime(plays, i, t = Infinity) {
  if (!startsGame(plays)) return null
  let seconds = 0
  for (let j = 0; j <= i; j++) {
    seconds += j === i ? Math.min(plays[j].duration, Math.max(0, t)) : plays[j].duration
    if (j < i) seconds += plays[j].pitch.before.top === plays[j + 1].pitch.before.top ? PITCH_GAP_S : HALF_GAP_S
  }
  return seconds
}

// First pitch in minutes after midnight [E], for a game that has no start time of its own
// (weather.js), chosen by the light the game is shown in.
export const FIRST_PITCH_MIN = { day: 13 * 60 + 5, night: 19 * 60 + 5 }

// The time of day `seconds` into the game: 7:32 PM.
export function timeOfDay(seconds, firstPitch = FIRST_PITCH_MIN.day) {
  const minutes = Math.floor(firstPitch + seconds / 60) % (24 * 60)
  const hour = Math.floor(minutes / 60)
  return `${hour % 12 || 12}:${String(minutes % 60).padStart(2, '0')} ${hour < 12 ? 'AM' : 'PM'}`
}

// Who bats in the half about to start, the next three hitters with their places
// in the batting order, and the pitcher they face.
// They are read from the pitches that follow, so a pinch hitter shows under his own name.
// A live game has only one pitch of the next half, and a short recording or half may have
// fewer than three hitters. The batting order on the play that ended the half fills the rest.
// Each has his season average before this game (`batting`: hits and at-bats by player id, only
// in league games) and his hits and at-bats today, once he has an at-bat.
export function dueUp(plays, i, count = 3, batting = null) {
  const order = plays[i].pitch.dueUp ?? []
  const side = plays[i + 1]?.pitch?.before?.top ? 0 : 1
  const hitters = []
  const seen = new Set()
  for (let j = i + 1; j < plays.length && hitters.length < count; j++) {
    const { pitch, batter, actors } = plays[j]
    if ((pitch.before.top ? 0 : 1) !== side || !pitch.batter || seen.has(batter)) continue
    seen.add(batter)
    // An agent id ends in the batting-order place, 1 to 9, whoever fills it.
    const playerId = actors?.find((a) => a.id === batter && !a.fielding)?.playerId
    hitters.push({ order: batter & 127, name: pitch.batter, playerId })
  }
  for (const { order: place, name, playerId } of order) {
    if (hitters.length < count && !hitters.some((h) => h.order === place)) hitters.push({ order: place, name, playerId })
  }
  for (const h of hitters) {
    // A pinch hitter is not the man the batting order named, so he must not get that man's line.
    // An exhibition's plays name their hitter but leave out his player id.
    const today = order.find((o) => o.order === h.order &&
      (h.playerId == null ? o.name === h.name : o.playerId === h.playerId))?.today
    h.average = average(batting?.[h.playerId])
    h.today = today ? today.join('-') : ''
  }
  return { side, hitters, pitcher: plays[i + 1]?.pitch?.pitcher ?? '' }
}

// Everything on the banner after play `i`, or null when it ends no half
// (or the game, which keeps its own card) or the recording has no line score.
export function bannerFor(plays, i, codes = ['Away', 'Home'], firstPitch, batting) {
  const score = cardFor(plays, i)
  if (!score || score.final || !plays[i + 1]) return null
  const { columns, rows } = cardRows(plays[i], codes)
  const seconds = elapsedGameTime(plays, i)
  const time = seconds == null ? '' : timeOfDay(seconds, firstPitch)
  return { title: cardTitle(plays[i]), columns, rows, time, ...dueUp(plays, i, 3, batting) }
}

// A new pitcher in the middle of an inning (#224): who comes in, for whom, and for which club.
export function pitcherBanner(prev, next, { old, relief }, codes = ['Away', 'Home']) {
  const named = (name, { actor: { number } }) => `${number == null ? '' : `#${number} `}${name ?? ''}`.trim()
  return {
    title: 'New pitcher',
    side: relief.team,
    code: codes[relief.team],
    comesIn: named(next.pitch.pitcher, relief),
    goesOut: named(prev.pitch.pitcher, old),
  }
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
      if (banner.comesIn) {
        const head = el('strong', 'club', banner.code)
        head.style.setProperty('--club', colors[banner.side].color)
        head.style.setProperty('--club-text', colors[banner.side].text)
        return root.replaceChildren(el('div', 'half', banner.title), el('div', 'relief',
          head, el('span', 'comes-in', banner.comesIn), el('span', 'goes-out', 'For ' + banner.goesOut)))
      }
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
        el(
          'div',
          'due-head',
          el('strong', '', 'Due up · ' + banner.rows[banner.side].code),
          ...(banner.time ? [el('span', 'game-time', banner.time)] : []),
        ),
        el('ol', '', ...banner.hitters.map(({ order, name, average, today }) => el('li', '',
          el('span', 'hitter', `${order}. ${name}`),
          el('span', 'average', average),
          el('span', 'today', today),
        ))),
      )
      if (banner.pitcher) next.append(el('span', 'pitching', 'Pitching: ' + banner.pitcher))
      root.replaceChildren(el('div', 'half', banner.title), table, next)
    },
  }
}
