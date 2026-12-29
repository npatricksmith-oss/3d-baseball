// The cloth over a shoulder. A shirt and its sleeve are one piece of cloth, sewn at the armhole.
// Here the shirt is a skinned garment (uniform.js) and the lower sleeve is a rigid tube on the
// upper arm (rig.js). This piece joins them: it starts as the sleeve, on the arm, and ends on
// the shirt round the armhole, where it moves exactly as the shirt does. Between the two it goes
// with both, so the chest, the top of the shoulder and the back go into the sleeve without a
// step in any pose (MOTION-REFERENCES.md, "One cloth over the shoulder").
import { BufferGeometry, Color, Float32BufferAttribute, Matrix4, Vector3 as V } from 'three'
import { ease } from './axes.js'
import { garment } from './shapes.js'

// How far the head of the sleeve is behind the middle of the arm, m. With the head on the
// middle, its front stood 2.5 cm in front of the chest beside it and its back was 1 cm inside
// the back of the shoulder. The step at the front gave a hard fold between sleeve and chest.
export const HEAD_BACK = 0.014

// Rows of the sleeve, from the elbow: [height, half depth, half width, middle].
// Fold the cloth back inside the cuff. The opening contracts to
// the upper arm instead of ending in a flat disc at the stripe.
// The hem is 44 cm round: loose, but not a bell (MOTION-REFERENCES.md, "Trunk, neck, hair, cap
// and sleeves"). It is 10 cm above the elbow, three quarters of the way down the upper arm,
// as on most players in the photos (MOTION-REFERENCES.md, "Sleeve length"). It was 6 cm above
// the elbow: the sleeve ended at the elbow, which two fresh checks named as the first fault.
export const HEM = 0.09
export const SLEEVE = [
  [HEM + 0.03, 0.047, 0.047, -0.004],
  [HEM + 0.019, 0.056, 0.056, -0.004],
  [HEM + 0.003, 0.066, 0.066, -0.004],
  [HEM, 0.071, 0.07, -0.004],
  [0.112, 0.0735, 0.0718, -0.002],
  [0.135, 0.076, 0.074, 0.001],
  [0.19, 0.081, 0.078, 0.002],
  [0.241, 0.085, 0.08, 0.003],
  [0.252, 0.085, 0.08, 0.005],
  [0.286, 0.088, 0.083, 0.01],
  [0.318, 0.091, 0.085, HEAD_BACK],
  // The head of the sleeve is round over the muscle of the shoulder, 3 cm above where it
  // was: the top of a real shoulder is 4 cm above the joint, and ours was level with it.
  [0.342, 0.09, 0.085, HEAD_BACK],
  [0.37, 0.089, 0.085, HEAD_BACK],
  [0.398, 0.085, 0.081, HEAD_BACK],
  [0.422, 0.076, 0.072, HEAD_BACK],
  [0.44, 0.062, 0.058, HEAD_BACK],
  [0.451, 0.04, 0.037, HEAD_BACK],
  [0.455, 0.015, 0.014, HEAD_BACK],
]
// The first row of the outside of the sleeve: the rows before it are the fold inside the cuff.
const OUTSIDE = 3

// Three wide, soft folds hang from the shoulder to the hem. They were six narrow ones.
export const sleeveCrease = (side) => (v, a) => {
  const fold = 0.0065 * (0.6 + Math.sin(3 * a + 13 * v.z + 0.8)) * ease(v.z, HEM - 0.008, 0.2) * (1 - ease(v.z, 0.33, 0.41))
  v.x += fold * Math.cos(a)
  v.y += fold * Math.sin(a)
  v.y -= side * 0.006 * (1 - ease(v.z, 0.2, 0.32))
}

// A point of the outside of the sleeve, in the frame of the upper arm.
function sleeveAt(crease, a, z) {
  const rows = SLEEVE.slice(OUTSIDE)
  const found = rows.findIndex((row) => row[0] >= z)
  const i = Math.max(1, found < 0 ? rows.length - 1 : found)
  const u = Math.max(0, Math.min(1, (z - rows[i - 1][0]) / (rows[i][0] - rows[i - 1][0])))
  const [deep, wide, middle] = [1, 2, 3].map((k) => rows[i - 1][k] + (rows[i][k] - rows[i - 1][k]) * u)
  const v = new V(middle + deep * Math.cos(a), wide * Math.sin(a), z)
  crease(v, a)
  return v
}

// The rigid sleeve stops here, and the cloth of the shoulder starts a little below.
export const SLEEVE_TOP = 0.2
const START = 0.17
// On the outside of the arm the cloth stays on the sleeve up to LEAVE + RISE, and at the front,
// the back and the inside up to LEAVE. From there it goes to the armhole.
const LEAVE = 0.215, RISE = 0.105
// The armhole on the shirt, in columns of its cloth and heights of its pattern: `HALF` columns
// to the back and to the front of the side seam, from `LOW` in the armpit to `HIGH` on top of
// the shoulder.
const HALF = 4.5, MIDDLE = 0.44, HIGH = 0.545, LOW = 0.35
// 2 gives an ellipse, and more gives an armhole with more square corners.
const SQUARE = 4

