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

export function scoreboard(plays, board = document.getElementById('scoreboard'), codes) {
  const [away, home] = codes ?? ['Away', 'Home']
  board.hidden = false
  const [score, count, matchup, result] = board.children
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
    const occupied = bases.map((id, j) => id == null ? '' : ['1st', '2nd', '3rd'][j]).filter(Boolean)
    count.textContent = `${balls}–${strikes}   ·   ${outs} out   ·   ${occupied.join(', ') || 'Bases empty'}`
    matchup.textContent = batter + ' vs ' + pitcher
    result.textContent = 'Last  ·  ' + caption(plays[done ? i : i - 1])
  }
}
