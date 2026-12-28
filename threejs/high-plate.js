import { Vector3 as V } from 'three'
import { clamp } from './motion.js'
import { lastName } from './scoreboard.js'
import { poseAt } from './tracks.js'

// Classic three-panel behind-home-plate camera view (#1031):
// - Center: tall elevated behind-home view along the home -> mound -> 2nd-base axis.
// - Left:   3rd-base line field-context view (score/count upper-left, batter card lower-left on desktop).
// - Right:  1st-base line field-context view (pitcher card lower-right on desktop).
export const HIGH_PLATE_VIEW = 'high-plate'

// Physical perch inside foul territory behind home plate, guaranteed in front
// of the closest backstop in the league (-14.02 m at Charles Bend Park) and
// well above the plate umpire (~1.65 m).
export const HIGH_PLATE_MOUNT = Object.freeze({
  back: 6.8,
  height: 6.2,
  sideHeight: 7.4,
  postHeight: 11.8,
  pitchDeg: -23.0,
  baseFov: 44,
  minFov: 36,
  maxFov: 56,
  dividerPx: 3,
})

const DEG = 180 / Math.PI
const RAD = Math.PI / 180
const degrees = (tangent) => 2 * Math.atan(tangent) * DEG

// Safe behind-home Y coordinate in front of any park's backstop wall and netting.
export function highPlateBackY(metrics) {
  const backY = metrics?.backY ?? -18.288
  return Math.max(-HIGH_PLATE_MOUNT.back, backY + 1.8)
}

// Compute the responsive three-panel viewport rectangles (in WebGL bottom-up pixels).
// Desktop & wide landscape: three vertical columns separated by thin dark dividers.
// Portrait / narrow screens: tall primary center view on top, 3B (left) & 1B (right) pair below.
// Extremely small windows fall back to the primary center view alone.
export function highPlateLayout(width, height) {
  const w = Math.max(1, Math.round(width))
  const h = Math.max(1, Math.round(height))
  const div = HIGH_PLATE_MOUNT.dividerPx
  const sideCards = w > 960 && h > 540

  if (w < 220 || h < 180) {
    return {
      stacked: false,
      single: true,
      sideCards: false,
      divider: 0,
      center: { id: 'center', x: 0, y: 0, w, h },
      left: null,
      right: null,
    }
  }

  const stacked = w < 560 || w < h * 0.95
  if (stacked) {
    const bottomH = clamp(Math.round(h * 0.32), 96, Math.round(h * 0.36))
    const topH = Math.max(1, h - bottomH - div)
    const leftW = Math.floor((w - div) / 2)
    const rightW = Math.max(1, w - leftW - div)
    return {
      stacked: true,
      single: false,
      sideCards: false,
      divider: div,
      center: { id: 'center', x: 0, y: bottomH + div, w, h: topH },
      left: { id: 'left', start: 3, x: 0, y: 0, w: leftW, h: bottomH },
      right: { id: 'right', start: 1, x: leftW + div, y: 0, w: rightW, h: bottomH },
    }
  }

  // Landscape three-column split: keep the center panel narrower and taller
  // (~45-48% of width on desktop, ~50% on short phone landscape) with balanced wings.
  const sideFrac = sideCards ? 0.27 : 0.25
  const minSide = sideCards ? 250 : 120
  const maxCenter = sideCards ? Math.max(360, Math.round(h * 1.12)) : Math.round(w * 0.52)
  let sideW = Math.max(minSide, Math.round(w * sideFrac))
  let centerW = w - 2 * sideW - 2 * div
  if (centerW > maxCenter) {
    centerW = maxCenter
    sideW = Math.floor((w - centerW - 2 * div) / 2)
  } else if (centerW < Math.round(w * 0.38)) {
    centerW = Math.round(w * 0.38)
    sideW = Math.floor((w - centerW - 2 * div) / 2)
  }
  const rightW = Math.max(1, w - sideW - centerW - 2 * div)
  return {
    stacked: false,
    single: false,
    sideCards,
    divider: div,
    center: { id: 'center', x: sideW + div, y: 0, w: centerW, h },
    left: { id: 'left', start: 3, x: 0, y: 0, w: sideW, h },
    right: { id: 'right', start: 1, x: sideW + div + centerW + div, y: 0, w: rightW, h },
  }
}

