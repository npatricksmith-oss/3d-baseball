// Faces and builds are art direction. Follow a league player across
// fielding and batting slots. Exhibition reels supply only a slot.
const looks = [
  // skin, hair, facial hair, jaw, build, stature
  ['#9c5735', '#24181a', 'beard', 1.06, 1.09, 1.03],
  ['#c48255', '#35201d', 'none', 0.94, 0.94, 1.06],
  ['#71402c', '#23171b', 'goatee', 1.04, 1.04, 0.99],
  ['#e8a579', '#764325', 'stubble', 1.12, 1.13, 1.01],
  ['#b76f47', '#2e2020', 'moustache', 0.98, 0.98, 1.02],
  ['#80442c', '#211b1d', 'none', 0.93, 0.92, 0.96],
  ['#e5a179', '#452a22', 'goatee', 1, 1.05, 1.05],
  ['#d89167', '#251c1b', 'beard', 1.03, 1.02, 0.97],
]

// Setup values are in metres and radians. One wide, high-handed
// stance with a flatter barrel, one tall stance and one compact rocker.
const stances = [
  {
    width: 0.32,
    open: 0.104,
    sink: 0.075,
    lift: 0.17,
    tip: 0.21,
    rate: 8.3,
    rake: 0.48,
    hands: 0.044,
    tap: 0.26,
    flare: 0.24,
  },
  {
    width: 0.22,
    open: -0.034,
    sink: 0,
    lift: 0.315,
    tip: 0.148,
    rate: 6.6,
    rake: 0.265,
    hands: -0.072,
    tap: 0.035,
    flare: -0.29,
  },
  {
    width: 0.27,
    open: 0.035,
    sink: 0.032,
    lift: 0.22,
    tip: 0.128,
    rate: 10.2,
    rake: 0.18,
    hands: -0.044,
    tap: 0.144,
    flare: -0.125,
  },
]

export function profile(actor) {
  if (actor.umpire) {
    const role = actor.umpireRole ?? (actor.id & 3)
    const face = (role * 2 + 1) % looks.length
    const [skin, hair, beard, jaw, build, stature] = looks[face]
    return {
      face,
      skin,
      hair,
      beard,
      jaw,
      build,
      stature,
      team: 0,
      pitcher: false,
      umpire: true,
      plateUmpire: role === 0,
      number: null,
      sleeves: 0,
      guard: false,
      socks: false,
      stance: stances[0],
      delivery: 'high-set',
    }
  }
  const slot = actor.id & 127
  const team = (actor.id >> 8) & 1
  const index = actor.playerId ?? (slot + 5 * team + (actor.fielding ? 3 : 0))
  const face = (actor.playerId ?? (index + 2 * team)) % looks.length
  const [skin, hair, beard, jaw, build, stature] = looks[face]
  const pitcher = Boolean(actor.fielding && slot === 1)
  const manager = Boolean(actor.manager)
  const bench = Boolean(actor.bench)
  return {
    face,
    skin,
    hair,
    beard,
    jaw,
    build,
    stature,
    team,
    pitcher,
    manager,
    bench,
    number: actor.number ?? (((slot * 17 + team * 5 + (actor.fielding ? 7 : 0)) % 89) + 1),
    sleeves: manager ? 0 : pitcher ? (index & 2 ? 3 : 0) : index % 4,
    guard: manager || bench ? false : index % 3 === 0,
    socks: manager ? false : index % 3 !== 1,
    stance: stances[index % stances.length],
    // Two pitchers and a quicker move with men on base.
    delivery: team ? 'rocker' : 'high-set',
  }
}
