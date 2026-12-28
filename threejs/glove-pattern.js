// Cut the leather in millimetres, in the frame solved by arms.js. X is
// depth into the pocket, Y runs toward the thumb and Z up the fingers.
import { BufferGeometry, CatmullRomCurve3, Color, DataTexture, Float32BufferAttribute, LinearFilter,
  LinearMipmapLinearFilter, MeshStandardMaterial, RepeatWrapping, TubeGeometry, Vector3 } from 'three'
import { ease } from './axes.js'

// A small original, tileable height field. Wrinkles sit underneath the
// fine pebble grain. UVs follow the open cut so the grain bends with it.
function grain() {
  const n = 128
  const pixels = new Uint8Array(n * n * 4)
  let seed = 812
  for (let i = 0; i < n * n; i++) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    const y = 2 * Math.PI * (i % n) / n, z = 2 * Math.PI * Math.floor(i / n) / n
    const wrinkle = Math.sin(9 * y + 4 * z + 3 * Math.sin(3 * z + y) + 1.4 * Math.cos(2 * y - z))
    // Fine lines run with the grain and catch the light on the creases.
    const crease = (0.5 + 0.5 * wrinkle) ** 14
    const h = 222 + (seed / 2 ** 32 - 0.5) * 44 - 22 * crease +
      9 * Math.sin(2 * y - 3 * z) + 6 * Math.cos(4 * z + Math.cos(5 * y))
    pixels.set([h, h, h, 255], 4 * i)
  }
  const texture = new DataTexture(pixels, n, n)
  texture.wrapS = texture.wrapT = RepeatWrapping
  texture.generateMipmaps = true
  texture.minFilter = LinearMipmapLinearFilter
  texture.magFilter = LinearFilter
  texture.needsUpdate = true
  return texture
}

const hide = grain()
export const leather = new MeshStandardMaterial({
  vertexColors: true, map: hide, bumpMap: hide, bumpScale: 0.001, roughness: 0.55,
})

// At a distance the laces cover less than a pixel. Blend their contrast
// into the edge before the small model takes over at a 16.5 m frame.
leather.onBeforeCompile = (shader) => {
  shader.vertexShader = 'attribute float binding;\n' + shader.vertexShader.replace('#include <color_vertex>', `
    #include <color_vertex>
    float span = 2.0 * length(modelViewMatrix[3].xyz) / projectionMatrix[1][1];
    vColor.rgb = mix(vColor.rgb, vec3(0.235, 0.084, 0.034), binding * smoothstep(5.0, 16.5, span));
  `)
}

// A diagonal hinge from the heel to the web. Curl the top over the ball
// and bring the two cheeks together, leaving the wrist and seat still.
// Apply the same bend to the welts, web and lace ends as to the hide.
function fold(x, y, z) {
  const u = y - 0.35 * Math.max(0, z)
  const pinch = Math.sign(u) * (u > 0 ? 0.81 : 0.86) *
    ease(Math.abs(u), 10, 91) * ease(z, -94, -43)
  const curl = 0.68 * ease(z, 25, 151) * (1 - 0.65 * ease(Math.abs(u), 43, 111))
  const across = y * Math.cos(pinch) + x * Math.sin(pinch)
  const depth = x * Math.cos(pinch) - y * Math.sin(pinch)
  return [depth * Math.cos(curl) - z * Math.sin(curl), across, z * Math.cos(curl) + depth * Math.sin(curl)]
}

// A single indexed surface with a closed and a transfer shape. Joining the
// last column of each ring back to its first keeps the normals continuous.
export function pattern() {
  const open = [], closed = [], colors = [], indices = [], binding = []
  function rings(rows, sides, sample, tie = 0) {
    for (let i = 0; i < rows.length; i++) {
      const start = open.length / 3
      for (let j = 0; j < sides; j++) {
        const a = j * 2 * Math.PI / sides
        const [p, color, shade = 1] = sample(rows[i], Math.cos(a), Math.sin(a), i, j)
        binding.push(tie)
        open.push(...p)
        closed.push(...fold(...p))
        new Color(color).multiplyScalar(shade).toArray(colors, colors.length)
        if (!i) continue
        const k = start + j, next = start + (j + 1) % sides
        indices.push(k - sides, next - sides, k, k, next - sides, next)
      }
    }
    const end = open.length / 3 - sides, start = end - (rows.length - 1) * sides
    for (let i = 1; i < sides - 1; i++)
      indices.push(start, start + i + 1, start + i, end, end + i, end + i + 1)
  }
  // Parallel transport a flat lace or round piping along its centre line.
  function cord(color, radius, points, sides = 4) {
    const path = points.map((p) => new Vector3(...p))
    let normal
    rings(path, sides, (p, c, s, i) => {
      const along = (path[i + 1] ?? p).clone().sub(path[i - 1] ?? p).normalize()
      normal ??= Math.abs(along.x) < 0.9 ? new Vector3(1, 0, 0) : new Vector3(0, 1, 0)
      const side = new Vector3().crossVectors(along, normal).normalize()
      normal.crossVectors(side, along)
      return [p.clone().addScaledVector(normal, c * radius).addScaledVector(side, s * radius).toArray(),
        color, 0.95 + 0.18 * c + 0.075 * Math.sin(i * 1.8 + radius)]
    }, radius <= 4 ? 1 : 0)
  }
  // The rolled edge on the first baseman's thumb lands on a diving
  // runner's sleeve. Preserve the rolled edge of the old mitt, down
  // to the curve sampling and thickness used for the millisecond tags.
  function thumbRoll(color) {
    const path = [[86, -68], [106, -30], [113, 16], [107, 62], [88, 108]].map(([y, z]) =>
      new Vector3(4 - 0.0031 * (y + 30) ** 2 - 0.0011 * Math.max(0, z) ** 2 +
        0.62 * (Math.hypot(Math.min(0, z), 18) - 18), y, z))
    const tube = new TubeGeometry(new CatmullRomCurve3(path), 10, 12.5, 8)
    const offset = open.length / 3
    const vertices = tube.attributes.position
    for (let i = 0; i < vertices.count; i++) {
      const p = new Vector3().fromBufferAttribute(vertices, i).toArray()
      binding.push(0)
      open.push(...p)
      closed.push(...fold(...p))
      new Color(color).toArray(colors, colors.length)
    }
    for (const i of tube.index.array) indices.push(offset + i)
  }
  function geometry(release) {
    function shape(vertices) {
      const g = new BufferGeometry()
      g.setIndex(indices)
      g.setAttribute('position', new Float32BufferAttribute(vertices, 3))
      g.scale(0.001, 0.001, 0.001)
      g.computeVertexNormals()
      return g
    }
    const spread = []
    for (let i = 0; i < open.length; i += 3)
      spread.push(...release(open[i], open[i + 1], open[i + 2]))
    const g = shape(open), target = shape(closed), wide = shape(spread)
    const uv = []
    for (let i = 0; i < open.length; i += 3)
      uv.push((open[i + 1] + 0.29 * open[i]) / 90, (open[i + 2] - 0.24 * open[i]) / 90)
    g.setAttribute('binding', new Float32BufferAttribute(binding, 1))
    g.setAttribute('uv', new Float32BufferAttribute(uv, 2))
    g.setAttribute('color', new Float32BufferAttribute(colors, 3))
    g.morphAttributes.position = [target.attributes.position, wide.attributes.position]
    g.morphAttributes.normal = [target.attributes.normal, wide.attributes.normal]
    return g
  }
  return { rings, cord, thumbRoll, geometry }
}
