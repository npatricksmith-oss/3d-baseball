import * as T from 'three'
import { Vector3 as V } from 'three'
import { angle, clamp, ease, forward, joint, lerp, point } from './motion.js'
import { HIP_HALF, legTarget } from './legs.js'
import { profile } from './profiles.js'
import { gazeAt, neckTurn } from './crew-look.js'
import { geometry } from './shapes.js'
import { frontage } from './frontage.js'
import { safetyScreen } from './safety-screen.js'
import { furnishDugout } from './dugout-equipment.js'
import { pitchEnd } from './tracks.js'

// Dugout architecture, bench rosters (9 starters + 4 reserves + manager per side),
// and live play-following / reaction poses (player-visuals.md §12, #263).
export const BENCH_RESERVES = 4
export const PIT_DEEP = 3.2
export const STEP_RUN = 0.4
export const STEP_RISE = 0.3
export const PIT_STEPS = 3
export const PIT_FLOOR = -STEP_RISE * PIT_STEPS
export const BENCH_SEAT_Z = PIT_FLOOR + 0.45
export const ROOF_THICK = 0.12
// A full-height opening over the stairs. Keep the front corners of
// the roof at the exported foul boundary and the bench under cover.
export const STAIR_HEADROOM = STEP_RUN * PIT_STEPS + 0.52
export const gateHalfWidth = length => Math.min(4, length * 0.23)

const FT = 0.3048
const DEFAULT_CLEAR = 60 * FT
const DEFAULT_FROM = 20 * FT
const DEFAULT_TO = 80 * FT
const DEFAULT_ROOF = 4 * FT

const PLATE = new V(0, 0.3, 0.9)
// The slowest man on the bench reacts this much after the quickest (estimate).
const BENCH_SPREAD_S = 0.3

function defaultDugoutPanels() {
  const r2 = Math.SQRT2
  const at = (sign, s) => [sign * (s + DEFAULT_CLEAR) / r2, (s - DEFAULT_CLEAR) / r2]
  // Match foulWalls winding (clockwise from RF pole -> 1B -> home -> 3B -> LF pole).
  return [
    { from: at(1, DEFAULT_TO), to: at(1, DEFAULT_FROM), height: 0, roof: DEFAULT_ROOF },
    { from: at(-1, DEFAULT_FROM), to: at(-1, DEFAULT_TO), height: 0, roof: DEFAULT_ROOF },
  ]
}

// Extract the away (index 0, 3B side) and home (index 1, 1B side) dugout geometry
// from park.foulWalls, with Cedar Hollow defaults for legacy recordings.
export function dugoutSpecs(park) {
  const raw = park?.foulWalls?.filter((p) => p.height === 0 && p.roof > 0)
  const panels = raw?.length === 2 ? raw : defaultDugoutPanels()
  const specs = [null, null]

  for (const { from: f, to: t, roof } of panels) {
    const from = new V(f[0], f[1], 0)
    const to = new V(t[0], t[1], 0)
    const length = Math.hypot(t[0] - f[0], t[1] - f[1])
    if (!length) continue
    const along = new V((t[0] - f[0]) / length, (t[1] - f[1]) / length, 0)
    // foulWalls runs clockwise around the field, so outward into the dugout is (y-v, u-x).
    const out = new V((f[1] - t[1]) / length, (t[0] - f[0]) / length, 0)
    const face = out.clone().negate()
    const mid = from.clone().add(to).multiplyScalar(0.5)
    const team = mid.x >= 0 ? 1 : 0
    const side = team ? 1 : -1
    const fromNearPlate = from.lengthSq() < to.lengthSq()
    const plateOrigin = (fromNearPlate ? from : to).clone()
    const awayAlong = fromNearPlate ? along.clone() : along.clone().negate()
    const door = mid.clone().addScaledVector(out, 1.5)
    const threshold = mid.clone().addScaledVector(face, 0.55)
    const pitCorners = [
      [from.x, from.y],
      [to.x, to.y],
      [to.x + out.x * PIT_DEEP, to.y + out.y * PIT_DEEP],
      [from.x + out.x * PIT_DEEP, from.y + out.y * PIT_DEEP],
    ]
    specs[team] = {
      team,
      side,
      from,
      to,
      length,
      roof: roof ?? DEFAULT_ROOF,
      along,
      out,
      face,
      faceHeading: angle(face),
      mid,
      fromNearPlate,
      plateOrigin,
      awayAlong,
      door,
      threshold,
      floorZ: PIT_FLOOR,
      seatZ: BENCH_SEAT_Z,
      pitCorners,
    }
  }
  return specs
}

