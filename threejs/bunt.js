// How a hitter bunts: he turns on his feet to face the pitcher, bends his knees,
// slides his top hand up the bat and looks at the ball over it. The bat is the
// simulation's (agent-models §3.7). Sources: MOTION-REFERENCES.md, "The bunt".
import { Vector3 as V } from 'three'
import { across, clamp, ease, forward } from './axes.js'
import { batAt } from './tracks.js'
import { leaves } from './bat-drop.js'

const rad = Math.PI / 180
// How long he takes to turn, in seconds from when the recording has him start.
const SQUARES_S = 0.36
// His body comes back more slowly than a bat that he pulls back from a ball (s).
const BACK_S = 0.35

// Hips and shoulders: 0 faces the plate and 90 the pitcher. Over: how far his
// back leans to the plate, and toward: to the pitcher (degrees).
export const SQUARE = { hips: 36 * rad, chest: 62 * rad, over: 24 * rad, toward: 11 * rad }
// How far his hips go toward the plate, toward the pitcher and down (m).
export const SITS = { plate: 0.02, pitcher: 0.06, down: 0.16 }
// How low his hips still are on his first steps, and how far he leans ahead of
// them, for his size (m).
export const LOW_START = 0.1
export const LEANS_OUT = 0.2
// His feet: how far each turns to the pitcher, and the back heel comes up (radians).
// The front one opens with a short step away from the plate (m).
export const PIVOTS = { front: 0.45, back: 0.5, heel: 0.1, opens: 0.14, lifts: 0.05 }
// His arms with the bat across the plate, as in bat-arm.js: the angle round the
// handle from straight up, forearm roll, wrist flex and deviation, and elbow
// bend, for the top and the bottom hand. With the bat, his shoulders and these
// upper arm slopes the joints leave little choice (degrees).
export const BUNT_ARMS = [[95, 78, 0, 8, 80], [125, 45, -15, 0, 85]]
export const BUNT_SLOPES = [-50, -20]
// The middle of his top hand, from the end of the knob: where the barrel begins (m).
export const HIGH_GRIP = 0.45

// The bunt as review.js gives a swing: when it starts, meets the ball and ends.
// He runs with a ball he meets. After a miss, a bat pulled back, and a foul that
// he does not run on, the recording takes the bat back to his stance.
export function buntTiming(play) {
  const { bunt, contact, call } = play.pitch ?? {}
  if (!bunt || !play.bat.length) return null
  const finish = play.bat.at(-1)[0]
  const goes = leaves(play.actors.find((a) => a.id === play.batter)?.track)
  const runs = contact != null && call !== 'FoulTip' && goes != null
  return { launch: bunt.turns, contact: contact ?? bunt.contact, finish, take: false, checked: !runs, stopped: true, goes, bunt }
}

// He pulls the bat back from a ball, and turns back with it. If he stays in the
// box he goes back into his stance with the bat.
const home = ({ bunt, checked }, t) => checked ? 1 - ease(t, ...bunt.home) : 1
const pulled = (timing, t) => home(timing, t) *
  (timing.bunt.back == null ? 1 : 1 - 0.5 * ease(t, timing.bunt.back, timing.bunt.back + BACK_S))
// How far he has turned to the pitcher, 0 to 1.
export const squared = (timing, t) => ease(t, timing.launch, timing.launch + SQUARES_S) * pulled(timing, t)
// His feet turn with him, and stay when he pulls the bat back: how far they
// have turned, and how high the front one is on its step.
export function feet(timing, t) {
  const [from, to] = timing.bunt.home
  const back = timing.checked ? clamp((t - from) / (to - from), 0, 1) : 0
  const u = back ? 1 - back : clamp((t - timing.launch) / SQUARES_S, 0, 1)
  return { turned: ease(u, 0, 1), up: PIVOTS.lifts * Math.sin(Math.PI * u) ** 2 }
}
// The top hand goes up the bat a moment later, once the bat comes down.
export const slidUp = (timing, t) => ease(t, timing.launch + 0.04, timing.launch + 0.3) * pulled(timing, t)

// He goes with his whole body to where the bat must be: down with his knees for
// a low pitch, over the plate for a far one. Where his hands are best, from the
// base of his neck: this far in front of his chest and below it (m).
const HANDS = { front: 0.38, below: 0.15 }
// How near to a shoulder and how far from it a hand works well, for his size (m).
const REACHES = [0.45, 0.575]
// How much of the way his hips go with his chest, level and down.
const HIPS = [0.4, 0.55]
const soft = (x, most) => most * Math.tanh(x / most)

// He pushes the bat at the ball with his arms, and his body comes after it: how
// far the bat is ahead of him. The two times are estimates (s).
const PUSH_S = 0.12
const COMES_AFTER_S = 0.25
const RAISES = 0.8
export function pushedOut(play, { bunt, contact, checked }, t) {
  if (bunt.back != null || t <= contact - PUSH_S) return new V()
  const at = (s) => batAt(play.bat, s).position
  const ahead = at(Math.min(t, contact)).sub(at(contact - PUSH_S)).multiplyScalar(1 - ease(t, contact, contact + COMES_AFTER_S))
  // As he goes his arms bring it up to his chest, and his knees stay bent.
  if (!checked) ahead.z += RAISES * Math.max(0, at(Math.max(t, contact)).z - at(contact).z)
  return ahead
}

// Moves neck and pelvis for the two hands on the bat. `ahead`: how
// far they are ahead of him. `half`: from his neck to a shoulder.
export function goWithBat(neck, pelvis, chest, hands, ahead, half, stature, weight) {
  if (weight <= 0) return
  const front = forward(chest)
  const best = hands[0].clone().add(hands[1]).multiplyScalar(0.5).sub(ahead).addScaledVector(front, -HANDS.front)
  best.z += HANDS.below
  const way = best.sub(neck)
  const level = way.clone().setZ(0)
  const far = level.length()
  const move = new V(0, 0, soft(0.85 * way.z, 0.3))
  if (far > 1e-6) move.addScaledVector(level, soft(0.4 * far, 0.2) / far)
  const to = neck.clone().add(move)
  for (let k = 0; k < 12; k++)
    for (const [i, side] of [[0, -1], [1, 1]]) {
      const span = hands[i].clone().sub(to).addScaledVector(across(chest), -side * half)
      const d = span.length()
      to.addScaledVector(span, 0.5 * (d - clamp(d, REACHES[0] * stature, REACHES[1] * stature)) / d)
    }
  move.copy(to).sub(neck).multiplyScalar(weight)
  neck.add(move)
  pelvis.add(new V(move.x * HIPS[0], move.y * HIPS[0], Math.min(0.02, move.z * HIPS[1])))
}
