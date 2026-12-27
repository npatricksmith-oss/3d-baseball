// Reads one play saved as a pair of files, `<name>.toml` and `<name>.timeline`, and makes the
// recording that the viewer shows (docs/data-formats.md §5.1). The .toml has the board, players,
// park and note. The .timeline is the FlatBuffer in sim/schemas/timeline.fbs with every movement.
// Works in both browsers and Node. The conversion follows sim/crates/bb_game/examples/three_replay.
import { md5Hex } from './validate.js'

const FT = 0.3048
const BASE_LINE_M = 90 * FT
const MAX_DURATION_S = 120
// sim/crates/bb_physics/src/ground.rs. A save holds only what can differ from park to park.
const GROUND = { base: BASE_LINE_M, mound: 59 * FT, moundRadius: 9 * FT, homeRadius: 13 * FT, cut: 13 * FT }
// bb_game::live: how far a diving fielder's glove is from his body, and how long a runner lies
// on the bag after he dives back to it.
const DIVE_REACH_M = 1
const DIVE_BACK_UP_S = 1
// How near the bag a man with the ball must be to have his foot on it, and how near a runner
// he must be to tag him.
const ON_BAG_M = 0.9
const TAG_REACH_M = 1.6

const D = BASE_LINE_M / Math.SQRT2
const BAGS = [null, [D, D], [0, 2 * D], [-D, D], [0, 0]]
const NOBODY = 0xffff
const CALLS = [null, 'Ball', 'CalledStrike', 'SwingingStrike', 'Foul', 'FoulTip', 'InPlay', 'HitByPitch',
  null, 'Foul', 'SwingingStrike'] // the last two on a bunt
const FOUL_BUNT = 9
const MARKERS = ['Unknown', 'DeliveryStart', 'Release', 'PlateCross', 'SwingStart', 'CheckSwingBrake',
  'Contact', 'Bounce', 'WallHit', 'FirstStep', 'Dive', 'Catch', 'Transfer', 'ThrowRelease', 'BaseTouch',
  'SlideStart', 'Tag', 'RunScores', 'BallDead', 'UmpireCall', 'DiveUp', 'FirstBaseCall']

class SaveError extends Error {}
const refuse = (message) => { throw new SaveError(message) }

// ---------------------------------------------------------------- the .toml

const ESCAPES = { n: '\n', t: '\t', r: '\r', '"': '"', '\\': '\\' }
const unescape = (text) => text.replace(/\\(.)/gs, (all, c) => ESCAPES[c] ?? all)

// The part of TOML that a saved play uses: comments, and one `key = value` on each line, where the
// value is a number, a date, true, false or a string. The note is a string over several lines.
export function parseToml(text) {
  const out = {}
  const row = /[ \t]*(?:([A-Za-z0-9_-]+)[ \t]*=[ \t]*(?:"""\n?((?:[^\\]|\\.)*?)"""|"((?:[^"\\\n]|\\.)*)"|([^"#\n]+)))?[ \t]*(?:#[^\n]*)?(?:\n|$)/gsy
  const source = text.replace(/\r\n/g, '\n')
  while (row.lastIndex < source.length) {
    const at = row.lastIndex
    const found = row.exec(source)
    if (!found || row.lastIndex === at) refuse('The .toml file is damaged or is not a saved play.')
    const [, key, long, short, bare] = found
    if (key) out[key] = bare == null ? unescape(long ?? short) : bare.trim()
  }
  return out
}

// "key=value;key=value"
const fields = (text) => Object.fromEntries((text ?? '').split(';').filter((part) => part.includes('='))
  .map((part) => [part.slice(0, part.indexOf('=')).trim(), part.slice(part.indexOf('=') + 1).trim()]))
const numbers = (text) => (text ? text.split(',').map(Number) : [])
const whole = (text) => (/^\d+$/.test(text ?? '') ? Number(text) : null)

