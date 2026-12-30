import {
  Bone,
  BufferGeometry,
  SkinnedMesh,
  Color,
  DataTexture,
  DoubleSide,
  Float32BufferAttribute,
  Group,
  LinearFilter,
  Skeleton,
  MeshStandardMaterial,
  SRGBColorSpace,
  TextureLoader,
  Vector3,
} from 'three'
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { clamp, ease, lerp } from './axes.js'
import { fieldKit } from './distance.js'
import { NECK_BASE } from './retarget.js'
import { bodyProportions, buildIndividualBody } from './rigid-body.js'
import { undershirtColor } from './uniform.js'

// One download for the whole roster. The UV maps live beside the GLB so
// players share the same skin, eye and hair textures across both teams.
export async function loadAthlete() {
  const loader = new TextureLoader()
  const names = [...faces.map((_, i) => 'skin' + i), 'eyes', 'brows', 'hair']
  const [{ scene }, ...textures] = await Promise.all([
    new GLTFLoader().loadAsync('./models/athlete.glb'),
    ...names.map(async (name) => {
      const texture = await loader.loadAsync('./models/' + name + '.webp')
      texture.flipY = false
      texture.colorSpace = SRGBColorSpace
      return [name, texture]
    }),
  ])
  const uniforms = new URLSearchParams(location.search).get('uniforms') === '1'
  return { scene, maps: Object.fromEntries(textures), baseBody: uniforms ? null : baseBody(scene) }
}

// Roster order matches the numbered atlases and profile(). The same
// reference shade can be used with several different features.
const faces = [
  // base shade, jaw, cheek planes, lip/nose width, bridge
  ['#603722', 0.8, 0, 1.03, -0.55],
  ['#c99980', 0, 0.87, -0.08, 0.06],
  ['#563624', 0.51, 0.23, 1.07, 0.31],
  ['#dca283', 1.19, 0, -0.32, -0.32],
  ['#c99980', -0.19, 0.25, 0.49, 0.91],
  ['#563624', -0.1, 1.16, 0.37, -0.63],
  ['#cd997c', 0.29, 0.61, -0.08, 0.74],
  ['#cd997c', 0.84, 0, 0.17, 0.18],
  ['#c99980', 0.23, 0.44, 0.11, 0.3],
]
// How far one man's features may be from those of his painted face, and the ends of the range
// the shapes are drawn for. The order is that of the numbers above.
const VARY = [0.38, 0.36, 0.34, 0.48]
const RANGE = [[-0.19, 1.19], [0, 1.16], [-0.32, 1.07], [-0.63, 0.91]]

// The GLB uses metres with Y up. Bake the soft shadow under the
// bill, the eye sockets and the neck into the shared bind geometry.
// This follows the face shapes without another shadow map or draw.
function faceLight(geometry) {
  if (geometry.attributes.color) return
  const { position, normal } = geometry.attributes
  const light = new Float32Array(position.count * 3)
  for (let i = 0; i < position.count; i++) {
    const x = Math.abs(position.getX(i)), y = position.getY(i), z = position.getZ(i)
    const front = ease(z, 0.047, 0.105)
    const brim = ease(y, 1.596, 1.677) * (0.16 + 0.41 * front)
    const orbit = Math.exp(-(((y - 1.64) / 0.016) ** 2 + ((x - 0.032) / 0.024) ** 2))
    // The shadow of the jaw is on the front of the neck and goes up slowly. It was as dark on the
    // back of the neck and started in one step, which gave a patch with hard edges on the side.
    const jaw = (1 - ease(y, 1.49, 1.57)) * (1 - ease(z, 0.087, 0.137)) * (0.35 + 0.65 * ease(z, -0.03, 0.05))
    const shade = (1 - brim) * (1 - 0.21 * orbit * front) * (1 - 0.36 * jaw)
    const bounce = Math.max(0, -normal.getY(i))
    light.set([shade, shade * (1 - 0.049 * bounce), shade * (1 - 0.081 * bounce)], i * 3)
  }
  geometry.setAttribute('color', new Float32BufferAttribute(light, 3))
  const grown = new Float32Array(position.count)
  for (let i = 0; i < position.count; i++) grown[i] = scalp(position.getX(i), position.getY(i), position.getZ(i))
  geometry.setAttribute('scalp', new Float32BufferAttribute(grown, 1))
}