// How far a point of the shirt is inside the armhole: 0 at its middle, 1 on its edge. `columns`
// is how far it is round the body from the side seam, and `z` its height in the pattern.
export function inArmhole(columns, z) {
  const up = (z - MIDDLE) / (z > MIDDLE ? HIGH - MIDDLE : MIDDLE - LOW)
  return (Math.abs(columns / HALF) ** SQUARE + Math.abs(up) ** SQUARE) ** (1 / SQUARE)
}
// The point on the edge of the armhole in the same direction from its middle.
export function onArmhole(columns, z) {
  const far = inArmhole(columns, z) || 1
  return [columns / far, MIDDLE + (z - MIDDLE) / far]
}
// How far each end of the cloth goes on in its own direction, as a share of the gap.
const FROM_SLEEVE = 0.2, ONTO_SHIRT = 0.2
// From this share of the way to the armhole, the cloth moves with the shirt only.
const WITH_SHIRT = 0.75
// How much of the cloth above the shoulder joint stays with the shoulder, on the outside of the arm.
const CAP = 1
// It lies this far above the sleeve and the shirt, so that it is the outer surface.
const ABOVE = 0.0015
const AROUND = 96, ON_SLEEVE = 4, ACROSS = 9
// How far the cloth goes on past the edge of the armhole, in the colour of the shirt.
const LAP = 0.006
const SINK = 0.002
// A pinstripe: every sixth column, as on the sleeve below, and this wide and this far above the cloth.
const STRIPE = 0.0013, STRIPE_ABOVE = 0.0008

// Where a sleeve is in the rest frame of the shirt's shoulder panel, when the man stands. The
// frame is from his standing pose and is the same for all builds, but for the width of the sleeve.
function sleeveFrame(side, wide) {
  return new Matrix4().makeBasis(
    new V(0.9944, 0.0018 * side, -0.105).multiplyScalar(wide),
    new V(0.0163 * side, 0.9865, 0.1627 * side).multiplyScalar(wide),
    new V(0.094, -0.151 * side, 0.9615),
  ).setPosition(-0.0346, 0.2415 * side, 0.1333)
}

