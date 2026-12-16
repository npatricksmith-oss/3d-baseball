import * as T from 'three'
import { mesh, park } from './field.js'
import { ballAt, batAt, poseAt } from './tracks.js'
import { batter } from './batter.js'
import { swingTiming } from './swing.js'

const skin = '#ca8e63'
function player(root, fielding) {
  const body = new T.Group()
  root.add(body)
  const color = fielding ? '#194ea9' : '#e24229'
  const sphere = (r, c, x, y, z) =>
    mesh(body, new T.SphereGeometry(r, 12, 8), c, x, y, z)
  sphere(0.29, color, 0, 0, 1.22).scale.set(0.9, 0.68, 1.38)
  sphere(0.215, '#162437', 0, 0, 0.976).scale.set(1.04, 0.8, 0.2)
  for (const side of [-1, 1])
    sphere(0.022, '#162437', side * 0.064, 0.155, 1.68)
  sphere(0.174, skin, 0, 0, 1.68)
  sphere(0.18, color, 0, 0, 1.77).scale.z = 0.68
  sphere(0.14, color, 0, 0.15, 1.76).scale.z = 0.18
  const shadow = mesh(
    body,
    new T.CircleGeometry(0.45, 20),
    '#163524',
    0,
    0,
    0.01,
  )
  shadow.scale.y = 0.65
  shadow.material.transparent = true
  shadow.material.opacity = 0.55
  const limbs = [-1, 1].map((side) => {
    const leg = mesh(
      body,
      new T.CapsuleGeometry(0.106, 0.7, 4, 8),
      '#ecece6',
      side * 0.125,
      0,
      0.54,
    )
    const shoe = sphere(0.104, '#132235', side * 0.125, 0.05, 0.105)
    shoe.scale.y = 1.7
    const arm = mesh(body, new T.CylinderGeometry(0.078, 0.087, 1, 8), color)
    const hand = sphere(
      fielding && side === -1 ? 0.14 : 0.087,
      fielding ? '#794424' : skin,
      0,
      0,
      0,
    )
    return { side, leg, shoe, arm, hand }
  })
  return (actor, t) => {
    body.visible = !!actor
    if (!actor) return
    const { position, yaw } = poseAt(actor.track, t)
    body.position.copy(position)
    const delta = poseAt(actor.track, t + 0.025).position.sub(
      poseAt(actor.track, t - 0.025).position,
    )
    const pace = Math.min(1, delta.length() / 0.25)
    body.rotation.z =
      pace > 0.08 ? -yaw : fielding ? Math.atan2(position.x, -position.y) : 0
    for (const { side, leg, shoe, arm, hand } of limbs) {
      const swing = side * pace * Math.sin(t * 18)
      leg.rotation.x = Math.PI / 2 + swing * 0.5
      leg.position.y = swing * 0.2
      shoe.position.y = swing * 0.4 + 0.05
      shoe.position.z = 0.105 + swing * swing * 0.1
      hand.position.set(
        side * 0.31,
        0.16 - swing * 0.4,
        0.88 + swing * swing * 0.22,
      )
      const shoulder = new T.Vector3(side * 0.215, 0, 1.41)
      arm.position.copy(shoulder).lerp(hand.position, 0.5)
      const direction = hand.position.clone().sub(shoulder)
      arm.scale.y = direction.length()
      arm.quaternion.setFromUnitVectors(
        new T.Vector3(0, 1, 0),
        direction.normalize(),
      )
    }
  }
}