// Shade the part of the arm that emerges from the sleeve. Keep a
// softer transition across the biceps when the elbow is bent.
function sleeveLight(geometry) {
  if (geometry.attributes.color) return
  const { position } = geometry.attributes
  const colors = new Float32Array(3 * position.count)
  for (let i = 0; i < position.count; i++) {
    const shade = 1 - 0.52 * ease(position.getY(i), 1.212, 1.297)
    colors.fill(shade, 3 * i, 3 * i + 3)
  }
  geometry.setAttribute('color', new Float32BufferAttribute(colors, 3))
}

// The base model's forearm gets thin too soon: it is 24 cm round at the middle and 15 cm at the
// wrist. A man of a ballplayer's size has about 26 and 18 cm there (ANSUR II,
// MOTION-REFERENCES.md, "Real proportions"). Widen it round its own bone, from a fifth of
// the way down to the wrist, and let the heel of the hand come back to the hand's own size.
const FOREARM_FULL = 0.18
// At the middle it is wider still: a forearm keeps its muscle for half its length.
const FOREARM_MID = 0.3
const HEEL_M = 0.05
const filled = new WeakSet()
function fullForearm({ geometry, skeleton, name }) {
  if (filled.has(geometry)) return
  filled.add(geometry)
  const side = name.includes('_l') ? '_l' : '_r'
  const rest = (joint) => {
    const i = skeleton.bones.findIndex((bone) => bone.name === joint + side)
    return new Vector3().setFromMatrixPosition(skeleton.boneInverses[i]).negate()
  }
  const elbow = rest('lowerarm')
  const along = rest('hand').sub(elbow)
  const length = along.length()
  along.normalize()
  const { position } = geometry.attributes
  const v = new Vector3()
  for (let i = 0; i < position.count; i++) {
    const t = v.fromBufferAttribute(position, i).sub(elbow).dot(along) / length
    const gain = FOREARM_MID * ease(t, 0.08, 0.45) - (FOREARM_MID - FOREARM_FULL) * ease(t, 0.5, 0.95) - FOREARM_FULL * ease(t, 1, 1 + HEEL_M / length)
    if (gain <= 0) continue
    const out = v.addScaledVector(along, -t * length)
    position.setXYZ(i, ...out.multiplyScalar(gain).add(new Vector3().fromBufferAttribute(position, i)).toArray())
  }
  position.needsUpdate = true
}

