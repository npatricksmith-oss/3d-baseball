import * as T from 'three'
import { Vector3 as V } from 'three'
import { angle, clamp, ease, forward, joint, lerp, point } from './motion.js'
import { HIP_HALF, legTarget } from './legs.js'
import { profile } from './profiles.js'
import { gazeAt, neckTurn } from './crew-look.js'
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
// (matches BbPark.cpp), capped at 33 ft off the foul line so wide foul-ground parks and
// legacy defaults keep the circle ~11.5 ft behind plate (OBR Appendix 2) rather than
// clamping s to 0 and drifting 28-30 ft back. Team 0 = away (3B side), team 1 = home (1B side).
export function onDeckCircle(team, park) {
  const specs = dugoutSpecs(park)
  const d = specs[team]
  const clear = d
    ? (Math.abs(d.plateOrigin.x) - d.plateOrigin.y) / Math.SQRT2
    : 50 * FT
  const c = Math.min(clear * 0.66, 33 * FT)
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

  const floorMat = new T.MeshStandardMaterial({ color: '#272b30', roughness: 0.94, metalness: 0.0 })
  const concreteMat = new T.MeshStandardMaterial({ color: '#7a7f83', roughness: 0.9, metalness: 0.0 })
  const wallMat = new T.MeshStandardMaterial({ color: '#394047', roughness: 0.88, metalness: 0.0 })
  const roofMat = new T.MeshStandardMaterial({
    color: Number.isInteger(park?.wallColor) ? park.wallColor : '#163d43',
    roughness: 0.86,
    metalness: 0.0,
  })
  const benchMat = new T.MeshStandardMaterial({ color: '#764e2c', roughness: 0.72, metalness: 0.0 })
  const steelMat = new T.MeshStandardMaterial({ color: '#2c333a', roughness: 0.5, metalness: 0.45 })

  const pitWall = 0.22

  for (const d of specs) {
    if (!d) continue
    const dugout = new T.Group()
    dugout.name = d.team ? 'dugout-home' : 'dugout-away'
    dugout.position.copy(d.from)
    // (d.along, d.out, +Z) is always right-handed (det = +1) for both dugouts.
    const basis = new T.Matrix4().makeBasis(d.along, d.out, new V(0, 0, 1))
    dugout.quaternion.setFromRotationMatrix(basis)

    const mapPlate = (x) => (d.fromNearPlate ? x : d.length - x)
    const box = (a0, a1, o0, o1, z0, z1, mat, castShadow = false) => {
      const lo = Math.min(a0, a1)
      const hi = Math.max(a0, a1)
      const m = new T.Mesh(new T.BoxGeometry(hi - lo, o1 - o0, z1 - z0), mat)
      m.position.set((lo + hi) / 2, (o0 + o1) / 2, (z0 + z1) / 2)
      m.castShadow = castShadow
      m.receiveShadow = true
      dugout.add(m)
      return m
    }
    const boxP = (p0, p1, o0, o1, z0, z1, mat, castShadow = false) =>
      box(mapPlate(p0), mapPlate(p1), o0, o1, z0, z1, mat, castShadow)

    // Sunken floor slab.
    box(-pitWall, d.length + pitWall, 0, PIT_DEEP + pitWall, PIT_FLOOR - 0.16, PIT_FLOOR, floorMat)

    // Descending concrete steps along the full dugout opening.
    for (let k = 0; k + 1 < PIT_STEPS; k++) {
      box(0, d.length, k * STEP_RUN, (k + 1) * STEP_RUN, PIT_FLOOR, -STEP_RISE * (k + 1), concreteMat)
    }

    // Concrete curb along the field edge of the opening.
    box(-pitWall, d.length + pitWall, -pitWall, 0, PIT_FLOOR, 0.015, concreteMat)

    // End walls and rear wall.
    box(-pitWall, 0, 0, PIT_DEEP + pitWall, PIT_FLOOR, d.roof, wallMat)
    box(d.length, d.length + pitWall, 0, PIT_DEEP + pitWall, PIT_FLOOR, d.roof, wallMat)
    box(0, d.length, PIT_DEEP, PIT_DEEP + pitWall, PIT_FLOOR, d.roof - ROOF_THICK, wallMat)

    // Roof soffit/fascia directly beneath foulGeometry's top roof surface.
    const left = d.length / 2 - gateHalfWidth(d.length)
    const right = d.length - left
    const fascia = (a, b, front) =>
      box(a, b, front, PIT_DEEP + pitWall, d.roof - ROOF_THICK, d.roof - 0.004, roofMat)
    fascia(-pitWall, left, 0)
    fascia(left, right, STAIR_HEADROOM)
    fascia(right, d.length + pitWall, 0)

    // A light fascia stripe traces the roof edge and turns around the
    // stair opening. It sits below the exported top of the canopy.
    const trim = new T.MeshStandardMaterial({ color: '#ced8d5', roughness: .64 })
    for (const [a, b, depth] of [[0, left, 0], [left, right, STAIR_HEADROOM], [right, d.length, 0]]) {
      box(a, b, depth - .014, depth, d.roof - .084, d.roof - .041, trim)
    }
    for (const x of [left, right]) {
      box(x - .014, x + .014, 0, STAIR_HEADROOM, d.roof - .084, d.roof - .041, trim)
    }

    // Front support posts standing on the top step.
    const bays = Math.max(2, Math.round(d.length / 4.5))
    const postH = d.roof - ROOF_THICK + STEP_RISE
    const postGeom = new T.CylinderGeometry(0.055, 0.055, postH, 8)
    postGeom.rotateX(Math.PI / 2)
    for (let k = 1; k < bays; k++) {
      const along = d.length * k / bays
      if (along > left - 0.12 && along < right + 0.12) continue
      const post = new T.Mesh(postGeom, steelMat)
      post.position.set(along, 0.12, -STEP_RISE + postH / 2)
      dugout.add(post)
    }

    // Protective dugout top-step railing with two clear walk-through openings.
    const railZ = 0.56
    const railSegments = [
      [0.15, 2.2],
      [3.8, left],
      [right, d.length - 0.25],
    ]
    for (const [r0, r1] of railSegments) {
      if (r1 - r0 < 0.6) continue
      boxP(r0, r1, -0.04, 0.02, railZ - 0.03, railZ + 0.03, steelMat)
      boxP(r0, r1, -0.03, 0.01, railZ - 0.26, railZ - 0.22, steelMat)
      const count = Math.max(2, Math.ceil((r1 - r0) / 2.2) + 1)
      for (let k = 0; k < count; k++) {
        const px = lerp(r0, r1, k / (count - 1))
        boxP(px - 0.025, px + 0.025, -0.04, 0.02, 0, railZ, steelMat)
      }
    }

    // Wooden dugout bench plank + metal leg supports along the rear wall.
    const benchStart = 1.4
    const benchEnd = d.length - 0.55
    const benchO0 = PIT_DEEP - 0.54
    const benchO1 = PIT_DEEP - 0.08
    const plank = boxP(benchStart, benchEnd, benchO0, benchO1, BENCH_SEAT_Z - 0.06, BENCH_SEAT_Z, benchMat)
    plank.name = 'bench-plank'
    // Backrest slat along the rear wall.
    boxP(benchStart, benchEnd, PIT_DEEP - 0.08, PIT_DEEP - 0.01, BENCH_SEAT_Z + 0.24, BENCH_SEAT_Z + 0.44, benchMat)
    const legCount = Math.max(4, Math.round((benchEnd - benchStart) / 2.4) + 1)
    for (let k = 0; k < legCount; k++) {
      const lx = lerp(benchStart + 0.25, benchEnd - 0.25, k / (legCount - 1))
      boxP(lx - 0.04, lx + 0.04, benchO0 + 0.05, benchO1 - 0.05, PIT_FLOOR, BENCH_SEAT_Z - 0.06, steelMat)
    }

    const interior = new T.Group()
    interior.name = 'dugout-interior'
    interior.position.set(mapPlate(0), PIT_DEEP, PIT_FLOOR)
    interior.scale.x = d.fromNearPlate ? 1 : -1
    furnishDugout(interior, d.length, benchStart, benchEnd, roofMat.color)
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
