import { attendance } from './crowd.js'
import { HANDLE } from './grips.js'
import { parkBoard } from './park-board.js'
import { fitMound, moundHeight } from './mound.js'
import { skyDome, parkLighting } from './lighting.js'
import * as T from 'three'
import { mesh, park } from './field.js'
import { ballAt } from './tracks.js'
import { BALL_RADIUS, TRAIL_SPAN, ballFlight, ballGlint, ballPixels, ballReferenceHeight, trailRibbon, trailShape, trailShown } from './ball-trail.js'
import { coachPose, firstCoach, thirdCoach } from './third-coach.js'
import { umpirePose, umpireSignals, umpires } from './umpires.js'
import { activeBenchCrew, dugoutPose, dugoutRoster } from './dugouts.js'
import { deckPose } from './hitter-walk.js'
import { breakPose, sideChangeState } from './side-change.js'
import { physicalLayer } from './physical-model.js'
import { inspectionCamera } from './physical-play.js'
import { measure } from './physical-measure.js'
import { momentAt } from './moment.js'
import { drawPenGates } from './pen-gate.js'
import { buildOnDeckCircles, onDeckBattingTeam } from './on-deck.js'
import { gateOpen } from './pitching-change.js'
import { closeShot } from './close-play.js'
import { framing, runnerInset, shotAt } from './camera.js'
import { baseCameras } from './base-cameras.js'
import { broadcastPanels, PANEL_VIEW, runnersAboard } from './broadcast-panels.js'
import { bounceEffects } from './ball-bounce.js'
import { orientBall, seamTexture, spinInset } from './ball-spin.js'
import { routeLines } from './overhead.js'
import { trackingLines } from './tracking-lines.js'
import { ballShadow } from './ball-shadow.js'
import { contactShadows } from './contact-shadow.js'
import { fitToBase } from './motion.js'
import { part } from './shapes.js'
import { playerRig } from './rig.js'
import { bareBatting, releaseFromGrip } from './rigid-bat.js'
import { batDrop, batPose, batReleaseTime, swingClock } from './bat-drop.js'
import { applyHbpBat, hbpInfo, hbpMotion } from './hbp.js'
import { carriedBat, swingBat } from './swing.js'
import { fieldWeather } from './field-weather.js'
import { skyline } from './skyline.js'
import { createStrikeZone, strikeZoneVisible } from './strike-zone.js'
import { createPitchMarker, markAt } from './pitch-marker.js'

// All lenses use the same sim-to-render transform and posed players.
function aim(camera, frustum, { position, target, fov, near = 0.1, far = 500, up }, aspect) {
  camera.position.set(position.x, position.z, -position.y)
  // Straight down has no upright of its own: `up` is what lies at the top of the picture.
  if (up) camera.up.set(up.x, up.z, -up.y)
  else camera.up.set(0, 1, 0)
  camera.lookAt(target.x, target.z, -target.y)
  camera.aspect = aspect
  camera.fov = fov
  camera.near = near
  camera.far = far
  camera.updateProjectionMatrix()
  camera.updateMatrixWorld()
  frustum.setFromProjectionMatrix(
    new T.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse),
  )
  return 2 * Math.tan((fov * Math.PI) / 360)
}

// How wide the routes are on the grass when the camera is not straight above, as the size of a pixel.
const ROUTE_PIXEL_M = 0.045
// Close to the men the lines would hide their feet.
const ROUTE_SHOTS = /^(action|broadcast-high|stands-|birds-eye)/

export function createViewer(canvas, athlete) {
  const renderer = new T.WebGLRenderer({ canvas })
  // Supersample paused views. Keep the multisample buffer off the
  // playback path so a software renderer spends its time on the poses.
  renderer.setPixelRatio(Math.min(Math.max(devicePixelRatio, 1.5), 2))
  // Team and skin albedos are sRGB. Keep normal, AO and roughness
  // linear and avoid applying a second exposure curve to the park.
  renderer.outputColorSpace = T.SRGBColorSpace
  renderer.shadowMap.enabled = true
  renderer.shadowMap.type = T.PCFShadowMap
  let current
  return data => {
    current?.dispose()
    current = createScene(renderer, canvas, data, athlete)
    return current
  }
}

