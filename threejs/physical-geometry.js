import { BoxGeometry, CircleGeometry, ExtrudeGeometry, RingGeometry, Shape, SphereGeometry } from 'three'

// For recordings carrying the Rust geometry snapshot. All local positions
// are metres with Z up. Keep old recordings on their own playback path.
export function physicalGeometry(spec) {
  if (spec?.version !== 1) throw new Error('Missing or unsupported physical geometry version')
  const { referenceMm, heightFractions, limitsDeg, cleat, bag, glove, ballRadius } = spec
  // Three.js constructors silently supply their own dimensions if any
  // are missing. Reject incomplete recordings before building a mesh.
  const dimensions = [
    ballRadius, bag?.side, bag?.height, cleat?.width, cleat?.height,
    glove?.pocketRadius, glove?.rimRadius, glove?.wristToPocket,
    referenceMm?.height, referenceMm?.upperArm, referenceMm?.forearm,
    referenceMm?.thigh, referenceMm?.shin, referenceMm?.spine, referenceMm?.sole,
    heightFractions?.ankleHeight, heightFractions?.hipHalf, heightFractions?.shoulderHalf,
    heightFractions?.shoulderDrop, heightFractions?.headOffset,
  ]
  if (!dimensions.every(n => Number.isFinite(n) && n > 0) ||
      !limitsDeg || !hasDirection(bag.axis) || !Array.isArray(cleat.outline) ||
      cleat.outline.length < 3 || cleat.outline.some(p => p?.length !== 2 || !p.every(Number.isFinite))) {
    throw new Error('Incomplete physical geometry')
  }

  function body(height, armScale) {
    if (!(Number.isFinite(height) && height > 0 && Number.isFinite(armScale) && armScale > 0)) {
      throw new Error('Missing or invalid player measurements')
    }
    const scale = height / referenceMm.height
    const soleLength = referenceMm.sole * scale
    return {
      upperArm: referenceMm.upperArm * scale * armScale,
      forearm: referenceMm.forearm * scale * armScale,
      thigh: referenceMm.thigh * scale,
      shin: referenceMm.shin * scale,
      spine: referenceMm.spine * scale,
      soleLength,
      ankleHeight: heightFractions.ankleHeight * height,
      hipHalf: heightFractions.hipHalf * height,
      shoulderHalf: heightFractions.shoulderHalf * height,
      shoulderDrop: heightFractions.shoulderDrop * height,
      headOffset: heightFractions.headOffset * height,
      wristToPocket: glove.wristToPocket,
      limitsDeg,

      // Origin at sole centre, toe toward local +X. No bevel or studs
      // beyond the footprint tested by the simulator.
      cleat() {
        const shape = new Shape()
        cleat.outline.forEach(([u, v], i) => {
          if (i === 0) shape.moveTo(u * soleLength, v * cleat.width)
          else shape.lineTo(u * soleLength, v * cleat.width)
        })
        return new ExtrudeGeometry(shape, { depth: cleat.height, bevelEnabled: false })
      },
    }
  }

  return {
    body,
    // Origin at first on the dirt. The sharp edges are part of v1.
    bag: () => new BoxGeometry(bag.side, bag.side, bag.height)
      .translate(0, 0, bag.height / 2)
      .rotateZ(Math.atan2(bag.axis[1], bag.axis[0])),
    ball: () => new SphereGeometry(ballRadius, 128, 64),
    // The two coplanar surfaces share the recorded pocket centre and
    // orientation. Local +Z is the front normal of the glove.
    pocket: () => new CircleGeometry(glove.pocketRadius, 128),
    rim: () => new RingGeometry(glove.pocketRadius, glove.rimRadius, 128),
  }
}

function hasDirection(axis) {
  return Number.isFinite(axis?.[0]) && Number.isFinite(axis[1]) && (axis[0] !== 0 || axis[1] !== 0)
}

// Use the shoe's own recorded direction even when the torso turns.
export function placeCleat(mesh, sole, forward) {
  if (!hasDirection(forward) || sole?.length !== 3 || !sole.every(Number.isFinite)) {
    throw new Error('Missing or invalid cleat pose')
  }
  mesh.position.fromArray(sole)
  mesh.rotation.set(0, 0, Math.atan2(forward[1], forward[0]))
}