// The muscle from the neck to the shoulder. On the base model a neck is a column down to the
// collar and gets wide only below it, under the shirt. On a player the neck gets wide from
// 4 cm above the collar, in one slope to the shoulder (MOTION-REFERENCES.md, "Trunk, neck,
// hair, cap and sleeves"). The throat stays as it is.
// How much wider the base of the neck is at each side, m. With 1.2 cm the neck was a cone in a
// wide collar; the collar now lies nearer and hides the rest of the slope.
const NECK_SLOPE = 0.007
// How much lower the skin under the collar is, m.
const NECK_UNDER = 0.02
// The skin of the neck goes with the second neck bone below NECK_STAYS (the height of the top
// of the collar at the back, in the base model's own metres) and with the neck bone above
// NECK_BENDS. Between them the neck bends.
const NECK_STAYS = 1.53
const NECK_BENDS = 1.585
// The skin in the collar and above it does not go with the bones of the back and the
// shoulders: from COLLAR_LOW up to COLLAR_BAND their part goes to the second neck bone, which
// is the frame that the collar has. In a throw those bones turned the skin out through the
// back of the collar by 1 cm. Not lower: the neck bone is drawn longer and thicker than the
// base model's, and skin far below its joint that goes with it comes out through the shirt.
const COLLAR_LOW = 1.47
const COLLAR_BAND = 1.51
const based = new WeakSet()
function neckBase(geometry, neck, base, trunk) {
  if (based.has(geometry)) return
  based.add(geometry)
  const { position, skinIndex, skinWeight } = geometry.attributes
  const [bone, weight] = [skinIndex.array, skinWeight.array]
  for (let i = 0; i < position.count; i++) {
    const y = position.getY(i)
    const slots = [0, 1, 2, 3].map((k) => 4 * i + k)
    // The weights are whole numbers that add up to one. Keep their sum.
    const give = (from, share) => {
      const moved = Math.round(weight[from] * share)
      if (!moved) return
      let to = slots.find((k) => bone[k] === base && weight[k] > 0)
      if (to === undefined && moved === weight[from]) {
        bone[from] = base
        return
      }
      if (to === undefined) {
        const others = slots.filter((k) => k !== from).sort((a, b) => weight[a] - weight[b])
        to = others[0]
        weight[others[2]] += weight[to]
        weight[to] = 0
        bone[to] = base
      }
      weight[from] -= moved
      weight[to] += moved
    }
    const stays = 1 - ease(y, NECK_STAYS, NECK_BENDS)
    const collar = ease(y, COLLAR_LOW, COLLAR_BAND)
    for (const k of slots) {
      if (!weight[k]) continue
      if (bone[k] === neck) give(k, stays)
      else if (trunk.includes(bone[k])) give(k, collar)
    }
  }
  skinIndex.needsUpdate = true
  skinWeight.needsUpdate = true
}

// The skin below the collar is put nearer the middle line of the neck by the share TUCK. It
// begins 2 cm below the top of the collar: at TUCK_BACK at the back and the sides, and at
// TUCK_FRONT at the throat, where the collar is lower (the base model's own metres).
const TUCK = 0.4
const TUCK_BACK = 1.5
const TUCK_FRONT = 1.462
const TUCK_LINE = 0.02
const sloped = new WeakSet()
function neckSlope(geometry) {
  if (sloped.has(geometry)) return
  sloped.add(geometry)
  const { position } = geometry.attributes
  for (let i = 0; i < position.count; i++) {
    const x = position.getX(i), y = position.getY(i), z = position.getZ(i)
    const low = (1 - ease(y, 1.53, 1.585)) * ease(y, 1.495, 1.52)
    const side = ease(Math.abs(x), 0.012, 0.045) * (1 - ease(z, 0.02, 0.06))
    if (low * side > 0) position.setX(i, x + Math.sign(x) * NECK_SLOPE * low * side)
    // Below the collar the skin goes out to the shoulders, at the height of the collar's own
    // edge, and points of the collar came out through it at the side of the neck. That part
    // is under the cloth: put it lower.
    const under = (1 - ease(y, 1.5, 1.532)) * ease(Math.abs(x), 0.058, 0.082)
    if (under > 0) position.setY(i, y - NECK_UNDER * under)
    // The skin below the collar is always under the cloth. Its bones are those of the back
    // and the shoulders, not the shirt's, and in a throw it came out through the shirt
    // below the collar by 2 cm. Make it thin round the middle line of the neck.
    const hidden = TUCK * ease(lerp(TUCK_BACK, TUCK_FRONT, ease(z, 0.02, 0.07)) - position.getY(i), 0, 0.025)
    if (hidden > 0) {
      position.setX(i, position.getX(i) * (1 - hidden))
      position.setZ(i, TUCK_LINE + (z - TUCK_LINE) * (1 - hidden))
    }
  }
  position.needsUpdate = true
}