// On-deck circle: 37 ft from home toward each dugout, two-thirds of the way to the wall
// (matches BbPark.cpp). Team 0 = away (3B side), team 1 = home (1B side).
export function onDeckCircle(team, park) {
  const specs = dugoutSpecs(park)
  const d = specs[team]
  const clear = d
    ? (Math.abs(d.plateOrigin.x) - d.plateOrigin.y) / Math.SQRT2
    : 50 * FT
  const c = clear * 0.66
  const radius = 37 * FT
  const s = Math.sqrt(Math.max(0, radius * radius - c * c))
  const side = team ? 1 : -1
  return new V((side * (s + c)) / Math.SQRT2, (s - c) / Math.SQRT2, 0)
}

// Stepped dugout elevation for a player walking in or out of either dugout pit.
export function dugoutFloorZ(pos, specs) {
  for (const d of specs) {
    if (!d) continue
    const dx = pos.x - d.plateOrigin.x
    const dy = pos.y - d.plateOrigin.y
    const along = dx * d.awayAlong.x + dy * d.awayAlong.y
    const out = dx * d.out.x + dy * d.out.y
    if (along >= -0.1 && along <= d.length + 0.1 && out > 0 && out <= PIT_DEEP + 0.1) {
      const steps = clamp(out / (STEP_RUN * PIT_STEPS), 0, 1)
      return PIT_FLOOR * steps
    }
  }
  return 0
}

// Build sunken concrete dugouts, steps, rear/end walls, wooden benches, roof posts and
// protective rails. The roof opening matches foulGeometry() in field.js.
export function buildDugouts(parent, park) {
  const group = new T.Group()
  group.name = 'dugouts'
  const specs = dugoutSpecs(park)

  const structure = new T.MeshStandardMaterial({ vertexColors: true, roughness: .79 })
  const benchMat = new T.MeshStandardMaterial({ color: '#764e2c', roughness: .72 })
  const { trim, pad, handrail, guard, bays } = frontage(park)
  const paint = park?.wallColor ?? '#163d43'
  const steel = '#374348'
  const concrete = '#9a9286'
  const pitWall = .22

  for (const d of specs) {
    if (!d) continue
    const dugout = new T.Group()
    dugout.name = d.team ? 'dugout-home' : 'dugout-away'
    dugout.position.copy(d.from)
    const basis = new T.Matrix4().makeBasis(d.along, d.out, new V(0, 0, 1))
    dugout.quaternion.setFromRotationMatrix(basis)

    const length = d.length, back = PIT_DEEP + pitWall
    const left = length / 2 - gateHalfWidth(length)
    const right = length - left
    const top = d.roof, soffit = top - ROOF_THICK
    const benchStart = 1.4, benchEnd = length - .55
    const mapPlate = x => d.fromNearPlate ? x : length - x
    const screens = []
    const shell = geometry(({ add, bar }) => {
      function box(color, a, b, y, end, z, high) {
        add(new T.BoxGeometry(Math.abs(b - a), end - y, high - z)
          .translate((a + b) / 2, (y + end) / 2, (z + high) / 2), color)
      }
      // The stair treads share their exact elevations with change-steps.js.
      // Contrasting nosings and two side returns lead into a clear landing.
      box('#393835', -pitWall, length + pitWall, 0, back, PIT_FLOOR - .16, PIT_FLOOR)
      for (let k = 1; k < PIT_STEPS; k++) {
        const level = -STEP_RISE * k, y = STEP_RUN * (k - 1)
        box(concrete, 0, length, y, y + STEP_RUN, PIT_FLOOR, level)
        box('#d1c4a8', left, right, y + STEP_RUN - .055, y + STEP_RUN, level, level + .003)
      }
      box(concrete, -pitWall, length + pitWall, -pitWall, 0, PIT_FLOOR, .015)
      box('#515353', left, right, -.19, -.04, .015, .016)
      box(paint, -pitWall, 0, 0, back, PIT_FLOOR, soffit)
      box(paint, length, length + pitWall, 0, back, PIT_FLOOR, soffit)
      box('#303b40', 0, length, PIT_DEEP, back, PIT_FLOOR, soffit)

      // One header over the entire bench with two forward wings. Follow
      // the exact U in foulGeometry, including its unroofed stair landing.
      function fascia(a, b, y) {
        box(paint, a, b, y + .002, back, soffit, top - .004)
        box(trim, a, b, y, y + .03, top - .042, top - .009)
        box(steel, a, b, y, y + .08, soffit - .018, soffit)
      }
      fascia(-pitWall, left, 0)
      fascia(left, right, STAIR_HEADROOM)
      fascia(right, length + pitWall, 0)
      // No exposed gap between the exported skin and the spectator deck.
      box(paint, 0, length, PIT_DEEP, back, top - .004, top)
      for (const x of [left, right]) {
        const sign = x === left ? -1 : 1
        box(trim, x, x - sign * .012, 0, STAIR_HEADROOM, top - .042, top - .009)
        // Stagger the plate-end column between the third and fourth
        // seats. The broad opening also clears both side-change routes.
        const jamb = x + sign * (mapPlate(x) < length / 2 ? .65 : .115)
        box(steel, jamb - .049, jamb + .049, .076, .174, -STEP_RISE, soffit)
        box(pad, jamb - .085, jamb + .085, 1.78, 1.94, PIT_FLOOR, soffit)
        bar(handrail, [jamb, .1, .37], [jamb, 1.18, -.07], .04)
        bar(handrail, [jamb, 1.18, -.07], [jamb, 1.18, PIT_FLOOR], .032)
        bar(handrail, [jamb, .1, .37], [jamb, .1, -STEP_RISE], .032)
      }

      // Guards sit entirely inside the dead-ball area. Keep the head
      // and shoulders of a seated player visible over the top cushion.
      for (const [a, b] of [[.04, left - .04], [right + .04, length - .04]]) {
        const width = (b - a) / bays
        const h = guard === 'open' ? .24 : .37
        for (let i = 0; i <= bays; i++) {
          const x = a + i * width
          if (x < .1 || x > length - .1) box(steel, x - .049, x + .049, .076, .174, -STEP_RISE, soffit)
          if (guard === 'open' && i > 0 && i < bays) continue
          box(pad, x - .064, x + .064, .016, .18, -STEP_RISE, h)
        }
        if (guard === 'open') continue
        box(pad, a - .04, b + .04, .003, .192, h - .12, h)
        box(trim, a, b, .024, .17, h, h + .006)
        if (guard === 'sill') box(pad, a, b, .012, .161, -.06, .08)
        if (guard === 'pipe') bar(pad, [a, .11, .145], [b, .11, .145], .038)
        screens.push([new V(a, .087, 0), new V(b, .087, 0), h - .1])
      }

      box('#80542e', mapPlate(benchStart), mapPlate(benchEnd), PIT_DEEP - .08, PIT_DEEP - .01,
        BENCH_SEAT_Z + .24, BENCH_SEAT_Z + .44)
      const count = Math.max(1, Math.round((benchEnd - benchStart) / 2.4))
      for (let k = 0; k <= count; k++) {
        const x = mapPlate(lerp(benchStart + .25, benchEnd - .25, k / count))
        box(steel, x - .04, x + .04, PIT_DEEP - .49, PIT_DEEP - .13, PIT_FLOOR, BENCH_SEAT_Z - .06)
      }
    })
    const frame = new T.Mesh(shell, structure)
    frame.name = 'dugout-structure'
    frame.receiveShadow = true
    dugout.add(frame)
    safetyScreen(dugout, 'rail-infill', screens)

    const plank = new T.Mesh(new T.BoxGeometry(benchEnd - benchStart, .46, .06), benchMat)
    plank.position.set(mapPlate((benchStart + benchEnd) / 2), PIT_DEEP - .31, BENCH_SEAT_Z - .03)
    plank.name = 'bench-plank'
    plank.receiveShadow = true
    dugout.add(plank)

    const interior = new T.Group()
    interior.name = 'dugout-interior'
    interior.position.set(mapPlate(0), PIT_DEEP, PIT_FLOOR)
    interior.scale.x = d.fromNearPlate ? 1 : -1
    furnishDugout(interior, d.length, benchStart, benchEnd, new T.Color(paint))
    dugout.add(interior)
    group.add(dugout)
  }

  if (parent) parent.add(group)
  return group
}

