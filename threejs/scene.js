import * as T from 'three'
import { mesh, park } from './field.js'
import { ballAt } from './tracks.js'
import { fieldingAt } from './tags.js'
import { framing, shotAt } from './camera.js'
import { distantPlayers } from './distance.js'
import { fitToBase } from './motion.js'
import { part } from './shapes.js'
import { playerRig } from './rig.js'
import { playerPose } from './defense.js'
import { swingPose, swingBat } from './swing.js'

export function createScene(canvas, data) {
  const renderer = new T.WebGLRenderer({ canvas })
  // Supersample paused views. Keep the multisample buffer off the
  // playback path so a software renderer spends its time on the poses.
  renderer.setPixelRatio(Math.min(Math.max(devicePixelRatio, 1.5), 2))
  renderer.shadowMap.enabled = true
  renderer.shadowMap.type = T.BasicShadowMap
  const camera = new T.PerspectiveCamera(43, 1, 0.1, 500)
  const scene = new T.Scene()
  scene.background = new T.Color('#aae0f8')
  scene.fog = new T.Fog(scene.background, 68, 262)
  scene.add(new T.HemisphereLight(0xfff9ed, 0xe0c9b7, 1.58))
  const sun = new T.DirectionalLight(0xfff0d5, 2.38)
  sun.castShadow = true
  sun.shadow.mapSize.set(1024, 1024)
  sun.shadow.normalBias = 0.016
  sun.shadow.bias = -0.00019
  sun.shadow.camera.far = 155
  const fill = new T.DirectionalLight(0xc8e4ff, 0.85)
  fill.position.set(28, 26, -21)
  scene.add(sun, sun.target, fill)
  // One right-handed basis change for all sim geometry: (x,y,z) -> (x,z,-y).
  const world = new T.Group()
  world.rotation.x = -Math.PI / 2
  scene.add(world)
  park(world, data.park)
  const ball = mesh(world, new T.SphereGeometry(0.037, 20, 16), '#fffdf2')
  ball.castShadow = true
  ball.material.emissive.setHex(0x48453c)
  const bat = new T.Group()
  world.add(bat)
  const wood = part(bat, ({ loft }) => {
    loft(
      '#e7ba80',
      [
        [0, 0.022, 0.022],
        [0.012, 0.025, 0.025],
        [0.021, 0.014, 0.014],
        [0.34, 0.014, 0.014],
        [0.48, 0.019, 0.019],
        [0.65, 0.032, 0.032],
        [0.85, 0.034, 0.034],
        [0.8636, 0.03, 0.03],
      ],
      24,
    )
    loft('#2a2530', [
      [0.021, 0.015, 0.015],
      [0.246, 0.015, 0.015],
    ])
    for (const z of [0.611, 0.628])
      loft('#583e2c', [
        [z, 0.033, 0.033],
        [z + 0.008, 0.033, 0.033],
      ])
  })
  wood.rotation.y = Math.PI / 2
  const trail = new T.Line(
    new T.BufferGeometry().setFromPoints(Array.from({ length: 32 }, () => new T.Vector3())),
    new T.LineBasicMaterial({ vertexColors: true, transparent: true, depthWrite: false }),
  )
  const fade = Array.from({ length: 32 }, (_, i) => [1, 0.98, 0.86, 0.88 * (i / 31) ** 1.5])
  trail.geometry.setAttribute('color', new T.Float32BufferAttribute(fade.flat(), 4))
  trail.frustumCulled = false
  world.add(trail)
  const rigs = new Map()
  const distant = distantPlayers(world, Math.max(...data.plays.map((p) => p.actors.length)))
  const frustum = new T.Frustum()
  const bounds = new T.Sphere(new T.Vector3(), 2.56)
  const projection = new T.Matrix4()
  const maxRatio = renderer.getPixelRatio()
  let motionRatio = Math.min(maxRatio, devicePixelRatio),
    slowFrames = 0
  const size = new T.Vector2()
  return (play, t, view, { timing, batting, ballEnd, fieldEnd, events: sequence }, running, dt) => {
    // Slow software renderers can miss a whole swing. Trade pixels for
    // frames during playback, then restore the full canvas on any seek.
    if (running && dt > 49) {
      if (++slowFrames >= 3) {
        motionRatio = Math.max(0.65, motionRatio * 0.75)
        slowFrames = 0
      }
    } else slowFrames = 0
    const ratio = running ? motionRatio : maxRatio
    if (renderer.getPixelRatio() !== ratio) renderer.setPixelRatio(ratio)
    // The cue row changes height once the first play has been read.
    // Check the CSS box here too, before the first or a resized draw.
    const width = canvas.clientWidth,
      height = canvas.clientHeight
    if (!width || !height) return
    renderer.getSize(size)
    if (size.x !== width || size.y !== height) renderer.setSize(width, height, false)
    camera.aspect = width / height
    const fieldTime = Math.min(t, fieldEnd)
    const contact = timing?.contact ?? sequence[0]?.at ?? Math.min(ballEnd, play.ball.at(-1)[0])
    const fielding = fieldingAt(play, sequence, t, contact)
    ball.position.copy(fielding?.ball ?? ballAt(play.ball, Math.min(t, ballEnd)))
    const trailStart = sequence.findLast((e) => e.throwAt <= t)?.throwAt ?? timing?.contact ?? 0
    const points = trail.geometry.attributes.position
    for (let i = 0; i < points.count; i++) {
      const v = ballAt(play.ball, Math.max(trailStart, t - (points.count - i - 1) * 0.004))
      points.setXYZ(i, v.x, v.y, v.z)
    }
    points.needsUpdate = true
    ball.visible = t >= play.ball[0][0] && t <= ballEnd
    const hitter = play.actors.find((a) => a.id === play.batter)
    // A runner returning to a base can outlast a stationary hitter's bat track.
    const hitterTime = play.pitch && hitter.track.length === 1 && batting
      ? Math.min(t, batting.finish) : t
    const swing = batting && swingBat(play, hitter, hitterTime)
    bat.visible = !!swing
    if (swing) {
      bat.position.copy(swing.position)
      bat.quaternion.copy(swing.rotation)
    }
    // The centre-field lens follows a pitch to home and crops out the bags.
    const wide = view === 'broadcast' && play.pitch?.call === 'Pickoff' &&
      (!sequence.length || t < sequence[0].at)
    const shot = shotAt(wide ? 'field' : view, t, timing, sequence)
    trail.visible =
      ball.visible &&
      !!timing &&
      t >= timing.contact &&
      !sequence.some((e) => !e.reachOnly && t >= e.at && t < (e.throwAt ?? Infinity))
    const { position, target, fov } = framing(play, fieldTime, shot, camera.aspect, sequence, ball.position)
    camera.position.set(position.x, position.z, -position.y)
    camera.lookAt(target.x, target.z, -target.y)
    camera.fov = fov
    camera.updateProjectionMatrix()
    camera.updateMatrixWorld()
    frustum.setFromProjectionMatrix(
      projection.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse),
    )
    const fovScale = 2 * Math.tan((fov * Math.PI) / 360)
    distant.begin()
    for (const move of rigs.values()) move(null)
    for (const actor of play.actors) {
      if ((shot.mode === 'side' || shot.mode === 'portrait') && actor.fielding) continue
      let pose
      if (batting && actor === hitter) pose = swingPose(play, actor, hitterTime, batting)
      else if (actor === fielding?.actor) pose = fielding.pose
      else {
        const pitcher = actor.fielding && (actor.id & 127) === 1
        pose = playerPose(play, actor, pitcher ? t : fieldTime, contact, sequence)
      }
      const hip = pose.pelvis
      bounds.center.set(hip.x * pose.mirror, hip.z, -hip.y)
      if (!frustum.intersectsSphere(bounds)) continue
      for (const leg of pose.legs) fitToBase(leg, data.park.base)
      // Below roughly a tenth of screen height the small details no
      // longer resolve. Batch these players, including distant runners.
      if (camera.position.distanceTo(bounds.center) * fovScale > 16.5) {
        distant.draw(actor, pose)
        continue
      }
      const key = [actor.id, pose.mirror, pose.gloveArm].join('/')
      if (!rigs.has(key)) rigs.set(key, playerRig(world, actor, pose.mirror, pose.gloveArm))
      rigs.get(key)(pose, t)
    }
    distant.end()
    // Keep the shadow map concentrated around the action in close views.
    const radius = { duel: 15, field: 52, follow: 48, plate: 22 }[shot.mode] ?? 5
    Object.assign(sun.shadow.camera, { top: radius, right: radius, bottom: -radius, left: -radius })
    sun.shadow.camera.updateProjectionMatrix()
    sun.target.position.set(target.x, 0, -target.y)
    sun.position.copy(sun.target.position).add(new T.Vector3(-43, 62, 32))
    renderer.render(scene, camera)
  }
}
