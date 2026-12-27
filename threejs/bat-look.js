import { Quaternion, Vector3 as V } from 'three'
import { ease } from './axes.js'
import { BOTTOM_GRIP, TOP_GRIP } from './grips.js'

// The bat as it is drawn. From the first moments of the swing until the ball is
// well away it is the bat of the game, to the millimetre. Before and after that
// it decides nothing. The game waits with the hands at the chest and the barrel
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

// A bunt leaves that place slowly, and comes back to it if he stays in the box.
const TURNS_S = 0.24
const waitsToBunt = ({ turns, home }, t, end) =>
  1 - ease(t, turns, turns + TURNS_S) + (end > home[0] ? ease(t, ...home) : 0)

const looks = new WeakMap()
export function drawnBat(play) {
  const track = play.bat
  if (!track?.length) return track
  if (!looks.has(track)) {
    const start = starts(track)
    const contact = meets(play)
    const bunt = play.pitch?.bunt
    looks.set(track, track.map((knot) => {
      const [t, knob, turn, ...rest] = knot
      const waits = bunt ? waitsToBunt(bunt, t, track.at(-1)[0]) : 1 - ease(t, start + JOINS[0], start + JOINS[1])
      const ends = bunt ? 0 : ease(t, contact + LEAVES[0], contact + LEAVES[1])
      if (!waits && !ends) return knot
      const rotation = new Quaternion(...turn)
      const position = new V(...knob)
      const barrel = X.clone().applyQuaternion(rotation)
      const hands = position.clone().addScaledVector(barrel, HANDS)
      const lift = barrel.clone().cross(UP).normalize()
      rotation.premultiply(new Quaternion().setFromAxisAngle(X, -WAITS.tip * rad * waits))
        .premultiply(new Quaternion().setFromAxisAngle(lift, ENDS.barrel * rad * ends))
      hands.z += WAITS.up * waits + ENDS.up * ends
      hands.y -= WAITS.back * waits
      position.copy(hands).addScaledVector(X.clone().applyQuaternion(rotation), -HANDS)
      return [t, position.toArray(), rotation.toArray(), ...rest]
    }))
  }
  return looks.get(track)
}
