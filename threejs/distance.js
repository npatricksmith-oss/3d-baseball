import { BufferGeometry, Color, Float32BufferAttribute, MeshLambertMaterial } from 'three'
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
    style.socks ? dark : pants,
    hitter || style.umpire ? dark : primary,
  ].map((shade) => new Color(shade))
  const original = player.geometry
  const { _panel: panels, ...attributes } = original.attributes
  const colors = new Float32Array(panels.count * 3)
  for (let i = 0; i < panels.count; i++) palette[panels.getX(i)].toArray(colors, i * 3)
  const geometry = new BufferGeometry().setIndex(original.index)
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
