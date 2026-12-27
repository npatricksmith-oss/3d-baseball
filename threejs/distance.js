import { BufferGeometry, Color, Float32BufferAttribute, MeshLambertMaterial } from 'three'
import { ease } from './axes.js'
import { cleatWhite } from './cleat.js'
import { part } from './shapes.js'
import { undershirtColor } from './uniform.js'

// Keep the actual weighted silhouette at infield scale. The exported Field
// mesh has one attribute per uniform panel and a cap bound to the head.
// Only the colour buffer differs between roster slots.
const fieldMaterial = new MeshLambertMaterial({ vertexColors: true })
export function fieldKit(player, style, kit, hitter) {
  const { pants, dark, primary } = kit
  const undershirt = undershirtColor(kit, style.pitcher)
  const palette = [
    primary,
    pants,
    style.pitcher ? undershirt : dark,
    style.skin,
    style.sleeves & 1 ? undershirt : style.skin,
    style.sleeves & 2 ? undershirt : style.skin,
    hitter ? '#f2eee2' : style.skin,
    style.socks ? kit.gear ?? dark : pants,
    hitter || style.umpire ? kit.gear ?? dark : kit.cap ?? primary,
  ].map((shade) => new Color(shade))
  const sleeve = new Color(kit.sleeve ?? primary)
  const yoke = new Color(kit.trim)
  const sock = new Color(kit.gear ?? dark)
  const boot = new Color(cleatWhite)
  const sole = new Color(0x595956)
  const original = player.geometry
  const { _panel: panels, ...attributes } = original.attributes
  const colors = new Float32Array(panels.count * 3)
  // Carry the deep shadows under the cap, sleeves and belt into the
  // one-draw field mesh, where the shadow map cannot resolve them.
  const shade = new Color()
  for (let i = 0; i < panels.count; i++) {
    const panel = panels.getX(i)
    const y = attributes.position.getY(i)
    const x = Math.abs(attributes.position.getX(i))
    let light = 1
    if (panel === 0) light = 0.9 - 0.21 * (1 - ease(y, 1.04, 1.21))
    if (panel === 1) light = 0.94 - 0.25 * ease(y, 0.78, 1.06) * (1 - ease(x, 0.03, 0.17))
    if (panel === 3) light = 0.98 - 0.32 * ease(y, 1.62, 1.7) - 0.29 * (1 - ease(y, 1.51, 1.59))
    if (panel === 4 || panel === 5) light -= 0.26 * ease(y, 1.21, 1.31)
    // Panel 2 includes both socks and shoes. Keep the white upper and
    // dark sole visible when switching to the single-draw field mesh.
    let color = palette[panel]
    // Panel 0 is the shirt with its sleeves. Colored sleeves and shoulders
    // tell a club from across the field. Lettering is too small to draw here.
    if (panel === 0 && x > 0.2 && y > 1.2) color = sleeve
    else if (panel === 0 && kit.cut === 'yoke' && y > 1.41) color = yoke
    if (panel === 2 && kit.gear && y < 0.6) color = sock
    if (panel === 2 && !style.umpire && y < 0.097) color = y < 0.003 ? sole : boot
    shade.copy(color).multiplyScalar(light).toArray(colors, i * 3)
  }
  // Panel 8 is the field cap, including its bill. The catcher wears a
  // separate helmet. Keep the shared Field geometry intact for everyone else.
  const geometry = new BufferGeometry()
  if (style.catcher) {
    const indices = []
    for (let i = 0; i < original.index.count; i += 3) {
      const a = original.index.getX(i)
      if (panels.getX(a) !== 8) indices.push(a, original.index.getX(i + 1), original.index.getX(i + 2))
    }
    geometry.setIndex(indices)
  } else geometry.setIndex(original.index)
  for (const [key, attribute] of Object.entries(attributes)) geometry.setAttribute(key, attribute)
  geometry.setAttribute('color', new Float32BufferAttribute(colors, 3))
  player.geometry = geometry
  player.material = fieldMaterial
}

export function fieldMitt(rig, team) {
  const glove = part(rig, ({ loft }) => {
    loft(
      team ? '#945039' : '#bf763c',
      [
        [-0.093, 0.039, 0.082, 0.053],
        [-0.036, 0.061, 0.122, 0.043],
        [0.076, 0.05, 0.127],
        [0.126, 0.037, 0.084, -0.03],
      ],
      8,
    )
  })
  glove.name = 'mitt'
  return (p, arm) => {
    glove.position.copy(arm.hand)
    glove.quaternion.setFromRotationMatrix(p.glove.frame)
  }
}
