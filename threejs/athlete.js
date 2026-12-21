import {
  Color,
  DoubleSide,
  Group,
  Skeleton,
  MeshStandardMaterial,
  SRGBColorSpace,
  TextureLoader,
} from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { fieldKit } from './distance.js'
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
  return { scene, maps: Object.fromEntries(textures) }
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
]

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
  const skeleton = new Skeleton(
    bind.bones.map((b) => joints.get(b.name)),
    bind.boneInverses,
  )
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
    fieldKit(pieces.Field, style, kit, hitter)
    return { skeleton }
  }
  const [tone, square, lean, full, bridge] = faces[style.face]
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
  const undershirt = surface(undershirtColor(kit, style.pitcher))
  const batting = surface('#f2eee2')
  const materials = {
    Face: skin,
    FaceLow: plain,
    Hair: surface(hair.clone().multiplyScalar(40), maps.hair, {
      alphaTest: 0.45,
      side: DoubleSide,
    }),
    Eyes: surface(0xffffff, maps.eyes, { roughness: 0.31 }),
    Brows: surface(hair, maps.brows, { alphaTest: 0.31, side: DoubleSide }),
    Shirt: surface(kit.primary),
    Leggings: surface(kit.pants),
  }
  for (const [i, side] of ['l', 'r'].entries()) {
    materials['Arm_' + side] = style.sleeves & (1 << i) ? undershirt : skin
    materials['Hand_' + side] = hitter ? batting : skin
    materials['Hand_' + side + 'Low'] = hitter ? batting : plain
  }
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
  function detail(t, density) {
    const close = density >= 128
    pieces.Face.visible = pieces.Eyes.visible = pieces.Brows.visible = close
    pieces.FaceLow.visible = !close
    for (const [i, key] of ['Hand_l', 'Hand_r'].entries()) {
      pieces[key].visible = density >= 190 && gloveArm !== i
      pieces[key + 'Low'].visible = density < 190 && gloveArm !== i
    }
    const phase = (t + 1.45 + (style.number % 9) / 18) / 3.83
    blend[keys.Blink] = Math.max(0, 1 - Math.abs(phase - Math.round(phase)) * 59)
  }
  return { skeleton, detail }
}
