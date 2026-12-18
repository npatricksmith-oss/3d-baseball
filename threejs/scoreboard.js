// Keep the simulation snapshots for the next pitch. On this pitch show
// only the strike (including strike three) if body contact killed a steal.
export function pitchResult(play) {
  const { before, after, hitBatter, call } = play.pitch
  if (!hitBatter && call !== 'HitByPitch') return { state: after, summary: play.summary }
  const summary = play.summary.replace(/ · (Stolen base|Caught stealing)$/, '')
  if (call === 'HitByPitch' || play.catches?.[0]?.throwAt == null) return { state: after, summary }
  const outs = before.outs + Number(before.strikes === 2)
  const bases = outs === 3 ? after.bases : before.bases
  return { state: { ...after, outs, bases, score: before.score }, summary }
}

export function scoreboard(plays) {
  const results = plays.map(pitchResult)
  const board = document.getElementById('scoreboard')
  board.hidden = false
  const [score, count, matchup, result] = board.children
  let previous
  return (i, done) => {
    const play = plays[i]
    const { before, batter, pitcher } = play.pitch
    const state = done ? results[i].state : before
    if (previous === state) return
    previous = state
    const { top, inning, outs, balls, strikes, bases } = state
    score.textContent = `${top ? '▲' : '▼'} ${inning}    Away ${state.score[0]}    Home ${state.score[1]}`
    const occupied = bases.map((id, j) => id == null ? '' : ['1st', '2nd', '3rd'][j]).filter(Boolean)
    count.textContent = `${balls}–${strikes}   ·   ${outs} out   ·   ${occupied.join(', ') || 'Bases empty'}`
    matchup.textContent = batter + ' vs ' + pitcher
    result.textContent = 'Last  ·  ' + (results[done ? i : i - 1]?.summary ?? '—')
  }
}
