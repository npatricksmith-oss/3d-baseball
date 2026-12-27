// A runner who stops at second or third goes a little past the base and comes
// back to it (docs/agent-models.md, 6.2, "Past the base"). On film he keeps a
// foot on the base as his body goes on, and he goes back the few tens of
// centimetres without a turn: he still faces the way he came in.

import { course } from './motion.js'

// He is at a base within this distance of its middle, in metres.
const AT_BASE_M = 0.7
// Past it by less than this, he has not gone past it. This near it, he is back.
const PAST_M = 0.08
const BACK_M = 0.04

const kept = new WeakMap()

// Each time he goes past a base and back: when he gets over the middle of it
// (`over`), stops past it (`stop`) and is on it again (`back`), in seconds.
export function pastBases(track, base) {
  if (!base) return []
  const cached = kept.get(track)
  if (cached?.base === base) return cached.list
  const list = []
  const d = base / Math.SQRT2
  for (const [x, y, wayX, wayY] of [[0, 2 * d, -1, 1], [-d, d, -1, -1]]) {
    const far = ([, p]) => Math.hypot(p[0] - x, p[1] - y)
    const past = ([, p]) => ((p[0] - x) * wayX + (p[1] - y) * wayY) / Math.SQRT2
    for (let i = 1; i < track.length; i++) {
      if (far(track[i]) > AT_BASE_M || far(track[i - 1]) <= AT_BASE_M || past(track[i]) > 0) continue
      let end = i
      while (end + 1 < track.length && far(track[end + 1]) <= AT_BASE_M) end++
      const at = track.slice(i, end + 1)
      const most = at.reduce((k, p, j) => (past(p) > past(at[k]) + 0.005 ? j : k), 0)
      if (past(at[most]) < PAST_M) continue
      let last = most
      while (last + 1 < at.length && past(at[last + 1]) <= past(at[last]) + 0.005) last++
      // Not one who goes on from there, to the next base or back to the last one.
      const home = at.findIndex((p, j) => j > most && past(p) < BACK_M)
      if (home < 0 && end + 1 < track.length || home > last) continue
      const stop = at.findLastIndex((p, j) => j <= last && past(p) > past(at[most]) - 0.01)
      list.push({ over: at.find((p) => past(p) >= 0)[0], stop: at[stop][0], back: at[home < 0 ? last : home][0], from: at[most][0], to: at[last][0] })
    }
  }
  kept.set(track, { base, list })
  return list
}

const facing = new WeakMap()

// The same way with the few steps back to the base left out, to read from it the
// way he faces.
export function withoutReturn(track, base) {
  const list = pastBases(track, base)
  // One who waits there to tag up turns to the next base (tag-up.js).
  if (!list.length || course(track, track[0][0])?.watched) return track
  if (!facing.has(track)) {
    let shift = [0, 0, 0]
    const moved = []
    for (const [t, p, ...rest] of track) {
      const near = list.find(({ from, to }) => t > from && t <= to)
      if (near) {
        const held = moved.at(-1)[1]
        shift = held.map((v, axis) => v - p[axis])
      }
      moved.push([t, p.map((v, axis) => v + shift[axis]), ...rest])
    }
    facing.set(track, moved)
  }
  return facing.get(track)
}
