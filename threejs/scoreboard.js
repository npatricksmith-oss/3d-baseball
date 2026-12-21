// Show the game's counts and bases verbatim, including across a half change.
// Flag a contradictory runner result without announcing it as a valid steal.
function caption(play) {
  if (!play) return '—'
  const { hitBatter, call } = play.pitch
  if ((!hitBatter && call !== 'HitByPitch') || play.catches?.[0]?.throwAt == null)
    return play.summary
  // Older exports appended the steal. New timelines name the base as well.
  const pitch = play.summary.split(/ · (?:Stolen base|Caught stealing)|, (?:stole|caught stealing) /)[0]
  return pitch + ' · Dead ball · Recorded runner result conflicts with call'
}

const BASE_NAMES = ['1st', '2nd', '3rd']

// Returns occupancy flags and a plain-language label for the three bases.
export function baseOccupancy(bases = []) {
  const occupied = [0, 1, 2].map((i) => bases[i] != null)
  const names = BASE_NAMES.filter((_, i) => occupied[i])
  const label = names.length ? names.join(', ') : 'Bases empty'
  return { occupied, names, label }
}

export function scoreboard(plays, board = document.getElementById('scoreboard'), codes) {
  const [away, home] = codes ?? ['Away', 'Home']
  board.hidden = false
  const [score, count, matchup, result] = board.children
  const countText = count.querySelector?.('.score-count') ?? count
  const diamond = board.querySelector?.('.bases-diamond') ?? null
  let previous
  return (i, done) => {
    const play = plays[i]
    const { before, batter, pitcher } = play.pitch
    const state = done ? play.pitch.after : before
    if (previous === state) return
    previous = state
    const { top, inning, outs, balls, strikes, bases } = state
    const half = codes && done && i === plays.length - 1 ? 'Final' : `${top ? '▲' : '▼'} ${inning}`
    score.textContent = `${half}    ${away} ${state.score[0]}    ${home} ${state.score[1]}`
    const { occupied, label } = baseOccupancy(bases)
    if (diamond) {
      for (const rect of diamond.querySelectorAll('.base')) {
        const index = Number(rect.dataset.base)
        rect.classList.toggle('occupied', Boolean(occupied[index]))
      }
      diamond.setAttribute('aria-label', label === 'Bases empty' ? label : `Runners on ${label}`)
    }
    countText.textContent = `${balls}–${strikes}   ·   ${outs} out   ·   ${label}`
    matchup.textContent = batter + ' vs ' + pitcher
    result.textContent = 'Last  ·  ' + caption(plays[done ? i : i - 1])
  }
}
