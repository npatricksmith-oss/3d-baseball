// What a fielder does with his feet and his back while the pitcher throws.
//
// He waits at ease. As the pitcher starts home he bends at the hips and takes
// his glove off his body. As the pitcher's arm comes forward he takes a short
// step with the foot of his throwing arm, and then both feet go apart in a low
// hop that lands as the ball gets to the hitting zone. Perry Hill, who has
// taught big league infielders for over 25 years, gives that order and that
// clock, and he keeps the step to half a shoe. Sources: MOTION-REFERENCES.md, "Before the
// pitch". How he waits, and the sizes in metres here, are by eye from film.
//
// Everything is done at contact: from then on he stands as he always did.
import { clamp, ease, lerp } from './axes.js'

const LANDS_S = 0.05 // before the ball gets to the bat
const SPLIT_S = 0.23 // from the first shoe off the ground to both down again
const STEP_S = 0.24
const BENDS = [-1.35, -0.55] // from release
const DEEP_M = 0.24 // how far a man goes down who sits right down first

// The ways to wait: his hands on his knees, at ease with his arms down, or
// upright with the bare hand in the glove.
const WAITS = {
  knees: { width: 0.28, rise: -0.1, bow: 0.62, sit: 0.13, knees: 1, together: 0 },
  loose: { width: 0.23, rise: 0.03, bow: 0, sit: 0, knees: 0, together: 0 },
  together: { width: 0.2, rise: 0.03, bow: 0.05, sit: 0, knees: 0, together: 1 },
}

// The same man has the same habits in every game.
export const habit = (id, k) => {
  const s = Math.sin(id * 12.9898 + k * 78.233) * 43758.5453
  return s - Math.floor(s)
}

// Some men sit right down as the pitcher starts home. Of the others in the
// infield some stay tall, with their hands at the belt.
const sitsDown = (id, role) => habit(id, 5) < (role >= 7 ? 0.2 : 0.45)
export const staysTall = (id, role) => role > 2 && role < 7 && !sitsDown(id, role) && habit(id, 6) < 0.45
// How far a man bends at the hips for the pitch, as a share of an outfielder's bend.
export const hipBend = (id, role) => role < 3 ? 0 : role > 6 || sitsDown(id, role) ? 1 : staysTall(id, role) ? 0.3 : 0.75

// Half the distance between his ankles as the ball is hit, for a man of 1.82 m.
export const stanceHalf = (id, role) => role >= 7 ? 0.32 : sitsDown(id, role) ? 0.45 : 0.4

export function waitsLike(id, role) {
  const at = habit(id, 1)
  if (sitsDown(id, role)) return at < 0.4 ? 'knees' : 'loose'
  // More of the men at the corners and in the outfield rest on their knees.
  const down = role === 4 || role === 6 ? 0.25 : 0.45
  return at < down ? 'knees' : at < down + 0.3 ? 'loose' : 'together'
}

// The pitch is over and nothing was hit: he comes up and takes his place for
// the next one, a foot at a time. He ends as `prepStep` starts.
const BACK_S = 0.42 // one step
export function stepBack(id, role, side, t, contact) {
  const from = contact + 0.6 + 0.7 * habit(id, 7)
  const start = prepStep(id, role, side, -9, contact)
  const whole = ease(t, from, from + 2 * BACK_S + 0.1)
  const foot = (which) => {
    // The other foot goes first this time.
    const at = from + (which === side ? BACK_S : 0)
    const gone = ease(t, at, at + BACK_S)
    const up = Math.sin(Math.PI * clamp((t - at) / BACK_S, 0, 1)) ** 1.5
    const { back, half } = start.feet[which]
    return { back: back * gone, half: lerp(stanceHalf(id, role), half, gone), lift: 0.05 * up, heel: 0.25 * up * (1 - gone) }
  }
  const part = (value) => value * whole
  return {
    back: part(start.back), sit: part(start.sit), rise: part(start.rise), bow: part(start.bow),
    ready: 1, knees: start.knees * ease(whole, 0.4, 1), together: part(start.together), in: 0,
    over: side * 0.05 * (ease(t, from - 0.15, from + 0.1) - 2 * ease(t, from + BACK_S - 0.12, from + BACK_S + 0.12) + ease(t, from + 2 * BACK_S - 0.1, from + 2 * BACK_S + 0.2)),
    feet: { [-1]: foot(-1), 1: foot(1) }, waits: whole,
  }
}

