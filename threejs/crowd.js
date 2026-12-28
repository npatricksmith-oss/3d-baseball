import * as T from 'three'
import { mergeVertices } from 'three/addons/utils/BufferGeometryUtils.js'
import { crowdResponse } from './fan-reactions.js'
import { useSectionBounds } from './seating-bounds.js'

function randomStream(seed) {
  let state = seed >>> 0
  return () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0
    return state / 4294967296
  }
}

export function attendance(data) {
  const seed = (data.seed ?? data.day ?? 0) ^ ((data.park.id ?? 0) * 997)
  const random = randomStream(seed)
  random()
  return .45 + .51 * random()
}

// No look-ahead. Even an eventual home run starts as contact, and a
// close game in the late innings draws a bigger reaction to an out.
export function reaction(play, t, info, signals) {
  const before = play.pitch?.before
  // A replay with both halves and the count uses the same timing as
  // the sound mix. Old highlights may not identify the batting side.
  if (before?.top != null) return crowdResponse(play, info, signals).at(t).energy
  const close = before && before.inning >= 7 && Math.abs(before.score[0] - before.score[1]) <= 2
  let level = 0
  function swell(at, size) {
    if (at == null || at > t) return
    const age = t - at
    level = Math.max(level, size * T.MathUtils.smoothstep(age, 0, .36) * Math.exp(-Math.max(0, age - 1) / 2))
  }
  swell(info.timing?.contact, .36)
  // Let the crowd build as a visibly deep drive carries toward the wall.
  for (const [at, [x, y, z]] of play.ball ?? []) {
    if (at > t) break
    if (z > 6 && Math.hypot(x, y) > 85) {
      swell(at, .88)
      break
    }
  }
  for (const signal of signals ?? []) {
    if (signal.kind === 'out' || signal.strikeThree || signal.kind === 'safe')
      swell(signal.at, close ? .96 : .63)
    else if (signal.kind === 'strike') swell(signal.at, .19)
  }
  if (t >= (play.recordedEnd ?? play.duration) && before && play.pitch.after.score.some((n, i) => n > before.score[i]))
    level = Math.max(level, Math.exp(-(t - (play.recordedEnd ?? play.duration)) / 2))
  return level
}