function createScene(renderer, canvas, data, athlete) {
  const camera = new T.PerspectiveCamera(43, 1, 0.1, 500)
  const closeups = baseCameras(aim, [
    document.getElementById('runner-inset'), document.getElementById('runner-third'),
  ])
  const scoreboard = document.getElementById('scoreboard')
  const panels = ['saved-note', 'ratings', 'tracking', 'manager'].map((id) => document.getElementById(id)).filter(Boolean)
  // Where they are in the picture. A hidden one has no size.
  const panelBoxes = () => {
    const view = renderer.domElement.getBoundingClientRect()
    return panels.map((el) => el.getBoundingClientRect()).filter((r) => r.width && r.height).map((r) => ({
      left: r.left - view.left, right: r.right - view.left, top: r.top - view.top, bottom: r.bottom - view.top,
    }))
  }
  const scene = new T.Scene()
  scene.fog = new T.Fog(0x79b2da, 68, 262)
  // One right-handed basis change for all sim geometry: (x,y,z) -> (x,z,-y).
  const world = new T.Group()
  world.rotation.x = -Math.PI / 2
  scene.add(world)
  const updateCrowd = park(world, data.park, attendance(data))
  const updateBoard = parkBoard(world, data.park)
  const openGate = drawPenGates(world, data.park)
  const updateOnDeck = buildOnDeckCircles(world, data.park)
  const strikeZone = createStrikeZone(world)
  const showPitch = createPitchMarker(world)
  const drawWeather = fieldWeather(world, data.park)
  // The home club's city stands kilometres beyond the park's 500 m depth
  // range. Draw it first through a matching long lens, then the park over it.
  const city = skyline(data.park.id)
  const far = {
    scene: new T.Scene(),
    camera: new T.PerspectiveCamera(43, 1, 40, 40000),
  }
  const dome = skyDome()
  far.scene.add(dome)
  const lighting = parkLighting(scene, world, data.park, dome, city)
  renderer.autoClear = false
  if (city) {
    const ground = new T.Group()
    ground.rotation.x = -Math.PI / 2
    ground.add(city)
    ground.updateMatrixWorld(true)
    far.scene.add(ground)
  }
  const ball = mesh(world, new T.SphereGeometry(BALL_RADIUS, 48, 32), '#fffdf2')
  const drawPhysical = physicalLayer(world, ball, athlete)
  const drawBallShadow = ballShadow(world, data.park)
  ball.material.map = seamTexture()
  const spin = spinInset(ball)
  const drawRoutes = routeLines(world)
  const drawTracking = trackingLines(world)
  const drawBounce = bounceEffects(world, data.park)
  ball.material.fog = false
  ball.material.emissive.setHex(0x48453c)
  // A high fly can project to less than a pixel. Draw a small soft
  // glint behind the actual sphere only while the ball is that small.
  const halo = document.createElement('canvas')
  halo.width = halo.height = 32
  const ctx = halo.getContext('2d')
  const grad = ctx.createRadialGradient(16, 16, 0, 16, 16, 16)
  grad.addColorStop(0, '#fff')
  grad.addColorStop(0.52, '#fffef3')
  grad.addColorStop(0.72, '#132638e6')
  grad.addColorStop(1, '#13263800')
  ctx.fillStyle = grad
  ctx.fillRect(0, 0, 32, 32)
  const glint = new T.Sprite(
    new T.SpriteMaterial({
      map: new T.CanvasTexture(halo), fog: false,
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
        [0.021, 0.0118, 0.0118],
        [0.3, 0.0118, 0.0118],
        [0.36, 0.0128, 0.0128],
        [0.48, 0.019, 0.019],
        [0.65, 0.032, 0.032],
        [0.85, 0.034, 0.034],
        [0.8636, 0.03, 0.03],
      ],
      24,
    )
    loft('#2a2530', [
      [0.021, HANDLE, HANDLE],
      [0.246, HANDLE, HANDLE],
    ])
    for (const z of [0.611, 0.628])
      loft('#583e2c', [
        [z, 0.033, 0.033],
        [z + 0.008, 0.033, 0.033],
      ])
  })
  wood.rotation.y = Math.PI / 2
  // One for each man who has his bat with him: at the plate, on deck, on his way.
  const bats = [bat]
  function drawBat({ position, rotation }) {
    let free = bats.find((b) => !b.visible)
    if (!free) world.add(free = bat.clone()), bats.push(free)
    free.position.copy(position)
    free.quaternion.copy(rotation)
    free.visible = true
  }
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
  const releasedBats = new WeakMap()
  let active = new Set()
  let lastUniforms
  let lastPlays = data.plays
  let roster = dugoutRoster(data.plays)
  const crew = umpires()
  // Reserve contact shadow slots for active players, coaches, umpires, and side-change walks.
  const count = Math.max(30, ...data.plays.map((p) => p.actors.length))
  const shadows = contactShadows(world, count + 3 + crew.length)
  const frustum = new T.Frustum()
  const bounds = new T.Sphere(new T.Vector3(), 2.56)
  const maxRatio = renderer.getPixelRatio()
  let motionRatio = Math.min(maxRatio, devicePixelRatio),
    slowFrames = 0
  const size = new T.Vector2()
  const draw = (play, t, view, info, running, dt, uniforms, weather, showZone = false, extra = null) => {
    if (athlete.baseBody) info = bareBatting(play, info)
    const { timing, batting, ballEnd, events: sequence } = info
    updateCrowd((extra?.elapsed ?? 0) + t, extra?.reaction ?? 0)
    const inspect = extra?.inspect
    updateBoard(inspect?.blind ? false : extra?.boardFrame ?? false)
    drawWeather(weather, t)
    lighting.update(!!extra?.night, weather?.rain, (extra?.elapsed ?? 0) + t)
    const playsList = extra?.plays ?? data.plays
    if (playsList !== lastPlays) {
      lastPlays = playsList
      roster = dugoutRoster(playsList)
    }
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
    const sideChange = extra?.sideChange ?? null
    const changing = Boolean(sideChange && t > play.duration)
    const { physical, ball: ballPos, ballVisible, possession, playTime, fieldTime, hitter, hitterTime, deflecting, dirtBall, walksOff, poseOf, mask, withoutMask } =
      momentAt(play, t, info, data.park, changing, running, !athlete.baseBody)
    const gate = changing && sideChange.gate
    openGate(gate?.side, gate ? gateOpen(sideChange, t - play.duration) : 0)
    updateOnDeck(onDeckBattingTeam(play, sideChange, t), uniforms)
    const model = drawPhysical(physical, {
      wire: inspect?.wire,
      measured: inspect?.measured,
      actors: play.actors,
      uniforms,
      t,
    })
    ball.position.copy(ballPos)
    const rotation = physical ? [...(play.ballSpin ?? []), ...physical.spin] : play.ballSpin
    const spinning = orientBall(ball.quaternion, rotation, physical ? t : Math.min(playTime, ballEnd))
    // Older recordings can run straight through the raised ground.
    if (!physical) ball.position.z = Math.max(ball.position.z, BALL_RADIUS + moundHeight(ball.position.x, ball.position.y, data.park))
    ball.visible = ballVisible
    for (const each of bats) each.visible = false
    const releaseAt = athlete.baseBody && batting ? batReleaseTime(play, hitter, batting) : null
    const released = releaseAt != null && playTime > releaseAt
    if (athlete.baseBody) {
      // Held bats are emitted only by the hands in drawActor, including on deck.
      if (released && !walksOff && (!changing || sideChange.walkUp)) {
        if (!releasedBats.has(play)) {
          const poseAt = when => momentAt(play, when, info, data.park, false, false, false).poseOf(hitter)
          releasedBats.set(play, releaseFromGrip(athlete, hitter, poseAt, releaseAt))
        }
        const loose = releasedBats.get(play)
        if (loose) drawBat(loose(playTime - releaseAt))
      }
    } else {
      // A bat on the ground stays there while the next hitter comes up.
      const drop = (!changing || sideChange.walkUp) && batting && batDrop(play, hitter, batting, data.park.base)
      const heldAt = batting ? swingClock(batting, hitterTime) : hitterTime
      const hbp = !changing && batting && hbpInfo(play, hitter, batting)
      const mirror = Math.sign(hitter.track[0][1][0]) || 1
      const drawnBat = walksOff || changing && !(drop && playTime > drop.at)
        ? null
        : drop && playTime > drop.at
          ? batPose(drop, playTime)
          // Between his two hands and the dirt only the bottom hand has it.
          : (drop && playTime > batting.finish && carriedBat(play, hitter, playTime, batting, data.park.base))
            || batting && applyHbpBat(swingBat(play, hitter, heldAt), hbpMotion(hbp, hitterTime), hitter, mirror)
      if (drawnBat) drawBat(drawnBat)
    }
    const shot = (!changing && closeShot(view, play, info, data.park)) || shotAt(view, t, timing, sequence, play.followed ?? play, sideChange)
    strikeZone.visible = !changing && strikeZoneVisible(showZone, shot.mode)
    showPitch(strikeZone.visible ? markAt(play, playTime, extra?.previous) : null)
    const flight = changing || deflecting || dirtBall ? null : ballFlight(play, playTime, { timing, events: sequence })
    trail.visible = !physical && ball.visible && trailShown(flight, shot.mode)
    const threePanel = view === PANEL_VIEW && !changing && shot.mode === 'broadcast-pitch' && runnersAboard(play)
    canvas.classList.toggle('panel-pitch', threePanel)
    const scoreBottom = scoreboard && !scoreboard.hidden
      ? Math.max(0, Math.ceil(scoreboard.getBoundingClientRect().bottom - renderer.domElement.getBoundingClientRect().top))
      : 0
    const layout = threePanel && broadcastPanels(play, fieldTime, data.park.base, width, height, scoreBottom, panelBoxes())
    const bottom = layout ? layout.bottom : 0
    const mainHeight = height - bottom
    const main = inspectionCamera(physical, inspect?.camera) ?? layout?.main ?? framing(play.followed ?? play, fieldTime, shot, width / height, sequence, {
      base: data.park.base, park: data.park, orbit: extra?.orbit,
    })
    const { target, fov } = main
    const fovScale = aim(camera, frustum, main, width / mainHeight)
    const inset = inspect?.camera || changing || layout ? null
      : runnerInset(play, fieldTime, shot, data.park.base, width, height, scoreBottom, panelBoxes())
    closeups.prepare(layout ? layout.insets : inset ? [inset] : [])
    const fromAbove = shot.mode === 'birds-eye' || shot.mode === 'overhead'
    const wideView =
      fromAbove ||
      shot.mode === 'broadcast-pitch' ||
      shot.mode === 'broadcast-high' ||
      shot.mode === 'broadcast-change' ||
      shot.mode === 'broadcast-pitcher' ||
      shot.mode === 'broadcast-batter' ||
      shot.mode.startsWith('stands-')
    // Relax fog in wide stadium views so outfielders and the wall stay crisp.
    // Straight down, the camera is hundreds of metres up: no haze at all.
    scene.fog.near = shot.mode === 'overhead' ? main.far : wideView ? 140 : 68
    scene.fog.far = shot.mode === 'overhead' ? 2 * main.far : wideView ? 420 : 262
    // With Tracking on, a ball in play has its routes in every wide view too.
    const routes = !physical && !changing && (shot.mode === 'overhead' || extra?.tracking &&
      play.pitch?.call === 'InPlay' && playTime > timing?.contact && ROUTE_SHOTS.test(shot.mode))
    drawRoutes(routes ? play : null, playTime, data.park, main.height ? main.height / height : ROUTE_PIXEL_M)
    drawTracking(extra?.tracking && !changing && !physical ? play : null, playTime, main.position, fovScale / mainHeight, extra?.tracking?.previous)
    const wall = drawBounce(play, timing?.contact, sequence, t, weather?.rain)
    const ballHeight = ballReferenceHeight(width, mainHeight, ratio, fromAbove)
    if (trail.visible) {
      // Start the outgoing streak at the wall so it never cuts the corner.
      const span = Math.min(TRAIL_SPAN, playTime - Math.max(flight.start, wall ?? -Infinity))
      for (let i = 0; i < trailCount; i++) {
        const at = playTime - span * (1 - i / (trailCount - 1))
        trailPoints[i].copy(i === trailCount - 1 ? ball.position : ballAt(play.ball, at))
      }
      // Keep the head at least 1.5 reference pixels wide so a far ball still leaves a streak.
      const head = Math.max(BALL_RADIUS, (0.75 * main.position.distanceTo(ball.position) * fovScale) / ballHeight)
      const points = trail.geometry.attributes.position
      trailRibbon(trailPoints, main.position, head, points)
      points.needsUpdate = true
    }
    const glintRule = ballGlint(
      ballPixels(main.position.distanceTo(ball.position), fovScale, ballHeight),
      fromAbove, ball.position.z,
    )
    glint.visible = !physical && ball.visible && glintRule.opacity > 0.01 && (fromAbove || !!flight)
    glint.material.opacity = glintRule.opacity
    glint.scale.setScalar((glintRule.px * fovScale) / ballHeight)
    shadows.begin()
    const visible = new Set()
    const signals = umpireSignals(play, sequence, data.park.base)

    function drawActor(actor, pose) {
      fitMound(pose, data.park, playTime)
      // The hitter keeps the guard on his shin until the next pitch.
      pose.batting = !actor.fielding && (actor.id === play.batter || Boolean(pose.carriedBat))
      if (!physical && !athlete.baseBody && pose.heldBall) {
        ball.position.copy(pose.heldBall)
        ball.position.z += pose.moundLift
        ball.visible = true
      }
      if (!athlete.baseBody && pose.carriedBat) drawBat(pose.carriedBat)
      const hip = pose.pelvis
      bounds.center.set(hip.x * pose.mirror, hip.z + pose.moundLift, -hip.y)
      const inMain = frustum.intersectsSphere(bounds)
      const detail = closeups.detail(bounds)
      const ownsBall = !physical && possession?.actor === actor
      const holding = athlete.baseBody && (ownsBall || (!physical && pose.heldBall) || pose.arms[1].grip)
      if (!inMain && !detail && !holding) return
      const inDugout = Boolean(actor.bench || actor.manager)
      if (!inDugout) {
        for (const leg of pose.legs) fitToBase(leg, data.park.base)
        if (hip.z > 0.2) shadows.draw(pose)
      }
      // At roughly a tenth of frame height, switch to the lighter
      // silhouette with the same joints. Keep detail stable across seeks.
      const span = inMain ? camera.position.distanceTo(bounds.center) * fovScale : Infinity
      // Keep the detailed runners. Peripheral coaches and fielders can
      // use the single-draw field mesh in the small corner windows.
      const peripheral = !inMain && (actor.coach || actor.umpire || actor.fielding)
      const far = Math.min(span, detail?.span ?? Infinity) > 16.5 ||
        (threePanel && (peripheral || inDugout || actor.umpireRole === 2))
      const roleTag = actor.bench ? 'b' : actor.manager ? 'm' : actor.coach ? 'c' : 'p'
      const key = [actor.id, actor.playerId, roleTag, pose.mirror, pose.gloveArm, far].join('/')
      if (!rigs.has(key))
        rigs.set(key, playerRig(world, athlete, actor, pose.mirror, pose.gloveArm, far, uniforms))
      const move = rigs.get(key)
      visible.add(move)
      const pixels = Math.max(mainHeight / span, detail?.pixels ?? 0)
      // A pause changes render resolution, not the camera. Keep facial
      // features and fingers at the same LOD while playing and scrubbing.
      const fk = move(pose, t, pixels * maxRatio)
      if (fk?.heldBat && !(actor === hitter && released)) drawBat(fk.heldBat)
      const held = physical ? null : ownsBall ? fk?.hands[possession.glove ? pose.gloveArm : 1 - pose.gloveArm]
        : !possession && fk?.heldBall
      if (held) {
        ball.position.copy(held)
        ball.position.x *= pose.mirror
        ball.position.z += pose.moundLift
        ball.visible = ownsBall ? ballVisible : true
        trail.visible = false
        glint.visible = false
      }
    }

    if (changing) {
      const changeT = t - play.duration
      const state = sideChangeState(sideChange, changeT)
      for (const mover of state.active) {
        const pose = breakPose(mover, changeT, sideChange)
        const bareHeaded = mask && mover.actor.fielding && mover.actor.id === mask.catcher.id && mover.actor.playerId === mask.catcher.playerId
        drawActor(mover.actor, bareHeaded ? withoutMask(pose) : pose)
      }
      for (const actor of crew) {
        drawActor(actor, umpirePose(play, actor, t, sequence, data.park.base, timing, sideChange.umpires))
      }
      for (const actor of activeBenchCrew(roster, play, data.park, state.benchOptions)) {
        drawActor(actor, dugoutPose(play, actor, t, sequence, signals))
      }
    } else {
      // The man on deck. He may set off before the play is over.
      const deck = extra?.deck
      const early = sideChange?.walkUp?.pose && sideChange.walkUp.depart < 0
      if (deck) drawActor(deck.actor, early ? sideChange.walkUp.pose(t - play.duration) : deckPose(deck, t))
      // Fielders set off for their places while the last runner still slows down.
      const goingOff = (actor) => {
        const mover = actor.fielding && sideChange?.movers.find((m) => m.leaves < t - play.duration && m.actor.id === actor.id && m.actor.playerId === actor.playerId)
        if (!mover) return null
        const pose = mover.pose(t - play.duration)
        return mask?.catcher.id === actor.id ? withoutMask(pose) : pose
      }
      const benchCrew = activeBenchCrew(roster, play, data.park, deck && {
        onFieldIds: [...play.actors, deck.actor].map((a) => a.id),
        onFieldPlayerIds: [...play.actors, deck.actor].flatMap((a) => a.playerId ?? []),
      })
      for (const actor of [...play.actors, thirdCoach(play), firstCoach(play), ...crew, ...benchCrew]) {
        if (inspect?.blind && actor.umpire) continue
        if (physical && !actor.bench && !actor.coach && !actor.umpire &&
          (actor.id === physical.r.receiver.id || actor.id === physical.r.runner.id)) continue
        let pose
        if (actor.bench || actor.manager) pose = dugoutPose(play, actor, playTime, sequence, signals)
        else if (actor.coach) pose = coachPose(play, actor, playTime, data.park.base, sequence, signals)
        else if (actor.umpire) pose = umpirePose(play, actor, playTime, sequence, data.park.base, timing)
        else pose = goingOff(actor) ?? poseOf(actor)
        drawActor(actor, pose)
      }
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
        'broadcast-change': 56,
        'broadcast-base': 11,
        'broadcast-coach': 12,
        action: 32,
        fielder: 6,
        close: 9,
        'stands-lf': 68,
        'stands-home': 68,
        'stands-rf': 68,
        'birds-eye': 78,
        overhead: Math.max(40, (main.height ?? 0) / 2 + 8),
      }[shot.mode] ?? 16
    // One shadow map covers all three bases and home in the experimental view.
    lighting.focus(ratio < 0.9, target, threePanel ? 28 : radius)
    if (bottom) renderer.setViewport(0, bottom, width, mainHeight)
    {
      renderer.clear()
      far.camera.position.copy(camera.position)
      far.camera.quaternion.copy(camera.quaternion)
      far.camera.fov = fov
      far.camera.aspect = camera.aspect
      far.camera.updateProjectionMatrix()
      renderer.render(far.scene, far.camera)
      renderer.clearDepth()
    }
    if (inspect?.report) inspect.report(physical, model && !running ? measure(model, ball, physical) : [])
    drawBallShadow(ball, flight, timing, main.position, fovScale, ballHeight)
    renderer.render(scene, camera)

    if (!physical && extra?.spinCloseup && spinning && flight && ball.visible)
      spin.draw(renderer, camera, width, height, inset, bottom > 0)
    closeups.draw(renderer, scene, width, height, threePanel, (box, scale) => {
      if (!threePanel) lighting.focus(true, box.target, 6)
      drawBallShadow(ball, flight, timing, box.position, scale, box.h)
    })
  }
  draw.dispose = () => {
    // Rigs own skeletons but share the loaded athlete. Detach them before
    // freeing the park, including its canvas maps and instanced buffers.
    for (const move of rigs.values()) move.dispose()
    drawPhysical(null)
    lighting.dispose()
    const resources = new Set()
    for (const root of [scene, far.scene, spin.scene]) root.traverse(obj => {
      if (obj.isInstancedMesh) resources.add(obj)
      if (obj.geometry && !obj.isSprite) resources.add(obj.geometry)
      for (const m of [obj.material].flat()) {
        if (!m) continue
        resources.add(m)
        for (const value of Object.values(m)) if (value?.isTexture) resources.add(value)
      }
    })
    for (const resource of resources) resource.dispose()
    renderer.renderLists.dispose()
  }
  return draw
}
