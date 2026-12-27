// The legs have their frame-by-frame check in joints.test.js. This is the same
// check for shoulders, elbows, wrists, hands and trunk (#228). Sources for the
// limits: MOTION-REFERENCES.md, "Arms and trunk".
import test from 'node:test'
import assert from 'node:assert/strict'
import { bodyAngles } from './body-angles.js'
import { momentAt, stagedPlay } from './moment.js'
import { fitMound } from './mound.js'
import { exportReplay, wholeGame } from './replay-fixtures.js'
import { review } from './review.js'

// For each measure: the range a man should keep to, the most time any of them
// may be out of it, as a share. Bones and backs do not stretch, so those also
// have a range that nothing drawn may leave.
// Degrees, metres, or a share of the man's own size (body-angles.js).
const TRUNK = {
  'trunk length': [[0.9, 1.1], 0.002, [0.8, 1.17]],
  'trunk twist': [[-55, 55], 0.001, [-65, 65]],
  'trunk sideways': [[-40, 40], 0.0005],
}
const ARMS = {
  'upper arm length': [[0.92, 1.1], 0.0005, [0.9, 1.13]],
  'forearm length': [[0.92, 1.1], 0.0005, [0.9, 1.13]],
  'shoulder pulled': [[0, 0.06], 0.0004, [0, 0.25]],
  'elbow bend': [[0, 147], 0, [0, 147]],
  'arm behind': [[-90, 60], 0.0015],
  'arm crossing': [[-90, 50], 0.0005],
  'palm up': [[-95, 100], 0.002],
  'wrist toward palm': [[-70, 75], 0.0005],
  'wrist toward thumb': [[-47, 43], 0.001],
  'hand in shirt': [[-Infinity, 0.03], 0.0005],
  'forearm in shirt': [[-Infinity, 0.05], 0.001],
  'elbow in shirt': [[-Infinity, 0.06], 0.001],
  'hand in leg': [[-Infinity, 0.04], 0.001],
  'forearm in leg': [[-Infinity, 0.06], 0.006],
  'hand in head': [[-Infinity, 0.01], 0.0003],
  'forearm in head': [[-Infinity, 0.01], 0.0003],
}

const isCatcher = (actor) => actor.fielding && (actor.id & 127) === 2

// Some angles say nothing in some poses.
function counts(name, m, actor, mitt) {
  // With the hand bent right back, or right in, the forearm's turn and the
  // wrist's sideways bend are the same turn.
  if (name === 'palm up' || name === 'wrist toward thumb') {
    if (Math.abs(m['wrist toward palm']) > 70) return false
    // A catcher's mitt low in front of him is drawn with the forearm turned
    // farther than it goes. The mitt hides it.
    if (name === 'palm up' && isCatcher(actor) && mitt) return false
  }
  return true
}

// Who has something to do. On a pitch that is not hit, most men only stand.
function busy(play) {
  if (play.pitch?.call === 'InPlay') return play.actors
  return play.actors.filter((actor) => actor.id === play.batter ||
    (actor.fielding && (actor.id & 127) <= 2) ||
    actor.track.some(([, [x, y]]) => Math.hypot(x - actor.track[0][1][0], y - actor.track[0][1][1]) > 1))
}

// These men, `hz` times a second. `each` sees every pose.
function measure(plays, park, hz, men, each) {
  const tally = new Map()
  const see = (name, value, limits, where) => {
    if (!tally.has(name)) tally.set(name, { limits, seen: 0, out: 0, least: [Infinity], most: [-Infinity] })
    const row = tally.get(name)
    const [low, high] = limits[0]
    row.seen++
    if (!(value >= low && value <= high)) row.out++
    if (value < row.least[0]) row.least = [value, where]
    if (value > row.most[0]) row.most = [value, where]
  }
  for (const [raw, next] of plays) {
    const play = stagedPlay(raw, park, next)
    const info = review(play)
    const actors = men(play)
    const frames = Math.floor((play.duration + 0.5) * hz)
    for (let i = 0; i <= frames; i++) {
      const t = i / hz - 0.5
      const moment = momentAt(play, t, info, park)
      for (const actor of actors) {
        const pose = moment.poseOf(actor)
        // As he is drawn: the mound lifts the man, but not the pitch.
        fitMound(pose, park, t)
        const body = bodyAngles(pose, actor)
        const where = `play ${raw.index} (${raw.summary}), man ${actor.id} at ${t.toFixed(2)} s`
        for (const [name, limits] of Object.entries(TRUNK)) see(name, body.trunk[name], limits, where)
        body.arms.forEach(({ m }, side) => {
          for (const [name, limits] of Object.entries(ARMS))
            if (counts(name, m, actor, side === pose.gloveArm)) see(name, m[name], limits, `${where}, ${side ? 'right' : 'left'} arm`)
        })
        each?.({ play, info, actor, pose, body, t, where })
      }
    }
  }
  return tally
}