// `shirt` is the cloth of the shirt (uniform.js), `tint` gives the colour of the sleeve in the
// frame of the upper arm, and `wide` is how much wider this man's sleeve is than the pattern.
// It gives a function that puts the cloth on the sleeve as it is now.
export function shoulderCloth(parent, shirt, side, wide, tint, seam, pins) {
  const frame = sleeveFrame(side, wide)
  const crease = sleeveCrease(side)
  const onSleeve = (a, z) => sleeveAt(crease, a, z)
  const power = (v) => Math.sign(v) * Math.abs(v) ** (2 / SQUARE)
  const points = [], normals = [], tints = [], skins = []
  const index = []
  const rows = ON_SLEEVE + ACROSS + 3
  for (let k = 0; k < AROUND; k++) {
    const a = (2 * Math.PI * k) / AROUND
    const out = side * Math.sin(a), back = Math.cos(a)
    const leave = LEAVE + RISE * Math.max(0, out) ** 1.5
    // The outward direction of the sleeve, for the small step above it.
    const off = (z) => {
      const h = 0.002
      const round = onSleeve(a + h, z).sub(onSleeve(a - h, z))
      const up = onSleeve(a, z + h).sub(onSleeve(a, z - h))
      return round.cross(up).normalize()
    }
    const place = (z) => onSleeve(a, z).addScaledVector(off(z), ABOVE / wide)
    const sleeveRows = []
    for (let j = 0; j <= ON_SLEEVE; j++) {
      const local = place(START + ((leave - START) * j) / ON_SLEEVE)
      points.push(local.clone().applyMatrix4(frame))
      normals.push(null)
      tints.push(tint(local))
      sleeveRows.push(skins.length)
      skins.push(local.z)
    }
    const start = points[points.length - 1]
    const along = place(leave + 0.004).applyMatrix4(frame).sub(place(leave - 0.004).applyMatrix4(frame)).normalize()
    const column = (side > 0 ? 12 : 36) - side * HALF * power(back)
    const height = MIDDLE + (out > 0 ? HIGH - MIDDLE : MIDDLE - LOW) * power(out)
    const hole = shirt.at(column, height)
    const end = hole.position.clone().addScaledVector(hole.normal, ABOVE)
    const gap = start.clone().sub(end)
    const length = gap.length()
    const flat = gap.addScaledVector(hole.normal, -gap.dot(hole.normal)).normalize()
    const b = start.clone().addScaledVector(along, FROM_SLEEVE * length)
    const c = end.clone().addScaledVector(flat, ONTO_SHIRT * length)
    const trunk = shirt.weights(hole.pattern)
    // The cloth on top of the shoulder stays with the shoulder when the arm goes up, as the
    // cloth of a real shirt does above its armhole seam. It bends round the joint, which is
    // 0.34 up the sleeve. Without this, the top of a raised sleeve went into the shoulder.
    const capped = (z) => CAP * Math.max(0, out) * ease(z, 0.27, 0.41)
    for (const i of sleeveRows) {
      const onShirt = capped(skins[i])
      skins[i] = [...trunk.map((w) => w * onShirt), 1 - onShirt]
    }
    const local = new Matrix4().copy(frame).invert()
    for (let j = 1; j <= ACROSS; j++) {
      const u = j / ACROSS, v = 1 - u
      const p = start.clone().multiplyScalar(v ** 3).addScaledVector(b, 3 * v * v * u).addScaledVector(c, 3 * v * u * u).addScaledVector(end, u ** 3)
      points.push(p)
      normals.push(j === ACROSS ? hole.normal : null)
      // The last quarter of the cloth, next to the armhole, is all the shirt's. With a share of
      // the sleeve in it, a raised arm pulled it across the edge of the armhole and through the
      // shirt, and the line between the two was torn (a throw at its release).
      const onShirt = Math.max(ease(u, 0, WITH_SHIRT), capped(p.clone().applyMatrix4(local).z))
      const dye = tint(p.clone().applyMatrix4(local))
      tints.push(seam ? dye : dye.lerp(new Color().setFromVector3(hole.color), onShirt))
      skins.push([...trunk.map((w) => w * onShirt), 1 - onShirt])
    }
    // The cloth goes on a little past the edge of the armhole, flat on the shirt. The edge of
    // the shirt is made of straight pieces and the edge of this cloth is a curve: where the two
    // only met, a line of light showed between them.
    // Its last edge goes down into the shirt. Flat above the shirt, it left a slit below it:
    // from behind and to the side, the eye went under the edge and through the armhole, and a
    // thin line of the field showed beside the name on the back.
    for (const far of [0, LAP]) {
      points.push(end.clone().addScaledVector(flat, -far).addScaledVector(hole.normal, far ? -(ABOVE + SINK) : 0))
      normals.push(hole.normal)
      tints.push(new Color().setFromVector3(hole.color))
      skins.push([...trunk, 0])
    }
    for (let j = 0; j < rows - 1; j++) {
      const i = k * rows + j, n = ((k + 1) % AROUND) * rows + j
      index.push(i, n, i + 1, n, n + 1, i + 1)
    }
  }
  const g = new BufferGeometry()
  g.setAttribute('position', new Float32BufferAttribute(points.flatMap((p) => [p.x, p.y, p.z]), 3))
  g.setIndex(index)
  g.computeVertexNormals()
  // Where it ends on the shirt, it has the light of the shirt.
  normals.forEach((n, i) => n && g.attributes.normal.setXYZ(i, n.x, n.y, n.z))
  // Pinstripes go on from the sleeve to the armhole.
  let stripes = null
  if (pins) {
    const at = [], faces = []
    const read = (attribute, k, j) => new V().fromBufferAttribute(attribute, (((k % AROUND) + AROUND) % AROUND) * rows + j)
    for (let k = 3; k < AROUND; k += 6) {
      for (let j = 0; j < rows - 1; j++) {
        const middle = read(g.attributes.position, k, j).addScaledVector(read(g.attributes.normal, k, j), STRIPE_ABOVE)
        const round = read(g.attributes.position, k + 1, j).sub(read(g.attributes.position, k - 1, j)).normalize()
        for (const edge of [-1, 1]) {
          at.push(middle.clone().addScaledVector(round, edge * STRIPE))
          skins.push(skins[k * rows + j])
        }
        if (j) {
          const i = at.length - 4
          faces.push(i, i + 1, i + 2, i + 1, i + 3, i + 2)
        }
      }
    }
    stripes = new BufferGeometry()
    stripes.setAttribute('position', new Float32BufferAttribute(at.flatMap((p) => [p.x, p.y, p.z]), 3))
    stripes.setIndex(faces)
    stripes.computeVertexNormals()
  }
  let painted = 0, skinned = 0
  const bones = garment(parent, ({ add }) => {
    add(g, () => new Color().copy(tints[painted++]))
    if (stripes) add(stripes, pins)
  }, 7, () => skins[skinned++])
  const mesh = bones[0].parent
  mesh.name = side > 0 ? 'shoulder_r' : 'shoulder_l'
  const arm = bones[6]
  arm.matrixAutoUpdate = false
  const back = new Matrix4().copy(frame).invert()
  return (sleeve) => {
    shirt.bones.forEach((bone, i) => {
      bones[i].position.copy(bone.position)
      bones[i].quaternion.copy(bone.quaternion)
      bones[i].scale.copy(bone.scale)
    })
    sleeve.updateMatrix()
    arm.matrix.multiplyMatrices(sleeve.matrix, back)
    arm.matrixWorldNeedsUpdate = true
  }
}
