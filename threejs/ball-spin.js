import * as T from 'three'
import { BALL_RADIUS } from './ball-trail.js'

// The world group already maps simulation axes into Three.js. Each new
// rotation is about a fixed world axis, not the ball's local (turned) one.
// Integrate from the play clock so a seek is identical to forward playback.
const axis = new T.Vector3(), turn = new T.Quaternion()
export function orientBall(rotation, intervals, t) {
  rotation.identity()
  for (const [start, end, omega] of intervals ?? []) {
    if (t < start) break
    axis.fromArray(omega)
    const speed = axis.length()
    if (speed > 0) {
      const angle = speed * (Math.min(t, end) - start)
      rotation.premultiply(turn.setFromAxisAngle(axis.normalize(), angle))
    }
    if (t < end) return true
  }
  // Hold the last orientation in gaps, including unmeasured throws and rolls.
  return false
}

// One continuous seam, with 108 pairs of red stitches. In sphere UVs,
// latitude swings north and south twice per trip around the equator.
export function seamTexture() {
  const canvas = document.createElement('canvas')
  canvas.width = 1024
  canvas.height = 512
  const ctx = canvas.getContext('2d')
  ctx.fillStyle = '#fff'
  ctx.fillRect(0, 0, canvas.width, canvas.height)
  ctx.lineCap = ctx.lineJoin = 'round'
  const scale = canvas.width / (2 * Math.PI)
  ctx.translate(0, canvas.height / 2)
  ctx.scale(scale, scale)
  function point(t) {
    const lon = Math.atan2(Math.sin(t) ** 3, Math.cos(t) ** 3)
    return [lon + Math.PI, Math.asin(Math.sqrt(.75) * Math.sin(2 * t))]
  }
  ctx.beginPath()
  for (let i = 0; i <= 432; i++) ctx.lineTo(...point((i / 216 - 1) * Math.PI))
  ctx.strokeStyle = '#ba8472'
  ctx.lineWidth = .038
  ctx.stroke()
  // Correct the east-west stretch of the map toward the poles.
  for (let i = 0; i < 108; i++) {
    const t = ((i + .5) / 54 - 1) * Math.PI
    const [x, y] = point(t), [u, v] = point(t + .001)
    // A stitch crossing the texture edge belongs on both sides.
    for (const offset of [0, x < Math.PI ? 2 * Math.PI : -2 * Math.PI]) {
      ctx.save()
      ctx.translate(x + offset, y)
      ctx.scale(1 / Math.cos(y), 1)
      ctx.rotate(Math.atan2(v - y, (u - x) * Math.cos(y)))
      ctx.beginPath()
      ctx.moveTo(-.028, -.084)
      ctx.lineTo(.019, 0)
      ctx.lineTo(-.028, .084)
      ctx.strokeStyle = '#a00e22'
      ctx.lineWidth = .038
      ctx.stroke()
      ctx.restore()
    }
  }
  const map = new T.CanvasTexture(canvas)
  map.colorSpace = T.SRGBColorSpace
  map.wrapS = T.RepeatWrapping
  return map
}

// Magnify the same mesh at the slowest replay speed. Keep the same
// viewing direction as the main camera, independent of the ball's size.
export function spinInset(ball) {
  const scene = new T.Scene()
  const lens = new T.OrthographicCamera(-1, 1, 1, -1, .1, 5)
  lens.position.z = 2
  const detail = new T.Mesh(ball.geometry, ball.material)
  detail.scale.setScalar(.87 / BALL_RADIUS)
  const key = new T.DirectionalLight(0xffffff, 2.5)
  key.position.set(-1, 1.5, 2)
  const rim = new T.Mesh(new T.CircleGeometry(1, 64), new T.MeshBasicMaterial({ color: 0x0c1a27 }))
  rim.position.z = -1
  scene.add(detail, rim, key, new T.AmbientLight(0xffffff, 1.1))
  return {
    scene,
    draw(renderer, camera, width, height, runner, above = false) {
      const size = Math.floor(Math.min(150, width * .23, height * .3))
      const right = width - size - 12
      const x = runner && runner.y < size + 12 && runner.x > width / 2 ? 12 : right
      ball.getWorldQuaternion(detail.quaternion)
      detail.quaternion.premultiply(turn.copy(camera.quaternion).invert())
      renderer.setViewport(x, above ? height - size - 12 : 12, size, size)
      renderer.clearDepth()
      renderer.render(scene, lens)
      renderer.setViewport(0, 0, width, height)
    },
  }
}
