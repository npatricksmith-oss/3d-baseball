// Self-contained live and final in-game box score module (#274, docs/hud.md §5 step 4).
// Aggregates strictly from recorded plays (never spoiling the current play before `done`)
// or passes through an authoritative league-log `serverBox` without double-counting.
import { cardRows } from './linescore.js'
import { scoreHistory } from './park-board.js'
import { clubText, startsGame } from './scoreboard.js'

const NON_PITCH_CALLS = new Set(['Pickoff', 'IntentionalWalk', 'Time', 'Timeout'])

function isNonPitch(pitch) {
  return !pitch || NON_PITCH_CALLS.has(pitch.call)
}

function isHalfEnded(before, after) {
  if (!before || !after) return false
  return (
    after.outs === 3 ||
    after.top !== before.top ||
    after.inning !== before.inning ||
    (before.outs === 2 && after.outs === 0)
  )
}

function outsAddedFor(before, after) {
  if (!before || !after) return 0
  if (after.outs === 0 && (before.inning !== after.inning || before.top !== after.top || before.outs === 2)) {
    return 3 - before.outs
  }
  if (after.outs === 3) return Math.max(0, 3 - before.outs)
  return Math.max(0, after.outs - before.outs)
}

function parsePlateAppearance(play) {
  const pitch = play?.pitch
  if (!pitch || isNonPitch(pitch)) return null
  const before = pitch.before
  const after = pitch.after
  const batSide = before?.top ? 0 : 1
  const scored = before && after
    ? Math.max(0, (after.score?.[batSide] ?? 0) - (before.score?.[batSide] ?? 0))
    : 0
  const body = (play.summary ?? '').replace(/^[^:]+:\s*/, '').trim()

  if (pitch.hitBatter || pitch.call === 'HitByPitch' || /^Hit by pitch\b/i.test(body)) {
    return { pa: 1, ab: 0, h: 0, doubles: 0, triples: 0, hr: 0, rbi: scored, bb: 0, hbp: 1, k: 0, sf: 0, hrHit: false }
  }
  if (/^Strikeout\b/i.test(body)) {
    return { pa: 1, ab: 1, h: 0, doubles: 0, triples: 0, hr: 0, rbi: 0, bb: 0, hbp: 0, k: 1, sf: 0, hrHit: false }
  }
  if (/^(?:Intentional walk|Walk)\b/i.test(body)) {
    return { pa: 1, ab: 0, h: 0, doubles: 0, triples: 0, hr: 0, rbi: scored, bb: 1, hbp: 0, k: 0, sf: 0, hrHit: false }
  }
  if (/^Sacrifice fly\b/i.test(body) || /^Double play: sacrifice fly\b/i.test(body)) {
    return { pa: 1, ab: 0, h: 0, doubles: 0, triples: 0, hr: 0, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 1, hrHit: false }
  }
  if (/^(?:Inside-the-park home run|Home run)\b/i.test(body)) {
    return { pa: 1, ab: 1, h: 1, doubles: 0, triples: 0, hr: 1, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 0, hrHit: true }
  }
  if (/^Triple\b(?! play)/i.test(body)) {
    return { pa: 1, ab: 1, h: 1, doubles: 0, triples: 1, hr: 0, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 0, hrHit: false }
  }
  if (/^(?:Ground-rule double|Double)\b(?! play)/i.test(body)) {
    return { pa: 1, ab: 1, h: 1, doubles: 1, triples: 0, hr: 0, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 0, hrHit: false }
  }
  if (/^Single\b/i.test(body)) {
    return { pa: 1, ab: 1, h: 1, doubles: 0, triples: 0, hr: 0, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 0, hrHit: false }
  }
  if (/^(?:Reached on an error|Reached on a throw out of play)\b/i.test(body)) {
    return { pa: 1, ab: 1, h: 0, doubles: 0, triples: 0, hr: 0, rbi: 0, bb: 0, hbp: 0, k: 0, sf: 0, hrHit: false }
  }
  if (/^(?:Double play|Triple play):/i.test(body)) {
    return { pa: 1, ab: 1, h: 0, doubles: 0, triples: 0, hr: 0, rbi: 0, bb: 0, hbp: 0, k: 0, sf: 0, hrHit: false }
  }
  if (/^(?:Ground out|Fly out|Pop out|Line out|Force out|Batter out|Ball hit)\b/i.test(body)) {
    return { pa: 1, ab: 1, h: 0, doubles: 0, triples: 0, hr: 0, rbi: scored, bb: 0, hbp: 0, k: 0, sf: 0, hrHit: false }
  }
  return null
}

