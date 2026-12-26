import { profile } from './profiles.js'
import { leavesSign } from './delivery.js'
import { clamp, ease } from './motion.js'
import { playStart, shakesOff } from './swing.js'

// The catcher calls the pitch and the pitcher answers (#233). Since 2022 a
// big-league catcher presses it on a small keypad on his glove forearm, and
// the pitcher hears it in his cap (MLB.com). The recording has none of this.
// No source gave the times: they are estimates, in seconds from the moment the
// catcher starts, with a second round when the pitcher does not want the pitch.
export const SIGN = Object.freeze({
  // His hand comes to the keypad, presses three times and goes away again.
  bring: [0, 0.3],
  presses: [0.36, 0.48, 0.6],
  away: [0.67, 0.99],
  // The answer: down and up, or side to side.
  nod: [0.66, 1.08],
  shake: [0.66, 1.16],
  // After a shake of the head the catcher presses again.
  again: 0.86,
  // How far the pitcher's head moves, in radians.
  down: 0.32,
  side: 0.36,
})

const role = (actor) => (actor.fielding ? actor.id & 127 : 0)
const plans = new WeakMap()

// When the catcher starts, and how many times he calls a pitch. Null if the
// pitcher is already on his way: old recordings start too late for a sign.
export function signPlan(play) {
  if (!plans.has(play)) plans.set(play, plan(play))
  return plans.get(play)
}
function plan(play) {
  if (!play.pitch && !play.batter) return null
  const pitcher = play.actors?.find((a) => role(a) === 1)
  if (!pitcher || !play.actors.some((a) => role(a) === 2)) return null
  const start = playStart(play)
  const room = leavesSign(play, pitcher, profile(pitcher)) - start
  const need = SIGN.nod[1]
  if (room < 0.75 * need) return null
  const rounds = shakesOff(play) && room >= 0.86 * (SIGN.again + need) ? 2 : 1
  const all = (rounds - 1) * SIGN.again + need
  // A quick pitcher gets the same sign in a little less time.
  return { start, rounds, pace: Math.min(1, room / all) }
}

const clock = ({ start, pace }, t) => (t - start) / pace

// The catcher: how much of his arms the sign has, and how hard he presses.
export function callAt(play, t) {
  const sign = signPlan(play)
  if (!sign) return { hold: 0, press: 0 }
  const s = clock(sign, t)
  const last = (sign.rounds - 1) * SIGN.again
  const hold = ease(s, ...SIGN.bring) * (1 - ease(s, last + SIGN.away[0], last + SIGN.away[1]))
  let press = 0
  for (let i = 0; i < sign.rounds; i++)
    for (const at of SIGN.presses) press += (1 - ease(Math.abs(s - i * SIGN.again - at), 0, 0.065))
  return { hold, press: clamp(press, 0, 1) }
}

// The pitcher's head: `down` for the nod, `side` for the shake.
export function answerAt(play, t) {
  const sign = signPlan(play)
  if (!sign) return { down: 0, side: 0 }
  const s = clock(sign, t)
  const wave = ([from, to], beats) => {
    const u = clamp((s - from) / (to - from), 0, 1)
    return Math.sin(Math.PI * u) * Math.sin(2 * Math.PI * beats * u)
  }
  const last = (sign.rounds - 1) * SIGN.again
  const nod = SIGN.nod.map((v) => v + last)
  const u = clamp((s - nod[0]) / (nod[1] - nod[0]), 0, 1)
  return {
    down: SIGN.down * Math.sin(Math.PI * ease(u, 0, 1)) ** 2,
    side: sign.rounds > 1 ? SIGN.side * wave(SIGN.shake, 1.5) : 0,
  }
}
