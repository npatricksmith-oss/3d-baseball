// Stands in for threejs/camera.js in the comparison server: `base05.look` takes the lens.
export * from '../../../threejs/camera.js'
import { framing as viewerFraming } from '../../../threejs/camera.js'

export function framing(...args) {
  return window.base05?.look?.(...args) ?? viewerFraming(...args)
}
