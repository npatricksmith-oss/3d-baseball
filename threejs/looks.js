// A player's face, hair and skin, drawn from the country he is from (#222). The recording sends
// the country's code. The same player always gets the same look, and countrymen differ from one
// another as people there do. Names play no part. Only the country sets the odds.

// Skin tones from 1, the lightest, to 11, the darkest: the steps of the PERLA palette, which
// interviewers in Latin America used. These shades are the viewer's own, picked under its light.
const TONES = [
  '#efb692', '#e8a981', '#dd9a70', '#cf8960', '#bb7a57', '#a66b4c',
  '#90583e', '#7b4732', '#6b3b28', '#593122', '#48281d',
]

// Each background: [share, mean tone, spread]. Means and spreads for the five Latin American
// countries with a figure are measured (Telles and Flores 2013, Table 1, whole populations in
// 2010). For the United States, the shares follow the 2023 count of major leaguers (59.5% white,
// 6.2% Black, of about 72% born there). Everything else is an estimate: the tones outside Latin
// America, Cuba and Puerto Rico, and the shares of the other countries.
const northern = [[0.83, 2.1, 0.6], [0.085, 8, 1.3], [0.085, 3.8, 1.2]]
const BACKGROUNDS = {
  US: { people: northern, fair: true },
  CA: { people: northern, fair: true },
  AU: { people: [[0.93, 2.1, 0.6], [0.07, 6, 2]], fair: true },
  DO: { people: [[1, 5, 1.8]] },
  VE: { people: [[1, 4.4, 1.7]] },
  CU: { people: [[1, 4.4, 2]] },
  PR: { people: [[1, 4.2, 1.7]] },
  MX: { people: [[1, 4.1, 1.5]] },
  PA: { people: [[1, 5, 2]] },
  CO: { people: [[1, 4.1, 1.4]] },
  JP: { people: [[1, 2.8, 0.6]], eastern: true },
  KR: { people: [[1, 2.6, 0.6]], eastern: true },
}

// The nine painted faces (`skin0.webp` to `skin8.webp`) and the facial hair painted on each.
const BEARDS = ['beard', 'none', 'goatee', 'stubble', 'moustache', 'none', 'goatee', 'beard', 'none']
// How often each face is drawn, by the skin it was painted for.
const DEEP = [[0.35, 0], [0.3, 2], [0.35, 5]]
const LIGHT = [[0.28, 3], [0.2, 6], [0.27, 7], [0.13, 8], [0.07, 1], [0.05, 4]]
const EASTERN = [[0.55, 8], [0.3, 1], [0.15, 4]]
// The beards are painted dark, so a man with fair hair has none.
const FAIR = [[0.6, 3], [0.25, 8], [0.15, 1]]

const DARK_HAIR = [[0.6, '#1d1614'], [0.4, '#2b1d18']]
const BROWN_HAIR = [[0.3, '#2b1d18'], [0.4, '#3d281c'], [0.3, '#583a26']]
const FAIR_HAIR = [[0.6, '#7b5838'], [0.32, '#a27f50'], [0.08, '#87452a']]
const FAIR_SHARE = 0.27

// Repeatable draws from a player's number. Neighbouring numbers give unrelated ones.
function dice(seed) {
  let state = Math.imul(seed ^ 0x5bd1e995, 0x9e3779b1) | 0
  return () => {
    state = (state + 0x6d2b79f5) | 0
    let bits = Math.imul(state ^ (state >>> 15), 1 | state)
    bits = (bits + Math.imul(bits ^ (bits >>> 7), 61 | bits)) ^ bits
    return ((bits ^ (bits >>> 14)) >>> 0) / 0x100000000
  }
}

function pick(options, roll) {
  let left = roll
  for (const option of options) if ((left -= option[0]) < 0) return option
  return options.at(-1)
}

function shade(tone) {
  const low = Math.min(TONES.length - 2, Math.floor(tone) - 1)
  const mix = tone - 1 - low
  const channel = (hex, at) => parseInt(hex.slice(at, at + 2), 16)
  return '#' + [1, 3, 5].map((at) => Math.round(channel(TONES[low], at) * (1 - mix) + channel(TONES[low + 1], at) * mix)
    .toString(16).padStart(2, '0')).join('')
}

// Null for a player whose country the recording does not give, or gives in a code from a later
// version. Those keep the look they always had.
export function lookFrom(id, code) {
  if (id == null || !Object.hasOwn(BACKGROUNDS, code)) return null
  const { people, fair, eastern } = BACKGROUNDS[code]
  const roll = dice(id)
  const [, mean, spread] = pick(people, roll())
  const normal = Math.sqrt(-2 * Math.log(1 - roll())) * Math.cos(2 * Math.PI * roll())
  const tone = Math.max(1, Math.min(TONES.length, mean + spread * normal))
  const [faceRoll, hairRoll, shadeRoll, deepRoll] = [roll(), roll(), roll(), roll()]
  // The faces painted for dark skin do not lighten well, nor the others darken past brown.
  const deep = !eastern && deepRoll < (tone - 5.5) / 1.5
  const blond = Boolean(fair) && tone < 3.2 && hairRoll < FAIR_SHARE
  const hairs = blond ? FAIR_HAIR : fair && !deep && tone < 4.5 ? BROWN_HAIR : DARK_HAIR
  const [, face] = pick(deep ? DEEP : blond ? FAIR : eastern ? EASTERN : LIGHT, faceRoll)
  return {
    face, tone, skin: shade(tone), beard: BEARDS[face],
    hair: pick(hairs, shadeRoll)[1],
    jaw: 0.94 + 0.17 * roll(),
    // How far his jaw line, cheeks, lips and nose, and bridge are from the painted face's usual ones.
    features: [roll(), roll(), roll(), roll()].map((r) => 2 * r - 1),
  }
}