function mergePlayerRecord(target, actor) {
  if (actor.number != null) target.number = actor.number
  if (actor.family) target.family = actor.family
  if (actor.throwingSide != null) target.throwingSide = actor.throwingSide
  if (actor.country != null) target.country = actor.country
  if (actor.physique && typeof actor.physique === 'object') {
    target.physique = { ...(target.physique ?? {}), ...actor.physique }
  }
}

// Build persistent bench rosters (9 lineup slots + 4 reserves + 1 manager per club)
// from the recording's plays. Tracks playerId traits (number, surname, throwing hand, country, physique)
// across batting and fielding appearances, updates lineup slots per play after
// substitutions/pitching changes, and assigns reserves/managers unused numbers.
export function dugoutRoster(plays = []) {
  const byPlayerByTeam = [new Map(), new Map()]
  const initialSlotsByTeam = [new Map(), new Map()]
  const currentSlotsByTeam = [new Map(), new Map()]
  const currentPitcherByTeam = [null, null]
  const usedNumbersByTeam = [new Set(), new Set()]
  const lineupsByPlay = new WeakMap()

  const entryFor = (team, order, actor) => {
    const entry = {
      id: (team << 8) | order,
      fielding: false,
      bench: true,
      reserve: false,
      team,
      order,
      playerId: actor.playerId,
      number: actor.number,
      family: actor.family,
      throwingSide: actor.throwingSide,
      country: actor.country,
      physique: actor.physique ? { ...actor.physique } : undefined,
    }
    if (actor.playerId != null) {
      const merged = byPlayerByTeam[team].get(actor.playerId)
      if (merged) {
        if (merged.number != null) entry.number = merged.number
        if (merged.family) entry.family = merged.family
        if (merged.throwingSide != null) entry.throwingSide = merged.throwingSide
        if (merged.country != null) entry.country = merged.country
        if (merged.physique) entry.physique = { ...merged.physique }
      }
    }
    return entry
  }

  // First pass: merge full player traits and non-colliding jersey numbers across every play.
  for (const play of plays) {
    for (const actor of play?.actors ?? []) {
      const team = (actor.id >> 8) & 1
      if (team !== 0 && team !== 1) continue
      if (actor.playerId != null) {
        let merged = byPlayerByTeam[team].get(actor.playerId)
        if (!merged) {
          merged = { playerId: actor.playerId }
          byPlayerByTeam[team].set(actor.playerId, merged)
        }
        mergePlayerRecord(merged, actor)
      }
      const num = actor.number ?? profile(actor).number
      if (num != null) usedNumbersByTeam[team].add(num)
    }
  }

  // Second pass: record starting lineup slots and per-play substitution snapshots.
  const snapshots = []
  for (const play of plays) {
    for (const actor of play?.actors ?? []) {
      const team = (actor.id >> 8) & 1
      if (team !== 0 && team !== 1) continue
      const slot = actor.id & 127
      if (!actor.fielding && slot >= 1 && slot <= 9) {
        const entry = entryFor(team, slot, actor)
        if (!initialSlotsByTeam[team].has(slot)) initialSlotsByTeam[team].set(slot, entry)
        currentSlotsByTeam[team].set(slot, entry)
      } else if (actor.fielding && slot === 1 && actor.playerId != null) {
        const prevPitcher = currentPitcherByTeam[team]
        if (prevPitcher != null && prevPitcher !== actor.playerId) {
          // In a non-DH game, replace the outgoing pitcher's batting slot immediately.
          for (const [order, existing] of currentSlotsByTeam[team].entries()) {
            if (existing.playerId === prevPitcher) {
              currentSlotsByTeam[team].set(order, entryFor(team, order, actor))
            }
          }
        }
        currentPitcherByTeam[team] = actor.playerId
      }
    }
    if (play && typeof play === 'object') {
      const pair = [0, 1].map((team) =>
        new Map([...currentSlotsByTeam[team].entries()].map(([order, e]) => [order, { ...e }])),
      )
      snapshots.push([play, pair])
    }
  }

  const buildLineup = (team, slots) => {
    const lineup = []
    for (let order = 1; order <= 9; order++) {
      const entry = slots.get(order) ?? {
        id: (team << 8) | order,
        fielding: false,
        bench: true,
        reserve: false,
        team,
        order,
      }
      const num = entry.number ?? profile(entry).number
      if (num != null) usedNumbersByTeam[team].add(num)
      lineup.push({ ...entry, benchIndex: order - 1 })
    }
    return lineup
  }

  const teams = [0, 1].map((team) => {
    const lineup = buildLineup(team, initialSlotsByTeam[team])
    let spare = 30
    const usedNumbers = usedNumbersByTeam[team]
    const nextNumber = () => {
      while (usedNumbers.has(++spare)) {}
      usedNumbers.add(spare)
      return spare
    }

    const reserves = []
    for (let k = 0; k < BENCH_RESERVES; k++) {
      reserves.push({
        id: (team << 8) | (80 + k),
        fielding: false,
        bench: true,
        reserve: true,
        team,
        benchIndex: 9 + k,
        number: nextNumber(),
      })
    }

    const manager = {
      id: (team << 8) | 90,
      fielding: false,
      manager: true,
      team,
      number: nextNumber(),
    }

    return { lineup, reserves, manager }
  })

  for (const [play, pair] of snapshots) {
    lineupsByPlay.set(
      play,
      [0, 1].map((team) =>
        buildLineup(
          team,
          new Map(
            Array.from({ length: 9 }, (_, i) => {
              const order = i + 1
              return [order, pair[team].get(order) ?? initialSlotsByTeam[team].get(order)]
            }).filter(([, e]) => e != null),
          ),
        ),
      ),
    )
  }

  return { teams, lineupsByPlay }
}

