import * as T from 'three'
import { Vector3 as V } from 'three'
import { angle, clamp, ease, forward, joint, lerp, point } from './motion.js'
import { HIP_HALF, legTarget } from './legs.js'
import { profile } from './profiles.js'
import { gazeAt, neckTurn } from './crew-look.js'
import { geometry } from './shapes.js'
import {
  PIT_DEEP, STEP_RUN, STEP_RISE, PIT_STEPS, PIT_FLOOR, BENCH_SEAT_Z, ROOF_THICK,
  CANOPY_START, RAIL_TOP, RAIL_STEP, BOARD_DEPTH, BENCH_RISER, LANDING, gateOffset, gateHalfWidth, pitLevel, railRuns, stairClearance,
} from './dugout-layout.js'
import { frontage } from './frontage.js'
import { safetyScreen } from './safety-screen.js'
import { dugoutSigns } from './dugout-trim.js'
import { furnishDugout } from './dugout-equipment.js'
import { pitchEnd } from './tracks.js'

// Dugout architecture, bench rosters (9 starters + 4 reserves + manager per side),
// and live play-following / reaction poses (player-visuals.md §12, #263).
export const BENCH_RESERVES = 4
export { PIT_DEEP, STEP_RUN, STEP_RISE, PIT_STEPS, PIT_FLOOR, BENCH_SEAT_Z, ROOF_THICK } from './dugout-layout.js'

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
    const door = mid.clone().addScaledVector(awayAlong, -gateOffset(length)).addScaledVector(out, LANDING)
    const threshold = mid.clone().addScaledVector(awayAlong, -gateOffset(length)).addScaledVector(face, 0.55)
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
      // The hips travel smoothly while change-steps seats the soles on
      // the individual treads. An abrupt 30 cm drop would snap the torso.
      const offset = along - d.length / 2
      if (stairClearance(d.length, offset) < 0) return pitLevel(d.length, offset, out)
      return PIT_FLOOR * clamp(out / (STEP_RUN * PIT_STEPS), 0, 1)
    }
  }
  return 0
}

