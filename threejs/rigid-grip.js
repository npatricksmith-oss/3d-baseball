import { Quaternion, Vector3 } from 'three'
import { lerp } from './axes.js'
import { BOTTOM_GRIP, batDepth, batReach, batSlant } from './grips.js'

// A finishGrip is a guide for unwinding fingers after release. It no longer
// carries anything. The bottom hand (index 1) is the last hand on the knob.
export const gripping = arm => !!arm.grip && !arm.release && !arm.empty

// In translation space each wrist can move inside a sphere centred at
// shoulder - intended wrist. Move the two wrists together, preserving the
// separation chosen for this swing (including a bunt's sliding top hand).
export function sharedReach(centres, radii) {
  const [a, b] = centres
  const [r, s] = radii
  const nearest = (c, radius) => c.clone().setLength(Math.max(0, c.length() - radius))
  const bottom = nearest(b, s)
  if (bottom.distanceTo(a) <= r) return bottom
  const top = nearest(a, r)
  if (top.distanceTo(b) <= s) return top

  // Both limits bind. The nearest common point lies on the intersection
  // circle. Disjoint reaches leave the bottom hand in control of the bat.
  const axis = b.clone().sub(a)
  const distance = axis.length()
  if (distance >= r + s) return bottom
  axis.normalize()
  const along = (distance * distance + r * r - s * s) / (2 * distance)
  const centre = a.clone().addScaledVector(axis, along)
  const radial = centre.clone().negate().projectOnPlane(axis)
  if (radial.lengthSq() < 1e-16) {
    radial.set(0, 0, 1).projectOnPlane(axis)
    if (radial.lengthSq() < 1e-16) radial.set(1, 0, 0).projectOnPlane(axis)
  }
  return centre.add(radial.setLength(Math.sqrt(Math.max(0, r * r - along * along))))
}

// Invert the wrist offset in bat-arm.js using the *solved* wrist and palm.
export function gripPoint(arm, side, wrist) {
  const slide = arm.slide ?? (side > 0 ? 1 : 0)
  return new Vector3(lerp(...batReach, slide), 0, -side * batDepth).applyMatrix4(arm.palm).add(wrist)
}

export function batFromHands(arms, hands, mirror) {
  const bottom = arms[1]
  if (!gripping(bottom)) return null
  const slant = lerp(...batSlant, bottom.slide ?? 1)
  const axis = new Vector3(Math.sin(slant), Math.cos(slant), 0).applyMatrix4(bottom.palm).normalize()
  const position = hands[1].clone().addScaledVector(axis, -BOTTOM_GRIP)
  const gapCm = gripping(arms[0]) ? hands[0].clone().sub(hands[1]).projectOnPlane(axis).length() * 100 : 0
  position.x *= mirror
  axis.x *= mirror
  return { position, rotation: new Quaternion().setFromUnitVectors(new Vector3(1, 0, 0), axis), gapCm }
}
