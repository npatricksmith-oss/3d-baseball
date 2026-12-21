import {
  DataTexture, LinearFilter, LinearMipmapLinearFilter, MeshStandardMaterial,
  RepeatWrapping, Vector2,
} from 'three'

// Original, tileable knit. One tile per 24 cm, shared by both teams.
// Red and green hold linear occlusion and roughness. Normal slopes come
// from the same height field, so a ridge catches light on the raised side.
function weave() {
  const size = 256
  const n = size * size
  const height = new Float32Array(n)
  const packed = new Uint8Array(4 * n)
  const normal = new Uint8Array(4 * n)
  const color = new Uint8Array(4 * n)
  let seed = 1147
  for (let i = 0; i < n; i++) {
    const x = (i % size) * Math.PI * 2 / size
    const y = Math.floor(i / size) * Math.PI * 2 / size
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0
    const fibre = seed / 2 ** 32 - 0.5
    const rib = Math.cos(64 * x + 1.3 * Math.sin(48 * y))
    const stitch = Math.sin(48 * y) * Math.cos(32 * x)
    const yarn = 0.36 * rib + 0.34 * stitch + 0.3 * fibre
    const crease = Math.sin(4 * x + 3 * y + 1.8 * Math.sin(2 * y)) *
      Math.cos(x - 3 * y + Math.sin(4 * x))
    height[i] = yarn + 0.84 * crease
    const value = Math.min(255, 232 + 27 * yarn + 6 * crease)
    color.set([value, value, value, 255], i * 4)
    packed.set([236 + 19 * yarn, 226 - 24 * yarn, 0, 255], i * 4)
  }
  const at = (x, y) => height[(y & 255) * size + (x & 255)]
  for (let i = 0; i < n; i++) {
    const x = i % size, y = Math.floor(i / size)
    const dx = 0.31 * (at(x - 1, y) - at(x + 1, y))
    const dy = 0.31 * (at(x, y - 1) - at(x, y + 1))
    const scale = 127 / Math.hypot(dx, dy, 1)
    normal.set([128 + dx * scale, 128 + dy * scale, 128 + scale, 255], 4 * i)
  }
  const tile = data => {
    const texture = new DataTexture(data, size, size)
    texture.wrapS = texture.wrapT = RepeatWrapping
    texture.generateMipmaps = true
    texture.minFilter = LinearMipmapLinearFilter
    texture.magFilter = LinearFilter
    texture.anisotropy = 2
    texture.needsUpdate = true
    return texture
  }
  const mask = tile(packed)
  return { map: tile(color), normalMap: tile(normal), roughnessMap: mask, aoMap: mask }
}

export const textile = new MeshStandardMaterial({
  vertexColors: true, ...weave(), normalScale: new Vector2(0.56, 0.56),
})
export const equipment = new MeshStandardMaterial({ vertexColors: true, roughness: 0.68 })
export const shell = new MeshStandardMaterial({ vertexColors: true, roughness: 0.41 })
