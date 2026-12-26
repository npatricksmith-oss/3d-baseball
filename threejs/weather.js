// Bearings run clockwise from center field as seen from home, in every camera.
// For wind blowing in, name the field it comes from.
const directions = [
  'out to center', 'out to right', 'across to right', 'in from left',
  'in from center', 'in from right', 'across to left', 'out to left',
]

// A game that starts at 5 PM or later is shown under the lights.
const NIGHT_FROM_MIN = 17 * 60

export function gameWeather({ weather, elevationFt }) {
  // Older replays can have a park elevation without any recorded weather.
  if (!weather) return null
  const { tempF, windMph, towardDeg, rain, firstPitchMin, sunny } = weather
  if (!Number.isFinite(tempF) || !Number.isFinite(windMph) || windMph < 0 ||
      !Number.isFinite(towardDeg) || towardDeg < 0 || towardDeg >= 360 || typeof rain !== 'boolean')
    return null
  const angle = towardDeg * Math.PI / 180
  const speed = windMph * 0.44704
  const wind = windMph ? `${windMph} mph ${directions[Math.round(towardDeg / 45) % 8]}` : 'Calm'
  const parts = [`${tempF}°F`, wind]
  // Minutes after midnight. Older replays, and games with no start time, have none.
  const firstPitch = Number.isFinite(firstPitchMin) && firstPitchMin > 0 ? firstPitchMin : null
  const night = firstPitch === null ? null : firstPitch >= NIGHT_FROM_MIN
  if (rain) parts.push('Rain')
  else if (sunny && night === false) parts.push('Sunny')
  if (elevationFt >= 3000) parts.push(elevationFt.toLocaleString('en-US') + ' ft')
  return {
    label: parts.join(' · '), rain, firstPitch, night,
    // Simulator axes and units, before the scene's basis change.
    x: speed * Math.sin(angle), y: speed * Math.cos(angle),
  }
}
