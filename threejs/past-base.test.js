import test from 'node:test'
import assert from 'node:assert/strict'
import { Vector3 as V } from 'three'
import { cleatRise } from './cleat.js'
import { hitterIntoBase, playerPose } from './defense.js'
import { bagOffset } from './motion.js'
import { pastBases, withoutReturn } from './past-base.js'

const base = 27.432
const d = base / Math.SQRT2
const bags = { 2: new V(0, 2 * d, 0), 3: new V(-d, d, 0) }
const from = { 2: new V(d, d, 0), 3: new V(0, 2 * d, 0) }
const [STOP, BACK] = [4, 5.8]

// He runs in from the base before, stops `past` metres past the middle of this one
// and is back on it at BACK.
function stops(no, past, id = 256) {
  const dir = bags[no].clone().sub(from[no]).normalize()
  const track = []
  for (let t = 0; t <= 9.001; t += 0.05) {
    let s
    if (t < STOP) {
      const left = STOP - t
      // Top speed, then an even braking over the last 2 s.
      s = past - (left < 2 ? (3.5 * left * left) / 2 : 7 + 7 * (left - 2))
    } else {
      const u = Math.min(1, Math.max(0, (t - STOP - 0.8) / (BACK - STOP - 0.8)))
      s = past * (1 - u * u * (3 - 2 * u))
    }
    track.push([t, bags[no].clone().addScaledVector(dir, s).toArray(), 0])
  }
  const runner = { id, fielding: false, track }
  return { runner, dir, play: { ball: [[0, [0, 0, 0], [0, 0, 0]]], duration: 9, actors: [runner], catches: [] } }
}

const onBag = ({ ankle, toe }) =>
  cleatRise({ ankle: ankle.clone().setZ(0.092), toe, heel: 0, bank: 0 }, bagOffset(ankle, base)) > 0.05

test('he keeps a foot on the base as his body goes past it and comes back', () => {
  for (const no of [2, 3]) for (const past of [0.2, 0.35, 0.5]) for (const id of [256, 259]) {
    const { play, runner } = stops(no, past, id)
    const [gone, ...more] = pastBases(runner.track, base)
    assert.equal(more.length, 0)
    for (let t = gone.over + 0.05; t < gone.back; t += 0.02) {
      const { legs } = playerPose(play, runner, t, 0.3, [], base)
      assert.ok(legs.some((leg) => onBag(leg) && leg.ankle.z < 0.32), `base ${no}, ${past} m past: no foot on it at ${t.toFixed(2)}`)
    }
  }
})

test('he goes back to it without a turn', () => {
  for (const no of [2, 3]) {
    const { play, runner } = stops(no, 0.45)
    const faces = (t) => playerPose(play, runner, t, 0.3, [], base).hips
    for (let t = STOP; t < BACK + 1; t += 0.05) assert.ok(Math.abs(faces(t) - faces(STOP)) < 0.35, `he turns at ${t.toFixed(2)}`)
  }
})

test('one who runs over a base, or stops on the middle of it, has no way back', () => {
  const { runner } = stops(2, 0)
  assert.deepEqual(pastBases(runner.track, base), [])
  assert.equal(withoutReturn(runner.track, base), runner.track)
  const over = [[0, from[2].toArray(), 0], [3.4, bags[2].toArray(), 0], [3.5, [-0.4, 2 * d - 0.4, 0], 0], [6.8, bags[3].toArray(), 0]]
  assert.deepEqual(pastBases(over, base), [])
})

// The hitter is drawn right-handed and turned over from side to side if he bats left.
test('a left-handed hitter slides into the base head first, not beside it', () => {
  for (const no of [2, 3]) {
    const dir = bags[no].clone().sub(from[no]).normalize()
    const [start, at, end] = [3, 3.43, 3.5]
    const track = [[0, from[no].toArray(), 0]]
    for (let i = 0; i <= 10; i++) track.push([start + ((end - start) * i) / 10, bags[no].clone().addScaledVector(dir, -3.4 * (1 - i / 10) ** 1.5).toArray(), 0])
    track.push([8, bags[no].toArray(), 0])
    const turned = ([x, ...rest]) => [-x, ...rest]
    const slide = { runner: 256, base: no, start, at, end, up: end + 1.5, headFirst: true, spot: bags[no].toArray() }
    const actor = { id: 256, fielding: false, track }
    const play = { batter: 256, ball: [[0, [0, 0, 0], [0, 0, 0]]], duration: 8, actors: [actor], catches: [], slides: [slide] }
    const standing = (t) => ({
      ...playerPose({ ...play, slides: [] }, { ...actor, track: track.map(([s, p, yaw]) => [s, turned(p), yaw]) }, t, 0.3, [], base),
      mirror: -1,
    })
    for (const t of [at + 0.02, at + 0.2]) {
      const { arms } = hitterIntoBase(standing(t), play, actor, t, standing)
      const near = Math.min(...arms.map(({ hand }) => Math.hypot(-hand.x - bags[no].x, hand.y - bags[no].y)))
      assert.ok(near < 0.15, `base ${no}: his hand is ${near.toFixed(2)} m from it`)
    }
  }
})
