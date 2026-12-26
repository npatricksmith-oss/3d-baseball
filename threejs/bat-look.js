import { Quaternion, Vector3 as V } from 'three'
import { ease } from './axes.js'
import { BOTTOM_GRIP, TOP_GRIP } from './grips.js'

// The bat as it is drawn. From 0.03 s before contact until the ball is well
// away it is the bat of the game, to the millimetre. Before and after that it
// decides nothing. The game waits with the hands at the chest and the barrel
// straight up, and finishes with the barrel hanging behind his back.
// Major leaguers wait with their hands behind the back shoulder and the barrel
// tipped over the head toward the pitcher, and finish with their hands at the
// height of the head and the barrel up (MOTION-REFERENCES.md, "The whole swing next
// to real hitters"). Metres and degrees.
const WAITS = { up: -0.02, back: 0.1, tip: 24 }
const ENDS = { up: 0.02, barrel: 26 }
// His hands leave that place as the swing starts and are on the game's path
// this long after. They leave it again this long after contact. Seconds.
const JOINS = [-0.03, 0.05]
const LEAVES = [0.09, 0.24]
// As the barrel comes down from his shoulder, the game carries the hands high
// and close to the chest. Major leaguers drop them first and swing them round
// clear of the body, so the hands are drawn this much lower and farther out,
// most of all halfway round. It follows the turn of the barrel and not the
// clock: a checked swing keeps the place where it stops. He is on the game's
// path again when the barrel is ROUND degrees round (270 is straight back at
// the catcher, 360 across the plate), and at the latest METS seconds before
// contact.
const SWEEP = { down: 0.1, out: 0.1 }
const METS = 0.03
const ROUND = 295
// Faster than this his hands are swinging, in metres a second.
const SWINGS = 0.8

const rad = Math.PI / 180
const HANDS = (BOTTOM_GRIP + TOP_GRIP) / 2
const X = new V(1, 0, 0)
const UP = new V(0, 0, 1)

// When his hands start, or never on a pitch he takes.
function starts(track) {
  for (let i = 1; i < track.length; i++) {
    const [[before, a], [t, b]] = [track[i - 1], track[i]]
    if (t > before && Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]) > SWINGS * (t - before)) return before
  }
  return Infinity
}

const meets = (play) =>
  play.ball?.find(([t], i) => i && t === play.ball[i - 1][0])?.[0] ?? play.pitch?.swing?.[1] ?? Infinity

// How far round the barrel is, 90 to 450, the same for both boxes: 360 points
// straight across the plate.
function round(barrel, side) {
  const angle = Math.atan2(barrel.y, -barrel.x * side) / rad
  return angle < 90 ? angle + 360 : angle
}

const looks = new WeakMap()
export function drawnBat(play) {
  const track = play.bat
  if (!track?.length) return track
  if (!looks.has(track)) {
    const start = starts(track)
    const contact = meets(play)
    const side = Math.sign(track[0][1][0]) || 1
    const turned = (turn) => round(X.clone().applyQuaternion(new Quaternion(...turn)), side)
    const at = (time) => turned((track.findLast(([t]) => t <= time) ?? track[0])[2])
    const from = at(start)
    const to = track.at(-1)[0] < contact ? ROUND : Math.min(ROUND, at(contact - METS))
    const middle = (from + to) / 2
    looks.set(track, track.map((knot) => {
      const [t, knob, turn, ...rest] = knot
      const waits = 1 - ease(t, start + JOINS[0], start + JOINS[1])
      const ends = ease(t, contact + LEAVES[0], contact + LEAVES[1])
      const now = t > start && t < contact ? turned(turn) : from
      const sweeps = ease(now, from, middle) * (1 - ease(now, middle, to))
      if (!waits && !ends && !sweeps) return knot
      const rotation = new Quaternion(...turn)
      const position = new V(...knob)
      const barrel = X.clone().applyQuaternion(rotation)
      const hands = position.clone().addScaledVector(barrel, HANDS)
      const lift = barrel.clone().cross(UP).normalize()
      rotation.premultiply(new Quaternion().setFromAxisAngle(X, -WAITS.tip * rad * waits))
        .premultiply(new Quaternion().setFromAxisAngle(lift, ENDS.barrel * rad * ends))
      hands.z += WAITS.up * waits + ENDS.up * ends
      hands.y -= WAITS.back * waits
      hands.z -= SWEEP.down * sweeps
      hands.x -= SWEEP.out * side * sweeps
      position.copy(hands).addScaledVector(X.clone().applyQuaternion(rotation), -HANDS)
      return [t, position.toArray(), rotation.toArray(), ...rest]
    }))
  }
  return looks.get(track)
}
