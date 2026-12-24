// A moving camera's plan for one play. A goal (aim, lens, place) is worked out
// at even steps along the replay clock, then read back as a weighted average
// around the moment shown. The average looks as far ahead as behind, so the
// camera starts a move gently and settles out of it like a practised operator,
// without trailing the play. It depends only on the clock: a seek or a rewind
// gives the same picture.
export const PATH_STEP = 1 / 30

export function planSteps(from, to) {
  const count = Math.max(1, Math.ceil((to - from) / PATH_STEP))
  return Array.from({ length: count + 1 }, (_, i) => from + i * PATH_STEP)
}

export function planPath(from, to, goal) {
  return { from, values: planSteps(from, to).map(goal) }
}

// Average the goals within `reach` seconds of t. The weight and its first two
// derivatives fall to zero at the edge, so speed never steps. With `still`,
// the camera holds until the path starts instead of leaving early.
export function glide({ from, values }, t, reach, still = false) {
  if (still) {
    if (t <= from) return [...values[0]]
    reach = Math.min(reach, Math.max(t - from, 2 * PATH_STEP))
  }
  const at = (t - from) / PATH_STEP
  const span = reach / PATH_STEP
  const out = values[0].map(() => 0)
  let total = 0
  for (let i = Math.ceil(at - span); i <= at + span; i++) {
    const weight = (1 - ((i - at) / span) ** 2) ** 3
    const value = values[Math.max(0, Math.min(values.length - 1, i))]
    for (let k = 0; k < out.length; k++) out[k] += weight * value[k]
    total += weight
  }
  return out.map((v) => v / total)
}

// Hold each peak for `reach` seconds either side. Gliding the result over the
// same reach never drops below the original, so a lens that must open for the
// ball starts opening early instead of cutting the ball off.
export function crest({ from, values }, reach) {
  const span = Math.ceil(reach / PATH_STEP)
  return {
    from,
    values: values.map((value, i) => {
      const near = values.slice(Math.max(0, i - span), i + span + 1)
      return value.map((_, k) => Math.max(...near.map((v) => v[k])))
    }),
  }
}
