import { BoxGeometry } from 'three'
import { BENCH_RISER } from './dugout-layout.js'
import { part } from './shapes.js'

const steel = '#38454c'
const ash = '#be9061'
const rim = '#dedfd5'

// Each fixture is one static draw. X runs away from home plate, Y is
// negative towards the field, Z starts at the pit floor.
function fixture(parent, name, x, draw, shiny = false) {
  const mesh = part(parent, tools => {
    const box = (color, x, y, z, width, depth, height) =>
      tools.add(new BoxGeometry(width, depth, height).translate(x, y, z), color)
    draw({ ...tools, box })
  }, shiny)
  mesh.name = name
  mesh.position.x = x
  mesh.castShadow = false
}

function batRack({ box, loft }) {
  // A kickboard, a shallow divided bin and two rails. The bats stand
  // barrel down, with their knobs accessible between the rails and shelf.
  box(steel, 0, -0.21, 0.035, 1.28, 0.42, 0.07)
  box('#654733', 0, -0.411, 0.15, 1.28, 0.022, 0.16)
  for (let i = -2; i <= 2; i++) box(steel, i * 0.31, -0.21, 0.41, 0.028, 0.38, 0.68)
  box(ash, 0, -0.416, 0.7, 1.28, 0.032, 0.05)
  box(ash, 0, -0.01, 0.7, 1.28, 0.02, 0.05)
  const finishes = [ash, '#342927', '#e4b77d', '#80452b']
  for (let i = 0; i < 12; i++) {
    if (i === 4 || i === 9) continue
    const x = (Math.floor(i / 3) - 1.5) * 0.31 + (i % 3 - 1) * 0.09
    const y = -0.24 + 0.035 * Math.sin(i * 4)
    const ring = (z, r) => [0.07 + z, r, r, x + 0.022 * z * Math.sin(i), y]
    loft(finishes[i % 4], [
      ring(0, 0.03), ring(0.015, 0.034), ring(0.21, 0.032), ring(0.39, 0.019),
      ring(0.54, 0.012), ring(0.843, 0.012), ring(0.85, 0.025), ring(0.864, 0.022),
    ], 10)
    loft(i % 3 ? '#292529' : rim, [ring(0.63, 0.014), ring(0.84, 0.014)], 8)
  }
}

function cubbies({ box }) {
  box('#242a30', 0, -0.012, 1.47, 1.28, 0.024, 0.9)
  for (let row = 0; row <= 3; row++) box(ash, 0, -0.217, 1.02 + row * 0.3, 1.28, 0.386, 0.024)
  for (let col = -2; col <= 2; col++) box('#966943', col * 0.312, -0.215, 1.47, 0.024, 0.382, 0.9)
}

function helmets({ loft, oval }) {
  const navy = '#263c57'
  for (let i = 0; i < 12; i++) {
    if (i === 2 || i === 5 || i === 11) continue
    const x = (i % 4 - 1.5) * 0.312
    const z = 1.032 + Math.floor(i / 4) * 0.3
    const y = -0.199
    const yaw = Math.sin(i * 2) * 0.28
    // Lower sides over the ears, open brow, rounded crown and projecting bill.
    loft(navy, [
      [0, 0.11, 0.094, 0, 0.02], [0.04, 0.119, 0.12], [0.12, 0.121, 0.133], [0.14, 0.116, 0.13],
      [0.19, 0.098, 0.111], [0.226, 0.061, 0.065], [0.239, 0.018, 0.02],
    ], 14, v => {
      v.z = z + Math.max(v.z, Math.min(0.114, -2 * v.y - 0.045))
      const dx = v.x
      v.x = x + dx * Math.cos(yaw) - v.y * Math.sin(yaw)
      v.y = y + dx * Math.sin(yaw) + v.y * Math.cos(yaw)
    })
    oval('#10161d', x, y - 0.049, z + 0.065, 0.09, 0.04, 0.055, 0, 0, yaw)
    oval(navy, x + 0.131 * Math.sin(yaw), y - 0.131 * Math.cos(yaw), z + 0.122,
      0.094, 0.073, 0.012, 0, 0.12, yaw)
  }
}