function readPark(text) {
  const save = fields(text)
  const pieces = (save.wall ?? '').split('/').map(numbers)
  const [fence, rubber, dirt, roof] = ['fence', 'rubber', 'dirt', 'dugout'].map((key) => Number(save[key]))
  const curve = pieces.findIndex(([, , , kind]) => kind !== 0)
  if (curve < 2 || pieces.some((p) => p.length !== 4 || !p.every(Number.isFinite)) ||
      ![fence, rubber, dirt, roof].every(Number.isFinite)) refuse("The save's ballpark is damaged.")
  const spot = ([x, y]) => [x, y]
  // Clockwise from the left pole. The outfield fence comes first and ends at the right pole.
  const outfield = pieces.slice(0, curve + 1)
  return {
    ...GROUND, rubber, dirt, height: fence,
    fence: outfield.map(spot),
    heights: outfield.map(([, , top], i) => (i === curve ? outfield[i - 1][2] : top)),
    foulWalls: pieces.slice(curve).map((piece, i, walls) => ({
      from: spot(piece), to: spot(walls[i + 1] ?? pieces[0]), height: piece[2],
      ...(piece[3] === 4 ? { roof } : {}),
    })),
  }
}

// Everyone in the two lineups, by the id he bats with and the id he fields with.
function readPlayers(save) {
  const players = new Map()
  for (const side of ['away', 'home']) {
    for (let order = 0; order <= 9; order++) {
      const text = save[`${side}_${order}`]
      if (!text) continue
      const p = fields(text)
      const player = {
        id: whole(p.id), number: whole(p.number), throws: whole(p.throws),
        name: `${p.given ?? ''} ${p.family ?? ''}`.trim(), family: p.family,
      }
      for (const agent of [whole(p.bat), whole(p.field)])
        if (agent != null && agent !== NOBODY) players.set(agent, player)
    }
  }
  return players
}

// The line score on the park's board. The first column can be a later inning.
function readBoard(text) {
  const board = fields(text)
  if (!board.hits) return null
  const skipped = Array(Math.max(1, whole(board.first) ?? 1) - 1).fill(null)
  return {
    runs: [board.away, board.home].map((row) => [...skipped, ...numbers(row)]),
    hits: numbers(board.hits),
  }
}

function readKits(save) {
  const kits = ['away', 'home'].map((side) => {
    const u = fields(save[side + '_uniform'])
    const color = (text) => (/^[0-9a-f]{6}$/i.test(text ?? '') ? parseInt(text, 16) : null)
    return {
      city: u.place, nickname: u.name, cut: u.cut,
      primary: color(u.primary), accent: color(u.accent), home: color(u.home),
    }
  })
  return kits.every((k) => k.primary != null && k.accent != null && k.home != null) ? kits : null
}

// ---------------------------------------------------------------- the .timeline

// Just enough of FlatBuffers to read a table: a list of offsets to its fields. A damaged file reads
// outside the buffer, which throws a RangeError.
function table(view, at) {
  const list = at - view.getInt32(at, true)
  const size = view.getUint16(list, true)
  const field = (id) => {
    const slot = 4 + 2 * id
    const offset = slot < size ? view.getUint16(list + slot, true) : 0
    return offset ? at + offset : 0
  }
  const follow = (p) => p + view.getUint32(p, true)
  const vector = (id) => {
    const p = field(id)
    return p ? [view.getUint32(follow(p), true), follow(p) + 4] : [0, 0]
  }
  return {
    f32: (id) => (field(id) ? view.getFloat32(field(id), true) : 0),
    u32: (id) => (field(id) ? view.getUint32(field(id), true) : 0),
    u16: (id, missing = 0) => (field(id) ? view.getUint16(field(id), true) : missing),
    u8: (id) => (field(id) ? view.getUint8(field(id)) : 0),
    vec3: (id) => (field(id) ? floats(view, field(id), 3) : null),
    table: (id) => (field(id) ? table(view, follow(field(id))) : null),
    text(id) {
      const [count, start] = vector(id)
      return new TextDecoder().decode(new Uint8Array(view.buffer, view.byteOffset + start, count))
    },
    tables(id) {
      const [count, start] = vector(id)
      return collect(count, (i) => table(view, follow(start + 4 * i)))
    },
    // A list of structs that hold only 32-bit floats.
    rows(id, width) {
      const [count, start] = vector(id)
      return collect(count, (i) => floats(view, start + 4 * width * i, width))
    },
  }
}