function batterIdentity(play, actor, agentId = play?.batter, fallbackName = null) {
  if (actor?.playerId != null) return 'p:' + actor.playerId
  const name = fallbackName ?? (agentId === play?.batter ? play?.pitch?.batter : null)
  if (agentId != null && name) return `a:${agentId}:${name}`
  if (agentId != null) return 'a:' + agentId
  return 'n:' + (name ?? 'unknown')
}

function pitcherIdentity(play, actor) {
  if (actor?.playerId != null) return 'p:' + actor.playerId
  const name = play?.pitch?.pitcher ?? ''
  if (actor?.id != null && name) return `a:${actor.id}:${name}`
  if (actor?.id != null) return 'a:' + actor.id
  return 'n:' + (name || 'unknown')
}

function emptyBatter({ id, slot, name, position, order }) {
  return {
    id,
    slot,
    name: name || (position === 'PR' ? 'Runner' : 'Batter'),
    position: position ?? null,
    order,
    pa: 0,
    ab: 0,
    r: 0,
    h: 0,
    rbi: 0,
    bb: 0,
    k: 0,
    doubles: 0,
    triples: 0,
    hr: 0,
    sf: 0,
    hbp: 0,
  }
}

function emptyPitcher({ id, name, starter, order }) {
  return {
    id,
    name: name || 'Pitcher',
    starter,
    order,
    outs: 0,
    ip: '0.0',
    h: 0,
    r: 0,
    bb: 0,
    k: 0,
    hr: 0,
    hbp: 0,
    pitches: 0,
  }
}

function trackCrossedHome(actor, baseDist = 27.432) {
  const track = actor?.track
  if (!track || track.length < 2) return false
  const d = baseDist / Math.SQRT2
  let rounded = false
  for (const [, pos] of track) {
    if (pos[1] > d * 0.9) rounded = true
    if (rounded && Math.hypot(pos[0], pos[1]) < 3.5) return true
  }
  return false
}

export function formatInnings(outs) {
  if (outs == null || !Number.isFinite(outs)) return '—'
  const whole = Math.max(0, Math.floor(outs))
  return `${Math.floor(whole / 3)}.${whole % 3}`
}

export function formatBoxTitle(box, codes) {
  if (!box) return 'Box score'
  const [away, home] = codes ?? box.codes ?? ['Away', 'Home']
  const [awayScore, homeScore] = box.score ?? [null, null]
  if (awayScore == null || homeScore == null) return box.final ? 'Final' : 'Box score'
  if (box.final) {
    const label = box.innings && box.innings !== 9 ? `FINAL - ${box.innings} INNINGS` : 'FINAL'
    const lead = homeScore > awayScore
      ? `${home} ${homeScore}, ${away} ${awayScore}`
      : `${away} ${awayScore}, ${home} ${homeScore}`
    return `${lead} · ${label}`
  }
  const half = box.top ? 'TOP' : 'BOTTOM'
  return `${half} ${box.inning ?? 1} · ${away} ${awayScore}, ${home} ${homeScore}`
}