// Compute the seated and standing dugout crew currently visible for `play`.
// Never duplicates a player who is currently on the field or walking in/out.
export function activeBenchCrew(roster, play, park, options = null) {
  if (!roster || !play) return []
  const specs = dugoutSpecs(park)
  const actors = play.actors ?? []
  const fieldingActor = actors.find((a) => a.fielding)
  const fieldingTeam = fieldingActor ? (fieldingActor.id >> 8) & 1 : null

  const onFieldIds = new Set(options?.onFieldIds ?? actors.map((a) => a.id))
  const onFieldPlayerIds = new Set(
    options?.onFieldPlayerIds ?? actors.filter((a) => a.playerId != null).map((a) => a.playerId),
  )
  const teamFieldingOverride = options?.fieldingTeams ?? null

  const visible = []
  for (let team = 0; team < 2; team++) {
    const dugout = specs[team]
    if (!dugout) continue
    const { reserves, manager } = roster.teams[team]
    const lineup = roster.lineupsByPlay?.get(play.source ?? play)?.[team] ?? roster.teams[team].lineup
    const totalSeats = lineup.length + reserves.length
    const seatStart = 1.85
    const seatEnd = dugout.length - 0.75
    const room = Math.max(1, seatEnd - seatStart)
    const gap = Math.min(0.88, room / Math.max(1, totalSeats))

    const teamIsFielding = teamFieldingOverride ? teamFieldingOverride.has(team) : team === fieldingTeam

    for (const member of [...lineup, ...reserves]) {
      if (member.playerId != null && onFieldPlayerIds.has(member.playerId)) continue
      if (!member.reserve) {
        if (member.playerId != null) {
          if (onFieldIds.has(member.id)) continue
        } else if (teamIsFielding || onFieldIds.has(member.id)) {
          continue
        }
      }
      const dist = seatStart + gap * (member.benchIndex + 0.5)
      const spot = dugout.plateOrigin
        .clone()
        .addScaledVector(dugout.awayAlong, dist)
        .addScaledVector(dugout.out, PIT_DEEP - 0.48)
      const hashId = member.playerId ?? (member.id * 2654435761) >>> 16
      const variant = Math.abs(hashId) % 3
      visible.push({
        ...member,
        dugout,
        spot,
        faceHeading: dugout.faceHeading,
        floorZ: dugout.floorZ,
        seatZ: dugout.seatZ,
        variant,
      })
    }

    // Manager stands at the plate-near end of the dugout, well inside the pit under the roof.
    const mgrSpot = dugout.plateOrigin
      .clone()
      .addScaledVector(dugout.awayAlong, 0.9)
      .addScaledVector(dugout.out, 1.45)
    visible.push({
      ...manager,
      dugout,
      spot: mgrSpot,
      faceHeading: dugout.faceHeading,
      floorZ: dugout.floorZ,
      seatZ: dugout.seatZ,
      variant: 0,
    })
  }
  return visible
}

