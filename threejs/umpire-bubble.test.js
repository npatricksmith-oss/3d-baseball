import assert from 'node:assert/strict'
import test from 'node:test'
import { PerspectiveCamera, Vector3 as V } from 'three'
import { bubbleFrame, bubblePlace } from './umpire-bubble.js'
import { activeCall, umpireSignals } from './umpires.js'

const speaker = { x: 160, y: 100, left: 145, right: 175, top: 80, bottom: 160 }
const above = { left: 159, right: 161, top: 16, bottom: 70 }
const left = { left: 70, right: 142, top: 105, bottom: 115 }
const right = { left: 180, right: 225, top: 98, bottom: 107 }

test('a call points down, moves beside the umpire when blocked, and yields to players on both sides', () => {
  const place = (...boxes) => bubblePlace(speaker, [speaker, ...boxes], 320, 220, 80, 36)
  assert.equal(place().tail, 'down')
  assert.equal(place(above).tail, 'right')
  assert.equal(place(above, left).tail, 'left')
  assert.equal(place(above, left, right), null)
  assert.deepEqual(place(), place(right))
})

test('no bubble for a missing or offscreen umpire or when the picture leaves too little room', () => {
  for (const who of [null, { ...speaker, x: -1 }, { ...speaker, y: 221 }]) {
    assert.equal(bubblePlace(who, [], 320, 220, 80, 36), null)
  }
  assert.equal(bubblePlace(speaker, [], 320, 220, 318, 36), null)
})

test('near a cropped head the bubble can slide along the top edge to clear a nearby hand', () => {
  const ump = { ...speaker, y: 6, top: -5 }
  const hand = { left: 130, right: 158, top: 0, bottom: 15 }
  assert.equal(bubblePlace(ump, [ump, hand], 320, 220, 80, 36).tail, 'left')
  const box = bubblePlace(ump, [ump, hand, { ...hand, left: 195, right: 230 }], 320, 220, 80, 36)
  assert.equal(box.y, 5)
  assert.equal(box.tail, 'right')
  assert.ok(box.x + 80 <= hand.left - 3)
})

const ball = { visible: false }
function figure(x = 0, z = 0) {
  return {
    mirror: 1, neck: new V(x, 0, 1.6 + z), pelvis: new V(x, 0, 1 + z),
    arms: [-1, 1].map(side => ({
      shoulder: new V(x + .2 * side, 0, 1.5 + z),
      elbow: new V(x + .3 * side, 0, 1.9 + z),
      hand: new V(x + .5 * side, 0, 2.2 + z),
    })),
    legs: [-1, 1].map(side => ({
      knee: new V(x + .1 * side, 0, .5 + z), ankle: new V(x + .2 * side, 0, .1 + z),
    })),
  }
}

test('the tail clears the raised hands, other players, ball and runner inset on wide and narrow views', () => {
  for (const [width, height] of [[1200, 630], [390, 600], [844, 224]]) {
    const camera = new PerspectiveCamera(40, width / height, .1, 300)
    camera.position.set(0, 1.7, 10)
    camera.updateMatrixWorld()
    const frame = bubbleFrame(camera, width, height, 0)
    frame.actor({ umpireRole: 1 }, figure(3))
    assert.equal(frame.place(80, 36, ball, []), null)
    frame.actor({ umpireRole: 0 }, figure())
    const top = frame.place(80, 36, ball, [])
    assert.equal(top.tail, 'down')
    const y = new V(0, 2.2, 0).project(camera).y
    assert.ok(top.y + 36 < (1 - y) * height / 2)
    const inset = { x: top.x, y: height - top.y - 36, w: 80, h: 36 }
    assert.notEqual(frame.place(80, 36, ball, [], inset).y, top.y)
    frame.actor({ fielding: true }, { ...figure(1.3), mirror: -1 })
    const viewY = 1 - 2 * (top.y + 18) / height
    const z = 1.7 + viewY * 10 / camera.projectionMatrix.elements[5]
    const placed = frame.place(80, 36, { visible: true, position: new V(0, 0, z) }, [])
    assert.notEqual(placed.y, top.y)
    assert.notEqual(placed.tail, 'right')
  }
})

test('the call follows the visible signal through a rewind and a change of pitch', () => {
  const strike = umpireSignals({ duration: 3, pitch: { call: 'CalledStrike' } }, [{ at: .5, receive: true }])
  assert.equal(activeCall(strike, 1)?.label, 'Strike')
  assert.equal(activeCall(strike, .4), null)
  assert.equal(activeCall(strike, 3), null)
  assert.equal(activeCall(umpireSignals({ duration: 3, pitch: { call: 'Ball' } }), 1), null)
})
