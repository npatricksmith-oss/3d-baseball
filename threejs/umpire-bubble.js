import { CanvasTexture, Mesh, MeshBasicMaterial, OrthographicCamera, PlaneGeometry, Scene, SRGBColorSpace, Vector3 } from 'three'
import { BAT_PROFILE } from './bat-drop.js'
import { helmetPivot } from './head.js'

// Screen space in CSS pixels, origin at the top left of the main view.
// Include a little room around the tail, even in a tight shot at a bag.
export function bubblePlace(speaker, blocked, width, height, w, h) {
  if (!speaker) return null
  const { x, y, top, left, right } = speaker
  if (x < 0 || x > width || y < 0 || y > height) return null
  // A short window can crop the space above his head. Try either ear,
  // and for a tight group allow up to one bubble's height of extra room.
  const middle = Math.max(5, Math.min(y - h / 2, height - h - 5))
  const candidates = [
    [x - w / 2, top - h, 0, -1, 'down'],
    [left - w, middle, -1, 0, 'right'],
    [right, middle, 1, 0, 'left'],
  ]
  // Try the other side before backing away. The tail could otherwise
  // seem to point at the batter between it and the plate umpire.
  for (let gap = 5; gap <= Math.min(33, h); gap += 2) {
    for (const [u, v, dx, dy, tail] of candidates) {
      const x = Math.round(u + gap * dx), y = Math.round(v + gap * dy)
      if (x < 5 || x + w > width - 5 || y < 5 || y + h > height - 5) continue
      if (blocked.some(b => x < b.right + 3 && x + w > b.left - 3 && y < b.bottom + 3 && y + h > b.top - 3)) continue
      return { x, y, tail }
    }
  }
  return null
}

// Project the same fitted joints the rig uses, including its left-right
// reflection and mound height. Each box goes out to the glove and cleats.
export function bubbleFrame(camera, width, height, role) {
  const p = new Vector3()
  const blocked = []
  let speaker
  function point(v, metres, mirror = 1, lift = 0) {
    p.set(v.x * mirror, v.z + lift, -v.y).applyMatrix4(camera.matrixWorldInverse)
    if (-p.z < camera.near || -p.z > camera.far) return null
    const r = Math.max(3, metres * height * camera.projectionMatrix.elements[5] / (-2 * p.z))
    p.applyMatrix4(camera.projectionMatrix)
    const x = (p.x + 1) * width / 2, y = (1 - p.y) * height / 2
    return { x, y, left: x - r, right: x + r, top: y - r, bottom: y + r }
  }

  function actor(person, pose) {
    const body = point(helmetPivot(pose), .23, pose.mirror, pose.moundLift)
    if (!body) return
    function add(v, radius) {
      const b = point(v, radius, pose.mirror, pose.moundLift)
      if (!b) return
      body.left = Math.min(body.left, b.left)
      body.right = Math.max(body.right, b.right)
      body.top = Math.min(body.top, b.top)
      body.bottom = Math.max(body.bottom, b.bottom)
    }
    add(pose.pelvis, .28)
    for (const arm of pose.arms) {
      add(arm.shoulder, .16)
      add(arm.elbow, .13)
      add(arm.hand, .23)
    }
    for (const leg of pose.legs) {
      add(leg.knee, .14)
      add(leg.ankle, .25)
    }
    blocked.push(body)
    if (person.umpireRole === role) speaker = body
  }

  function place(w, h, ball, panels, inset, bats = []) {
    const avoid = blocked.concat(panels)
    for (const bat of bats) {
      if (!bat.visible) continue
      const tip = new Vector3(BAT_PROFILE.at(-1)[0], 0, 0).applyQuaternion(bat.quaternion).add(bat.position)
      const a = point(bat.position, .04), b = point(tip, .04)
      if (a && b) avoid.push({
        left: Math.min(a.left, b.left), right: Math.max(a.right, b.right),
        top: Math.min(a.top, b.top), bottom: Math.max(a.bottom, b.bottom),
      })
    }
    const b = ball.visible && point(ball.position, .08)
    if (b) avoid.push(b)
    if (inset) avoid.push({
      left: inset.x, right: inset.x + inset.w,
      top: height - inset.y - inset.h - 18, bottom: height - inset.y,
    })
    return bubblePlace(speaker, avoid, width, height, w, h)
  }
  return { actor, place }
}