function contactTime(play) {
  if (play?.pitch?.contact != null) return play.pitch.contact
  const ball = play?.ball ?? []
  for (let i = 1; i < ball.length; i++) {
    if (ball[i][0] === ball[i - 1][0]) return ball[i][0]
  }
  return null
}

function earliestHomeCrossing(play, minTime = 0) {
  let earliest = Infinity
  for (const actor of play?.actors ?? []) {
    if (actor.fielding || !actor.track || actor.track.length < 2) continue
    let rounded = false
    for (const [at, xyz] of actor.track) {
      if (xyz[1] > 16) rounded = true
      if (rounded && at >= minTime && Math.hypot(xyz[0], xyz[1]) < 0.85) {
        earliest = Math.min(earliest, at)
        break
      }
    }
  }
  return Number.isFinite(earliest) ? earliest : null
}

// The moment that decides the play, and whether it favors this team:
// { at, kind: 'celebrate' | 'cheer' | 'deflate' }, or null.
export function turningPoint(play, team, events = [], signals = []) {
  const ballTrack = play?.ball ?? []
  const pitch = play?.pitch
  const summary = play?.summary ?? ''
  const contact = contactTime(play)
  const battingTeam = play?.batter != null ? (play.batter >> 8) & 1 : 0
  const isBatting = team === battingTeam
  const before = pitch?.before
  const after = pitch?.after
  const runsScored = before && after ? Math.max(0, after.score[battingTeam] - before.score[battingTeam]) : 0
  const outsAdded =
    before && after
      ? before.outs === 2 && after.outs === 0
        ? 1
        : Math.max(0, after.outs - before.outs)
      : /\bout\b/i.test(summary)
        ? 1
        : 0
  const inningEnded = Boolean(after?.outs === 3 || pitch?.lineScore)
  const isHomeRun =
    contact != null &&
    (/\bhome run\b/i.test(summary) ||
      (!events.length &&
        ballTrack.some(([at, p]) => at > contact && Math.hypot(p[0], p[1]) > 96)))
  const isFoul = pitch ? pitch.call === 'Foul' : /\bfoul\b/i.test(summary) && !/\bout\b/i.test(summary)
  const isHit =
    contact != null &&
    !isFoul &&
    !events[0]?.caughtInAir &&
    (/\b(?:single|double|triple|home run)\b/i.test(summary) ||
      (pitch?.call === 'InPlay' && outsAdded === 0))

  let moment = null

  if (isHomeRun) {
    const wallAt =
      ballTrack.find(([at, p]) => at > contact && Math.hypot(p[0], p[1]) > 78)?.[0] ??
      Math.min(contact + 1.5, play.duration ?? contact + 1.5)
    moment = { at: wallAt, kind: isBatting ? 'celebrate' : 'deflate' }
  } else if (runsScored > 0) {
    const scoreAt = earliestHomeCrossing(play, contact ?? 0) ?? Math.min((contact ?? 0) + 2.2, play.duration ?? 2.2)
    moment = { at: scoreAt, kind: isBatting ? 'celebrate' : 'deflate' }
  } else if (outsAdded > 0) {
    const outSig = signals.find((s) => s.kind === 'out' || (s.kind === 'strike' && s.strikeThree))
    const diveEv = events.find((e) => e.diving)
    const catchEv = events.find((e) => !e.receive && e.caughtInAir)
    const outAt = outSig?.at ?? diveEv?.at ?? catchEv?.at ?? events.at(-1)?.at ?? (play.duration ?? 1) * 0.75
    const bigDefense = Boolean(inningEnded || diveEv || outsAdded >= 2)
    moment = {
      at: outAt,
      kind: isBatting ? 'deflate' : bigDefense ? 'celebrate' : 'cheer',
    }
  } else if (isHit) {
    const hitAt =
      events[0]?.at != null
        ? Math.min(events[0].at + 0.15, (play.duration ?? 2))
        : Math.min(contact + 1.1, play.duration ?? contact + 1.1)
    moment = { at: hitAt, kind: isBatting ? 'cheer' : 'deflate' }
  } else if (pitch?.call === 'Ball' && before?.balls === 3) {
    const callAt = pitchEnd(play, events) ?? 0.48
    moment = { at: callAt + 0.1, kind: isBatting ? 'cheer' : 'deflate' }
  } else if (pitch?.hitBatter || pitch?.call === 'HitByPitch') {
    const callAt = ballTrack.at(-1)?.[0] ?? 0.45
    moment = { at: callAt + 0.08, kind: isBatting ? 'cheer' : 'deflate' }
  }

  return moment && { ...moment, isHit, runs: runsScored }
}