// Each section shares the same animation. Head, shirt and arms
// share a local vertical axis. Feet stay planted as people stand.
function fans(close = false) {
  const positions = [], colors = [], joints = []
  function part(x, z, w, h, color, joint, y = 0, depth = w) {
    // The shirt and limbs meet at their ends, so skip the hidden caps.
    const open = close && joint !== 1
    const geo = joint === 1 ? new T.IcosahedronGeometry(1) :
      new T.CylinderGeometry(.91, .72, 2, 5, 1, open).rotateX(Math.PI / 2).toNonIndexed()
    const p = geo.attributes.position
    for (let i = 0; i < p.count; i++) {
      positions.push(x + p.getX(i) * w, y + p.getY(i) * depth, z + p.getZ(i) * h)
      colors.push(...new T.Color(color).toArray())
      joints.push(joint)
    }
    geo.dispose()
  }
  if (close) {
    // These seats are visible right down to the feet. The cap bill,
    // sleeves and lap break up the silhouette behind the screen.
    part(0, .35, .225, .327, '#eeeff1', 0, -.025, .165)
    part(0, .782, .126, .15, '#da976e', 1, -.085, .145)
    part(0, .881, .133, .074, '#33363d', 1, -.068, .157)
    part(0, .878, .10, .014, '#353f47', 1, -.20, .089)
    for (const side of [-1, 1]) {
      part(side * .203, .408, .069, .204, '#e2e3e6', 5, -.065)
      part(side * .197, .238, .055, .121, '#ce936a', 6, -.134)
      part(side * .103, .067, .1, .103, '#384552', 3, -.136, .234)
      part(side * .103, -.159, .083, .231, '#394957', 4, -.27, .1)
    }
  } else {
    part(0, .43, .242, .38, '#f3f4fa', 0)
    part(0, .92, .155, .19, '#d79870', 1)
    part(0, 1.055, .16, .085, '#384655', 1)
    for (const side of [-1, 1]) part(.23 * side, .47, .075, .29, '#ebbd98', 2)
  }
  const geometry = new T.BufferGeometry()
  geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
  geometry.setAttribute('color', new T.Float32BufferAttribute(colors, 3))
  geometry.setAttribute('joint', new T.Float32BufferAttribute(joints, 1))
  // A fan's shape and joint attributes stay the same across sections.
  // Index identical corners before adding the per-instance animation data.
  const model = mergeVertices(geometry, 1e-6)
  const material = new T.MeshBasicMaterial({ vertexColors: true })
  if (close) material.defines = { FIELD_BOX: 1 }
  const clock = { value: 0 }, energy = { value: 0 }
  material.onBeforeCompile = shader => {
    Object.assign(shader.uniforms, { clock, energy })
    shader.vertexShader = 'attribute float phase, joint; uniform float clock, energy;\n' +
      shader.vertexShader.replace('#include <begin_vertex>', `
        vec3 transformed = position;
        float wave = sin(phase * 100. + clock * (3. + phase * 3.));
        float stand = smoothstep(phase*.85, phase*.85+.20, energy);
        transformed.z += .51 * stand + (.023 + .045*stand) * wave;
        transformed.x += .035 * wave;
        #ifdef FIELD_BOX
        if (joint > 4.5) {
          float tilt = stand * (2.75 + .26*wave);
          float dy = position.y + .06, dz = position.z - .59;
          transformed.y += (cos(tilt) - 1.) * dy + sin(tilt) * dz;
          transformed.z += (cos(tilt) - 1.) * dz - sin(tilt) * dy;
        } else if (joint > 2.5) {
          // Plant the shin. The lap unfolds towards the knee as the
          // spectator gets up, without sliding the feet along a row.
          float lift = joint > 3.5 ? 0. : smoothstep(-.33, .02, position.y);
          transformed.z = position.z + .51 * stand * lift;
          transformed.x = position.x;
        }
        #else
        if (joint > 1.5) {
          float angle = stand * (2.5 + .37*wave);
          float lengthFromShoulder = .73 - position.z;
          transformed.x += sign(position.x) * sin(angle) * lengthFromShoulder;
          transformed.z += (1. - cos(angle)) * lengthFromShoulder;
        }
        #endif
      `).replace('#include <color_vertex>', `
        #include <color_vertex>
        #ifdef FIELD_BOX
        if (joint > .5 && joint != 5.) vColor.rgb = color * (.36 + .54 * fract(phase * 17.));
        vColor.rgb *= .58 + .42 * smoothstep(.0, .87, position.z);
        #else
        if (joint > .5) vColor.rgb = color * (.36 + .54 * fract(phase * 17.));
        #endif
      `)
  }
  return {
    section(count) {
      const shape = new T.BufferGeometry()
      shape.setIndex(model.index)
      for (const [name, attr] of Object.entries(model.attributes)) shape.setAttribute(name, attr)
      shape.setAttribute('phase', new T.InstancedBufferAttribute(new Float32Array(count), 1))
      return new T.InstancedMesh(shape, material, count)
    },
    update(t, strength) {
      clock.value = t
      energy.value = strength
    },
  }
}

function path(line) {
  const loop = new T.CurvePath()
  for (let i = 1; i < line.length; i++) {
    const a = new T.Vector3(...line[i-1], 0), b = new T.Vector3(...line[i], 0)
    loop.add(new T.LineCurve3(a, b))
  }
  return loop
}

