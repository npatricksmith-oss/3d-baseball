import * as T from 'three'
import { CANOPY_START, PIT_DEEP, RAIL_TOP, ROOF_THICK, railRuns } from './dugout-layout.js'

// One stencil for the entire dugout. Keep the same two invented local
// businesses that bought the outfield signs. A plain fallback works in
// older exhibitions, and geometry tests don't need a DOM.
export function dugoutSigns(parent, d, labels = ['Foxglove Mill', 'Pine & Post']) {
  if (typeof document === 'undefined') return
  const canvas = document.createElement('canvas')
  canvas.width = 1024
  canvas.height = 256
  const ctx = canvas.getContext('2d')
  ctx.textAlign = 'center'
  ctx.textBaseline = 'middle'
  ctx.fillStyle = '#fffdf3'
  labels.forEach((label, i) => {
    ctx.font = i ? 'italic bold 100px serif' : '900 92px sans-serif'
    ctx.fillText(label.toUpperCase(), 512, i * 128 + 69, 940)
  })
  const positions = [], uv = [], indices = []
  function repeat(a, b, depth, z, height, row, spacing) {
    const count = Math.max(1, Math.round((b - a) / spacing))
    const pitch = (b - a) / count
    const half = Math.min(pitch * .46, height * 5)
    for (let j = 0; j < count; j++) {
      const x = a + pitch * (j + .5), i = positions.length / 3
      positions.push(x - half, depth, z, x + half, depth, z,
        x + half, depth, z + height, x - half, depth, z + height)
      const v = row ? 0 : .5
      uv.push(0, v, 1, v, 1, v + .5, 0, v + .5)
      indices.push(i, i + 1, i + 2, i, i + 2, i + 3)
    }
  }
  repeat(0, d.length, CANOPY_START - .004, d.roof - ROOF_THICK, .108, 0, 1.52)
  const start = d.fromNearPlate ? 3 : .7
  repeat(start, d.length - 3.7 + start, PIT_DEEP - .039, .54, .215, 1, 3.15)
  for (const [a, b] of railRuns(d.length)) repeat(a, b, .003, RAIL_TOP - .167, .157, 0, 1.95)
  const g = new T.BufferGeometry()
  g.setAttribute('position', new T.Float32BufferAttribute(positions, 3))
  g.setAttribute('uv', new T.Float32BufferAttribute(uv, 2))
  g.setIndex(indices)
  g.computeVertexNormals()
  const map = new T.CanvasTexture(canvas)
  map.colorSpace = T.SRGBColorSpace
  map.anisotropy = 4
  const signs = new T.Mesh(g, new T.MeshLambertMaterial({ map, transparent: true, depthWrite: false }))
  signs.name = 'dugout-lettering'
  parent.add(signs)
}
