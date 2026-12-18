// Keep breaks on the replay clock so pause, speed and seek need no timers.
export function breakLength(plays, i) {
  if (!plays[i + 1]) return 0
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
    for (const button of controls.children) {
      const j = destination(plays, i, button.dataset.move)
      button.disabled = !plays[j]
      button.onclick = () => jump(j)
    }
  }
}