// Pre-contact center camera: high and centered behind home plate looking forward
// along the home-plate -> mound -> second-base axis, pitched downward so the
// catcher's helmet sits near the lower edge, both batter's boxes & full-body
// batter fill the lower foreground, pitcher is centered at middle distance,
// and second base appears behind him.
export function highPlateStartFrame(aspect, metrics = {}) {
  const safeAspect = Math.max(0.45, aspect)
  const y = highPlateBackY(metrics)
  const z = HIGH_PLATE_MOUNT.height
  const position = new V(0, y, z)

  // Ensure both batter's boxes and full swing width (±2.35 m at home plate) fit
  // comfortably inside narrower center panels without clipping either handedness.
  const basePitch = HIGH_PLATE_MOUNT.pitchDeg * RAD
  const plateDepth = -y * Math.cos(-basePitch) + z * Math.sin(-basePitch)
  const widthFov = degrees(2.35 / 0.88 / (plateDepth * safeAspect))
  const fov = clamp(Math.max(HIGH_PLATE_MOUNT.baseFov, widthFov), HIGH_PLATE_MOUNT.minFov, HIGH_PLATE_MOUNT.maxFov)

  // Keep the bottom ray anchored near the catcher/home-plate edge even when
  // a narrow window opens the vertical FOV, so the foreground never drifts away.
  const extraHalf = ((fov - HIGH_PLATE_MOUNT.baseFov) * 0.5) * RAD
  const pitch = basePitch + extraHalf * 0.45
  const target = new V(0, y + 30 * Math.cos(pitch), z + 30 * Math.sin(pitch))
  return { position, target, fov }
}

// Find the most relevant active runner near a corner base (`start` = 1 or 3)
// using only live positions at time `t` so a side panel never tips a steal.
function cornerRunner(play, t, bag, start, d) {
  const bases = play?.pitch?.before?.bases
  const actors = play?.actors ?? []
  let started = null
  if (bases?.[start - 1] != null) {
    started = actors.find((a) => !a.fielding && a.id === bases[start - 1])
  } else {
    started = actors.find(
      (a) => !a.fielding && a.id !== play.batter && a.track?.length && 2 - Math.round(a.track[0][1][0] / d) === start,
    )
  }
  const candidates = actors.filter((a) => !a.fielding && a.track?.length)
  let best = null
  let bestDist = Infinity
  for (const actor of candidates) {
    const pos = poseAt(actor.recorded ?? actor.track, t).position
    const dist = Math.hypot(pos.x - bag.x, pos.y - bag.y)
    // Prefer the runner who started on this bag while still within a base-path reach;
    // otherwise pick any active runner closing on this bag (e.g. batter running to 1st).
    const bonus = actor === started ? -3.0 : 0
    if (dist < 14 && dist + bonus < bestDist) {
      bestDist = dist + bonus
      best = pos
    }
  }
  return best
}

// Field-context camera for the Left (3rd base, start=3) and Right (1st base, start=1)
// panels. Shares the same behind-home-plate perch so perspective, foul lines,
// lighting and action stay coherent across all three panels without wide-angle
// distortion or backstop clipping.
export function highPlateSideFrame(play, t, base, start, box, metrics = {}, sideCards = false) {
  const d = base / Math.SQRT2
  const side = start === 1 ? 1 : -1
  const bag = new V(side * d, d, 0)
  const y = highPlateBackY(metrics)
  const position = new V(0, y, HIGH_PLATE_MOUNT.sideHeight)

  const runner = cornerRunner(play, t, bag, start, d)
  const lead = runner ? Math.hypot(runner.x - bag.x, runner.y - bag.y) : 0

  // Shift aim gently toward a leading/approaching runner while keeping the bag anchored.
  const aim = bag.clone().setZ(0.85)
  if (runner && lead > 0.5) {
    const shift = runner.clone().setZ(0.85).sub(aim).clampLength(0, 3.2)
    aim.addScaledVector(shift, 0.45)
  } else {
    // Show a touch of the fair-side lane (infielder & lead corridor) alongside the foul line.
    aim.add(new V(-side * 1.1, 1.0, 0))
  }

  const dist = position.distanceTo(aim)
  const aspect = Math.max(0.3, box.w / box.h)
  const halfW = Math.max(5.8, Math.min(lead, 9.5) * 0.52 + 2.8)
  const halfH = 4.6
  const fov = clamp(Math.max(degrees(halfH / dist), degrees(halfW / (dist * aspect))), 16, 48)

  // On desktop left/right panels, top-left holds the score/count and bottom corners hold
  // the batter/pitcher cards. Nudge the target slightly up so the bag and foul line sit
  // squarely in the unobstructed middle window between top and bottom overlays.
  if (sideCards) {
    const halfSpan = dist * Math.tan((fov * RAD) / 2)
    aim.z += halfSpan * (start === 3 ? 0.14 : 0.04)
  }

  return {
    ...box,
    start,
    position,
    target: aim,
    fov,
    near: 0.2,
    far: 450,
    drawSky: true,
    chrome: false,
  }
}

