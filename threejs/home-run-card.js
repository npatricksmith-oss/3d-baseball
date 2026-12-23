// The TV-style graphic after a home run (#622): the hitter, his home runs and runs batted in,
// and how far, how high and how hard he hit it. The simulator supplies every figure.
import { contactTime, exitMetrics, homeRunCallAt, homeRunDistanceFt } from './scoreboard.js'

const M_TO_FT = 3.28084
// Seconds after the ball comes down, so the graphic does not cover the landing.
export const CARD_DELAY_S = 1

const count = ([hr, rbi]) => `${hr} HR · ${rbi} RBI`

// What the graphic for `play` says and when it appears, or null when the play is no home run
// or its recording was made before the hitter's figures were kept.
// `batting` holds hits, at-bats, home runs and RBIs before this game by player id, in league games
// only. `inSeason` says that this game counts toward them: a practice or playoff game does not.
export function homeRunFor(play, { batting = null, inSeason = false } = {}) {
  const line = play?.pitch?.homeRun
  const contact = contactTime(play)
  if (!line || contact == null) return null
  const landed = homeRunCallAt(play)
  const { duration } = play
  // One inside the park has no landing in the seats. Its graphic waits for the end of the play.
  const at = landed == null ? duration : Math.min(landed + CARD_DELAY_S, duration)
  const figures = [['Today', count(line.today)]]
  if (batting) {
    const [, , hr, rbi] = batting[line.playerId] ?? [0, 0, 0, 0]
    figures.unshift(['Season', count(inSeason ? [hr + line.today[0], rbi + line.today[1]] : [hr, rbi])])
  }
  const flight = play.ball.filter(([t]) => t >= contact && (landed == null || t <= landed))
  const distance = homeRunDistanceFt(play, contact)
  const exit = exitMetrics(play, contact)
  const hit = []
  if (distance != null) hit.push(['Distance', Math.round(distance), 'ft'])
  // A ball inside the park is thrown back in, and a throw can go higher than a low drive.
  if (landed != null) hit.push(['Height', Math.round(Math.max(...flight.map(([, p]) => p[2])) * M_TO_FT), 'ft'])
  if (exit) hit.push(['Exit speed', Math.round(exit.mph), 'mph'])
  return { at, name: play.pitch.batter, side: play.pitch.before.top ? 0 : 1, figures, hit }
}

export function homeRunCard(root) {
  let shown = null
  const el = (tag, className, ...children) => {
    const node = document.createElement(tag)
    if (className) node.className = className
    node.append(...children)
    return node
  }
  return {
    // Call every frame: `card` is one object per home run, null for none.
    show(card, colors) {
      if (card === shown) return
      shown = card
      root.hidden = !card
      if (!card) return root.replaceChildren()
      const hitter = el(
        'div',
        'hitter',
        el('strong', '', card.name),
        ...card.figures.map(([label, text]) => el('span', '', el('small', '', label), ' ' + text)),
      )
      const color = colors?.[card.side]
      if (color) {
        hitter.style.setProperty('--club', color.color)
        hitter.style.setProperty('--club-text', color.text)
      }
      root.replaceChildren(
        el('div', 'title', 'Home run'),
        hitter,
        ...card.hit.map(([label, value, unit]) => el('div', 'figure',
          el('b', '', String(value), el('small', '', ' ' + unit)), el('span', '', label))),
      )
    },
  }
}
