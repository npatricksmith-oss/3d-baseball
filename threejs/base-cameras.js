import { Frustum, PerspectiveCamera } from 'three'

// The usual Broadcast close-up and the experimental pair share a renderer,
// posed bodies, visibility tests and the play-report canvas.
export function baseCameras(aim, labels) {
  const lenses = labels.map(label => ({
    label, camera: new PerspectiveCamera(), frustum: new Frustum(),
  }))
  let count = 0
  return {
    prepare(boxes) {
      count = boxes.length
      for (const [i, lens] of lenses.entries()) {
        const box = boxes[i]
        const { label, camera, frustum } = lens
        label.hidden = !box || box.chrome === false
        if (!box) continue
        const { x, y, w, h, start } = box
        lens.box = box
        lens.scale = aim(camera, frustum, box, w / h)
        if (box.chrome !== false) {
          label.setAttribute('aria-label', ['', '1st', '2nd', '3rd'][start] + ' base')
          Object.assign(label.style, {
            width: w + 'px', height: h + 'px', marginLeft: x + 'px', marginBottom: y + 'px',
          })
        }
      }
    },

    // The two corner frusta are disjoint over the infield. Return the
    // metres per frame height and the screen density of a visible actor.
    detail(bounds) {
      for (let i = 0; i < count; i++) {
        const { camera, frustum, box, scale } = lenses[i]
        if (!frustum.intersectsSphere(bounds)) continue
        const span = camera.position.distanceTo(bounds.center) * scale
        return { span, pixels: box.h / span }
      }
      return null
    },

    draw(renderer, scene, width, height, sharedShadows, beforeDraw, far = null) {
      if (!count) return
      // The three-panel shot covers the entire infield with one map.
      // Ordinary Broadcast still refocuses the lights for its close-up.
      const auto = renderer.shadowMap.autoUpdate
      if (sharedShadows) renderer.shadowMap.autoUpdate = false
      try {
        for (let i = 0; i < count; i++) {
          const { camera, box, scale } = lenses[i]
          const { x, y, w, h } = box
          renderer.setViewport(x, y, w, h)
          renderer.setScissor(x, y, w, h)
          renderer.setScissorTest(true)
          if (box.drawSky && far) {
            far.camera.position.copy(camera.position)
            far.camera.quaternion.copy(camera.quaternion)
            far.camera.fov = camera.fov
            far.camera.aspect = camera.aspect
            far.camera.updateProjectionMatrix()
            renderer.render(far.scene, far.camera)
          }
          renderer.clearDepth()
          beforeDraw(box, scale)
          renderer.render(scene, camera)
        }
      } finally {
        renderer.shadowMap.autoUpdate = auto
        renderer.setScissorTest(false)
        renderer.setViewport(0, 0, width, height)
      }
    },
  }
}
