import * as T from 'three'
import { mesh, park } from './field.js'
import { ballAt, batAt, poseAt } from './tracks.js'
import { playerRig } from './rig.js'
import { fieldingWindow, playerPose } from './defense.js'
import { swingTiming, swingPose } from './swing.js'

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
  const hit = playerRig(world)
  const timings = new Map(data.plays.map((p) => [p, swingTiming(p)]))
  const events = new Map(
    data.plays.map((p) => [p, fieldingWindow(p, timings.get(p)?.contact ?? 0)]),
  )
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
      () => playerRig(group, fielding),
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
    const event = events.get(play)
    hit(timing && swingPose(play, hitter, t, timing))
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
          move(playerPose(play, actor, t, timing?.contact ?? 0, event))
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
    } else if (view === 'pitcher' || (view === 'fielder' && event)) {
      const mound = view === 'pitcher'
      const actor = mound
        ? play.actors.find((a) => a.fielding && (a.id & 127) === 1)
        : event.actor
      const target = poseAt((actor ?? hitter).track, t).position
      const d = Math.max(1, 1.45 / camera.aspect)
      camera.position.set(
        target.x + (mound ? 3.9 : -3.6) * d,
        1.52 * d,
        -target.y + (mound ? 2.3 : 3.5) * d,
      )
      camera.lookAt(target.x, 1, -target.y + (mound ? 0.86 : 0))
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
