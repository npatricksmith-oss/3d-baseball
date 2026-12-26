import * as T from 'three'

// Keep only completed plays in each snapshot. A seek is a lookup, including
// when it jumps backward over a scoring play or a change of sides.
export function scoreHistory(plays) {
  const opening = plays[0]?.pitch?.before
  const known = opening?.top && opening.inning === 1 && !opening.score.some(Boolean)
  // A saved play brings the board that it was saved with, before the pitch and after the play.
  const history = [opening && plays[0].pitch.boards?.[0] || { runs: [[], []], hits: known ? [0, 0] : [null, null] }]
  for (const play of plays) {
    const { before, after, lineScore, boards } = play.pitch
    const { top, inning } = before
    const batting = top ? 0 : 1
    const previous = history.at(-1)
    const runs = previous.runs.map(row => [...row])
    const hits = [...previous.hits]
    const delta = after.score[batting] - before.score[batting]
    runs[batting][inning - 1] = (runs[batting][inning - 1] ?? 0) + delta
    // Older exports only give official hit totals at half boundaries.
    // Match the scorer's result at the start, excluding "Double play".
    const result = (play.summary ?? '').replace(/^[^:]+: /, '')
    if (hits[batting] != null && /^(Single|Double(?! play)|Triple|Ground-rule double|Home run|Inside-the-park home run)\b/i.test(result))
      hits[batting]++
    history.push(boards?.[1] ?? { runs: lineScore?.runs ?? runs, hits: lineScore?.hits ?? hits })
  }
  return history
}

export function scoreFrame(play, done, t, signals) {
  const { before, after } = play.pitch
  if (t == null || !signals) return done ? after : before
  const calls = signals.filter(s => s.kind === 'out' || s.strikeThree)
  const outs = before.outs + calls.filter(s => s.at <= t).length
  if (done && !calls.some(s => s.at > t)) return after
  if (outs === before.outs) return before
  return { ...before, outs: Math.min(3, outs) }
}

const ROW_LETTERS = 44

// A line for the board: one row, or two of nearly the same length cut at a space.
export function twoRows(text) {
  if (text.length <= ROW_LETTERS) return [text]
  const cuts = [...text.matchAll(/ /g)].map((m) => m.index)
  if (!cuts.length) return [text]
  const middle = text.length / 2
  const cut = cuts.reduce((a, b) => (Math.abs(b - middle) < Math.abs(a - middle) ? b : a))
  return [text.slice(0, cut), text.slice(cut + 1)]
}

export function parkBoard(world, park) {
  const canvas = document.createElement('canvas')
  canvas.width = 1024
  canvas.height = 512
  const c = canvas.getContext('2d')
  const map = new T.CanvasTexture(canvas)
  map.colorSpace = T.SRGBColorSpace
  map.anisotropy = 4
  const board = new T.Group()
  board.name = 'outfield-scoreboard'
  const angle = Math.PI / 15
  const [x, y] = park.fence[Math.round((park.fence.length - 1) * (0.5 + angle * 2 / Math.PI))]
  board.position.set(x + 22 * Math.sin(angle), y + 22 * Math.cos(angle), 0)
  board.rotation.z = -angle
  const steel = new T.MeshStandardMaterial({ color: '#14282d', roughness: .64 })
  for (const side of [-1, 1]) {
    const leg = new T.Mesh(new T.BoxGeometry(.65, .75, 12), steel)
    leg.position.set(side * 6, 0, 6)
    board.add(leg)
  }
  const casework = new T.Mesh(new T.BoxGeometry(18, .8, 9.5), steel)
  casework.position.z = 16
  const face = new T.Mesh(new T.PlaneGeometry(17, 8.5), new T.MeshBasicMaterial({ map, fog: false }))
  face.rotation.x = Math.PI / 2
  face.position.set(0, -.41, 16)
  board.add(casework, face)
  world.add(board)
  let last
  function label(text, x, y, size, color = '#fff5d4', width = 940) {
    c.fillStyle = color
    c.font = 'bold ' + size + 'px system-ui'
    c.textAlign = 'center'
    c.fillText(text, x, y, width)
  }
  return frame => {
    if (last === frame) return
    last = frame
    c.fillStyle = '#0b2025'
    c.fillRect(0, 0, 1024, 512)
    const gold = '#ffc44d'
    label((park.name ?? 'Baseball').toUpperCase(), 512, 72, 60, gold)
    if (frame) {
      const { state, teams, hits, runs, result } = frame
      const offset = Math.max(0, state.inning - 9)
      for (let i = 0; i < 9; i++) label(i + 1 + offset, 240 + i * 64, 140, 42, '#91ccba')
      label('R', 865, 140, 45, gold)
      label('H', 965, 140, 45, gold)
      for (let side = 0; side < 2; side++) {
        const y = 215 + side * 80
        label(teams[side].toUpperCase(), 102, y, 52, state.top === (side === 0) ? gold : '#fff5d4', 172)
        for (let i = 0; i < 9; i++) label(runs[side][i + offset] ?? '', 240 + i * 64, y, 52, '#fff5d4', 59)
        label(state.score[side], 865, y, 58, gold, 88)
        label(hits[side] ?? '–', 965, y, 58, gold, 88)
      }
      label('B  ' + state.balls + '       S  ' + state.strikes + '       OUT  ' + state.outs, 512, 389, 62, '#91ccba')
      // A long line in one row is squeezed until nobody can read it from the seats.
      const rows = twoRows(result ?? '')
      if (rows.length === 1) label(rows[0], 512, 475, 48)
      else rows.forEach((row, i) => label(row, 512, 450 + i * 42, 38))
    }
    map.needsUpdate = true
  }
}