const floats = (view, at, count) => collect(count, (i) => view.getFloat32(at + 4 * i, true))

// Not Array.from: a damaged count must stop at the end of the file and not fill the memory first.
function collect(count, read) {
  const out = []
  for (let i = 0; i < count; i++) out.push(read(i))
  return out
}

// What the viewer uses of a PlayTimeline table.
export function readTimeline(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  if (bytes.length < 8 || new TextDecoder().decode(bytes.subarray(4, 8)) !== 'BBTL')
    refuse('The .timeline file is not a recorded play.')
  const play = table(view, view.getUint32(0, true))
  const telemetry = play.table(10)
  const after = play.table(11)
  return {
    index: play.u32(2),
    duration: play.f32(3),
    summary: play.text(12),
    batter: play.u16(13),
    ball: (play.table(4)?.tables(0) ?? []).map((segment) => ({
      flight: segment.u8(0) === 1,
      knots: segment.rows(2, 7).map((k) => [k[0], k.slice(1, 4), k.slice(4)]),
      spin: segment.vec3(3),
    })),
    bat: (play.table(5)?.rows(2, 8) ?? []).map((s) => [s[0], s.slice(1, 4), s.slice(4)]),
    actors: play.tables(6).map((actor) => ({
      id: actor.u16(0),
      track: actor.rows(1, 8).map((k) => [k[0], k.slice(1, 4), k[7]]),
    })),
    markers: play.tables(7).map((m) => ({
      t: m.f32(0), kind: MARKERS[m.u8(1)], agent: m.u16(2), base: m.u8(3), p: m.vec3(4) ?? [0, 0, 0],
    })),
    signs: (play.table(8)?.tables(5) ?? [])
      .map((d) => ({ at: d.f32(1), runner: d.u16(0), option: d.u8(2), coach: d.u8(4) })),
    speed: telemetry?.f32(0) || null,
    distance: telemetry?.f32(14) || null,
    pitchType: telemetry?.u8(17) || null,
    call: CALLS[telemetry?.u8(22) ?? 0] ?? null,
    foulBunt: telemetry?.u8(22) === FOUL_BUNT,
    after: after && {
      inning: after.u8(0), top: after.u8(1) === 1, outs: after.u8(2), balls: after.u8(3), strikes: after.u8(4),
      bases: [5, 6, 7].map((id) => after.u16(id, NOBODY)).map((id) => (id === NOBODY ? null : id)),
      score: [11, 12].map((id) => after.table(id)?.u8(1) ?? 0),
    },
  }
}

// ---------------------------------------------------------------- the play

const apart = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1])

function placeAt(track, t) {
  const next = track.findIndex(([at]) => at > t)
  if (next < 0) return track.at(-1)[1]
  if (!next) return track[0][1]
  const [[t0, a], [t1, b]] = [track[next - 1], track[next]]
  return a.map((v, i) => v + ((b[i] - v) * (t - t0)) / (t1 - t0))
}

function joinBall(segments) {
  const ball = []
  for (const { knots } of segments) {
    // A steal takes over at the plate, before the free flight ends.
    while (ball.length && knots.length && ball.at(-1)[0] > knots[0][0]) ball.pop()
    ball.push(...knots)
  }
  return ball
}

// The spin of the pitch, and of a batted ball until it first touches something. The recording has
// no spin for a bounce or a throw.
function ballSpin(segments, touched) {
  const spin = []
  for (const { flight, knots, spin: w } of segments) {
    if (!flight || knots.length < 2 || !w?.some(Boolean)) continue
    const from = knots[0][0]
    const to = Math.min(knots.at(-1)[0], touched.find((t) => t > from) ?? Infinity)
    if (spin.length) spin.at(-1)[1] = Math.min(spin.at(-1)[1], from)
    if (from < to) spin.push([from, to, w])
  }
  return spin
}

