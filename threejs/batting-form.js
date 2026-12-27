// The body of a hitter from his stance to the end of his swing: when he picks
// up his front foot and puts it down, how his hips and shoulders turn, and how
// he leans (#231). The bat and the hands stay the simulation's.
// Sources and MLB clips: MOTION-REFERENCES.md, "Stance, stride and swing".
import { curve } from './kinetics.js'
import { clamp, ease, lerp } from './axes.js'

const rad = Math.PI / 180

// Seconds from contact, then degrees. Hips and shoulders: 0 faces the plate and
// 90 the pitcher. Over the plate and toward the pitcher: which way his back
// leans. Fortenbaugh 2011, 33 professionals against live pitching, with the
// lean at contact from Welch et al. 1995 (docs/research/swing).
const TURN = [
  [-0.25, -21, -34, 18, -6, 11],
  [-0.186, -17, -38, 19, -11, 14],
  [-0.15, -5, -31, 20, -13, 15],
  [-0.093, 21, 1, 22, -13, 16],
  [-0.045, 50, 38, 25, -16, 21],
  [0, 76, 74, 28, -18, 27],
  [0.05, 90, 99, 29, -17, 25],
  [0.12, 97, 121, 28, -14, 22],
  [0.2, 102, 142, 25, -12, 20],
  [0.3, 104, 154, 23, -11, 18],
]

// When the ball is level with where he would hit it. He judges every pitch by
// this, so a take and a swing look the same until he decides.
const HITS_AT = 0.4
const plates = new WeakMap()
function atPlate(ball) {
  if (!plates.has(ball)) {
    // A ball he hits never gets that far, so carry it on from where he met it.
    const i = ball.findIndex(([t, p], k) => k && (p[1] <= HITS_AT || t === ball[k - 1][0]))
    const [t, p, v] = ball[Math.max(0, i - 1)]
    plates.set(ball, i > 0 && v?.[1] < 0 ? t + (p[1] - HITS_AT) / -v[1] : ball.at(-1)[0])
  }
  return plates.get(ball)
}

// His front foot is down this long before the ball gets to him, and at the
// latest this long after the release.
const PLANT_BEFORE = 0.18
const PLANT_BY = 0.31

// up: the front foot leaves the dirt. down: it is planted. plate: the ball is there.
export function strideClock(play, { launch, contact, take }, stance) {
  const plate = take || !play.ball.length ? atPlate(play.ball) : contact
  const usual = Math.min(PLANT_BY, atPlate(play.ball) - PLANT_BEFORE)
  return { up: -stance.gather, down: take ? usual : Math.min(usual, launch - 0.012), plate }
}

// How far he is into it at `t`, each from 0 to 1: weight on the back leg, foot
// off the ground, and the way to where the foot lands. `back` is a hitter who
// is stepping back into his stance: his clock runs backward from the finish.
export function loading({ up, down }, t, back = false) {
  if (back) {
    const home = ease(t, 0.04, down)
    return { load: home, stride: home, lift: Math.sin(Math.PI * home), step: true }
  }
  return {
    load: ease(t, up - 0.12, Math.min(0.02, up + 0.36)),
    stride: ease(t, Math.max(up + 0.1, down - 0.27), down),
    lift: ease(t, up, Math.min(up + 0.3, down - 0.24)) * (1 - ease(t, down - 0.24, down)),
    step: false,
  }
}

// A hitter who stops late holds his hips and shoulders back while the bat still
// goes out: from HELD_FROM on they go on at only a third of their pace. He is
// also bent farther over the plate.
const HELD_FROM = -0.065
const HELD_OVER = 13
const holdsBack = (at) => at - 0.67 * 0.012 * Math.log(1 + Math.exp((at - HELD_FROM) / 0.012))

// Hips, shoulders and lean, in radians, for a hitter in this stance.
// `brought` is how far one who held up his swing has the bat back, 0 to 1.
export function trunkTurn(clock, { take, checked, finish }, t, stance, { load, stride }, back, brought = 0) {
  const at = t - clock.plate
  const set = [8 + stance.open / rad, -20 + 0.5 * stance.open / rad, stance.lean, 0, 4]
  let swing = curve(checked ? holdsBack(at) : at, TURN)
  if (checked) swing[2] += HELD_OVER * ease(at, HELD_FROM - 0.03, HELD_FROM + 0.05)
  // A hitter who leaves the pitch alone stays closed and follows it into the
  // mitt with his chest over the plate.
  const hold = [-6, -22, 27, -4, 8]
  if (take) {
    // He starts to open as on a swing, sees it is not his pitch and holds.
    const quit = back ? 1 : ease(at, -0.17, -0.08)
    swing = curve(Math.min(at, -0.1), TURN).map((v, i) => lerp(v, hold[i], quit))
  }
  // More coil for a man who turns his back to the pitcher as he loads.
  // On his way back to his stance he does not wind up again. Only his
  // shoulders give a little, or the front arm would not reach the bat.
  const ended = finish - clock.plate
  const coil = stance.coil * load * (1 - ease(back && !checked ? ended : at, -0.2, -0.06)) * (1 - brought)
  if (checked && back) swing = swing.map((v, i) => lerp(v, hold[i], brought))
  else if (back && !take) {
    const stopped = curve(ended, TURN)
    swing = swing.map((v, i) => i < 2 ? Math.max(v, Math.min(set[i] - 14 * i, stopped[i])) : v)
  }
  const u = back ? load : Math.max(0.55 * load, load * ease(t, clock.up + 0.15, clock.down - 0.02))
  const [hips, chest, over, toward, belt] = set.map((v, i) => lerp(v, swing[i], u))
  return {
    hips: (hips - coil) * rad,
    chest: (chest - 0.8 * coil) * rad,
    over: over * rad,
    toward: toward * rad,
    // His front hip is this much higher than the back one.
    belt: belt * rad,
    // How far the back foot has pivoted: it follows the hips.
    pivot: take ? 0 : clamp((hips + 17) / 112, 0, 1) * u * ease(at, -0.18, -0.12),
    stride,
  }
}