// Build sunken concrete dugouts, steps, rear/end walls, wooden benches, roof posts and
// protective rails. The roof opening matches foulGeometry() in field.js.
export function buildDugouts(parent, park, sponsors) {
  const group = new T.Group()
  group.name = 'dugouts'
  const specs = dugoutSpecs(park)

  const structure = new T.MeshStandardMaterial({ vertexColors: true, roughness: .79 })
  const { trim, pad, handrail, guard, bays } = frontage(park)
  const paint = park?.wallColor ?? '#163d43'
  const classic = park?.id === 0 || park?.id === 20
  const doubleRow = [0, 6, 9, 12, 17, 25].includes(park?.id)
  const ledge = park?.id === 20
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

    const { length, roof: top } = d
    const back = PIT_DEEP + pitWall, soffit = top - ROOF_THICK
    const benchStart = 1.4, benchEnd = length - .55
    const mapPlate = x => d.fromNearPlate ? x : length - x
    const screens = []
    const shell = geometry(({ add, bar, seam }) => {
      function box(color, a, b, y, end, z, high) {
        add(new T.BoxGeometry(Math.abs(b - a), end - y, high - z)
          .translate((a + b) / 2, (y + end) / 2, (z + high) / 2), color)
      }

      // Darken the floor continuously as daylight falls away under the
      // canopy. The undercut returns frame the opening without sealing it.
      const rubber = new T.Color('#514d49')
      const shade = p => rubber.clone().multiplyScalar(1 - .84 * ease(p.y, 1, PIT_DEEP))
      box(shade, -pitWall, length + pitWall, 0, back, PIT_FLOOR - .16, PIT_FLOOR)
      box(concrete, -pitWall, length + pitWall, -pitWall, 0, PIT_FLOOR, .015)
      // At each end the adjoining foul wall and its deck meet at the
      // exported roof height, well above the padded rail. Return the
      // wall at that full height right to the front plane. The inside
      // face meets the deck without laying another top face over it.
      for (const x of [0, length]) {
        const sign = x === 0 ? 1 : -1
        add(new T.PlaneGeometry(back, top - PIT_FLOOR)
          .rotateX(Math.PI / 2).rotateZ(sign * Math.PI / 2)
          .translate(x, back / 2, (top + PIT_FLOOR) / 2), paint)
        box(pad, x, x + sign * .036, .004, CANOPY_START, top - .12, top)
        box(trim, x, x + sign * .038, .004, CANOPY_START, top - .018, top + .003)
      }
      box('#161c23', 0, length, PIT_DEEP, back, PIT_FLOOR, soffit)
      box('#181f23', 0, length, CANOPY_START, back, soffit, top - .006)
      box(paint, 0, length, CANOPY_START, CANOPY_START + .08, soffit - .012, top)
      box(trim, 0, length, CANOPY_START - .003, CANOPY_START + .03, top - .012, top)
      box(paint, 0, length, PIT_DEEP, back, top - .006, top)
      // The two historic parks retain exposed posts and a masonry ledge.
      if (classic) {
        for (const x of [1.35, length - 1.35]) {
          bar(pad, [x, 2.04, PIT_FLOOR], [x, 2.04, soffit], .067)
          box(steel, x - .11, x + .11, 1.97, 2.11, soffit - .08, soffit)
        }
      }

      // Each stair crosses a break in the rail, with rounded continuous
      // returns outside the walking width. The two flights mirror each other.
      for (const sign of [-1, 1]) {
        const centre = length / 2 + sign * gateOffset(length)
        const a = centre - gateHalfWidth(length), b = centre + gateHalfWidth(length)
        box('#515353', a, b, -.19, -.04, .015, .016)
        for (let k = 1; k < PIT_STEPS; k++) {
          const level = -STEP_RISE * k, y = STEP_RUN * (k - 1)
          box(concrete, a, b, y, y + STEP_RUN, PIT_FLOOR, level)
          box('#e1cba5', a, b, y + STEP_RUN - .055, y + STEP_RUN, level, level + .003)
        }
        for (const x of [a - .065, b + .065]) {
          seam(handrail, .035, [[x, .16, .37], [x, .19, .56], [x, .25, .595],
            [x, .36, .56], [x, 1.18, .01], [x, 1.24, -.07], [x, 1.24, PIT_FLOOR]], false, 7)
        }
      }

      // Raised footboard at the rail. Its deck, the pads and the forearms
      // use the same section. Keep the protective mesh behind the padding.
      for (const [a, b] of railRuns(length)) {
        box('#484640', a, b, 0, BOARD_DEPTH, PIT_FLOOR, RAIL_STEP)
        box('#282e32', a, b, BOARD_DEPTH - .02, BOARD_DEPTH, RAIL_STEP - .08, RAIL_STEP)
        const n = Math.max(1, Math.round((b - a) * bays / 5.5))
        for (let i = 0; i <= n; i++) {
          const x = lerp(a + .07, b - .07, i / n)
          box(pad, x - .068, x + .068, .015, .18, -.08, RAIL_TOP - .08)
        }
        box(pad, a, b, .006, .202, RAIL_TOP - .18, RAIL_TOP)
        box(trim, a, b, .017, .035, RAIL_TOP, RAIL_TOP + .003)
        bar(pad, [a, .16, RAIL_TOP - .048], [b, .16, RAIL_TOP - .048], .055)
        if (guard === 'sill' || doubleRow) box(pad, a, b, .012, .161, -.06, .078)
        if (guard === 'pipe') bar(pad, [a, .11, .098], [b, .11, .098], .032)
        screens.push([new V(a, .087, 0), new V(b, .087, 0), RAIL_TOP - .12])
        // A second bench broken only at the landings. Leave a full aisle
        // between this seat and the knees of the men at the back.
        if (doubleRow || ledge) {
          for (let j = 0; j < 4; j++) {
            const y = .88 + j * .097
            box(ledge ? concrete : j % 2 ? '#aa774e' : '#bd8c61', a + .14, b - .14, y, y + .093, -.29, -.23)
          }
          for (const x of [a + .35, (a + b) / 2, b - .35]) {
            box(steel, x - .035, x + .035, 1.04, 1.15, PIT_FLOOR, ledge ? -.29 : -.035)
          }
          if (!ledge) box('#80502f', a + .14, b - .14, 1.18, 1.235, -.14, -.012)
        }
      }

      // Raise the rear bench and its footrest together to give the
      // seated players a view over the rail without lengthening their legs.
      box('#292828', mapPlate(benchStart), mapPlate(benchEnd), 2.04, PIT_DEEP, PIT_FLOOR, PIT_FLOOR + BENCH_RISER)
      box('#473f36', mapPlate(benchStart), mapPlate(benchEnd), 2.035, 2.07,
        PIT_FLOOR + BENCH_RISER - .022, PIT_FLOOR + BENCH_RISER + .001)
      box('#72462c', mapPlate(benchStart), mapPlate(benchEnd), PIT_DEEP - .08, PIT_DEEP - .01,
        BENCH_SEAT_Z + .24, BENCH_SEAT_Z + .44)
      const count = Math.max(1, Math.round((benchEnd - benchStart) / 2.4))
      for (let k = 0; k <= count; k++) {
        const x = mapPlate(lerp(benchStart + .25, benchEnd - .25, k / count))
        box(steel, x - .04, x + .04, PIT_DEEP - .49, PIT_DEEP - .13, PIT_FLOOR, BENCH_SEAT_Z - .06)
      }

      // Bullpen telephone on the wall beside the clipped lineup card.
      const x = mapPlate(2.32)
      box('#11191d', x - .117, x + .117, 3.035, 3.17, .34, .78)
      box('#c9c4ad', x - .085, x + .085, 3.025, 3.04, .63, .734)
      bar('#494f4e', [x, 2.99, .42], [x, 2.99, .69], .035)
      for (const z of [.42, .69]) bar('#24262a', [x, 2.975, z], [x, 3.045, z], .058)
      seam('#101214', .01, [[x, 3, .42], [x + .045, 3, .2], [x + .14, 3.01, .17], [x + .1, 3.05, .4]])
    })
    const frame = new T.Mesh(shell, structure)
    frame.name = 'dugout-structure'
    frame.receiveShadow = true
    dugout.add(frame)
    safetyScreen(dugout, 'rail-infill', screens)

    dugoutSigns(dugout, d, sponsors)
    const plank = new T.Mesh(geometry(({ add }) => {
      for (let i = 0; i < 4; i++) {
        const slat = new T.BoxGeometry(benchEnd - benchStart, .112, .06)
        add(slat.translate(0, (i - 1.5) * .116, 0), i % 2 ? '#a16e47' : '#af7c53')
      }
    }), structure)
    plank.position.set(mapPlate((benchStart + benchEnd) / 2), PIT_DEEP - .31, BENCH_SEAT_Z - .03)
    plank.name = 'bench-plank'
    plank.receiveShadow = true
    dugout.add(plank)

    const interior = new T.Group()
    interior.name = 'dugout-interior'
    interior.position.set(mapPlate(0), PIT_DEEP, PIT_FLOOR)
    interior.scale.x = d.fromNearPlate ? 1 : -1
    furnishDugout(interior, d.length, benchStart, benchEnd, new T.Color(paint).multiplyScalar(.45))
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

// Fixed places in roster order, measured from the plate end as a share
// of the wall length. Leave the stair approaches free. Two reserves use
// the rail so it is occupied even while the nine starters are fielding.
const benchPlaces = [
  [.175], [.424, 'lean'], [.25], [.317], [.478, 'lean'], [.903, 'stand'],
  [.59], [.112, 'stand'], [.65], [.525, 'lean'], [.735], [.566, 'lean'], [.793],
]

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
      const [station, rail] = benchPlaces[member.benchIndex]
      const depth = rail === 'lean' ? .54 : rail === 'stand' ? .63 : PIT_DEEP - .48
      const spot = dugout.plateOrigin
        .clone()
        .addScaledVector(dugout.awayAlong, station * dugout.length)
        .addScaledVector(dugout.out, depth)
      const hashId = member.playerId ?? (member.id * 2654435761) >>> 16
      const variant = Math.abs(hashId) % 3
      visible.push({
        ...member,
        rail,
        dugout,
        spot,
        faceHeading: dugout.faceHeading,
        floorZ: rail ? RAIL_STEP : dugout.floorZ + BENCH_RISER,
        seatZ: dugout.seatZ,
        variant,
      })
    }

    // Manager stands at the plate-near end of the dugout, in the open aisle.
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

  if (actor.manager || actor.rail) {
    const leaning = actor.rail === 'lean'
    const rest = leaning ? 1 - Math.max(cheer, celebrate) : 0
    const hips = face
    const eyeWorldZ = floorZ + 1.56 * stature
    const { head, chest, look } = watch(play, t, hips, spot, eyeWorldZ)
    const lookPitch = look - 0.16 * deflate
    const lean = rest * .24 + 0.08 + 0.18 * anticipate + 0.06 * cheer + 0.08 * celebrate + 0.05 * deflate
    const pelvisZ = (0.905 - 0.025 * anticipate - 0.015 * deflate) * stature
    const pelvis = point(localOrigin, hips, 0, 0.03 * anticipate, pelvisZ)
    const neck = point(pelvis, chest, 0, .05 + .11 * lean + .135 * rest,
      (.495 - .02 * deflate - .054 * rest) * stature)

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

      // Rest the forearms across the cushion at a fixed height even
      // for different statures. Free them again when the bench cheers.
      const hand = baseHand
        .clone()
        .lerp(alertHand, anticipate)
        .lerp(clapHand, clap)
      const padZ = RAIL_TOP - floorZ
      const crossed = actor.benchIndex % 2
      const over = actor.benchIndex === 9 && side < 0
      if (rest) hand.lerp(point(localOrigin, hips, side * (crossed ? -.037 : .117),
        over ? .62 : crossed ? .46 : .57, padZ + (side > 0 ? .088 : .046)), rest)
      hand.z = Math.min(hand.z, roofCapZ)

      const pole = basePole
        .clone()
        .lerp(point(new V(), chest, side * 0.75, -0.25, -0.6), Math.max(anticipate, clap))
      const elbow = joint(shoulder, hand, pole.normalize(), 0.33 * stature)
      if (rest) elbow.lerp(point(localOrigin, hips, side * .273, .32, padZ + .065), rest)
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
