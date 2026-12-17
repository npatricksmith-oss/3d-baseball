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

// One download for the whole roster. The UV maps live beside the GLB so
// players share the same skin, eye and hair textures across both teams.
export async function loadAthlete() {
  const loader = new TextureLoader()
  const names = ['skin0', 'skin1', 'skin2', 'skin3', 'skin4', 'eyes', 'brows', 'hair']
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

// Texture, jaw, cheek planes and nose/lips. A player's skin tint is
// independent of the facial blend. These are fictional roster slots.
const faces = [
  [4, 0.65, 0, 0.7],
  [2, 0, 0.8, 0.22],
  [1, 0.33, 0.28, 0.93],
  [0, 0.95, 0, -0.19],
  [2, 0.06, 0.25, 0.62],
  [1, 0, 1, 0.2],
  [3, 0.09, 0.39, 0.07],
  [3, 0.46, 0, 0.3],
]
const swatches = ['#dca283', '#563624', '#c99980', '#cd997c', '#603722']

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
  const [tone, square, lean, full] = faces[style.face]
  const { maps } = asset
  const surface = (color, map, options) =>
    new MeshStandardMaterial({ color, map: map ?? null, roughness: 0.81, ...options })
  const tint = new Color(style.skin)
  const base = new Color(swatches[tone])
  const dye = new Color(tint.r / base.r, tint.g / base.g, tint.b / base.b)
  const skin = surface(dye, maps['skin' + tone], { roughness: 0.66 })
  const plain = surface(tint)
  const undershirt = surface(kit.dark)
  const batting = surface('#f2eee2')
  const materials = {
    Face: skin,
    FaceLow: plain,
    Hair: surface(0xffffff, maps.hair, { alphaTest: 0.45, side: DoubleSide }),
    Eyes: surface(0xffffff, maps.eyes, { roughness: 0.24 }),
    Brows: surface(0xffffff, maps.brows, { alphaTest: 0.23, side: DoubleSide }),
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
  function detail(t, density) {
    const close = density >= 190
    pieces.Face.visible = pieces.Eyes.visible = pieces.Brows.visible = pieces.Hair.visible = close
    pieces.FaceLow.visible = !close
    for (const [i, key] of ['Hand_l', 'Hand_r'].entries()) {
      pieces[key].visible = close && gloveArm !== i
      pieces[key + 'Low'].visible = !close && gloveArm !== i
    }
    const phase = (t + 1.45 + (style.number % 9) / 18) / 3.83
    blend[keys.Blink] = Math.max(0, 1 - Math.abs(phase - Math.round(phase)) * 59)
  }
  return { skeleton, detail }
}