// The top of the arm piece is wide where it goes into the armpit, and with the fuller upper
// arm its edge came out through the back of the sleeve. This part is always inside the
// sleeve, so make it thin round its own bone.
const tucked = new WeakSet()
function tuckedArm({ geometry, skeleton, name }) {
  if (tucked.has(geometry)) return
  tucked.add(geometry)
  const side = name.includes('_l') ? '_l' : '_r'
  const rest = (joint) => {
    const i = skeleton.bones.findIndex((bone) => bone.name === joint + side)
    return new Vector3().setFromMatrixPosition(skeleton.boneInverses[i]).negate()
  }
  const elbow = rest('lowerarm')
  const along = rest('upperarm').sub(elbow)
  const length = along.length()
  along.normalize()
  const { position } = geometry.attributes
  const v = new Vector3()
  for (let i = 0; i < position.count; i++) {
    const t = v.fromBufferAttribute(position, i).sub(elbow).dot(along) / length
    // The hem of the sleeve is 6 cm above the elbow (0.22 of the upper arm). From there
    // up the arm gets thin, so that a bent arm does not come out through the cloth there.
    const thin = 0.34 * ease(t, 0.2, 0.37)
    if (thin <= 0) continue
    const out = v.addScaledVector(along, -t * length)
    position.setXYZ(i, ...out.multiplyScalar(-thin).add(new Vector3().fromBufferAttribute(position, i)).toArray())
  }
  position.needsUpdate = true
}

// The base model has a shirt of its own. The jersey, the sleeves and the cloth over each shoulder
// (uniform.js, rig.js, shoulder.js) are now one closed surface over it, and this piece showed only
// where it came out through them: a smooth patch behind the armpit, a ball on the shoulder of a
// raised arm, and a patch on the back in a throw that hid part of the number. It is not drawn.
// The piece stays in the rig, because the head and the arms are fitted beside it.
function notDrawn(geometry) {
  if (geometry.index?.count) geometry.setIndex([])
}

// Hair below a cap is one short mass that ends in a soft line at the nape. The base model also
// has loose strands, which were patches with hard edges round the ear, and its hair went 6 cm
// down the neck to a point (MOTION-REFERENCES.md, "Trunk, neck, hair, cap and sleeves").
const NAPE = 1.58
const tidy = new WeakSet()
function shortHair(geometry) {
  if (tidy.has(geometry)) return
  tidy.add(geometry)
  const { index, attributes: { position } } = geometry
  // The pieces of the mesh: corners at the same place are one corner.
  const first = new Map(), group = []
  for (let i = 0; i < position.count; i++) {
    const key = [position.getX(i), position.getY(i), position.getZ(i)].map((v) => v.toFixed(4)).join()
    if (!first.has(key)) first.set(key, i)
    group.push(first.get(key))
  }
  const root = (i) => {
    while (group[i] !== i) i = group[i] = group[group[i]]
    return i
  }
  for (let i = 0; i < index.count; i += 3) {
    const a = root(index.getX(i))
    group[root(index.getX(i + 1))] = a
    group[root(index.getX(i + 2))] = a
  }
  const size = new Map()
  for (let i = 0; i < position.count; i++) size.set(root(i), (size.get(root(i)) ?? 0) + 1)
  const mass = [...size].sort((a, b) => b[1] - a[1])[0][0]
  const kept = []
  for (let i = 0; i < index.count; i += 3) {
    const face = [0, 1, 2].map((k) => index.getX(i + k))
    // Round the ear the hair is short: it is the colour of the skin there (`scalp`), not this
    // mass, whose edge was torn.
    const ear = face.some((k) => position.getZ(k) > -0.014 && position.getY(k) < 1.672)
    if (root(face[0]) === mass && !ear) kept.push(...face)
  }
  geometry.setIndex(kept)
  // Below the line of the nape the hair goes into the head.
  for (let i = 0; i < position.count; i++) {
    const y = position.getY(i)
    if (y >= NAPE) continue
    const in_ = 1 - 0.3 * ease(NAPE - y, 0, 0.02)
    position.setXYZ(i, position.getX(i) * in_, NAPE - 0.2 * (NAPE - y), 0.05 + (position.getZ(i) - 0.05) * in_)
  }
  geometry.computeVertexNormals()
}