// Compute seek-safe reaction weights for a team's dugout at replay time `t`.
// Reactions trigger strictly at or after the moment the play unfolds on screen.
export function benchReaction(play, team, t, events = [], signals = []) {
  const contact = contactTime(play)
  const isFoul = play?.pitch ? play.pitch.call === 'Foul' : /\bfoul\b/i.test(play?.summary ?? '')
  const moment = turningPoint(play, team, events, signals)

  let celebrate = 0
  let cheer = 0
  let deflate = 0
  let reactElapsed = 0

  if (moment && t >= moment.at) {
    reactElapsed = t - moment.at
    const env = ease(reactElapsed, 0, 0.4) * (1 - 0.25 * ease(reactElapsed, 3.2, 5.5))
    if (moment.kind === 'celebrate') celebrate = env
    else if (moment.kind === 'cheer') cheer = env
    else if (moment.kind === 'deflate') deflate = moment.isHit && !moment.runs ? env * 0.45 : env
  }

  // Anticipation: both benches lean forward intently while a batted ball is in play.
  const settled = Math.max(celebrate, cheer, deflate)
  const inPlayWindow =
    contact != null && !isFoul
      ? ease(t, contact + 0.12, contact + 0.42) * (1 - ease(t, (play.duration ?? 10) + 0.3, (play.duration ?? 10) + 0.8))
      : 0
  const pitchFocus = !play?.pitch || play.pitch.call !== 'Pickoff'
    ? 0.35 * ease(t, -0.45, -0.05) * (1 - ease(t, (contact ?? 0.55) + 0.25, (contact ?? 0.55) + 0.6))
    : 0
  const anticipate = clamp(Math.max(inPlayWindow, pitchFocus) * (1 - settled * 0.85), 0, 1)

  const phase =
    celebrate > 0.2
      ? 'celebrate'
      : cheer > 0.2
        ? 'cheer'
        : deflate > 0.2
          ? 'deflate'
          : anticipate > 0.2
            ? 'anticipate'
            : 'watch'

  return { anticipate, cheer, celebrate, deflate, reactElapsed, phase }
}

// Shift all 3D points of a solved pose vertically by `dz` so legTarget/solveLeg
// always solve against z = 0 ground and never clamp sunken dugout ankles.
function shiftPoseZ(pose, dz) {
  if (!dz) return pose
  pose.pelvis.z += dz
  pose.neck.z += dz
  for (const leg of pose.legs) {
    leg.hip.z += dz
    leg.knee.z += dz
    leg.ankle.z += dz
    if (leg.print) leg.print.z += dz
  }
  for (const arm of pose.arms) {
    arm.shoulder.z += dz
    arm.elbow.z += dz
    arm.hand.z += dz
  }
  return pose
}