// `steps` is false for a man who leaves his place before the ball is hit.
export function prepStep(id, role, side, t, contact, steps = true) {
  const out = role >= 7
  const sits = steps && sitsDown(id, role)
  const wait = { ...WAITS[waitsLike(id, role)] }
  const stance = stanceHalf(id, role)
  // To sit down he already has his feet well apart.
  if (sitsDown(id, role)) wait.width = 0.9 * stance
  const bends = 0.4 * (habit(id, 2) - 0.5)
  const bent = ease(t, BENDS[0] + bends, BENDS[1] + bends)
  const lands = contact - LANDS_S - 0.04 * habit(id, 3)
  const goes = lands - SPLIT_S - STEP_S
  const far = (out ? 0.12 : 0.17) + 0.14 * habit(id, 4)
  // He comes in with his weight going forward, up a little on the hop, and
  // sinks as he lands.
  const set = ease(t, lands - 0.16, contact)
  // Some men sit right down first, and come up into the step.
  const deep = sits
    ? ease(t, BENDS[0] + bends, BENDS[1] + bends) * (1 - ease(t, goes - 0.3, goes + 0.2)) : 0
  const hop = Math.sin(Math.PI * clamp((t - (lands - SPLIT_S)) / SPLIT_S, 0, 1))
  const at = (from, to) => ease(t, from, to)
  const over = (from, to) => Math.sin(Math.PI * clamp((t - from) / (to - from), 0, 1)) ** 1.5
  const foot = (which) => {
    const first = which === side
    // A man breaking early to cover a steal starts in his usual place
    // too. Come forward one shoe at a time as he bends, before he runs.
    if (!steps) {
      const move = first ? ease(bent, 0, 0.5) : ease(bent, 0.5, 1)
      return {
        back: far * (1 - move), half: lerp(wait.width, stance, move),
        lift: 0.05 * Math.sin(Math.PI * move), heel: 0,
      }
    }
    // The first foot steps, and moves out a little on the hop. The other one
    // comes up to it and out, all in one.
    const from = lands - (first ? 0.14 : SPLIT_S)
    const to = lands - (first ? 0 : 0.015)
    const stepped = first ? at(goes, goes + STEP_S) : 0
    const split = at(from, to)
    const half = lerp(lerp(wait.width, wait.width + 0.45 * (stance - wait.width), stepped), stance, split)
    return {
      back: far * (1 - (first ? stepped : split)),
      half,
      lift: (first ? 0.05 * over(goes, goes + STEP_S) + 0.025 * over(from, to) : 0.05 * over(from, to)) * (out ? 0.8 : 1),
      // The heel leaves the ground first and he lands on the balls of his feet.
      heel: 0.4 * (first ? at(goes - 0.1, goes + 0.06) * (1 - at(goes + 0.08, goes + STEP_S)) + 0.5 * at(from - 0.06, from + 0.03) * (1 - at(to - 0.02, contact))
        : at(from - 0.12, from + 0.04) * (1 - at(to - 0.1, contact))),
    }
  }
  return {
    back: steps ? far * (1 - lerp(0.42 * at(goes + 0.02, goes + STEP_S + 0.06), 1, at(goes + STEP_S - 0.06, lands + 0.03))) : far * (1 - bent),
    sit: wait.sit * (1 - bent) + 0.13 * deep,
    rise: wait.rise * (1 - bent) - DEEP_M * deep + (steps ? 0.045 * hop * (out ? 0.6 : 1) : 0),
    bow: wait.bow * (1 - bent) + 0.3 * deep,
    ready: lerp(lerp(0, out ? 0.5 : 0.62, bent), 1, set),
    knees: wait.knees * (1 - ease(t, BENDS[0] + bends, BENDS[0] + bends + 0.35)),
    together: wait.together * (1 - ease(t, BENDS[0] + bends, BENDS[1] + bends)),
    // His weight is over the other foot while the first one steps.
    over: steps ? -side * 0.07 * at(goes - 0.12, goes + 0.08) * (1 - at(lands - 0.17, lands)) : 0,
    // From in front of his hip the glove goes out as he lands.
    in: 1 - at(goes, contact),
    feet: { [-1]: foot(-1), 1: foot(1) },
  }
}