// Where short hair grows on the skin of the head, 0 to 1: above the nape, over the ear and
// in front of it. Round the ears the hair of a cut is a few millimetres long, and the skin
// there has the colour of the hair.
function scalp(x, y, z) {
  // Behind the ear the line of the hair is the nape. Over the ear (z 0.02 to 0.06, top at
  // 1.644) it is 1 cm above the ear, in front of the ear it goes down to the middle of the
  // ear, and at the temple it goes up to the forehead.
  const back = ease(y, NAPE - 0.022, NAPE + 0.002)
  const over = ease(y, 1.648, 1.662)
  const burn = ease(y, 1.61, 1.635)
  const brow = ease(y, 1.7, 1.712)
  if (z < 0.022) return lerp(back, over, ease(z, 0.004, 0.02))
  if (z < 0.07) return lerp(over, burn, ease(z, 0.056, 0.064))
  return lerp(burn, brow, ease(z, 0.072, 0.084))
}

// The skin's material, with the colour of short hair where hair grows.
function skinWithHair(material, hair) {
  material.onBeforeCompile = (shader) => {
    shader.uniforms.stubble = { value: hair }
    shader.vertexShader = shader.vertexShader
      .replace('#include <common>', '#include <common>\nattribute float scalp;\nvarying float vScalp;')
      .replace('#include <begin_vertex>', '#include <begin_vertex>\nvScalp = scalp;')
    shader.fragmentShader = shader.fragmentShader
      .replace('#include <common>', '#include <common>\nuniform vec3 stubble;\nvarying float vScalp;')
      .replace('#include <color_fragment>', '#include <color_fragment>\ndiffuseColor.rgb = mix(diffuseColor.rgb, stubble, 0.88 * vScalp);')
  }
  material.customProgramCacheKey = () => 'scalp'
  return material
}

// A batting glove is white leather in the palm and on the fingers, with the
// club's colour across the back of the hand and a strap at the wrist. The seam
// follows the shape of the hand at rest: `u` of the mesh goes from the leather
// (0) over the seam (0.5) to the back of the hand (1), and a narrow texture
// makes one clean edge of it, also between two corners of the mesh.
const gloves = new WeakSet()
function battingGlove({ geometry, skeleton, name }) {
  if (gloves.has(geometry)) return
  gloves.add(geometry)
  const side = name.startsWith('Hand_l') ? '_l' : '_r'
  const rest = (joint) => {
    const i = skeleton.bones.findIndex((bone) => bone.name === joint + side)
    return new Vector3().setFromMatrixPosition(skeleton.boneInverses[i]).negate()
  }
  const wrist = rest('hand')
  const along = rest('middle_01').sub(wrist)
  const length = along.length()
  along.normalize()
  const outward = along.clone().cross(rest('index_01').sub(rest('pinky_01'))).normalize()
    .multiplyScalar(side === '_l' ? -1 : 1)
  const { position, normal } = geometry.attributes
  const seam = new Float32Array(position.count * 2)
  const v = new Vector3()
  for (let i = 0; i < position.count; i++) {
    const u = v.fromBufferAttribute(position, i).sub(wrist).dot(along) / length
    const back = v.fromBufferAttribute(normal, i).dot(outward)
    seam[2 * i] = clamp(0.5 + Math.min(back - 0.28, 1.5 * (0.93 - u)), 0, 1)
  }
  geometry.setAttribute('uv1', new Float32BufferAttribute(seam, 2))
}

const leather = new Color('#f2eee2')
const seams = new Map()
function gloveColors(color) {
  if (!seams.has(color)) {
    const width = 128
    const data = new Uint8Array(width * 4)
    for (let i = 0; i < width; i++) {
      const { r, g, b } = (i < width / 2 ? leather : new Color(color)).clone().convertLinearToSRGB()
      data.set([r, g, b, 1].map((c) => Math.round(255 * c)), 4 * i)
    }
    const map = new DataTexture(data, width, 1)
    map.colorSpace = SRGBColorSpace
    map.magFilter = map.minFilter = LinearFilter
    map.channel = 1
    map.needsUpdate = true
    seams.set(color, map)
  }
  return seams.get(color)
}

