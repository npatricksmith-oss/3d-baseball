import * as T from 'three'

// A single one-sided mesh for each run. One dark thread per 5 cm cell,
// filtered down to a faint tint at distance. Never draw a grid across
// the field when the viewer is looking through the back of the screen.
export function safetyScreen(parent, name, panels) {
  if (!panels.length) return
  const positions = [],
    uv = [],
    indices = []
  for (const [a, b, height] of panels) {
    const i = positions.length / 3
    const u = a.distanceTo(b) / 0.05,
      v = height / 0.05
    positions.push(...a, ...b, b.x, b.y, b.z + height, a.x, a.y, a.z + height)
    uv.push(0, 0, u, 0, u, v, 0, v)
    indices.push(i, i + 1, i + 2, i, i + 2, i + 3)
  }
  const geometry = new T.BufferGeometry()
  geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
  geometry.setAttribute('uv', new T.Float32BufferAttribute(uv, 2))
  geometry.setIndex(indices)
  const data = new Uint8Array(32 * 32 * 4)
  for (let i = 0; i < 32 * 32; i++) data[i * 4 + 3] = i < 32 || i % 32 === 0 ? 255 : 0
  const map = new T.DataTexture(data, 32, 32)
  map.wrapS = map.wrapT = T.RepeatWrapping
  map.generateMipmaps = true
  map.minFilter = T.LinearMipmapLinearFilter
  map.magFilter = T.LinearFilter
  map.needsUpdate = true
  const mesh = new T.Mesh(
    geometry,
    new T.MeshBasicMaterial({
      map,
      transparent: true,
      depthWrite: false,
      opacity: 0.58,
    }),
  )
  mesh.name = name
  parent.add(mesh)
  return mesh
}
