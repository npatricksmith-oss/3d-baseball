import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { Group, Quaternion, Vector3 as V } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { reel } from './pool-games.js'
import { playerRig } from './rig.js'
import { swingPose, swingTiming } from './swing.js'
import { batAt } from './tracks.js'
import { drawnBat } from './bat-look.js'

const { scene } = await new GLTFLoader().parseAsync(
  Uint8Array.from(readFileSync('public/models/athlete.glb')).buffer,
  '',
)
const { park, plays } = reel()
const FINGERS = ['index', 'middle', 'ring', 'pinky']
const KNOB = 0.021 // The top of the knob, from its end (scene.js).
const deg = 180 / Math.PI

// Each point of a hand as [distance from the end of the knob, angle round the handle].
function onTheBat(play, actor, timing, world, move) {
  return (t) => {
    move(swingPose(play, actor, t, timing, park.base), t)
    world.updateMatrixWorld()
    const { position, rotation } = batAt(drawnBat(play), t)
    const back = (rotation.clone ? rotation.clone() : new Quaternion(...rotation)).invert()
    const place = (v) => {
      v.sub(position).applyQuaternion(back)
      return [v.x, Math.atan2(v.z, v.y) * deg]
    }
    const joint = (name) => place(new V().setFromMatrixPosition(world.getObjectByName(name).matrixWorld))
    return joint
  }
}
const apart = (a, b) => ((a - b + 540) % 360) - 180

// Which way the back of a hand faces, in degrees above the horizon.
function backOfHand(world, side, mirror) {
  const at = (name) => new V().setFromMatrixPosition(world.getObjectByName(`${name}_${side}`).matrixWorld)
  const wrist = at('hand')
  const back = at('index_01').sub(wrist).cross(at('pinky_01').sub(wrist)).normalize()
  // The two hands, and a man and his mirror image, turn opposite ways.
  return Math.asin(back.z) * deg * mirror * (side === 'r' ? -1 : 1)
}

// The hands of a hitter touch, the bottom hand is against the knob, and
// his fingers lie side by side. The top hand's middle knuckles lie between the
// middle and the big knuckles of the bottom hand, and the hands do not turn on
// the handle before the ball is hit. As he hits it, his lead palm faces down
// and his top palm faces up.
test('a hitter holds the bat with both hands together at the knob, and they stay there', () => {
  let right = 0, left = 0
  for (const play of plays) {
    const timing = swingTiming(play)
    if (!timing) continue
    const actor = play.actors.find((a) => a.id === play.batter)
    const { mirror } = swingPose(play, actor, 0, timing, park.base)
    mirror < 0 ? right++ : left++
    const world = new Group()
    const look = onTheBat(play, actor, timing, world, playerRig(world, { scene, maps: {} }, actor, mirror))
    const turned = []
    for (const t of [0, timing.launch, timing.contact - 0.05, timing.contact]) {
      const at = ` in play ${play.index} at ${t.toFixed(2)}`
      const joint = look(t)
      // The middle of a finger is about a centimetre from its side.
      const room = joint('pinky_02_r')[0] - KNOB
      assert.ok(room > 0 && room < 0.024, `${room.toFixed(3)} m from the knob to his bottom hand` + at)
      const between = joint('pinky_02_l')[0] - joint('index_02_r')[0]
      assert.ok(between > 0.005 && between < 0.03, `${between.toFixed(3)} m from one hand to the other` + at)
      for (const side of ['l', 'r'])
        for (let i = 1; i < 4; i++) {
          const gap = joint(`${FINGERS[i - 1]}_02_${side}`)[0] - joint(`${FINGERS[i]}_02_${side}`)[0]
          assert.ok(gap > 0.012 && gap < 0.03, `${FINGERS[i]} finger ${gap.toFixed(3)} m from the next` + at)
        }
      // The angle from the bottom hand's middle knuckles to the top hand's.
      // Positive: the top hand's lie towards the bottom hand's big knuckles.
      const knuckles = ['middle', 'ring'].map((f) => {
        const [low, high, big] = [`${f}_02_r`, `${f}_02_l`, `${f}_01_r`].map((n) => joint(n)[1])
        const way = Math.sign(apart(big, low))
        return [apart(high, low) * way, apart(big, low) * way]
      })
      const [middle, big] = [0, 1].map((k) => (knuckles[0][k] + knuckles[1][k]) / 2)
      turned.push(middle)
      assert.ok(middle > 0 && middle < big,
        `top knuckles at ${middle.toFixed(0)} degrees, not between 0 and ${big.toFixed(0)}` + at)
    }
    const words = turned.map((x) => x.toFixed(0)).join(', ') + ' in play ' + play.index
    // The model stands as at contact now.
    const [lead, top] = ['r', 'l'].map((side) => backOfHand(world, side, mirror))
    assert.ok(lead > 30, `the back of his lead hand faces ${lead.toFixed(0)} degrees up in play ${play.index}`)
    assert.ok(top < -20, `the back of his top hand faces ${top.toFixed(0)} degrees up in play ${play.index}`)
    assert.ok(Math.max(...turned) - Math.min(...turned) < 20, 'his hands turn on the bat: ' + words)
  }
  assert.ok(right && left)
})