// Build the full synchronized three-panel specification for one frame.
export function highPlatePanels(play, t, base, width, height, { park, mainFrame } = {}) {
  const metrics = {
    backY: park?.foulWalls?.length
      ? Math.min(...park.foulWalls.flatMap((w) => [w.from[1], w.to[1]]))
      : -18.288,
  }
  const layout = highPlateLayout(width, height)
  const centerAspect = layout.center.w / layout.center.h
  const main = mainFrame ?? highPlateStartFrame(centerAspect, metrics)
  const insets = layout.single
    ? []
    : [
        highPlateSideFrame(play, t, base, 3, layout.left, metrics, layout.sideCards),
        highPlateSideFrame(play, t, base, 1, layout.right, metrics, layout.sideCards),
      ]
  return { layout, main, insets }
}

function setCardText(el, selector, value) {
  const node = el?.querySelector?.(selector)
  if (!node) return
  node.textContent = value
  node.hidden = !value
}

function makeNode(doc, tag, className, text = '') {
  const node = doc.createElement(tag)
  node.className = className
  if (text) node.textContent = text
  return node
}

function ensureCardMarkup(el, kind) {
  if (!el || el.dataset?.ready === kind) return
  const doc = el.ownerDocument ?? globalThis.document
  if (!doc?.createElement) return
  if (el.dataset) el.dataset.ready = kind
  const head = makeNode(doc, 'div', 'hp-card-head')
  head.append(makeNode(doc, 'span', 'hp-role', kind === 'batter' ? 'Batter' : 'Pitcher'))
  head.append(makeNode(doc, 'span', 'hp-meta'))
  if (kind === 'batter') head.append(makeNode(doc, 'span', 'hp-badge'))
  const nodes = [head, makeNode(doc, 'div', 'hp-name'), makeNode(doc, 'div', 'hp-stat')]
  if (kind === 'batter') {
    const extra = makeNode(doc, 'div', 'hp-extra')
    extra.hidden = true
    nodes.push(extra)
  }
  el.replaceChildren(...nodes)
}

// Update the original compact Batter (bottom-left) and Pitcher (bottom-right) cards
// in desktop High Behind Plate mode, reusing the exact state produced by scoreboard.js.
export function updateHighPlateCards({ batterEl, pitcherEl, boardFrame, readout, visible }) {
  if (!batterEl || !pitcherEl) return
  const show = Boolean(visible && boardFrame?.matchup)
  batterEl.hidden = !show
  pitcherEl.hidden = !show
  if (!show) return

  ensureCardMarkup(batterEl, 'batter')
  ensureCardMarkup(pitcherEl, 'pitcher')

  const { matchup, batterSlot, batterAverage, batterDay, thrown, lastVelocity, lastPitchType, battingClub, fieldingClub } =
    boardFrame

  if (battingClub) batterEl.style.setProperty('--club', battingClub)
  if (fieldingClub) pitcherEl.style.setProperty('--club', fieldingClub)

  const batName = lastName(matchup.batter.name) || matchup.batter.name || '—'
  const batMeta = [batterSlot ? `#${batterSlot}` : '', matchup.batter.position ?? ''].filter(Boolean).join(' · ')
  setCardText(batterEl, '.hp-meta', batMeta)
  setCardText(batterEl, '.hp-badge', batterAverage ? `${batterAverage} AVG` : '')
  setCardText(batterEl, '.hp-name', batName)
  setCardText(batterEl, '.hp-stat', batterDay?.text ?? '')
  setCardText(batterEl, '.hp-extra', readout?.exitText ?? '')

  const pitName = lastName(matchup.pitcher.name) || matchup.pitcher.name || '—'
  const pitCount = thrown == null ? '' : `${thrown} ${thrown === 1 ? 'pitch' : 'pitches'}`
  const pitchLine = [lastVelocity, lastPitchType].filter(Boolean).join(' · ')
  setCardText(pitcherEl, '.hp-meta', pitCount)
  setCardText(pitcherEl, '.hp-name', pitName)
  setCardText(pitcherEl, '.hp-stat', pitchLine || 'Ready')
}