export function crowd(world, park, line, fraction, { boxes = [], upper = line, pole = 0 } = {}) {
  const rng = randomStream(137 + (park.id ?? 0))
  const slots = []
  // Keep the original distances for every random choice, including the
  // start of the next row. Only foul-side seats move back behind the boxes.
  const loop = path(line)
  const length = loop.getLength()
  const back = pole ? path(upper.slice(pole)) : null
  const outfield = pole ? loop.getCurveLengths()[pole - 1] : length
  const radial = new T.Vector3()
  function place(u, depth, z) {
    const d = u * length
    const p = back && d > outfield
      ? back.getPoint((d - outfield) / (length - outfield))
      : loop.getPoint(u)
    radial.set(p.x, p.y - park.rubber, 0).normalize()
    return p.addScaledVector(radial, depth).setZ(z)
  }
  for (let row = 0; row < 17; row++) {
    for (let d = rng() * 2; d < length; d += 1.4 + rng() * 2) {
      if (d % 9.5 < 1.2 || rng() > fraction * .72) continue
      slots.push({ position: place(d / length, 1 + row * .86, 2.91 + row * .408), section: Math.floor(d / 35) })
    }
  }
  const shape = new T.Object3D()
  const shirts = ['#657f90', '#c3c1ab', '#944a40', '#557992', '#36495f', park.wallColor ?? '#38565e']
  const upperRows = fans(), fieldBoxes = fans(true), concourse = fans()
  // Assign colors and motion in row order, before grouping. A tight lens
  // can discard whole sections without changing who sits in them.
  function seatRows(rows, random, close) {
    const sections = new Map()
    for (const [i, { position, yaw, section }] of rows.entries()) {
      shape.position.copy(position)
      if (close) shape.position.z += .41
      shape.rotation.z = close ? yaw + (random() - .5) * .28 : Math.atan2(-position.x, position.y - park.rubber)
      shape.scale.setScalar(close ? .88 + .16 * random() : .83 + .22 * random())
      shape.updateMatrix()
      const shirt = shirts[Math.floor(random() * shirts.length)]
      if (!sections.has(section)) sections.set(section, [])
      sections.get(section).push({ matrix: shape.matrix.clone(), shirt, i })
    }
    for (const people of sections.values()) {
      const seats = (close ? fieldBoxes : upperRows).section(people.length)
      seats.name = close ? 'box-spectators' : 'spectators'
      people.forEach(({ matrix, shirt, i }, j) => {
        seats.setMatrixAt(j, matrix)
        seats.setColorAt(j, new T.Color(shirt))
        seats.geometry.attributes.phase.setX(j, (i * .618034) % 1)
      })
      seats.computeBoundingBox()
      // Allow for hands overhead and the rise from a seated pose.
      useSectionBounds(seats, [seats.boundingBox.expandByScalar(1.5)])
      world.add(seats)
    }
  }
  seatRows(slots, rng, false)
  const boxRandom = randomStream(7907 + (park.id ?? 0))
  seatRows(boxes.filter(() => boxRandom() < fraction * .52), boxRandom, true)
  const walkers = concourse.section(Math.round(42 * fraction))
  walkers.name = 'concourse'
  walkers.frustumCulled = false
  for (let i = 0; i < walkers.count; i++) {
    walkers.setColorAt(i, new T.Color(shirts[i % shirts.length]))
    walkers.geometry.attributes.phase.setX(i, (i * .618034) % 1)
  }
  world.add(walkers)
  return (t, strength) => {
    upperRows.update(t, strength)
    fieldBoxes.update(t, strength)
    concourse.update(t, 0)
    for (let i = 0; i < walkers.count; i++) {
      const speed = (i % 2 ? 1 : -1) * (1 + (i % 5) * .11)
      const u = (i * .618034 + t * speed / length) % 1
      shape.position.copy(place(u < 0 ? u+1 : u, 15.9, 10.08 + .045 * Math.sin(9*t + i)))
      shape.scale.set(.95,.95,1.15)
      shape.updateMatrix()
      walkers.setMatrixAt(i, shape.matrix)
    }
    walkers.instanceMatrix.needsUpdate = true
  }
}