function check(tally) {
  for (const [name, { limits: [usual, share, never = [-Infinity, Infinity]], seen, out, least, most }] of tally) {
    assert.ok(seen && !Number.isNaN(least[0] + most[0]), `${name} is not a number`)
    assert.ok(least[0] >= never[0], `${name} ${least[0].toFixed(2)}, never less than ${never[0]}: ${least[1]}`)
    assert.ok(most[0] <= never[1], `${name} ${most[0].toFixed(2)}, never more than ${never[1]}: ${most[1]}`)
    assert.ok(out <= share * seen,
      `${name} is outside ${usual.join(' to ')} for ${(100 * out / seen).toFixed(2)}% of the time (at most ${(100 * share).toFixed(2)}%). ` +
      `Least ${least[0].toFixed(2)}: ${least[1]}. Most ${most[0].toFixed(2)}: ${most[1]}`)
  }
}

test('arms and trunk of every man stay in reach, 60 times a second, in the default reel', () => {
  const { park, plays } = exportReplay(1)
  const tally = measure(plays.map((play, i) => [play, plays[i + 1]]), park, 60, (play) => play.actors)
  check(tally)
})

for (const seed of [2, 3]) {
  test(`arms and trunk of every man stay in reach in game ${seed}`, () => {
    const { park, plays } = wholeGame(seed)
    const seen = { swings: 0, holds: 0, behind: 0, caught: 0, takes: 0 }
    const boxes = new Set()
    const tally = measure(plays.map((play, i) => [play, plays[i + 1]]), park, 30, busy, ({ play, info, actor, body, pose, t, where }) => {
      const { batting, events } = info
      if (actor.id === play.batter && play.pitch?.call === 'InPlay' && t > batting.contact + 0.2 && t < batting.finish) {
        // As the bat comes round, the top elbow hangs under the line from
        // shoulder to hand. Up over it, that arm looks wrung out.
        const { cap, elbow, wrist } = body.arms[0]
        const line = wrist.clone().sub(cap).normalize()
        const down = body.frame.up.clone().negate()
        down.addScaledVector(line, -down.dot(line)).normalize()
        const drop = elbow.clone().sub(cap).dot(down)
        assert.ok(drop > -0.05, `top elbow ${(-100 * drop).toFixed(0)} cm over the line to his hand: ${where}`)
        boxes.add(pose.mirror)
        seen.swings++
      }
      if (isCatcher(actor) && events[0]?.receive && Math.abs(t - events[0].at) < 0.05) seen.caught++
      if (actor.id === play.batter && batting?.take) seen.takes++
      // Some recordings stop with the ball in a man's glove while he is still
      // on the move. He takes it with him.
      const last = play.ball.at(-1)[0]
      if (t > last + 0.1 && events.at(-1)?.actor === actor && events.at(-1).throwAt == null && !events.at(-1).reachOnly) {
        seen.holds++
        if (body.arms.some(({ m }) => m['shoulder pulled'] > 0.08)) seen.behind++
      }
    })
    assert.ok(seen.swings && seen.holds && boxes.size === 2, 'no swing from each box, or nobody holds the ball at the end')
    assert.ok(seen.caught && seen.takes, 'no pitch caught, or none taken')
    assert.ok(seen.behind < 0.02 * seen.holds, `arms left behind with the ball in ${seen.behind} of ${seen.holds} pictures`)
    check(tally)
  })
}
