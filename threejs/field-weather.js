import * as T from 'three'

// Hoist fixed at the pole. Let the free edge hang in a lull and ripple
// across the mean wind. The clock is the play time, including on a seek.
const columns = 20, rows = 8
function flag(color) {
  const geometry = new T.PlaneGeometry(1, 1, columns, rows)
  const colors = []
  for (let j = 0; j <= rows; j++) {
    const band = new T.Color(j >= 3 && j <= 5 ? '#fff4cf' : color)
    for (let i = 0; i <= columns; i++) colors.push(...band.toArray())
  }
  geometry.setAttribute('color', new T.Float32BufferAttribute(colors, 3))
  const cloth = new T.Mesh(geometry, new T.MeshLambertMaterial({
    side: T.DoubleSide, vertexColors: true,
  }))
  geometry.boundingSphere = new T.Sphere(new T.Vector3(), 6)
  return cloth
}

function fly(cloth, wind, t, phase) {
  const speed = Math.hypot(wind.x, wind.y)
  const lift = speed / Math.hypot(speed, 1.8)
  const positions = cloth.geometry.attributes.position
  cloth.rotation.z = speed ? Math.atan2(wind.y, wind.x) : 0
  for (let i = 0; i <= columns; i++) {
    const u = i / columns
    const wave = speed ? 10 * u - (3 + speed) * t + phase : 0
    const x = 0.09 + u * (0.55 + 3.5 * lift)
    const y = u * (0.13 * Math.sin(14 * u) + 0.36 * lift * Math.sin(wave))
    const z = -3.9 * u * Math.sqrt(1 - lift * lift) + 0.14 * u * lift * Math.cos(wave)
    for (let j = 0; j <= rows; j++)
      positions.setXYZ(j * (columns + 1) + i, x, y, z - 2.1 * j / rows)
  }
  positions.needsUpdate = true
  cloth.geometry.computeVertexNormals()
}

// Repeat a volume of drops around the camera. World-space streaks pass
// behind the players and stop at the grass. One draw call, no per-frame
// particle integration or random draws.
function shower() {
  const geometry = new T.BufferGeometry()
  const points = []
  let seed = 264
  function random() {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    return seed / 2 ** 32
  }
  for (let i = 0; i < 24000; i++) {
    const x = random(), y = random(), z = random()
    points.push(x, y, z, x, y, z)
  }
  geometry.setAttribute('position', new T.Float32BufferAttribute(points, 3))
  const material = new T.ShaderMaterial({
    transparent: true, depthWrite: false,
    uniforms: {
      time: { value: 0 }, wind: { value: new T.Vector2() },
      center: { value: new T.Vector3() }, ahead: { value: 0 },
    },
    vertexShader: `
      uniform float time;
      uniform vec2 wind;
      uniform vec3 center;
      uniform float ahead;
      varying float opacity;
      void main() {
        vec3 velocity = vec3(wind, -6.0 - 2.0 * position.x);
        vec3 delta = mod(position * 48.0 + velocity * time - center + 24.0, 48.0) - 24.0;
        float distanceM = length(delta);
        // The center-field lens sees a narrower, deeper column of rain.
        float farM = clamp(9.0 + 1.2 * projectionMatrix[1][1], 12.0, 24.0);
        float end = float(gl_VertexID % 2);
        // Keep drops off a lens inside the column.
        float clear = ahead > 0.0 ? 1.0 : smoothstep(2.0, 5.0, distanceM);
        float streak = ahead > 0.0 ? 0.019 : min(0.019, 0.14 / projectionMatrix[1][1]);
        opacity = (0.45 - 0.30 * end) * clear
          * (1.0 - smoothstep(farM * 0.7, farM, distanceM));
        vec3 p = center + delta - end * velocity * streak;
        opacity *= smoothstep(0.0, 0.12, p.z);
        gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.0);
      }`,
    fragmentShader: `
      varying float opacity;
      void main() {
        gl_FragColor = vec4(0.76, 0.88, 1.0, opacity);
        #include <colorspace_fragment>
      }`,
  })
  const rain = new T.LineSegments(geometry, material)
  rain.frustumCulled = false
  // The column surrounds the lens. The center-field pitch camera draws nothing
  // close to it, so there the column stands over the mound and the plate.
  const forward = new T.Vector3()
  rain.onBeforeRender = (renderer, scene, camera) => {
    const { center, ahead } = material.uniforms
    ahead.value = camera.near > 1 ? camera.near + 20 : 0
    camera.getWorldDirection(forward).multiplyScalar(ahead.value).add(camera.position)
    center.value.set(forward.x, -forward.z, forward.y)
    material.uniformsNeedUpdate = true
  }
  return rain
}

export function fieldWeather(world, park) {
  // Three poles in left-center, along the rear bullpen wall, clear of both practice lanes.
  const flags = ['#b32231', '#164888', '#c62736'].map((color, i) => {
    const [x, y] = park.fence[Math.round((park.fence.length - 1) * (0.29 + i * 0.04))]
    const scale = 1 + 7.35 / Math.hypot(x, y)
    const height = i === 1 ? 21 : 19
    const pole = new T.Mesh(new T.CylinderGeometry(0.09, 0.16, height, 8),
      new T.MeshLambertMaterial({ color: '#d7d9d4' }))
    pole.rotation.x = Math.PI / 2
    pole.position.set(x * scale, y * scale, height / 2)
    const cloth = flag(color)
    cloth.position.set(x * scale, y * scale, height - 0.2)
    world.add(pole, cloth)
    return { pole, cloth }
  })
  let rain, previous
  return (weather, t) => {
    flags.forEach(({ pole, cloth }, i) => {
      pole.visible = cloth.visible = !!weather
      if (weather && (weather !== previous || weather.x || weather.y)) fly(cloth, weather, t, i * 2)
    })
    previous = weather
    if (weather?.rain) {
      if (!rain) {
        rain = shower()
        world.add(rain)
      }
      rain.material.uniforms.time.value = t
      rain.material.uniforms.wind.value.set(weather.x, weather.y)
      rain.visible = true
    } else if (rain) rain.visible = false
  }
}