export function formatExtras(team) {
  const batters = team?.batters ?? []
  const fields = [
    ['doubles', '2B'],
    ['triples', '3B'],
    ['hr', 'HR'],
    ['sf', 'SF'],
    ['hbp', 'HBP'],
  ]
  const out = []
  for (const [key, label] of fields) {
    const parts = []
    for (const batter of batters) {
      const n = batter[key]
      if (n > 0) parts.push(n > 1 ? `${batter.name} (${n})` : batter.name)
    }
    if (parts.length) out.push({ label, text: parts.join(', ') })
  }
  return out
}

function sumField(rows, key) {
  let has = false
  let total = 0
  for (const row of rows) {
    if (typeof row[key] === 'number' && Number.isFinite(row[key])) {
      total += row[key]
      has = true
    }
  }
  return has ? total : null
}

function buildLineScore(plays, end, codes, fallbackHistory, final) {
  for (let j = end; j >= 0; j--) {
    const ls = plays[j]?.pitch?.lineScore
    if (ls) {
      const { columns, rows } = cardRows(plays[j], codes)
      return {
        columns,
        rows: rows.map((row) => ({ ...row, e: row.e ?? '—' })),
        total: [...ls.total],
        hits: [...ls.hits],
        errors: [...ls.errors],
        innings: Math.max(ls.runs[0]?.length ?? 0, ls.runs[1]?.length ?? 0),
        final: Boolean(ls.final || final),
      }
    }
  }
  const snap = fallbackHistory?.[end + 1] ?? { runs: [[], []], hits: [null, null] }
  const columns = Math.max(9, snap.runs[0].length, snap.runs[1].length)
  const total = [
    snap.runs[0].reduce((sum, n) => sum + (n ?? 0), 0),
    snap.runs[1].reduce((sum, n) => sum + (n ?? 0), 0),
  ]
  const rows = [0, 1].map((side) => ({
    code: codes[side],
    cells: Array.from({ length: columns }, (_, n) => {
      const runs = snap.runs[side][n]
      if (runs != null) return String(runs)
      const unplayed = side === 1 && final && n === snap.runs[0].length - 1
      return unplayed ? 'X' : ''
    }),
    r: String(total[side]),
    h: snap.hits[side] == null ? '—' : String(snap.hits[side]),
    e: '—',
  }))
  return {
    columns,
    rows,
    total,
    hits: [...snap.hits],
    errors: [null, null],
    innings: Math.max(snap.runs[0].length, snap.runs[1].length),
    final,
  }
}

function buildFromServerBox(serverBox, codes, plays, end, state, final) {
  const history = scoreHistory(plays)
  const lineScore = buildLineScore(plays, end, codes, history, final)
  const teams = [0, 1].map((side) => {
    const raw = serverBox[side] ?? { batters: [], pitchers: [] }
    const batters = (raw.batters ?? []).map((b, i) => ({
      id: b.id ?? b.playerId ?? `b:${side}:${i}`,
      slot: b.slot ?? b.batting_order ?? null,
      name: b.name ?? 'Batter',
      position: b.position ?? null,
      order: i,
      pa: b.pa ?? null,
      ab: b.ab ?? null,
      r: b.r ?? b.runs ?? null,
      h: b.h ?? null,
      rbi: b.rbi ?? null,
      bb: b.bb ?? null,
      k: b.k ?? null,
      doubles: b.doubles ?? null,
      triples: b.triples ?? null,
      hr: b.hr ?? null,
      sf: b.sf ?? null,
      hbp: b.hbp ?? null,
    }))
    const pitchers = (raw.pitchers ?? []).map((p, i) => {
      const outs = p.outs ?? null
      return {
        id: p.id ?? p.playerId ?? `p:${side}:${i}`,
        name: p.name ?? 'Pitcher',
        starter: Boolean(p.starter ?? i === 0),
        order: i,
        outs,
        ip: formatInnings(outs),
        h: p.h ?? null,
        r: p.r ?? null,
        bb: p.bb ?? null,
        k: p.k ?? null,
        hr: p.hr ?? null,
        hbp: p.hbp ?? null,
        pitches: p.pitches ?? null,
      }
    })
    const totals = {
      ab: sumField(batters, 'ab'),
      r: sumField(batters, 'r'),
      h: sumField(batters, 'h'),
      rbi: sumField(batters, 'rbi'),
      bb: sumField(batters, 'bb'),
      k: sumField(batters, 'k'),
      doubles: sumField(batters, 'doubles'),
      triples: sumField(batters, 'triples'),
      hr: sumField(batters, 'hr'),
      sf: sumField(batters, 'sf'),
      hbp: sumField(batters, 'hbp'),
    }
    return {
      side,
      code: codes[side],
      batters,
      pitchers,
      totals,
      lob: raw.lob ?? null,
      extras: formatExtras({ batters }),
    }
  })
  return {
    codes: [...codes],
    score: state?.score ? [...state.score] : lineScore.total,
    inning: state?.inning ?? (lineScore.innings || 1),
    top: state?.top ?? true,
    innings: lineScore.innings || state?.inning || 0,
    final,
    partial: false,
    fromServer: true,
    lineScore,
    teams,
  }
}

