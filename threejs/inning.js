// Keep breaks on the replay clock so pause, speed and seek need no timers.
// After a foul the ball and the players take three seconds to run down (7855/3).
export const FOUL_BREAK_S = 3
export function breakLength(plays, i) {
  if (!plays[i + 1]) return 0
  if (plays[i].pitch?.call === 'Foul' && plays[i].pitch.contact != null) return FOUL_BREAK_S
  return plays[i].batter === plays[i + 1].batter ? 0.8 : 2.4
}

export function destination(plays, i, move) {
  if (move === 'next') return i + 1
  if (move === 'previous') return i - 1
  if (move === 'nextBatter') {
    return plays.findIndex((p, j) => j > i && p.batter !== plays[i].batter)
  }
  while (i && plays[i - 1].batter === plays[i].batter) i--
  if (!i) return -1
  i--
  while (i && plays[i - 1].batter === plays[i].batter) i--
  return i
}

export function advancePitch(plays, i, elapsed) {
  const remaining = plays[i].duration - elapsed
  if (remaining > 0) return 'play'
  const gap = breakLength(plays, i)
  if (!gap) return 'stop'
  return -remaining >= gap ? 'next' : 'hold'
}

export function inningControls(plays, jump) {
  const controls = document.getElementById('steps')
  controls.hidden = false
  return (i) => {
    for (const button of controls.querySelectorAll('[data-move]')) {
      const j = destination(plays, i, button.dataset.move)
      button.disabled = !plays[j]
      button.onclick = () => jump(j)
    }
  }
}