// Who had the ball, from when to when, and which out he made with it. The recording names each out
// and its base, but not how: by the rules a man is forced when everyone behind him has to run.
function catches({ markers, actors, batter }, before, contact) {
  const of = (kind) => markers.filter((m) => m.kind === kind).sort((a, b) => a.t - b.t)
  const secured = of('Catch'), thrown = of('ThrowRelease'), outs = of('UmpireCall')
  const dives = of('Dive').filter((m) => m.agent & 128), up = of('DiveUp')
  const track = new Map(actors.map((a) => [a.id, a.track]))
  const inAir = contact != null && outs.some((m) => m.agent === batter && !m.base)
  const list = secured.map(({ t, agent }, i) => {
    const next = secured[i + 1]?.t ?? Infinity
    return {
      id: agent, at: t, base: null, touches: [], tags: [],
      diving: dives.some((d) => d.agent === agent && d.t <= t &&
        up.some((u) => u.agent === agent && u.t > d.t && t < u.t)),
      caughtInAir: i === 0 && (inAir || (contact == null && (agent & 127) === 2)),
      throwAt: thrown.find((m) => m.agent === agent && m.t >= t && m.t < next)?.t ?? null,
    }
  })
  // The moment within a man's hold on the ball when he is within `reach` of a spot that can move.
  const meets = (c, i, spot, reach, until) => {
    const last = Math.min(c.throwAt ?? Infinity, list[i + 1]?.at ?? Infinity, until)
    for (let t = c.at; t <= last; t += 1 / 60)
      if (apart(placeAt(track.get(c.id), t), spot(t)) <= reach) return t
    return null
  }
  const started = [batter, ...before.bases]
  const out = new Set()
  for (const { agent, base, t: called } of outs) {
    if (!base || !track.has(agent)) continue
    const from = started.indexOf(agent)
    const forced = contact != null && !inAir && from === base - 1 &&
      started.slice(0, from).every((id) => id != null && !out.has(id))
    // A man who left early on a caught ball is out when the ball beats him back to his base.
    const late = inAir && from === base
    out.add(agent)
    for (let i = list.length - 1; i >= 0; i--) {
      const c = list[i]
      if (c.at > called || !track.has(c.id)) continue
      const spot = forced || late ? () => BAGS[base] : (t) => placeAt(track.get(agent), t)
      const at = meets(c, i, spot, forced || late ? ON_BAG_M : TAG_REACH_M, called)
      if (at == null) continue
      if (!forced && !late) c.tags.push({ at, runner: agent })
      else if (at === c.at) c.base = base
      else c.touches.push({ at, base })
      break
    }
  }
  return list
}

// An ordinary pitch has no catch marker. The catcher has it when it gets to the depth of his mitt.
function received(ball, batter) {
  const knot = ball.find(([, p]) => p[1] <= -0.4)
  return knot ? [{ id: (batter & 256 ? 0 : 256) | 0x82, at: knot[0], caughtInAir: true, receive: true }] : []
}

const pairs = (markers, wanted) => markers
  .filter((m) => m.kind === 'Dive' && wanted(m))
  .map((dive) => ({ dive, up: markers.find((m) => m.kind === 'DiveUp' && m.agent === dive.agent && m.t > dive.t) }))
  .filter(({ up }) => up)

// One who gets the ball later, from the ground, has a dive here and a catch.
function missedDives({ markers }) {
  return pairs(markers, (m) => m.agent & 128)
    .filter(({ dive, up }) => !markers.some((m) => m.kind === 'Catch' && m.agent === dive.agent && Math.abs(m.t - dive.t) < 1e-3))
    .flatMap(({ dive, up }) => {
      const far = apart(dive.p, up.p)
      // With the ball within his arm's reach his body stays where it is.
      const glove = [0, 1].map((k) => up.p[k] + (far < 1e-6 ? 0 : ((up.p[k] - dive.p[k]) / far) * DIVE_REACH_M))
      return [{ id: dive.agent, at: dive.t, up: up.t, glove }]
    })
}

function divesBack({ markers }) {
  return pairs(markers, (m) => !(m.agent & 128)).map(({ dive, up }) => {
    const touch = markers.find((m) => m.kind === 'BaseTouch' && m.agent === dive.agent && m.t >= dive.t && m.t < up.t)
    return {
      runner: dive.agent, base: dive.base, leave: dive.t, end: touch?.t ?? Math.max(dive.t, up.t - DIVE_BACK_UP_S),
      up: up.t, touch: touch?.t ?? null, from: dive.p, to: up.p,
    }
  })
}