// Compute a complete live or final box score from `plays[0..=end]` (never spoiling
// the current play before `done`), or pass through `serverBox` faithfully when given.
export function computeBoxScore(plays, index, done = false, codes = ['Away', 'Home'], { live = false, serverBox = null, baseDist = 27.432 } = {}) {
  const safePlays = Array.isArray(plays) ? plays : []
  const labels = [codes?.[0] ?? 'Away', codes?.[1] ?? 'Home']
  const hasPlays = safePlays.length > 0 && index >= 0 && index < safePlays.length
  const current = hasPlays ? safePlays[index] : null
  const end = hasPlays ? (done ? index : index - 1) : -1
  const state = current ? (done ? current.pitch?.after : current.pitch?.before) : null
  const final = Boolean(
    hasPlays &&
      done &&
      index === safePlays.length - 1 &&
      (!live || current?.pitch?.lineScore?.final),
  )

  if (serverBox) {
    return buildFromServerBox(serverBox, labels, safePlays, end, state, final)
  }

  const partial = safePlays.length > 0 && !startsGame(safePlays)
  const history = scoreHistory(safePlays)
  const lineScore = buildLineScore(safePlays, end, labels, history, final)

  const teamsState = [0, 1].map((side) => ({
    side,
    code: labels[side],
    batters: new Map(),
    pitchers: new Map(),
    slotSeen: new Map(),
    runnerByAgent: new Map(),
    lob: 0,
    halfPa: 0,
    halfRuns: 0,
    halfOuts: 0,
  }))

  const ensureBatter = (team, play, actor, agentId = play.batter, name = null, explicitPos = null) => {
    const isCurrentBatter = agentId === play.batter
    const resolvedName = name ?? (isCurrentBatter ? play.pitch?.batter : null)
    const resolvedPos = explicitPos ?? actor?.position ?? (isCurrentBatter ? play.pitch?.batterPosition : null)
    const key = batterIdentity(play, actor, agentId, resolvedName)
    let row = team.batters.get(key)
    if (!row) {
      const slot = agentId != null ? (agentId & 127) || null : null
      const priorKey = slot != null ? team.slotSeen.get(slot) : null
      const defaultPos = priorKey && priorKey !== key ? 'PH' : null
      row = emptyBatter({
        id: key,
        slot,
        name: resolvedName || actor?.name || null,
        position: resolvedPos ?? defaultPos,
        order: team.batters.size,
      })
      team.batters.set(key, row)
      if (slot != null && !team.slotSeen.has(slot)) team.slotSeen.set(slot, key)
    } else if (resolvedPos) {
      row.position = resolvedPos
    }
    if (agentId != null) team.runnerByAgent.set(agentId, key)
    return row
  }

  const ensurePitcher = (team, play) => {
    const actor = play.actors?.find((a) => a.fielding && (a.id & 127) === 1)
    const key = pitcherIdentity(play, actor)
    let row = team.pitchers.get(key)
    if (!row) {
      row = emptyPitcher({
        id: key,
        name: play.pitch?.pitcher || actor?.name || 'Pitcher',
        starter: team.pitchers.size === 0,
        order: team.pitchers.size,
      })
      team.pitchers.set(key, row)
    }
    return row
  }

  for (let j = 0; j <= end; j++) {
    const play = safePlays[j]
    const pitch = play?.pitch
    if (!pitch?.before || !pitch?.after) continue
    const { before, after } = pitch
    const batSide = before.top ? 0 : 1
    const fieldSide = 1 - batSide
    const batTeam = teamsState[batSide]
    const fieldTeam = teamsState[fieldSide]

    const batterActor = play.actors?.find((a) => !a.fielding && a.id === play.batter)
    const batter = ensureBatter(batTeam, play, batterActor)
    const pitcher = ensurePitcher(fieldTeam, play)

    // Register any pinch runners already standing on base who have not batted yet.
    const baseAgents = [...(before.bases ?? []), ...(after.bases ?? [])].filter((id) => id != null)
    for (const agentId of baseAgents) {
      if (agentId === play.batter) continue
      const runnerActor = play.actors?.find((a) => !a.fielding && a.id === agentId)
      const knownKey = batTeam.runnerByAgent.get(agentId)
      if (runnerActor?.playerId != null && knownKey && knownKey !== 'p:' + runnerActor.playerId) {
        ensureBatter(batTeam, play, runnerActor, agentId, runnerActor.name ?? null, runnerActor.position ?? 'PR')
      } else if (!knownKey && runnerActor) {
        ensureBatter(batTeam, play, runnerActor, agentId, runnerActor.name ?? null, runnerActor.position ?? 'PR')
      }
    }

    const runsDelta = Math.max(0, (after.score?.[batSide] ?? 0) - (before.score?.[batSide] ?? 0))
    const outsAdded = outsAddedFor(before, after)

    if (!isNonPitch(pitch)) pitcher.pitches += 1
    pitcher.outs += outsAdded
    pitcher.r += runsDelta

    const pa = parsePlateAppearance(play)
    if (pa) {
      batter.pa += pa.pa
      batter.ab += pa.ab
      batter.h += pa.h
      batter.rbi += pa.rbi
      batter.bb += pa.bb
      batter.k += pa.k
      batter.doubles += pa.doubles
      batter.triples += pa.triples
      batter.hr += pa.hr
      batter.sf += pa.sf
      batter.hbp += pa.hbp
      pitcher.h += pa.h
      pitcher.bb += pa.bb
      pitcher.k += pa.k
      pitcher.hr += pa.hr
      pitcher.hbp += pa.hbp
      batTeam.halfPa += pa.pa
    }

    // Credit runs scored to the runners who crossed home (or starting bases fallback).
    if (runsDelta > 0) {
      const candidates = [
        ...(before.bases ?? []).slice().reverse().filter((id) => id != null),
        ...(play.batter != null ? [play.batter] : []),
      ]
      const credited = new Set()
      if (pa?.hrHit) {
        for (const id of candidates) {
          if (credited.size >= runsDelta) break
          const key = batTeam.runnerByAgent.get(id)
          const row = key ? batTeam.batters.get(key) : null
          if (row) {
            row.r += 1
            credited.add(id)
          }
        }
      } else {
        for (const id of candidates) {
          if (credited.size >= runsDelta) break
          const actor = play.actors?.find((a) => !a.fielding && a.id === id)
          if (actor && trackCrossedHome(actor, baseDist)) {
            const key = batTeam.runnerByAgent.get(id)
            const row = key ? batTeam.batters.get(key) : null
            if (row) {
              row.r += 1
              credited.add(id)
            }
          }
        }
        const afterSet = new Set((after.bases ?? []).filter((id) => id != null))
        for (const id of candidates) {
          if (credited.size >= runsDelta) break
          if (credited.has(id) || afterSet.has(id)) continue
          const key = batTeam.runnerByAgent.get(id)
          const row = key ? batTeam.batters.get(key) : null
          if (row) {
            row.r += 1
            credited.add(id)
          }
        }
        for (const id of candidates) {
          if (credited.size >= runsDelta) break
          if (credited.has(id)) continue
          const key = batTeam.runnerByAgent.get(id)
          const row = key ? batTeam.batters.get(key) : null
          if (row) {
            row.r += 1
            credited.add(id)
          }
        }
      }
      batTeam.halfRuns += runsDelta
    }

    batTeam.halfOuts += outsAdded
    if (isHalfEnded(before, after)) {
      batTeam.lob += Math.max(0, batTeam.halfPa - batTeam.halfRuns - batTeam.halfOuts)
      batTeam.halfPa = 0
      batTeam.halfRuns = 0
      batTeam.halfOuts = 0
    } else if (final && j === end) {
      batTeam.lob += (after.bases ?? []).filter((id) => id != null).length
    }
  }

  const teams = teamsState.map((team) => {
    const batters = [...team.batters.values()].sort(
      (a, b) => (a.slot ?? 99) - (b.slot ?? 99) || a.order - b.order,
    )
    const pitchers = [...team.pitchers.values()].map((p) => ({
      ...p,
      ip: formatInnings(p.outs),
    }))
    const totals = {
      ab: sumField(batters, 'ab') ?? 0,
      r: sumField(batters, 'r') ?? 0,
      h: sumField(batters, 'h') ?? 0,
      rbi: sumField(batters, 'rbi') ?? 0,
      bb: sumField(batters, 'bb') ?? 0,
      k: sumField(batters, 'k') ?? 0,
      doubles: sumField(batters, 'doubles') ?? 0,
      triples: sumField(batters, 'triples') ?? 0,
      hr: sumField(batters, 'hr') ?? 0,
      sf: sumField(batters, 'sf') ?? 0,
      hbp: sumField(batters, 'hbp') ?? 0,
    }
    return {
      side: team.side,
      code: team.code,
      batters,
      pitchers,
      totals,
      lob: team.lob,
      extras: formatExtras({ batters }),
    }
  })

  return {
    codes: [...labels],
    score: state?.score ? [...state.score] : lineScore.total,
    inning: state?.inning ?? (lineScore.innings || 1),
    top: state?.top ?? true,
    innings: lineScore.innings || state?.inning || 0,
    final,
    partial,
    fromServer: false,
    lineScore,
    teams,
  }
}

