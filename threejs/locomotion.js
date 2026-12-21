// All channels share a contact clock. Changing speed changes the blend,
// never the phase. The weights also work in reverse and on a first seek.
import { ease, across } from './axes.js'

export function locomotion(speed) {
  const moving = ease(speed, 0.08, 1.06)
  const running = ease(speed, 1.54, 2.59)
  const fast = ease(speed, 4.6, 7.6)
  return { idle: 1 - moving, walk: moving - running, jog: running - fast, sprint: fast }
}

// Unhurried breathing and slower changes of support. Vary both period
// and phase per player so the infield never rocks in unison.
export function restMotion(id, t) {
  const phase = (id % 31) * 2.39996
  const breath = Math.sin((1.73 + 0.08 * (id % 6)) * t + phase)
  const shift = Math.sin(1.19 * t + phase) * 0.74 + Math.sin(2.08 * t - phase) * 0.26
  return { breath, shift }
}

// The rib cage follows the pelvis, then continues over the plant while
// the belt is already unloading. Never translate a recorded root or foot.
export function carryWeight(run, neck, heading, free) {
  const { walk, jog, sprint } = run.weights
  const roll = -Math.sin(Math.PI * (run.phase - 0.14))
  const lag = (0.009 * walk + 0.015 * jog + 0.011 * sprint) * roll
  run.roll = lag * free
  neck.addScaledVector(across(heading), run.roll)
  // Damped recovery after a braking step, with no frame history.
  const { brake, settle } = run.shift
  neck.z -= free * (0.009 * brake - 0.005 * settle)
}
