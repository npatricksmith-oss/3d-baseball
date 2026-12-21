import * as T from 'three'
import { mesh, park } from './field.js'
import { ballAt } from './tracks.js'
import { BALL_RADIUS, TRAIL_SPAN, ballFlight, ballGlint, ballPixels, trailRibbon, trailShape, trailShown } from './ball-trail.js'
import { coachPose, thirdCoach } from './third-coach.js'
import { umpirePose, umpires } from './umpires.js'
import { fieldingAt } from './tags.js'
import { framing, runnerInset, shotAt } from './camera.js'
import { contactShadows } from './contact-shadow.js'
import { fitToBase } from './motion.js'
import { part } from './shapes.js'
import { playerRig } from './rig.js'
import { playerPose } from './defense.js'
import { batDrop, batPose, swingClock } from './bat-drop.js'
import { applyHbpBat, hbpInfo, hbpMotion } from './hbp.js'
import { swingPose, swingBat } from './swing.js'
import { fieldWeather } from './field-weather.js'
import { skyline } from './skyline.js'
import { createStrikeZone, strikeZoneVisible } from './strike-zone.js'

// Both lenses use the same sim-to-render transform and posed players.
function aim(camera, frustum, { position, target, fov }, aspect) {
  camera.position.set(position.x, position.z, -position.y)
  camera.lookAt(target.x, target.z, -target.y)
  camera.aspect = aspect
  camera.fov = fov
  camera.updateProjectionMatrix()
  camera.updateMatrixWorld()
  frustum.setFromProjectionMatrix(
    new T.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse),
  )
  return 2 * Math.tan((fov * Math.PI) / 360)
}