function el(tag, text, className) {
  const node = document.createElement(tag)
  if (text != null) node.textContent = text
  if (className) node.className = className
  return node
}

function cellText(value) {
  return value == null ? '—' : String(value)
}

function makeTable(headers, rows, leftCols = [0]) {
  const left = new Set(leftCols)
  const table = document.createElement('table')
  const head = table.createTHead().insertRow()
  headers.forEach((label, i) => {
    const th = el('th', label, left.has(i) ? 'left' : '')
    head.append(th)
  })
  const body = table.createTBody()
  for (const { values, total } of rows) {
    const tr = body.insertRow()
    if (total) tr.className = 'box-total'
    values.forEach((value, i) => {
      const td = el('td', cellText(value), left.has(i) ? 'left' : '')
      tr.append(td)
    })
  }
  return table
}

function batterLabel(batter) {
  const prefix = batter.slot != null ? `${batter.slot}. ` : ''
  const pos = batter.position ? ` · ${batter.position}` : ''
  return `${prefix}${batter.name}${pos}`
}

export function renderBoxScore(box, { colors } = {}) {
  const root = el('div', null, 'box-score-panel')
  if (!box) {
    root.append(el('div', 'No game data available.', 'box-empty'))
    return root
  }

  root.append(el('h2', formatBoxTitle(box), 'box-title'))
  if (box.partial && !box.fromServer) {
    root.append(el('div', 'Partial recording — totals include only the plays shown here.', 'box-note'))
  }

  if (box.lineScore) {
    const lsHeaders = [
      '',
      ...Array.from({ length: box.lineScore.columns }, (_, n) => String(n + 1)),
      'R',
      'H',
      'E',
    ]
    const lsRows = box.lineScore.rows.map((row) => ({
      values: [row.code, ...row.cells, row.r, row.h, row.e],
    }))
    root.append(makeTable(lsHeaders, lsRows, [0]))
  }

  const grid = el('div', null, 'box-grid')
  for (const team of box.teams ?? []) {
    const section = el('section', null, 'box-team')
    const heading = el('h3', team.code, 'box-team-head')
    const color = colors?.[team.side]
    if (color) {
      heading.style?.setProperty('--club', color)
      heading.style?.setProperty('--club-text', clubText(color))
    }
    section.append(heading)

    if (team.batters.length) {
      const rows = team.batters.map((b) => ({
        values: [batterLabel(b), b.ab, b.r, b.h, b.rbi, b.bb, b.k],
      }))
      rows.push({
        total: true,
        values: [
          team.lob != null ? `Totals (LOB: ${team.lob})` : 'Totals',
          team.totals.ab,
          team.totals.r,
          team.totals.h,
          team.totals.rbi,
          team.totals.bb,
          team.totals.k,
        ],
      })
      section.append(makeTable(['Batter', 'AB', 'R', 'H', 'RBI', 'BB', 'K'], rows, [0]))
    } else {
      section.append(el('div', 'No completed plate appearances yet.', 'box-empty'))
    }

    if (team.extras?.length) {
      const list = el('div', null, 'box-extras')
      for (const extra of team.extras) {
        list.append(el('div', `${extra.label}: ${extra.text}`, 'box-extra'))
      }
      section.append(list)
    }

    if (team.pitchers.length) {
      const pRows = team.pitchers.map((p) => ({
        values: [p.name, p.ip, p.h, p.r, p.bb, p.k, p.pitches],
      }))
      section.append(makeTable(['Pitcher', 'IP', 'H', 'R', 'BB', 'K', 'P'], pRows, [0]))
    } else {
      section.append(el('div', 'No pitches completed yet.', 'box-empty'))
    }

    grid.append(section)
  }
  root.append(grid)
  return root
}