// The bases before the pitch: `bases` has a bit for each one. The man on it is the runner who
// stands nearest to it as the pitch is thrown.
function runnersOn(save, line) {
  const runners = line.actors.filter((a) => a.id < 512 && !(a.id & 128) && a.id !== line.batter)
    .map((a) => ({ id: a.id, at: placeAt(a.track, 0) }))
  const bits = whole(save.bases)
  return [1, 2, 3].map((base) => {
    if (bits != null && !(bits & (1 << (base - 1)))) return null
    const [near] = runners.filter((r) => apart(r.at, BAGS[base]) < 8)
      .sort((a, b) => apart(a.at, BAGS[base]) - apart(b.at, BAGS[base]))
    return near?.id ?? null
  })
}

function boardBefore(save, line) {
  const count = (save.count ?? '').match(/^(\d+)-(\d+)$/)
  const score = (save.score ?? '').match(/^away (\d+), home (\d+)$/)
  const [inning, outs] = [whole(save.inning), whole(save.outs)]
  if (!count || !score || !inning || outs == null || !['top', 'bottom'].includes(save.half))
    refuse('The save does not say what the board showed.')
  return {
    inning, top: save.half === 'top', balls: +count[1], strikes: +count[2], outs,
    bases: runnersOn(save, line), score: [+score[1], +score[2]],
  }
}

function makePlay(save, line, players, before) {
  const marker = (kind) => line.markers.find((m) => m.kind === kind)
  const contact = marker('Contact')?.t ?? null
  const ball = joinBall(line.ball)
  // The call in the recording is a first guess from where the ball came down. The ruling is in the words.
  // The third strike on a foul bunt has other words.
  const foul = line.foulBunt || /^(?:.*: )?Foul(?: bunt)?(?:, error\b.*)?$/.test(line.summary)
  const call = contact == null || line.call === 'FoulTip' ? line.call : foul ? 'Foul' : 'InPlay'
  if (!call) refuse('The recording does not say what the umpire called.')
  // The recording is made after the rules have set up the next half. Hold the third out on screen.
  const { inning, top } = before
  const after = line.after.top === top && line.after.inning === inning
    ? line.after : { ...line.after, inning, top, outs: 3 }
  const name = (agent) => players.get(agent)?.name ?? ''
  const swung = marker('SwingStart')?.t
  const missed = ball.find(([, p]) => p[1] <= 0.4)?.[0] ?? ball.at(-1)[0]
  const hasMarkers = line.markers.some((m) => m.kind === 'Catch')
  const had = hasMarkers ? catches(line, before, contact)
    : contact == null && call !== 'HitByPitch' ? received(ball, line.batter) : []
  const touched = line.markers.filter((m) => ['Bounce', 'WallHit', 'Catch'].includes(m.kind))
    .map((m) => m.t).sort((a, b) => a - b)
  const wave = marker('FirstBaseCall')
  const start = marker('DeliveryStart')
  const [back, short] = [divesBack(line), missedDives(line)]
  const first = line.signs.find((s) => [3, 4].includes(s.coach))
  const answer = first && line.signs.find((s) => !s.coach && s.option && s.runner === first.runner)
  return {
    index: line.index, summary: line.summary, batter: line.batter, speed: line.speed,
    duration: Math.max(line.duration, line.bat.at(-1)?.[0] ?? 0),
    deliveryStart: start?.t ?? null,
    // With men on he stops first. His step after the stop starts the pitch.
    deliveryCommit: (line.markers.find((m) => m.kind === 'FirstStep' && m.agent === start?.agent)
      ?? start)?.t ?? null,
    homeDecisions: line.signs.filter((s) => [1, 2].includes(s.coach) && [1, 2].includes(s.option))
      .map((s) => ({ at: s.at, runner: s.runner, go: s.coach === 2, runnerGo: s.option === 2 })),
    firstSign: first
      ? { at: first.at, runner: first.runner, go: first.coach === 4,
        choice: answer ? { at: answer.at, go: answer.option === 2 } : null }
      : null,
    ball, ballSpin: ballSpin(line.ball, touched), bat: line.bat, catches: had,
    actors: line.actors.map(({ id, track }) => {
      const player = players.get(id)
      return {
        id, fielding: !!(id & 128), track,
        throwingSide: player ? (player.throws === 1 ? -1 : 1) : null,
        ...(player ? { playerId: player.id, number: player.number, family: player.family } : {}),
      }
    }),
    ...(back.length ? { divesBack: back } : {}),
    ...(short.length ? { missedDives: short } : {}),
    ...(wave ? { firstBaseCall: { at: wave.t, id: wave.agent } } : {}),
    pitch: {
      before, after, call, hitBatter: call === 'HitByPitch', pitchType: line.pitchType, contact,
      batter: name(line.batter), pitcher: name((top ? 256 : 0) | 0x81),
      swing: swung == null ? null : [swung, contact ?? missed],
      // The moment he made up his mind is not in the file. This is when a taken pitch is judged.
      decision: swung ?? missed,
      ...(line.distance && /home run/i.test(line.summary) ? { projectedDistanceM: line.distance } : {}),
      // The line score and hits on the park's board, before the pitch and after the play.
      ...(save.board_before && save.board_after
        ? { boards: [readBoard(save.board_before), readBoard(save.board_after)] } : {}),
    },
  }
}

