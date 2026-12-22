import * as T from 'three'
import { lightTowerPositions } from './stands.js'

// Use a separate depth pass for the distant sky and skyline. Sampling on a
// horizontal plane keeps the clouds fixed in the world through camera cuts.
export function skyDome() {
  const uniforms = {
    horizon: { value: new T.Color() }, high: { value: new T.Color() },
    cloud: { value: new T.Color() }, time: { value: 0 },
  }
  const material = new T.ShaderMaterial({
    uniforms, side: T.BackSide, depthWrite: false,
    vertexShader: `
      varying vec3 ray;
      void main() {
        ray = position;
        gl_Position = projectionMatrix * vec4(mat3(viewMatrix) * position, 1.);
      }`,
    fragmentShader: `
      varying vec3 ray;
      uniform vec3 horizon, high, cloud;
      uniform float time;
      float hash(vec2 p) {
        vec3 a = fract(p.xyx * .1031);
        a += dot(a, a.yzx + 33.33);
        return fract((a.x + a.y) * a.z);
      }
      float noise(vec2 p) {
        vec2 i = floor(p), f = fract(p);
        f = f*f*(3.-2.*f);
        return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),
                   mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);
      }
      void main() {
        vec3 d = normalize(ray);
        vec2 uv = d.xz * 1.65 / max(d.y+.08,.08) + vec2(.022,.004)*time;
        float n = .53*noise(uv)+.27*noise(uv*2.1)+.14*noise(uv*4.3)+.06*noise(uv*9.);
        vec3 sky = mix(horizon, high, smoothstep(-.06,.58,d.y));
        float cover = smoothstep(.51,.8,n)*smoothstep(.012,.14,d.y);
        gl_FragColor = vec4(mix(sky,cloud,cover),1.);
        #include <colorspace_fragment>
      }`,
  })
  const dome = new T.Mesh(new T.SphereGeometry(32000, 24, 16), material)
  dome.frustumCulled = false
  dome.renderOrder = -100
  return dome
}

export function parkLighting(scene, world, park, dome, city) {
  const ambient = new T.HemisphereLight(0xe4f1ff, 0xffdbba)
  const sun = new T.DirectionalLight(0xfff2de)
  const towers = world.getObjectByName('field-lights')
  const surround = world.getObjectByName('night-ground')
  const beyond = ['outer-hills', 'outer-trees'].map(name => world.getObjectByName(name)).filter(Boolean)
  const daylight = beyond.map(mesh => mesh.material)
  // Unlit silhouettes keep the six banks from putting white reflections
  // on the far side of the hills. Preserve the colours of individual trees.
  const silhouette = new T.MeshBasicMaterial({ color: '#182642' })
  scene.add(ambient, sun, sun.target)
  // Approximate the parallel rays from each distant bank. Two opposing
  // banks cast shadows. All six contribute to gloss on leather and metal.
  const banks = lightTowerPositions(park).map(({ x, y, height, bearingDeg }) => {
    // Shift a little light from the four shallow fill beams to the two
    // steeper shadow casters. Keep full light on horizontal turf steady.
    const key = Math.abs(bearingDeg) === 110
    const light = new T.DirectionalLight(0xf4f8ff, key ? 2.88 : .72)
    light.position.set(x, height, -y)
    light.target.position.set(0, 0, -park.rubber - 6)
    scene.add(light, light.target)
    light.castShadow = key
    return light
  })
  sun.castShadow = true
  const casters = [sun, ...banks.filter(l => l.castShadow)].map(light => {
    const detail = light.shadow
    detail.mapSize.setScalar(light === sun ? 2048 : 1024)
    detail.camera.far = 320
    detail.normalBias = .006
    detail.radius = light === sun ? 1.1 : .88
    detail.bias = -.00012
    const motion = detail.clone()
    motion.mapSize.setScalar(light === sun ? 1024 : 512)
    const offset = light === sun ? new T.Vector3(-43, 62, 32)
      : light.position.clone().sub(light.target.position)
    offset.setLength(150)
    return { light, detail, motion, offset }
  })
  let lastNight
  return {
    update(night, rain, time) {
      const u = dome.material.uniforms
      u.time.value = time
      u.horizon.value.set(night ? '#0b1429' : rain ? '#899ba9' : '#79b2da')
      u.high.value.set(night ? '#010413' : rain ? '#556b7e' : '#2167a5')
      u.cloud.value.set(night ? '#182442' : rain ? '#9cabb5' : '#afc9df')
      scene.fog.color.copy(u.horizon.value)
      sun.intensity = rain ? 1.45 : 2.63
      ambient.intensity = night ? .48 : rain ? 1.85 : 1.62
      if (lastNight === night) return
      lastNight = night
      sun.visible = !night
      for (const light of banks) light.visible = night
      towers.userData.illuminate(night)
      if (surround) surround.visible = night
      // The stadium banks point into the park. Let distant vegetation
      // fall into the blue of the sky beyond the lit seating bowl.
      beyond.forEach((mesh, i) => { mesh.material = night ? silhouette : daylight[i] })
      if (city) city.material.uniforms.night.value = night
    },
    focus(reduced, target, radius) {
      for (const { light, detail, motion, offset } of casters) {
        if (!light.visible) continue
        light.shadow = reduced ? motion : detail
        const camera = light.shadow.camera
        Object.assign(camera, { top: radius, right: radius, bottom: -radius, left: -radius })
        camera.updateProjectionMatrix()
        light.target.position.set(target.x, 0, -target.y)
        light.position.copy(light.target.position).add(offset)
      }
    },
    dispose() {
      beyond.forEach((mesh, i) => { mesh.material = daylight[i] })
      silhouette.dispose()
      for (const { detail, motion } of casters) {
        detail.dispose()
        motion.dispose()
      }
    },
  }
}