// Turn the head to the ball, at most 57 deg from the way he sits or stands.
function watch(play, t, facing, spot, eyeZ) {
  const { heading, point: ball } = gazeAt(play, t, spot, PLATE)
  const head = neckTurn(facing, heading, 1)
  const dist = Math.max(1.5, Math.hypot(ball.x - spot.x, ball.y - spot.y))
  const look = clamp(Math.atan2(ball.z - eyeZ, dist), -0.34, 0.42)
  return { head, chest: lerp(facing, head, 0.25), look }
}

// Compute full anatomical pose for a dugout bench player or standing manager.
export function dugoutPose(play, actor, t, events = [], signals = []) {
  const { stature, build } = profile(actor)
  const spot = actor.spot ?? new V()
  const floorZ = actor.floorZ ?? PIT_FLOOR
  const seatH = (actor.seatZ ?? BENCH_SEAT_Z) - floorZ // 0.45 m above dugout floor
  const face = actor.faceHeading ?? 0
  const roofCapZ = (actor.dugout?.roof ?? DEFAULT_ROOF) - ROOF_THICK - floorZ - 0.14
  // Each man is a little quicker or slower than the next, and claps in his own time.
  const seed = ((actor.playerId ?? actor.id) * 1.6180339) % 1
  const reaction = benchReaction(play, actor.team ?? ((actor.id >> 8) & 1), t - BENCH_SPREAD_S * seed, events, signals)
  const { anticipate, cheer, celebrate, deflate, reactElapsed } = reaction
  // From clapping to a raised fist as a cheer grows into a celebration.
  const fist = ease(celebrate, 0.3, 0.9)
  const clapCycle = Math.sin(reactElapsed * 13.5 + seed * Math.PI * 2)

  const localOrigin = new V(spot.x, spot.y, 0)

  if (actor.manager) {
    // Manager stands at the plate-near end of the dugout facing the field.
    const hips = face
    const eyeWorldZ = floorZ + 1.56 * stature
    const { head, chest, look } = watch(play, t, hips, spot, eyeWorldZ)
    const lookPitch = look - 0.16 * deflate
    const lean = 0.08 + 0.18 * anticipate + 0.06 * cheer + 0.08 * celebrate + 0.05 * deflate
    const pelvisZ = (0.905 - 0.025 * anticipate - 0.015 * deflate) * stature
    const pelvis = point(localOrigin, hips, 0, 0.03 * anticipate, pelvisZ)
    const neck = point(pelvis, chest, 0, 0.05 + 0.11 * lean, (0.495 - 0.02 * deflate) * stature)

    const legs = [-1, 1].map((side) =>
      legTarget(
        point(pelvis, hips, side * HIP_HALF * build, 0, 0),
        point(localOrigin, hips, side * 0.21, side * 0.04, 0.092),
        hips + side * 0.2,
        0,
        hips,
        0.443 * stature,
        side * 0.12,
      ),
    )

    const clap = Math.max(cheer, celebrate)
    const arms = [-1, 1].map((side) => {
      const shoulder = point(neck, chest, side * 0.214 * build, 0, -0.047)
      const aim = (x, y, z) => point(shoulder, chest, side * x, y, z)
      // Base: hands on hips / resting on belt.
      const baseHand = aim(0.06, 0.09, -0.44 * stature)
      const basePole = point(new V(), chest, side * 0.9, -0.35, -0.45)

      // Anticipating: leaning slightly forward, hands clasped in front.
      const alertHand = aim(-0.08, 0.24, -0.38 * stature)

      // Cheering / celebrating: clapping in front of chest (right fist slightly raised on celebrate).
      const clapSpread = 0.02 + 0.085 * (0.5 + 0.5 * clapCycle)
      const raised = side > 0 ? fist : 0
      const clapHand = aim(-0.18 + clapSpread, 0.3, -0.22 * stature)
        .lerp(aim(0.14, 0.28, Math.min(0.16, roofCapZ - shoulder.z)), raised)

      const hand = baseHand
        .clone()
        .lerp(alertHand, anticipate)
        .lerp(clapHand, clap)
      hand.z = Math.min(hand.z, roofCapZ)

      const pole = basePole
        .clone()
        .lerp(point(new V(), chest, side * 0.75, -0.25, -0.6), Math.max(anticipate, clap))
      const elbow = joint(shoulder, hand, pole.normalize(), 0.33 * stature)
      return {
        shoulder,
        hand,
        elbow,
        open: lerp(0.32, lerp(0.72, 0.05, raised), clap),
        roll: 0,
      }
    })

    return shiftPoseZ(
      {
        mirror: 1,
        hips,
        hipPitch: lean,
        chest,
        head,
        look: lookPitch,
        pelvis,
        neck,
        arms,
        legs,
        reaction: reaction.phase,
      },
      floorZ,
    )
  }

  // Seated dugout bench player (3 sitting styles, rising/clapping on big plays).
  const variant = actor.variant ?? 0
  const hips = face
  // On a big celebration (HR, run scored, diving 3rd out), bench players rise to their feet.
  const standUp = clamp(celebrate * 0.92, 0, 1)
  const seatPelvisZ = seatH + 0.095 * stature
  const standPelvisZ = 0.895 * stature
  const pelvisZ = lerp(seatPelvisZ, standPelvisZ, standUp)

  const baseFwd = variant === 0 ? 0.04 : variant === 2 ? -0.05 : 0.0
  const pelvisFwd = lerp(baseFwd + 0.05 * anticipate + 0.04 * cheer, 0.34, standUp)
  const pelvis = point(localOrigin, hips, 0, pelvisFwd, pelvisZ)

  const basePitch = variant === 0 ? 0.34 : variant === 2 ? -0.14 : 0.08
  const hipPitch = lerp(
    basePitch + 0.16 * anticipate + 0.08 * cheer - 0.1 * deflate,
    0.14,
    standUp,
  )
  const eyeWorldZ = floorZ + pelvisZ + 0.66 * stature
  const { head, chest, look } = watch(play, t, hips, spot, eyeWorldZ)
  const lookPitch = look - 0.14 * deflate

  const torsoFwd = 0.04 + 0.36 * hipPitch
  const torsoH = (0.495 - 0.055 * Math.abs(hipPitch)) * stature
  const neck = point(pelvis, chest, 0, torsoFwd, torsoH)

  // Feet stay planted on the dugout floor in front of the bench.
  const footFwd = variant === 2 ? 0.42 : 0.35
  const legs = [-1, 1].map((side) => {
    const hip = point(pelvis, hips, side * HIP_HALF * build, 0, 0)
    const footSide = side * lerp(0.16, 0.19, standUp)
    return legTarget(
      hip,
      point(localOrigin, hips, footSide, footFwd, 0.092),
      hips + side * 0.14,
      0,
      hips,
      0.443 * stature,
      side * 0.12,
    )
  })

  const clap = Math.max(cheer, celebrate)
  const arms = [-1, 1].map((side) => {
    const shoulder = point(neck, chest, side * 0.214 * build, 0, -0.047)
    const aim = (x, y, z) => point(shoulder, chest, side * x, y, z)
    const knee = legs[side < 0 ? 0 : 1].knee

    let baseHand
    let basePole
    if (variant === 0) {
      // Leaning forward, forearms resting on thighs near knees.
      baseHand = knee.clone().addScaledVector(forward(hips), 0.06).add(new V(0, 0, 0.07))
      basePole = point(new V(), chest, side * 0.9, -0.2, -0.35)
    } else if (variant === 1) {
      // Sitting upright, hands on thighs.
      baseHand = knee.clone().addScaledVector(forward(hips), -0.1).add(new V(0, 0, 0.06))
      basePole = point(new V(), chest, side * 0.85, -0.35, -0.5)
    } else {
      // Leaning back, arms folded across torso.
      baseHand = aim(-0.24, 0.18, -0.24 * stature + (side > 0 ? 0.03 : -0.02))
      basePole = point(new V(), chest, side * 0.75, 0.1, -0.65)
    }

    // Anticipating: leaning forward, hands braced on knees.
    const alertHand = knee.clone().addScaledVector(forward(hips), 0.04).add(new V(0, 0, 0.06))

    // Cheering / celebrating: clapping or fist-pumping (clamped below dugout roof).
    const clapSpread = 0.02 + 0.08 * (0.5 + 0.5 * clapCycle)
    const raised = variant === 0 || side > 0 ? fist : 0
    const clapHand = aim(-0.18 + clapSpread, 0.28, -0.2 * stature)
      .lerp(aim(0.12, 0.25, Math.min(0.14 + 0.08 * clapCycle, roofCapZ - shoulder.z)), raised)

    const hand = baseHand
      .clone()
      .lerp(alertHand, anticipate)
      .lerp(clapHand, clap)
    hand.z = Math.min(hand.z, roofCapZ)

    const pole = basePole
      .clone()
      .lerp(point(new V(), chest, side * 0.8, -0.3, -0.55), Math.max(anticipate, clap))
    const elbow = joint(shoulder, hand, pole.normalize(), 0.33 * stature)
    return {
      shoulder,
      hand,
      elbow,
      open: lerp(0.35, lerp(0.78, 0.05, side > 0 ? fist : 0), clap),
      roll: 0,
    }
  })

  return shiftPoseZ(
    {
      mirror: 1,
      hips,
      hipPitch,
      chest,
      head,
      look: lookPitch,
      pelvis,
      neck,
      arms,
      legs,
      reaction: reaction.phase,
    },
    floorZ,
  )
}