function aboutGame(save) {
  if (save.league != null)
    return `Season ${save.season}, day ${save.day} · ${save.away_abbr} @ ${save.home_abbr}`
  return `Seed ${save.seed}`
}

// The recording made from the two files. `spare` is a park to stand in for one that an old save does
// not have. Throws an Error with plain words when the play cannot be shown.
export function savedPlayRecording(tomlText, bytes, { spare } = {}) {
  const save = parseToml(tomlText)
  const number = whole(save.play)
  const league = save.league != null
  if (number == null || !(league ? save.away_abbr && save.home_abbr : save.seed))
    refuse('The .toml file does not say which play it is.')
  if (!save.timeline)
    refuse(`This old save is only a note. It has no recording, and only version ${save.commit ?? 'unknown'} of the game could show the play.`)
  if (!bytes) refuse(`The recording ${save.timeline} is missing. Choose both files of the play.`)
  if (md5Hex(bytes) !== save.timeline_md5?.toLowerCase())
    refuse('The .timeline file does not belong to this .toml file, or it is damaged.')
  let play, park
  const missing = []
  const players = readPlayers(save)
  try {
    const line = readTimeline(bytes)
    if (line.index !== number) refuse('The .timeline file is a recording of another play.')
    if (!(line.duration > 0 && line.duration <= MAX_DURATION_S)) refuse('The recording has an invalid length.')
    if (!line.after || !line.actors.length || line.actors.some((a) => !a.track.length) || !line.ball.some((s) => s.knots.length))
      refuse('The recording has no players or no ball.')
    const before = boardBefore(save, line)
    if (league && !(players.size && save.park)) refuse('The save has no players or no ballpark.')
    if (!players.size) missing.push('names')
    if (!save.park) missing.push('park')
    if (!save.park && !spare) refuse('The save has no ballpark.')
    park = save.park ? readPark(save.park) : spare
    play = makePlay(save, line, players, before)
  } catch (error) {
    if (error instanceof SaveError) throw error
    if (error instanceof RangeError) refuse('The .timeline file is damaged.')
    throw error
  }
  const kits = readKits(save)
  return {
    ...(league ? {
      day: whole(save.day), codes: [save.away_abbr, save.home_abbr],
      names: [save.away_name, save.home_name],
    } : { seed: save.seed }),
    ...(kits ? { kits } : {}),
    park, plays: [play],
    saved: {
      about: `${aboutGame(save)} · Play ${number}`, note: (save.comment ?? '').trim(),
      when: save.saved ?? '', commit: save.commit ?? '',
      ...(missing.length ? { warning: `This older save has no ${missing.join(' and no ')}, so it does not look exactly as it did.` } : {}),
    },
  }
}
