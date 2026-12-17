export function scoreboard(plays) {
  const board = document.getElementById('scoreboard')
  board.hidden = false
  const [score, count, matchup, result] = board.children
  let previous
  return (i, done) => {
    const play = plays[i]
    const { before, after, batter, pitcher } = play.pitch
    const state = done ? after : before
    if (previous === state) return
    previous = state
    const { top, inning, outs, balls, strikes, bases } = state
    score.textContent = `${top ? '▲' : '▼'} ${inning}    Away ${state.score[0]}    Home ${state.score[1]}`
    const occupied = bases.map((id, j) => id == null ? '' : ['1st', '2nd', '3rd'][j]).filter(Boolean)
    count.textContent = `${balls}–${strikes}   ·   ${outs} out   ·   ${occupied.join(', ') || 'Bases empty'}`
    matchup.textContent = batter + ' vs ' + pitcher
    result.textContent = 'Last  ·  ' + (plays[done ? i : i - 1]?.summary ?? '—')
  }
}
