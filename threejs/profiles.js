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

// How a hitter stands, strides and finishes. Metres, radians and seconds, but
// `lean` (his back over the plate) and `coil` (how far he turns away as he
// loads) are in degrees. Three kinds of stride, in about the shares seen in 27
// MLB clips: a high kick, a middle one and a short step (MOTION-REFERENCES.md,
// "Stance, stride and swing").
const strides = [
  { share: 0.3, lift: [0.25, 0.32], gather: [0.31, 0.4], stride: [0.64, 0.7], width: [0.39, 0.47], coil: [3, 9] },
  { share: 0.44, lift: [0.1, 0.18], gather: [0.22, 0.31], stride: [0.63, 0.69], width: [0.42, 0.52], coil: [0, 5] },
  { share: 0.26, lift: [0.045, 0.085], gather: [0.15, 0.22], stride: [0.61, 0.67], width: [0.48, 0.56], coil: [0, 3] },
]
// The rest does not depend on the stride. These are estimates, kept to what
// leaves the barrel clear of his helmet.
const setups = {
  open: [-0.035, 0.115], // front foot away from the plate
  closed: [-0.1, -0.05], // where it lands
  sink: [0, 0.08],
  lean: [9, 17],
  tip: [0.12, 0.21],
  rate: [6.6, 10.2],
  rake: [-0.12, 0.3],
  hands: [-0.07, 0.044],
  tap: [0.035, 0.26],
  flare: [-0.29, 0.24],
}
// About 10 of the 27 took the top hand off the bat after it came round.
const ONE_HAND = 0.38
// His own hitting form, the same each time he bats.
const forms = new Map()
function hittingForm(id) {
  if (!forms.has(id)) {
    const draw = (salt, [low, high] = [0, 1]) => low + (high - low) * share(id, salt)
    let pick = draw(0x51ed)
    const kind = strides.find((s) => (pick -= s.share) < 0) ?? strides[1]
    const form = { oneHand: draw(0x2f1b) < ONE_HAND, letsGo: draw(0x6d2b, [0.15, 0.19]), far: draw(0x7a31), spin: draw(0x44c7), floats: draw(0x2b9d) }
    for (const [i, key] of ['lift', 'gather', 'stride', 'width', 'coil'].entries()) form[key] = draw(0x1009 * (i + 1), kind[key])
    for (const [i, key] of Object.keys(setups).entries()) form[key] = draw(0x3d4d * (i + 1), setups[key])
    forms.set(id, form)
  }
  return forms.get(id)
}

// How a pitcher works: his windup, leg lift, hands, stride and finish. Drawn
// from 53 MLB pitchers on video with the bases empty (MOTION-REFERENCES.md,
// "A motion of his own"). `lift` and `top` are seconds from the release:
// the front foot leaves the dirt, and the knee is at its highest.
const legLifts = [
  // The knee comes up to the belt, to the chest, or the shin swings out too.
  { share: 0.4, knee: [1.06, 1.24], kick: [0.02, 0.14] },
  { share: 0.34, knee: [1.3, 1.58], kick: [0.03, 0.17] },
  { share: 0.26, knee: [1.22, 1.52], kick: [0.2, 0.34] },
]
const ROCKER = 0.3 // steps back first; the others lift from a side-on set
const TO_FACE = 0.36 // hands go up in front of the face
const SPINS_OFF = 0.12 // back leg swings right across in front of him
const workings = {
  top: [-0.88, -0.68],
  climb: [0.37, 0.54], // from foot off the dirt to the top
  pace: [1, 1.25], // of the steps before the lift
  // The rest are estimates, in statures and degrees.
  width: [0.32, 0.42], // front foot in the set
  setHands: [-0.34, -0.22],
  coil: [-9, 8],
  stride: [0.965, 1.035],
  closed: [-0.035, 0.05],
  bent: [42, 53], // front knee as that foot lands
  side: [-7, 6], // trunk over to the glove side, beside what his arm slot needs
  lead: [-26, 34], // glove arm: how high he reaches with it
  kickUp: [0.86, 1.34], // back foot after the pitch
  lands: [0.71, 0.82], // and when it is down
  show: [-16, 64], // forearm of the glove arm hangs down, or shows the glove to the batter
  flies: [0, 1], // glove stays on the chest after the pitch, or swings out
  trail: [-0.03, 0.22], // back toe drags to his glove side or throwing side
  falls: [0, 0.14], // off to his glove side at the end, in metres
  kickBend: [10, 42], // knee of that back leg at the top
  cocks: [-0.03, 0.022], // throwing hand comes up early or late, in seconds
}
const motions = new Map()
export function pitchingForm(id) {
  if (!motions.has(id)) {
    const draw = (salt, [low, high] = [0, 1]) => low + (high - low) * share(id, salt)
    let pick = draw(0x4c1f)
    const leg = legLifts.find((l) => (pick -= l.share) < 0) ?? legLifts[0]
    const form = {
      windup: draw(0x7a35) < ROCKER ? 'rocker' : 'side',
      spinsOff: draw(0x1e6b) < SPINS_OFF,
      knee: draw(0x5b27, leg.knee),
      kick: draw(0x6e91, leg.kick),
    }
    for (const [i, key] of Object.keys(workings).entries()) form[key] = draw(0x2b3d * (i + 1), workings[key])
    // The glove is on his chest or it swings out, seldom between.
    form.flies = Math.min(1, Math.max(0, 0.5 + 2.5 * (form.flies - 0.5)))
    form.lift = form.top - form.climb
    form.raise = draw(0x35c9, draw(0x7e0b) < TO_FACE ? [0.02, 0.1] : [-0.15, -0.05])
    motions.set(id, form)
  }
  return motions.get(id)
}

