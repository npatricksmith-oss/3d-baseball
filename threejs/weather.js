// Bearings run clockwise from center field as seen from home, in every camera.
// For wind blowing in, name the field it comes from.
const directions = [
  'out to center', 'out to right', 'across to right', 'in from left',
  'in from center', 'in from right', 'across to left', 'out to left',
]

export function gameWeather({ weather, elevationFt }) {
  // Older replays can have a park elevation without any recorded weather.
  if (!weather) return null
  const { tempF, windMph, towardDeg, rain } = weather
  if (!Number.isFinite(tempF) || !Number.isFinite(windMph) || windMph < 0 ||
      !Number.isFinite(towardDeg) || towardDeg < 0 || towardDeg >= 360 || typeof rain !== 'boolean')
    return null
  const angle = towardDeg * Math.PI / 180
  const speed = windMph * 0.44704
  const wind = windMph ? `${windMph} mph ${directions[Math.round(towardDeg / 45) % 8]}` : 'Calm'
  const parts = [`${tempF}°F`, wind]
  if (rain) parts.push('Rain')
  if (elevationFt >= 3000) parts.push(elevationFt.toLocaleString('en-US') + ' ft')
  return {
    label: parts.join(' · '), rain,
    // Simulator axes and units, before the scene's basis change.
    x: speed * Math.sin(angle), y: speed * Math.cos(angle),
  }
}