function isEditableTarget(target) {
  if (!target) return false
  const tag = (target.tagName ?? '').toUpperCase()
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || Boolean(target.isContentEditable)
}

export function boxScoreOverlay(container, { onToggle } = {}) {
  let open = false
  let lastBox = null
  let lastColors = null

  function syncVisibility() {
    if (!container) return
    container.hidden = !open
    container.setAttribute?.('aria-hidden', String(!open))
  }

  function paint() {
    if (!container || !open) return
    container.replaceChildren(renderBoxScore(lastBox, { colors: lastColors }))
  }

  function setOpen(next) {
    if (open === next) return
    open = next
    syncVisibility()
    if (open) paint()
    onToggle?.(open)
  }

  syncVisibility()

  return {
    get visible() {
      return open
    },
    open() {
      setOpen(true)
    },
    close() {
      setOpen(false)
    },
    toggle() {
      setOpen(!open)
    },
    update(box, colors = lastColors) {
      if (box === lastBox && colors === lastColors) return
      lastBox = box
      lastColors = colors
      if (open) paint()
    },
    handleKey(event) {
      if (!event || event.ctrlKey || event.metaKey || event.altKey) return false
      if (isEditableTarget(event.target)) return false
      if (event.key === 'Tab') {
        event.preventDefault?.()
        setOpen(!open)
        return true
      }
      if (event.key === 'Escape' && open) {
        event.preventDefault?.()
        setOpen(false)
        return true
      }
      return false
    },
    destroy() {
      open = false
      lastBox = null
      lastColors = null
      syncVisibility()
      container?.replaceChildren?.()
    },
  }
}