// Draw in the replay canvas so the words also appear in flagged pictures.
// Repaint only when the words or the direction of the pointer change.
export function umpireBubble() {
  const canvas = document.createElement('canvas')
  canvas.width = 512
  canvas.height = 128
  const ctx = canvas.getContext('2d')
  const map = new CanvasTexture(canvas)
  map.colorSpace = SRGBColorSpace
  const scene = new Scene()
  const lens = new OrthographicCamera(-1, 1, 1, -1, .1, 5)
  lens.position.z = 2
  scene.add(new Mesh(new PlaneGeometry(2, 2), new MeshBasicMaterial({
    map, transparent: true, depthTest: false, depthWrite: false,
  })))
  let cached
  function draw(renderer, call, frame, width, height, ball, panels, inset, bats) {
    const size = Math.round(Math.max(18, Math.min(22, height / 31)))
    const font = '700 ' + size + 'px "Score Box", sans-serif'
    const text = call.label.toUpperCase() + '!'
    ctx.font = font
    const w = Math.ceil(ctx.measureText(text).width) + 34, h = size + 21
    const box = frame.place(w, h, ball, panels, inset, bats)
    if (!box) return
    const { x, y, tail } = box
    const key = [text, w, h, tail].join('/')
    if (key !== cached) {
      cached = key
      // Keep the same 2:1 sample spacing in both directions. Stretching
      // short words over the whole texture blurs their narrow strokes.
      map.repeat.set(w * 2 / canvas.width, h * 2 / canvas.height)
      map.offset.y = 1 - map.repeat.y
      ctx.setTransform(2, 0, 0, 2, 0, 0)
      ctx.clearRect(0, 0, canvas.width / 2, canvas.height / 2)
      const l = tail === 'left' ? 11 : 2, r = tail === 'right' ? w - 11 : w - 2
      const b = tail === 'down' ? h - 11 : h - 2
      const cx = (l + r) / 2, cy = (2 + b) / 2
      ctx.beginPath()
      ctx.moveTo(l + 8, 2)
      ctx.arcTo(r, 2, r, b, 8)
      if (tail === 'right') {
        ctx.lineTo(r, cy - 5)
        ctx.lineTo(w - 2, cy)
        ctx.lineTo(r, cy + 5)
      }
      ctx.arcTo(r, b, l, b, 8)
      if (tail === 'down') {
        ctx.lineTo(cx + 5, b)
        ctx.lineTo(cx, h - 2)
        ctx.lineTo(cx - 5, b)
      }
      ctx.arcTo(l, b, l, 2, 8)
      if (tail === 'left') {
        ctx.lineTo(l, cy + 5)
        ctx.lineTo(2, cy)
        ctx.lineTo(l, cy - 5)
      }
      ctx.arcTo(l, 2, r, 2, 8)
      ctx.fillStyle = '#fff9e8'
      ctx.fill()
      ctx.lineWidth = 2
      ctx.lineJoin = 'round'
      ctx.strokeStyle = '#0c1a27'
      ctx.stroke()
      ctx.fillStyle = ctx.strokeStyle
      ctx.font = font
      ctx.textAlign = 'center'
      ctx.fillText(text, cx, cy + size * .35)
      map.needsUpdate = true
    }
    renderer.setViewport(x, height - y - h, w, h)
    renderer.render(scene, lens)
    renderer.setViewport(0, 0, width, height)
  }
  return { scene, draw }
}