// The neutral body from 710684d9 (model 2). The GLB still contains those
// triangles and weights, split at different seams. Shirt and Leggings are
// the torso and legs. Copy them before fitting the umpires changes the
// shared geometry. One skin per player at every camera distance.
export function baseBody(scene) {
  const parts = ['Face', 'Eyes', 'Shirt', 'Leggings', 'Arm_l', 'Arm_r', 'Hand_l', 'Hand_r']
  const pieces = parts.map(name => {
    const source = scene.getObjectByName(name).geometry
    const piece = new BufferGeometry()
    for (const key of ['position', 'normal', 'skinIndex', 'skinWeight'])
      piece.setAttribute(key, source.getAttribute(key))
    return piece.setIndex(source.index)
  })
  // Hide the hand inside the mitt, as on the uniformed player.
  const both = mergeGeometries(pieces)
  const left = mergeGeometries(pieces.filter((_, i) => parts[i] !== 'Hand_l'))
  const right = mergeGeometries(pieces.filter((_, i) => parts[i] !== 'Hand_r'))
  return gloveArm => gloveArm === 0 ? left : gloveArm === 1 ? right : both
}

export function dressAthlete(parent, asset, style, kit, hitter, gloveArm, far) {
  // All primitives bind to a single named hierarchy. Clone that hierarchy
  // once per actor, then keep only the meshes for this camera distance.
  const model = new Group()
  parent.add(model)
  const root = asset.scene.getObjectByName('Root').clone()
  model.add(root)
  const bind = asset.scene.getObjectByName('Field').skeleton
  const joints = new Map()
  root.traverse((bone) => joints.set(bone.name, bone))
  const bones = bind.bones.map((b) => joints.get(b.name))
  const inverses = [...bind.boneInverses]
  if (!far && !style.baseBody) {
    // The near body has a second neck bone, for the part of the neck that is in the collar.
    const neck = bind.bones.findIndex((b) => b.name === 'neck_01')
    const base = new Bone()
    base.name = NECK_BASE
    bones[neck].parent.add(base)
    bones.push(base)
    inverses.push(bind.boneInverses[neck])
  }
  const skeleton = new Skeleton(bones, inverses)
  if (style.baseBody) {
    // Apply one fixed uniform player scale once here so every bone keeps unit local scale (1,1,1)
    // and mirroring stays isolated on rig.scale.x.
    model.scale.setScalar(style.stature || 1)
    const props = style.bodyProps ?? bodyProportions(style, {})
    const { geometry } = buildIndividualBody(asset.baseBody(gloveArm), bind, skeleton, props)
    const clay = new MeshStandardMaterial({ color: '#afc1d2', roughness: 0.9 })
    const mesh = new SkinnedMesh(geometry, clay)
    mesh.name = 'base-body'
    mesh.bind(skeleton, asset.scene.getObjectByName('Face').bindMatrix)
    mesh.frustumCulled = false
    mesh.castShadow = mesh.receiveShadow = true
    model.add(mesh)
    return { skeleton }
  }
  const pieces = {}
  for (const original of asset.scene.children) {
    if (!original.isSkinnedMesh || (original.name === 'Field') !== !!far) continue
    const mesh = original.clone()
    mesh.skeleton = skeleton
    mesh.frustumCulled = false
    mesh.castShadow = true
    pieces[mesh.name] = mesh
    model.add(mesh)
  }
  if (far) {
    fieldKit(pieces.Field, style, kit, hitter, gloveArm, parent.scale.x)
    return { skeleton }
  }
  const [tone, ...usual] = faces[style.face]
  const [square, lean, full, bridge] = usual.map((value, i) => {
    const own = value + VARY[i] * (style.features?.[i] ?? 0)
    return Math.max(RANGE[i][0], Math.min(RANGE[i][1], own))
  })
  const { maps } = asset
  const surface = (color, map, options) =>
    new MeshStandardMaterial({ color, map: map ?? null, roughness: 0.81, ...options })
  const tint = new Color(style.skin)
  const base = new Color(tone)
  const dye = new Color(tint.r / base.r, tint.g / base.g, tint.b / base.b)
  const skin = surface(dye, maps['skin' + style.face], { roughness: 0.74 })
  // The short hair map has very dark strands. Scale its midpoint to the
  // chosen hair colour and use a lighter mask for the finer brow hairs.
  const hair = new Color(style.hair)
  const plain = surface(tint)
  const undershirt = surface(undershirtColor(kit, style.pitcher), null, { vertexColors: true })
  const bare = surface(dye, maps['skin' + style.face], { roughness: 0.74, vertexColors: true })
  const batting = hitter ? surface('#ffffff', gloveColors(kit.gear ?? kit.primary)) : null
  for (const mesh of [pieces.Face, pieces.FaceLow, pieces.Eyes]) faceLight(mesh.geometry)
  notDrawn(pieces.Shirt.geometry)
  // The same for its legs: the trousers, the socks and the shoes are a closed surface over
  // them. They came out through the trousers as smooth pale patches in the fold of the hip
  // when a man bent or lifted his knee.
  notDrawn(pieces.Leggings.geometry)
  shortHair(pieces.Hair.geometry)
  neckSlope(pieces.Face.geometry)
  neckBase(pieces.Face.geometry, bind.bones.findIndex((b) => b.name === 'neck_01'), bind.bones.length,
    ['spine_03', 'clavicle_l', 'clavicle_r', 'upperarm_l', 'upperarm_r'].map((name) => bind.bones.findIndex((b) => b.name === name)))
  const materials = {
    Face: skinWithHair(surface(dye, maps['skin' + style.face], { roughness: 0.71, vertexColors: true }), hair.clone().multiplyScalar(0.8)),
    FaceLow: surface(tint, null, { vertexColors: true }),
    Hair: surface(hair.clone().multiplyScalar(40), maps.hair, {
      alphaTest: 0.45,
      side: DoubleSide,
    }),
    Eyes: surface(0xffffff, maps.eyes, { roughness: 0.24, vertexColors: true }),
    Brows: surface(hair, maps.brows, { alphaTest: 0.31, side: DoubleSide }),
    // Not drawn (`notDrawn`).
    Shirt: surface(kit.sleeve ?? kit.primary),
    Leggings: surface(kit.pants),
  }
  for (const [i, side] of ['l', 'r'].entries()) {
    for (const name of ['Arm_', 'Hand_']) fullForearm(pieces[name + side])
    fullForearm(pieces['Hand_' + side + 'Low'])
    tuckedArm(pieces['Arm_' + side])
    sleeveLight(pieces['Arm_' + side].geometry)
    materials['Arm_' + side] = style.sleeves & (1 << i) ? undershirt : bare
    materials['Hand_' + side] = hitter ? batting : skin
    materials['Hand_' + side + 'Low'] = hitter ? batting : plain
  }
  if (hitter)
    for (const side of ['l', 'r'])
      for (const name of ['Hand_' + side, 'Hand_' + side + 'Low'])
        battingGlove(pieces[name])
  for (const part of Object.values(pieces)) {
    part.material = materials[part.name]
    part.castShadow = !['Hair', 'Eyes', 'Brows'].includes(part.name)
    part.receiveShadow = part.castShadow && part.name !== 'Face'
  }
  const { morphTargetDictionary: keys, morphTargetInfluences: blend } = pieces.Face
  blend[keys.Square] = square
  blend[keys.Lean] = lean
  blend[keys.Full] = full
  blend[keys.Bridge] = bridge
  blend[keys.Trim] = style.beard === 'beard' ? 1 : style.beard === 'goatee' ? 0.24 : 0
  function detail(t, density, showFingers = false) {
    const close = density >= 128
    pieces.Face.visible = pieces.Eyes.visible = pieces.Brows.visible = close
    pieces.FaceLow.visible = !close
    for (const [i, key] of ['Hand_l', 'Hand_r'].entries()) {
      const detailed = (density >= 190 || showFingers) && gloveArm !== i
      pieces[key].visible = detailed
      pieces[key + 'Low'].visible = !detailed && gloveArm !== i
    }
    const phase = (t + 1.45 + (style.number % 9) / 18) / 3.83
    blend[keys.Blink] = Math.max(0, 1 - Math.abs(phase - Math.round(phase)) * 59)
  }
  return { skeleton, detail }
}
