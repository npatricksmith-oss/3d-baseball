import { Quaternion, Vector3 } from 'three'

// Find the last sample at or before t, including the outgoing knot at contact.
export function interval(track, t) {
  let lo = 0,
    hi = track.length
  while (lo < hi) {
    const mid = (lo + hi) >>> 1
    if (track[mid][0] <= t) lo = mid + 1
    else hi = mid
  }
  const a = track[Math.max(0, lo - 1)]
  const b = track[Math.min(lo, track.length - 1)]
  return [a, b, a === b ? 0 : (t - a[0]) / (b[0] - a[0])]
}

// Match bb_timeline_sample's cubic Hermite curve, in metres and seconds.
export function ballAt(track, t) {
  const [a, b, u] = interval(track, t)
  const h = b[0] - a[0]
  return new Vector3(...a[1])
    .lerp(new Vector3(...b[1]), u * u * (3 - 2 * u))
    .addScaledVector(new Vector3(...a[2]), h * u * (1 - u) ** 2)
    .addScaledVector(new Vector3(...b[2]), -h * u * u * (1 - u))
}

export function poseAt(track, t) {
  const [a, b, u] = interval(track, t)
  const position = new Vector3(...a[1]).lerp(new Vector3(...b[1]), u)
  return { position, yaw: u < 0.5 ? a[2] : b[2] }
}

export function batAt(track, t) {
  if (!track.length || (track.length > 1 && t > track.at(-1)[0] + 0.25))
    return null
  const [a, b, u] = interval(track, t)
  return {
    position: new Vector3(...a[1]).lerp(new Vector3(...b[1]), u),
    rotation: new Quaternion(...a[2]).slerp(new Quaternion(...b[2]), u),
  }
}
