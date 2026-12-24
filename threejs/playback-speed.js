// Playback speeds: the keys and the menu (#211, docs/hud.md §5).
import { typesText } from './keys.js'

export const SLOWEST = 0.25
export const FASTEST = 10
const JUMPS = { 1: 1, 2: 2, 3: 4, 4: 6, 5: 10 }
const QUARTERS = ['', '¼', '½', '¾']

// The speed that a key asks for, or null if the key is not a speed key. 1 to 5 jump to 1×, 2×, 4×,
// 6× and 10×. Minus and equals go to the next quarter down and up. The 1/16× spin view is below the
// quarters: minus stays there and equals leaves it.
export function speedForKey(event, rate) {
  if (event.altKey || event.metaKey || event.ctrlKey || typesText(event.target)) return null
  if (Object.hasOwn(JUMPS, event.key)) return JUMPS[event.key]
  if (event.key === '-') return rate <= SLOWEST ? rate : Math.ceil(rate * 4 - 1) / 4
  if (event.key === '=' || event.key === '+') return Math.min(FASTEST, Math.floor(rate * 4 + 1) / 4)
  return null
}

export function speedText(rate) {
  return (Math.floor(rate) || '') + QUARTERS[(rate % 1) * 4] + '×'
}

// Show a speed in the menu. One that is not on the list is added in its place while it is in use.
export function showSpeed(select, rate) {
  select.querySelector('[data-extra]')?.remove()
  let option = [...select.options].find((o) => Number(o.value) === rate)
  if (!option) {
    option = document.createElement('option')
    option.value = rate
    option.textContent = speedText(rate)
    option.dataset.extra = ''
    select.insertBefore(option, [...select.options].find((o) => Number(o.value) > rate) ?? null)
  }
  select.value = option.value
}
