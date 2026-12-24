import { lookFrom } from './looks.js'

// Faces and builds are art direction. A player whose recording says where he is from gets a look
// of his own (looks.js). The rest, and the umpires, share these eight. Follow a player across
// fielding and batting slots. Exhibition reels without ratings supply only a slot.
const looks = [
  // skin, hair, facial hair, jaw, build, stature
  ['#9c5735', '#24181a', 'beard', 1.06, 1.09, 1.03],
  ['#c48255', '#35201d', 'none', 0.94, 0.94, 1.06],
  ['#71402c', '#23171b', 'goatee', 1.04, 1.04, 0.99],
  ['#e8a579', '#764325', 'stubble', 1.12, 1.13, 1.01],
  ['#b76f47', '#2e2020', 'moustache', 0.98, 0.98, 1.02],
  ['#80442c', '#211b1d', 'none', 0.93, 0.92, 0.96],
  ['#e5a179', '#452a22', 'goatee', 1, 1.05, 1.05],
  ['#d89167', '#251c1b', 'beard', 1.03, 1.02, 0.97],
]

// Setup values are in metres and radians. One wide, high-handed
// stance with a flatter barrel, one tall stance and one compact rocker.
const stances = [
  {
    width: 0.32,
    open: 0.104,
    sink: 0.075,
    lift: 0.17,
    tip: 0.21,
    rate: 8.3,
    rake: 0.48,
    hands: 0.044,
    tap: 0.26,
    flare: 0.24,
  },
  {
    width: 0.22,
    open: -0.034,
    sink: 0,
    lift: 0.315,
    tip: 0.148,
    rate: 6.6,
    rake: 0.265,
    hands: -0.072,
    tap: 0.035,
    flare: -0.29,
  },
  {
    width: 0.27,
    open: 0.035,
    sink: 0.032,
    lift: 0.22,
    tip: 0.128,
    rate: 10.2,
    rake: 0.18,
    hands: -0.044,
    tap: 0.144,
    flare: -0.125,
  },
]

// The frames the motion is checked for: 1.67 to 2.05 m tall, and the
// widths of men from about 15% lighter to 15% heavier for their height.
// The exporter's limits (three_replay/body.rs) are the same.
export const STATURE = [0.9, 1.17]
export const BUILD = [0.92, 1.13]

// The four umpires, by role: height and shoulder width as ratios to the
// base model, on the players' scale (1.81 m, and 1.43 m for each 1.0).
// The 119 major-league umpires since 2015 with a listed height average
// 1.84 m and 92 kg, about 3 cm shorter than the players (Retrosheet's
// biographical file). The plate umpire has that height. The three on the
// bases are 1.88, 1.79 and 1.84 m. Their shares of width are estimates.
const crew = [
  { stature: 1.02, build: 1.01 },
  { stature: 1.05, build: 1.02 },
  { stature: 0.985, build: 0.99 },
  { stature: 1.02, build: 0.985 },
]

const mod = (n, m) => ((n % m) + m) % m

function playerIndex(actor) {
  const team = (actor.id >> 8) & 1
  return actor.playerId ?? ((actor.id & 127) + 5 * team + (actor.fielding ? 3 : 0))
}

// A recording that knows the man's height and weight sends his frame. An
// older one gets a frame from his ID. Mix the ID before taking either
// dimension. Neighbouring player IDs (and IDs eight apart with the same
// face) need unrelated silhouettes.
function frameRatio(value, limits, id, fallback, salt, low, high) {
  if (Number.isFinite(value)) return Math.max(limits[0], Math.min(limits[1], value))
  if (id == null) return fallback
  let bits = Math.imul(id ^ salt, 0x9e3779b1)
  bits = Math.imul(bits ^ (bits >>> 16), 0x85ebca6b) >>> 0
  return low + (high - low) * (bits / 0x100000000)
}