export function createScene(canvas, data, athlete) {
  const renderer = new T.WebGLRenderer({ canvas })
  // Supersample paused views. Keep the multisample buffer off the
  // playback path so a software renderer spends its time on the poses.
  renderer.setPixelRatio(Math.min(Math.max(devicePixelRatio, 1.5), 2))
  renderer.shadowMap.enabled = true
  renderer.shadowMap.type = T.PCFShadowMap
  const camera = new T.PerspectiveCamera(43, 1, 0.1, 500)
  const closeup = camera.clone()
  const insetFrame = document.getElementById('runner-inset')
  const scoreboard = document.getElementById('scoreboard')
  const scene = new T.Scene()
  const sky = new T.Color('#aae0f8')
  scene.background = sky
  scene.fog = new T.Fog(scene.background, 68, 262)
  scene.add(new T.HemisphereLight(0xe4f1ff, 0xffd2b1, 1.31))
  const sun = new T.DirectionalLight(0xfff2de, 2.63)
  sun.castShadow = true
  sun.shadow.mapSize.set(1024, 1024)
  sun.shadow.normalBias = 0.007
  sun.shadow.bias = -0.00019
  sun.shadow.camera.far = 155
  // Reuse a smaller depth target during reduced-resolution playback.
  // Keep the full map allocated for a seek back to a detailed pose.
  const detailShadow = sun.shadow
  const motionShadow = detailShadow.clone()
  motionShadow.mapSize.set(512, 512)
  motionShadow.normalBias = 0.012
  const sunOffset = new T.Vector3(-43, 62, 32)
  function focusShadow(shadow, target, radius) {
    sun.shadow = shadow
    Object.assign(shadow.camera, { top: radius, right: radius, bottom: -radius, left: -radius })
    shadow.camera.updateProjectionMatrix()
    sun.target.position.set(target.x, 0, -target.y)
    sun.position.copy(sun.target.position).add(sunOffset)
  }
  const fill = new T.DirectionalLight(0xbcdcff, 1.05)
  fill.position.set(28, 26, -21)
  scene.add(sun, sun.target, fill)
  // One right-handed basis change for all sim geometry: (x,y,z) -> (x,z,-y).
  const world = new T.Group()
  world.rotation.x = -Math.PI / 2
  scene.add(world)
  park(world, data.park)
  const strikeZone = createStrikeZone(world)
  const drawWeather = fieldWeather(world, data.park)
  // The home club's city stands kilometres beyond the park's 500 m depth
  // range. Draw it first through a matching long lens, then the park over it.
  const city = skyline(data.park.id)
  const far = city && {
    scene: new T.Scene(),
    camera: new T.PerspectiveCamera(43, 1, 40, 40000),
  }
  if (far) {
    far.scene.background = scene.background
    scene.background = null
    const ground = new T.Group()
    ground.rotation.x = -Math.PI / 2
    ground.add(city)
    ground.updateMatrixWorld(true)
    far.scene.add(ground)
    renderer.autoClear = false
  }
  const ball = mesh(world, new T.SphereGeometry(BALL_RADIUS, 20, 16), '#fffdf2')
  ball.castShadow = true
  ball.material.emissive.setHex(0x48453c)
  // A high fly can project to less than a pixel. Draw a small soft
  // glint behind the actual sphere only while the ball is that small.
  const halo = document.createElement('canvas')
  halo.width = halo.height = 32
  const ctx = halo.getContext('2d')
  const grad = ctx.createRadialGradient(16, 16, 0, 16, 16, 16)
  grad.addColorStop(0, '#fff')
  grad.addColorStop(0.43, '#fff9dcbb')
  grad.addColorStop(1, '#fff9dc00')
  ctx.fillStyle = grad
  ctx.fillRect(0, 0, 32, 32)
  const glint = new T.Sprite(
    new T.SpriteMaterial({
      map: new T.CanvasTexture(halo),
      depthWrite: false,
      sizeAttenuation: false,
    }),
  )
  ball.add(glint)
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
  // A camera-facing ribbon behind the ball in flight: ball-wide at the
  // ball, narrowing and fading to nothing over the last TRAIL_SPAN s.
  const trailCount = 20
  const trailGeometry = new T.BufferGeometry()
  trailGeometry.setAttribute('position', new T.Float32BufferAttribute(new Float32Array(trailCount * 6), 3))
  const fade = []
  for (let i = 0; i < trailCount; i++) {
    const { alpha } = trailShape(i / (trailCount - 1))
    fade.push(1, 0.98, 0.9, alpha, 1, 0.98, 0.9, alpha)
  }
  trailGeometry.setAttribute('color', new T.Float32BufferAttribute(fade, 4))
  const strip = []
  for (let i = 0; i < trailCount - 1; i++) {
    const a = 2 * i
    strip.push(a, a + 1, a + 2, a + 1, a + 3, a + 2)
  }
  trailGeometry.setIndex(strip)
  const trail = new T.Mesh(
    trailGeometry,
    new T.MeshBasicMaterial({ vertexColors: true, transparent: true, depthWrite: false, side: T.DoubleSide }),
  )
  trail.frustumCulled = false
  world.add(trail)
  const trailPoints = Array.from({ length: trailCount }, () => new T.Vector3())
  const rigs = new Map()
  let active = new Set()
  let lastUniforms
  const crew = umpires()
  // A full league game can follow a short reel with fewer runners.
  const count = Math.max(13, ...data.plays.map((p) => p.actors.length))
  const shadows = contactShadows(world, count + 1 + crew.length)
  const frustum = new T.Frustum()
  const bounds = new T.Sphere(new T.Vector3(), 2.56)
  const closeFrustum = new T.Frustum()
  const maxRatio = renderer.getPixelRatio()
  let motionRatio = Math.min(maxRatio, devicePixelRatio),
    slowFrames = 0
  const size = new T.Vector2()
  return (play, t, view, { timing, batting, ballEnd, fieldEnd, events: sequence }, running, dt, uniforms, weather, showZone = false) => {
    drawWeather(weather, t)
    sky.set(weather?.rain ? '#aebdc9' : '#aae0f8')
    scene.fog.color.copy(sky)
    sun.intensity = weather?.rain ? 1.45 : 2.63
    if (lastUniforms !== uniforms) {
      for (const move of rigs.values()) move.dispose()
      rigs.clear()
      active.clear()
      lastUniforms = uniforms
    }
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
    const fieldTime = Math.min(t, fieldEnd)
    const contact = timing?.contact ?? sequence[0]?.at ?? Math.min(ballEnd, play.ball.at(-1)[0])
    const fielding = fieldingAt(play, sequence, t, contact, data.park.base)
    ball.position.copy(fielding?.ball ?? ballAt(play.ball, Math.min(t, ballEnd)))
    ball.visible = t >= play.ball[0][0] && t <= ballEnd
    const hitter = play.actors.find((a) => a.id === play.batter)
    // A runner returning to a base can outlast a stationary hitter's bat track.
    // A hitter who held up his swing is still bringing the bat back.
    const hitterTime = play.pitch && hitter.track.length === 1 && batting && !batting.checked
      ? Math.min(t, batting.finish) : t
    const drop = batting && batDrop(play, hitter, batting)
    const heldAt = batting ? swingClock(batting, hitterTime) : hitterTime
    const hbp = batting && hbpInfo(play, hitter, batting)
    const mirror = Math.sign(hitter.track[0][1][0]) || 1
    const drawnBat =
      drop && t > drop.at
        ? batPose(drop, t)
        : batting && applyHbpBat(swingBat(play, hitter, heldAt), hbpMotion(hbp, hitterTime), hitter, mirror)
    bat.visible = !!drawnBat
    if (drawnBat) {
      bat.position.copy(drawnBat.position)
      bat.quaternion.copy(drawnBat.rotation)
    }
    const shot = shotAt(view, t, timing, sequence, play)
    strikeZone.visible = strikeZoneVisible(showZone, shot.mode)
    const flight = ballFlight(play, t, { timing, events: sequence })
    trail.visible = ball.visible && trailShown(flight, shot.mode)
    const main = framing(play, fieldTime, shot, width / height, sequence, {
      base: data.park.base, ball: ball.position, park: data.park,
    })
    const { target, fov } = main
    const fovScale = aim(camera, frustum, main, width / height)
    const scoreBottom = scoreboard && !scoreboard.hidden
      ? Math.max(0, Math.ceil(scoreboard.getBoundingClientRect().bottom - renderer.domElement.getBoundingClientRect().top))
      : 0
    const inset = runnerInset(play, fieldTime, shot, data.park.base, width, height, scoreBottom)
    const closeScale = inset && aim(closeup, closeFrustum, inset, inset.w / inset.h)
    const wideView =
      shot.mode === 'birds-eye' ||
      shot.mode === 'broadcast-high' ||
      shot.mode.startsWith('stands-')
    // Relax fog in wide stadium views so outfielders and the wall stay crisp.
    scene.fog.near = wideView ? 140 : 68
    scene.fog.far = wideView ? 420 : 262
    if (trail.visible) {
      const span = Math.min(TRAIL_SPAN, t - flight.start)
      for (let i = 0; i < trailCount; i++) {
        const at = t - span * (1 - i / (trailCount - 1))
        trailPoints[i].copy(i === trailCount - 1 ? ball.position : ballAt(play.ball, at))
      }
      // Keep the head at least 1.5 px wide so a far ball still leaves a streak.
      const head = Math.max(BALL_RADIUS, (0.75 * main.position.distanceTo(ball.position) * fovScale) / height)
      const points = trail.geometry.attributes.position
      trailRibbon(trailPoints, main.position, head, points)
      points.needsUpdate = true
    }
    const glintRule = ballGlint(
      ballPixels(main.position.distanceTo(ball.position), fovScale, height),
      shot.mode === 'birds-eye',
    )
    glint.visible = ball.visible && glintRule.opacity > 0.01 && (shot.mode === 'birds-eye' || !!flight)
    glint.material.opacity = glintRule.opacity
    glint.scale.setScalar((glintRule.px * fovScale) / height)
    shadows.begin()
    const visible = new Set()
    for (const actor of [...play.actors, thirdCoach(play), ...crew]) {
      let pose
      if (actor.coach) pose = coachPose(play, actor, t, data.park.base)
      else if (actor.umpire) pose = umpirePose(play, actor, t, sequence, data.park.base, timing)
      else if (batting && actor === hitter) pose = swingPose(play, actor, hitterTime, batting, data.park.base)
      else if (actor === fielding?.actor) pose = fielding.pose
      else {
        const pitcher = actor.fielding && (actor.id & 127) === 1
        pose = playerPose(play, actor, pitcher ? t : fieldTime, contact, sequence, data.park.base)
      }
      // The reel has no flight samples during the labelled setup. Show
      // the same ball in the pitcher's grip until the first recorded knot.
      if (pose.heldBall) {
        ball.position.copy(pose.heldBall)
        ball.visible = true
      }
      const hip = pose.pelvis
      bounds.center.set(hip.x * pose.mirror, hip.z, -hip.y)
      const inMain = frustum.intersectsSphere(bounds)
      const inCloseup = inset && closeFrustum.intersectsSphere(bounds)
      if (!inMain && !inCloseup) continue
      for (const leg of pose.legs) fitToBase(leg, data.park.base)
      shadows.draw(pose)
      // At roughly a tenth of frame height, switch to the lighter
      // silhouette with the same joints. Keep detail stable across seeks.
      const span = inMain ? camera.position.distanceTo(bounds.center) * fovScale : Infinity
      const closeSpan = inCloseup ? closeup.position.distanceTo(bounds.center) * closeScale : Infinity
      const far = Math.min(span, closeSpan) > 16.5
      const key = [actor.id, actor.playerId, pose.mirror, pose.gloveArm, far].join('/')
      if (!rigs.has(key))
        rigs.set(key, playerRig(world, athlete, actor, pose.mirror, pose.gloveArm, far, uniforms))
      const move = rigs.get(key)
      visible.add(move)
      const pixels = Math.max(height / span, inCloseup ? inset.h / closeSpan : 0)
      move(pose, t, pixels * ratio)
    }
    // Detach unused skeletons. Even hidden trees would otherwise update
    // their world matrices for every player seen earlier in the reel.
    for (const move of active) if (!visible.has(move)) move(null)
    active = visible
    shadows.end()
    // Keep the shadow map concentrated around the action in close views.
    const radius =
      {
        'broadcast-pitch': 16,
        'broadcast-high': 52,
        'broadcast-base': 11,
        'broadcast-coach': 12,
        action: 32,
        'stands-lf': 68,
        'stands-home': 68,
        'stands-rf': 68,
        'birds-eye': 78,
      }[shot.mode] ?? 16
    focusShadow(ratio < 0.9 ? motionShadow : detailShadow, target, radius)
    if (far) {
      far.camera.position.copy(camera.position)
      far.camera.quaternion.copy(camera.quaternion)
      far.camera.fov = fov
      far.camera.aspect = camera.aspect
      far.camera.updateProjectionMatrix()
      renderer.render(far.scene, far.camera)
      renderer.clearDepth()
    }
    renderer.render(scene, camera)

    insetFrame.hidden = !inset
    if (!inset) return
    const { x, y, w, h, start } = inset
    insetFrame.setAttribute('aria-label', ['', '1st', '2nd', '3rd'][start] + ' base')
    Object.assign(insetFrame.style, {
      width: w + 'px', height: h + 'px', marginLeft: x + 'px', marginBottom: y + 'px',
    })
    // Draw into the same canvas so captured play reports include the runner.
    // The pitch shadow map is centred on home and doesn't reach second.
    focusShadow(motionShadow, inset.target, 6)
    renderer.setViewport(x, y, w, h)
    renderer.setScissor(x, y, w, h)
    renderer.setScissorTest(true)
    if (far) renderer.clearDepth()
    renderer.render(scene, closeup)
    renderer.setScissorTest(false)
    renderer.setViewport(0, 0, width, height)
  }
}