function waterStation({ box, loft, bar }) {
  const orange = '#cb602b'
  for (const x of [-0.2, 0.2]) box(steel, x, -0.25, 0.39, 0.04, 0.42, 0.78)
  box('#798383', 0, -0.25, 0.81, 0.5, 0.5, 0.06)
  // Keep the spare cups on the lower shelf, out of the drip line.
  box('#657176', 0, -0.25, 0.425, 0.36, 0.42, 0.03)
  for (const x of [-0.07, 0.07]) {
    const height = x < 0 ? 0.64 : 0.59
    loft(rim, [[0.44, 0.042, 0.042, x, -0.31], [height, 0.044, 0.044, x, -0.31],
      [height + 0.09, 0.03, 0.03, x, -0.31]], 12)
    for (let z = 0.45; z < height; z += 0.028) {
      loft('#b5bfbd', [[z, 0.048, 0.048, x, -0.31], [z + 0.009, 0.048, 0.048, x, -0.31]], 12)
    }
  }
  const jug = (color, a, b, radius) =>
    loft(color, [[a, radius, radius, 0, -0.24], [b, radius, radius, 0, -0.24]], 20)
  jug(rim, 0.84, 0.89, 0.196)
  jug(orange, 0.89, 1.33, 0.19)
  jug(rim, 1.33, 1.405, 0.204)
  jug(orange, 1.405, 1.42, 0.17)
  for (const z of [0.904, 1.293]) jug('#b54c23', z, z + 0.014, 0.195)
  for (const x of [-0.206, 0.206]) box(rim, x, -0.24, 1.275, 0.04, 0.14, 0.046)
  bar(rim, [0, -0.42, 0.95], [0, -0.504, 0.95], 0.028)
  box(steel, 0, -0.49, 0.96, 0.04, 0.035, 0.094)
}

function benchDetails({ box }, width, color) {
  // Match the existing backrest's front face, leaving its seating depth alone.
  for (const z of [0.59, 0.99]) box('#834f31', 0, -0.045, z + BENCH_RISER, width, 0.07, 0.16)
  box('#aa7546', 0, -0.05, 1.095 + BENCH_RISER, width, 0.1, 0.05)
  const panels = Math.ceil(width / 1.8)
  for (let i = 0; i < panels; i++) {
    const x = width * ((i + 0.5) / panels - 0.5)
    box(color, x, -0.017, 1.52, width / panels - 0.016, 0.034, 0.78)
    box(steel, x, -0.005, 0.78 + BENCH_RISER, 0.055, 0.01, 0.58)
  }
  // A clipped lineup sheet near the manager, with two columns of entries.
  const board = -width / 2 + 0.27
  box(steel, board, -0.05, 1.5, 0.34, 0.032, 0.48)
  box('#cccaca', board, -0.07, 1.5, 0.305, 0.008, 0.42)
  box('#82888b', board, -0.085, 1.71, 0.128, 0.023, 0.052)
  for (const x of [-0.068, 0.068]) {
    for (let row = 0; row < 9; row++) box('#757d81', board + x, -0.076, 1.62 - row * 0.035, 0.11, 0.004, 0.01)
  }
}

export function furnishDugout(parent, length, start, end, wallColor) {
  fixture(parent, 'bat-rack', start / 2, batRack)
  fixture(parent, 'helmet-rack', start / 2, cubbies)
  fixture(parent, 'batting-helmets', start / 2, helmets, true)
  fixture(parent, 'water-station', (length + end) / 2, waterStation)
  fixture(parent, 'bench-back', (start + end) / 2, tools => benchDetails(tools, end - start, wallColor))
}