// Which leg a runner puts out in front when he slides feet first, the same each time. Either
// leg leads in MLB clips. The share of left legs is our choice. The recording has who goes in
// head first (sim, live/past_base.rs). `back`: how far he lies back, from a man who sits nearly
// upright (0) to one who is in one long line with his leg (1). Both are seen on film.
const LEFT_LEG = 0.35
const slidingForm = (id) => ({ leg: share(id, 0x1c6f) < LEFT_LEG ? 0 : 1, back: share(id, 0x2ad3) })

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
  return low + (high - low) * share(id, salt)
}

// A number from 0 to 1 that belongs to this ID and salt.
export function share(id, salt) {
  let bits = Math.imul(id ^ salt, 0x9e3779b1)
  bits = Math.imul(bits ^ (bits >>> 16), 0x85ebca6b) >>> 0
  return bits / 0x100000000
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
      stance: hittingForm(0),
      delivery: pitchingForm(0),
      sliding: slidingForm(0),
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
    catcher: Boolean(actor.fielding && slot === 2),
    manager,
    bench,
    number: actor.number ?? fallbackNumber,
    family: !manager && typeof actor.family === 'string' ? actor.family : undefined,
    sleeves: manager ? 0 : pitcher ? (index & 2 ? 3 : 0) : mod(index, 4),
    guard: manager || bench ? false : mod(index, 3) === 0,
    socks: manager ? false : mod(index, 3) !== 1,
    stance: hittingForm(index),
    delivery: pitchingForm(index),
    sliding: slidingForm(index),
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
// The thigh and the hips are those of an athlete: 65 cm and 105 cm round on the skin of the
// usual man (ANSUR II, the leaner men of 1.83 to 1.93 m and 86 to 102 kg), 67 and 111 with the
// cloth. fit.test.js holds a tape to them.
export function fittedBody(actor) {
  const body = physique(actor)
  if (actor.umpire) {
    // Only the plate umpire has a rigid protector under the polo.
    // Keep the padding under the fabric so the placket follows it.
    const plate = (actor.umpireRole ?? (actor.id & 3)) === 0
    return {
      neck: 0.99, chest: plate ? 1.03 : 0.9, depth: plate ? 1.06 : 0.83,
      waist: plate ? 0.99 : 0.92, hips: 0.96, arm: 0.88, thigh: 0.92, calf: 0.94,
    }
  }
  return {
    neck: 0.99 * body.neck,
    chest: 0.94 * body.chest,
    depth: 0.84 * body.depth,
    waist: 0.91 * body.waist,
    hips: 0.97 * body.hips,
    arm: 0.88 * body.arm,
    thigh: body.thigh,
    calf: 0.97 * body.calf,
  }
}

// The mitt's stop on a dive tag and the visible cuff must agree.
export function sleeveScale(build, body) {
  return build * 0.86 * Math.sqrt(body.arm)
}