export function profile(actor) {
  if (actor.umpire) {
    const role = actor.umpireRole ?? (actor.id & 3)
    const face = mod(role * 2 + 1, looks.length)
    const [skin, hair, beard, jaw] = looks[face]
    return {
      face,
      skin,
      hair,
      beard,
      jaw,
      ...crew[mod(role, crew.length)],
      team: 0,
      pitcher: false,
      umpire: true,
      plateUmpire: role === 0,
      number: null,
      sleeves: 0,
      guard: false,
      socks: false,
      stance: stances[0],
      delivery: 'high-set',
    }
  }
  const slot = actor.id & 127
  const team = (actor.id >> 8) & 1
  const index = playerIndex(actor)
  const shared = mod(actor.playerId ?? (index + 2 * team), looks.length)
  const [skin, hair, beard, jaw, width, height] = looks[shared]
  const look = lookFrom(actor.playerId, actor.country) ?? { face: shared, skin, hair, beard, jaw }
  const build = frameRatio(actor.physique?.build, BUILD, actor.playerId, width, 0x7b57, 0.92, 1.13)
  const stature = frameRatio(actor.physique?.stature, STATURE, actor.playerId, height, 0x1df3, 0.96, 1.06)
  const pitcher = Boolean(actor.fielding && slot === 1)
  const manager = Boolean(actor.manager)
  const bench = Boolean(actor.bench)
  const fallbackNumber =
    actor.playerId != null
      ? mod(Math.abs(actor.playerId) * 17 + 7, 89) + 1
      : mod(slot * 17 + team * 5 + (actor.fielding ? 7 : 0), 89) + 1
  return {
    ...look,
    build,
    stature,
    team,
    pitcher,
    manager,
    bench,
    number: actor.number ?? fallbackNumber,
    sleeves: manager ? 0 : pitcher ? (index & 2 ? 3 : 0) : mod(index, 4),
    guard: manager || bench ? false : mod(index, 3) === 0,
    socks: manager ? false : mod(index, 3) !== 1,
    stance: stances[mod(index, stances.length)],
    // Two pitchers and a quicker move with men on base.
    delivery: team ? 'rocker' : 'high-set',
  }
}

// Surface proportions are independent of the eight heads. The joint
// targets still use stature and build so a change of kit or muscle mass
// never moves a grip, the pocket of the glove, or a planted foot.
// These are ratios to the existing frame, read once when a rig is made.
const shapes = [
  // neck, chest, depth, waist, hips, upper arm, thigh, calf
  [0.94, 0.95, 0.89, 0.88, 0.94, 0.91, 0.93, 0.94],
  [1.08, 1.07, 1.06, 0.91, 0.98, 1.12, 1.01, 1.02],
  [1.12, 1.06, 1.12, 1.11, 1.07, 1.09, 1.10, 1.05],
  [0.99, 0.97, 0.97, 0.97, 1.06, 0.98, 1.14, 1.12],
  [1.02, 1.01, 1.01, 1.00, 1.02, 1.04, 1.05, 0.98],
]

export function physique(actor) {
  const seed = playerIndex(actor)
  const a = shapes[mod(seed, shapes.length)]
  const b = shapes[mod(Math.floor(seed / shapes.length) + 2, shapes.length)]
  const mix = 0.12 + 0.24 * mod(seed * 13, 17) / 16
  const ratio = (key, i) => {
    if (actor.umpire) return 1
    const value = actor.physique?.[key]
    if (Number.isFinite(value)) return Math.max(0.86, Math.min(1.24, value))
    return a[i] + (b[i] - a[i]) * mix
  }
  return {
    neck: ratio('neck', 0), chest: ratio('chest', 1), depth: ratio('depth', 2),
    waist: ratio('waist', 3), hips: ratio('hips', 4), arm: ratio('arm', 5),
    thigh: ratio('thigh', 6), calf: ratio('calf', 7),
  }
}

// Fit the surface to the skeleton, leaving the player's frame and
// authored physique ratios intact. The jersey needs more room across
// the shoulders than front to back. Keep the same cut at both LODs.
export function fittedBody(actor) {
  const body = physique(actor)
  if (actor.umpire) {
    // Only the plate umpire has a rigid protector under the polo.
    // Keep the padding under the fabric so the placket follows it.
    const plate = (actor.umpireRole ?? (actor.id & 3)) === 0
    return {
      neck: 0.92, chest: plate ? 1.03 : 0.87, depth: plate ? 1.06 : 0.81,
      waist: plate ? 0.95 : 0.88, hips: 0.94, arm: 0.88, thigh: 0.87, calf: 0.93,
    }
  }
  return {
    neck: 0.91 * body.neck,
    chest: 0.91 * body.chest,
    depth: 0.82 * body.depth,
    waist: 0.86 * body.waist,
    hips: 0.9 * body.hips,
    arm: 0.88 * body.arm,
    thigh: 0.86 * body.thigh,
    calf: 0.91 * body.calf,
  }
}

// The mitt's stop on a dive tag and the visible cuff must agree.
export function sleeveScale(build, body) {
  return build * 0.86 * Math.sqrt(body.arm)
}
