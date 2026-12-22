import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Group, Object3D, Vector3 } from 'three'
import { ballShadow } from './ball-shadow.js'
import { BALL_RADIUS, ballFlight } from './ball-trail.js'
import { moundHeight } from './mound.js'

const { park } = JSON.parse(readFileSync('public/replay.json'))
const timing = { contact: 0.4 }
const eye = new Vector3(0, -40, 35)

function setup() {
  const world = new Group()
  const update = ballShadow(world, park)
  const ball = new Object3D()
  const draw = (flight = { start: timing.contact }) => update(ball, flight, timing, eye, 1, 720)
  return { draw, ball, shadow: world.children[0] }
}

test('only a visible batted ball replaces the lighting shadow, including after a seek', () => {
  const { ball, draw, shadow } = setup()
  const play = { ball: [[0], [5]] }
  const events = [{ at: 1, reachOnly: true }, { at: 2, throwAt: 3 }]
  for (const [t, visible] of [[0, false], [0.4, true], [1.5, true], [2, false], [3, false], [1, true]]) {
    draw(ballFlight(play, t, { timing, events }))
    assert.equal(shadow.visible, visible)
    assert.equal(ball.castShadow, !visible)
  }
  ball.visible = false
  draw()
  assert.equal(shadow.visible, false)
})

test('the edge softens with height while the centre stays visible in wide shots', () => {
  const { ball, draw, shadow } = setup()
  const { position, color } = shadow.geometry.attributes
  const alpha = (x) => {
    for (let i = 0; i < position.count; i++)
      if (position.getX(i) === x && position.getY(i) === 0) return color.getW(i)
    assert.fail('Missing shadow sample')
  }
  let previous = Infinity
  for (const height of [0, 1, 6, 25, 50]) {
    ball.position.set(8, 60, height + BALL_RADIUS)
    draw()
    assert.ok(alpha(0) * shadow.material.opacity > 0.45)
    assert.equal(alpha(0.5), 0)
    assert.ok(alpha(0.375) < previous)
    previous = alpha(0.375)
    assert.ok(shadow.scale.y * 720 / eye.distanceTo(shadow.position) >= 5.99)
  }
})

test('the footprint tracks the ball and conforms to the mound', () => {
  const { ball, draw, shadow } = setup()
  for (const y of [park.mound - 1, park.mound, park.mound + 10]) {
    ball.position.set(0, y, 1)
    draw()
    assert.equal(shadow.position.x, 0)
    assert.equal(shadow.position.y, y)
    const { position } = shadow.geometry.attributes
    for (let i = 0; i < position.count; i++) {
      const p = shadow.localToWorld(new Vector3().fromBufferAttribute(position, i))
      assert.ok(Math.abs(p.z - moundHeight(p.x, p.y, park) - 0.003) < 1e-6)
    }
  }
})