export function createScene(canvas, data) {
  const renderer = new T.WebGLRenderer({ canvas, antialias: true })
  renderer.setPixelRatio(Math.min(devicePixelRatio, 2))
  const camera = new T.PerspectiveCamera(43, 1, 0.1, 500)
  const scene = new T.Scene()
  scene.background = new T.Color('#abe0f5')
  scene.fog = new T.Fog(scene.background, 135, 335)
  scene.add(new T.HemisphereLight(0xfff9ed, 0xbdd5ea, 1.7))
  const sun = new T.DirectionalLight(0xfff5dd, 2)
  sun.position.set(-45, 75, 25)
  scene.add(sun)
  // One right-handed basis change for all sim geometry: (x,y,z) -> (x,z,-y).
  const world = new T.Group()
  world.rotation.x = -Math.PI / 2
  scene.add(world)
  park(world, data.park)
  const ball = mesh(world, new T.SphereGeometry(1, 16, 12), 'white')
  ball.material.emissive.setHex(0xaaaaaa)
  const bat = mesh(
    world,
    new T.CylinderGeometry(0.036, 0.016, 0.8636, 12)
      .rotateZ(-Math.PI / 2)
      .translate(0.4318, 0, 0),
    '#f0bf80',
  )
  const trail = new T.Line(
    new T.BufferGeometry().setFromPoints(
      Array.from({ length: 32 }, () => new T.Vector3()),
    ),
    new T.LineBasicMaterial({ color: 0xffe368 }),
  )
  trail.frustumCulled = false
  world.add(trail)
  const hit = batter(world)
  const timings = new Map(data.plays.map((p) => [p, swingTiming(p)]))
  const squads = [false, true].map((fielding) => {
    const group = new T.Group()
    world.add(group)
    return Array.from(
      {
        length: Math.max(
          ...data.plays.map(
            (p) => p.actors.filter((a) => a.fielding === fielding).length,
          ),
        ),
      },
      () => player(group, fielding),
    )
  })
  function resize() {
    renderer.setSize(canvas.clientWidth, canvas.clientHeight, false)
    camera.aspect = canvas.clientWidth / canvas.clientHeight
    camera.updateProjectionMatrix()
  }
  resize()
  window.addEventListener('resize', resize)
  return (play, t, view) => {
    const pos = ballAt(play.ball, t)
    ball.position.copy(pos)
    const points = trail.geometry.attributes.position
    for (let i = 0; i < points.count; i++) {
      const v = ballAt(play.ball, t - (points.count - i - 1) * 0.007)
      points.setXYZ(i, v.x, v.y, v.z)
    }
    points.needsUpdate = true
    const swing = batAt(play.bat, t)
    bat.visible = !!swing
    if (swing) {
      bat.position.copy(swing.position)
      bat.quaternion.copy(swing.rotation)
    }
    const hitter = play.actors.find((a) => a.id === play.batter)
    const timing = timings.get(play)
    hit(play, hitter, t, timing)
    if (timing && t > timing.finish) bat.visible = false
    for (const fielding of [false, true]) {
      const actors = play.actors.filter((a) => a.fielding === fielding)
      squads[Number(fielding)].forEach((move, i) => {
        const actor = actors[i]
        if (
          actor &&
          !(timing && actor === hitter) &&
          !(view === 'side' && fielding)
        )
          move(actor, t)
        else move(null)
      })
    }
    const [x, y, z] = pos.toArray()
    if (view === 'side') {
      const target = poseAt(hitter.track, t).position
      const side = Math.sign(hitter.track[0][1][0])
      const distance = Math.max(3.15, 3 / camera.aspect)
      camera.position.set(target.x - side * distance, 1.34, -target.y - 0.12)
      camera.lookAt(target.x, 1.04, -target.y - 0.12)
    } else if (view === 'follow') {
      camera.position.set(x * 0.68, 14 + z * 0.65, 22 - y * 0.65)
      camera.lookAt(x, z, -y)
    } else if (view === 'plate') {
      camera.position.set(2, 2.8, 6)
      camera.lookAt(0, 1, -4)
    } else {
      const distance = Math.max(1, 1.05 / camera.aspect)
      camera.position.set(0, 55 * distance, 76 * distance - 34)
      camera.lookAt(0, 0, -34)
    }
    ball.scale.setScalar(
      Math.max(
        0.055,
        camera.position.distanceTo(new T.Vector3(x, z, -y)) * 0.005,
      ),
    )
    renderer.render(scene, camera)
  }
}
