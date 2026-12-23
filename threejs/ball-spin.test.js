import test from 'node:test'
import assert from 'node:assert/strict'
import { Quaternion, Vector3 } from 'three'
import { orientBall } from './ball-spin.js'
import { bounceMarks } from './ball-bounce.js'
import { validateReplay } from './validate.js'
import { exportReplay } from './replay-fixtures.js'

const x = new Vector3(1, 0, 0), y = new Vector3(0, 1, 0), z = new Vector3(0, 0, 1)
function close(a, b) {
  assert.ok(a.distanceTo(b) < 1e-9, a.toArray() + ' expected ' + b.toArray())
}

test('spin uses rad/s about simulation axes and composes at the instant of contact', () => {
  const q = new Quaternion()
  const spin = [[0, .25, [Math.PI, 0, 0]], [.25, .5, [0, -Math.PI, 0]]]
  const at = t => {
    orientBall(q, spin, t)
    return y.clone().applyQuaternion(q)
  }
  const halfway = new Vector3(0, Math.SQRT1_2, Math.SQRT1_2)
  close(at(.25), halfway)
  close(at(.5), new Vector3(-.5, Math.SQRT1_2, .5))
  close(at(.3), halfway.clone().applyAxisAngle(y, -.05 * Math.PI))
  close(at(.25), halfway)
  close(at(-1), y)
})

test('no spin before release, on old saves or between measured flights', () => {
  const q = new Quaternion()
  const spin = [[1, 1.25, [0, 0, 2 * Math.PI]], [2, 2.5, [0, 0, 0]], [3, 4, [Math.PI, 0, 0]]]
  for (const [t, known] of [[1, true], [1.25, false], [2.2, true], [2.99, false], [3, true], [4, false]]) {
    assert.equal(orientBall(q, spin, t), known)
    if (t >= 1.25 && t <= 3) close(x.clone().applyQuaternion(q), y)
  }
  for (const list of [spin, [], undefined]) {
    q.setFromAxisAngle(z, 1)
    assert.equal(orientBall(q, list, .8), false)
    assert.deepEqual(q, new Quaternion())
  }
})

test('all measured flights turn at their exported rate and direction on either side of a seek', () => {
  const { plays } = exportReplay(1)
  let turns = 0
  for (const play of plays) {
    for (const [start, end, omega] of play.ballSpin) {
      const axis = new Vector3(...omega)
      if (!axis.length()) continue
      const dt = Math.min((end - start) / 2, .001)
      const initial = new Quaternion(), later = new Quaternion()
      assert.ok(orientBall(later, play.ballSpin, start + dt))
      assert.ok(orientBall(initial, play.ballSpin, start))
      const step = later.multiply(initial.invert())
      const angle = dt * axis.length()
      for (const v of [x, y, z]) close(v.clone().applyQuaternion(step), v.clone().applyAxisAngle(axis.normalize(), angle))
      turns++
    }
  }
  assert.ok(turns > 0)
})

test('malformed spin cannot corrupt a frame, but empty or missing spin is valid', async () => {
  const game = exportReplay(1)
  for (const bad of [{}, [null], [[0, 1, [0, NaN, 0]]], [[1, 1, [0, 1, 0]]],
    [[0, 2, [0, 0, 0]], [1, 3, [1, 0, 0]]]]) {
    const replay = { ...game, plays: game.plays.map(p => ({ ...p, ballSpin: bad })) }
    assert.ok((await validateReplay(replay)).errors.some(e => e.includes('ball spin')))
  }
  for (const ballSpin of [[], undefined]) {
    const replay = { ...game, plays: game.plays.map(p => ({ ...p, ballSpin })) }
    assert.ok((await validateReplay(replay)).ok)
  }
})

const park = {
  base: 27.432, dirt: 28.956, cut: 3.9624, rubber: 18.5166,
  moundRadius: 2.7432, mound: 17.9832, homeRadius: 3.9624,
  fence: [[-70,75],[0,120],[70,75]], height: 3,
}
const spin = [[0, .4, [10, 0, 0]], [.4, .5, [-120, 0, 0]]]
function hit(y, height, dy, dz) {
  return { ballSpin: spin, ball: [
    [.4, [0, y-1, height+.5], [0, 10, -5]],
    [.5, [0, y, height], [0, 0, 0]],
    [.6, [0, y+dy, height+dz], [0, dy*10, dz*10]],
  ] }
}

test('dust follows dirt and warning track hits, a scuff follows only low ground travel', () => {
  for (const [y, dirt] of [[2, true], [12, false], [119, true]]) {
    const play = hit(y, .037, 1, 0)
    const [mark] = bounceMarks(play, .4, [], park)
    assert.equal(mark.at, .5)
    assert.equal(mark.dirt, dirt)
    assert.ok(mark.scuff)
    assert.deepEqual(bounceMarks(play, .4, [{at: .5}], park), [])
    assert.deepEqual(bounceMarks({ ...play, ballSpin: [] }, .4, [], park), [])
    const hop = hit(y, .037, 1, .2)
    hop.ballSpin = [...spin, [.5, .6, [-240, 0, 0]]]
    const marks = bounceMarks(hop, .4, [], park)
    assert.equal(marks.length, Number(dirt))
    if (dirt) assert.equal(marks[0].scuff, false)
  }
})

test('the outgoing trail restarts on a wall reversal but continues over the fence', () => {
  for (const dy of [-1, 1]) {
    const play = hit(120, dy > 0 ? 4 : 2, dy, .1)
    play.ballSpin = [...spin, [.5, .6, [-200, 0, 0]]]
    assert.deepEqual(bounceMarks(play, .4, [], park), dy < 0 ? [{ at: .5, wall: true }] : [])
  }
})
