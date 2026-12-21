import * as T from 'three'

// Regulation MLB strike-zone dimensions (fixed, non-changing across batters).
//
// Width: 17 in (0.4318 m), exact width of home plate (MLB Official Baseball Rules).
// Height: 2026 MLB ABS ratios (27.0%–53.5% of height, baseballsavant.mlb.com/abs)
// evaluated at a standard 6'2" (74 in / 1.8796 m) batter height so the box does
// not change from hitter to hitter:
//   bottom = 0.270 * 1.8796 = 0.507492 m (19.98 in / 1.665 ft)
//   top    = 0.535 * 1.8796 = 1.005586 m (39.59 in / 3.299 ft)
//   height = 0.498094 m (19.61 in / 1.634 ft)
// Plane: midpoint of home plate (y = 0.2159 m, 8.5 in back from the front edge).
const INCH_M = 0.0254
const PLATE_WIDTH_M = 17 * INCH_M
const STANDARD_HEIGHT_M = 74 * INCH_M
const BOTTOM_M = 0.27 * STANDARD_HEIGHT_M
const TOP_M = 0.535 * STANDARD_HEIGHT_M

export const STRIKE_ZONE = Object.freeze({
  width: PLATE_WIDTH_M,
  halfWidth: PLATE_WIDTH_M / 2,
  bottom: BOTTOM_M,
  top: TOP_M,
  height: TOP_M - BOTTOM_M,
  plateY: PLATE_WIDTH_M / 2,
})

// Show the zone only when toggled on, on the Broadcast pitcher/batter camera,
// and not behind the between-innings line-score card.
export function strikeZoneVisible(enabled, shotMode, cardVisible = false) {
  return Boolean(enabled) && shotMode === 'broadcast-pitch' && !cardVisible
}

// Build a subtle white border rectangle (no fill) in sim coordinates inside `world`.
// Four thin strips avoid WebGL's 1px linewidth cap while keeping the outline crisp.
export function createStrikeZone(world, border = 0.008) {
  const group = new T.Group()
  group.name = 'strike-zone'
  const { width, halfWidth, bottom, top, height, plateY } = STRIKE_ZONE
  const midZ = (bottom + top) / 2
  const mat = new T.MeshBasicMaterial({
    color: 0xffffff,
    transparent: true,
    opacity: 0.65,
    side: T.DoubleSide,
    depthWrite: false,
    depthTest: false,
  })
  const hGeo = new T.PlaneGeometry(width + border, border)
  const vGeo = new T.PlaneGeometry(border, height + border)
  // Rotate from XY to XZ so each strip lies flat in the y = plateY vertical plane.
  for (const [name, geo, x, z] of [
    ['top', hGeo, 0, top],
    ['bottom', hGeo, 0, bottom],
    ['left', vGeo, -halfWidth, midZ],
    ['right', vGeo, halfWidth, midZ],
  ]) {
    const edge = new T.Mesh(geo, mat)
    edge.name = `strike-zone-${name}`
    edge.rotation.x = Math.PI / 2
    edge.position.set(x, plateY, z)
    edge.renderOrder = 10
    edge.frustumCulled = false
    group.add(edge)
  }
  group.visible = false
  world.add(group)
  return group
}
