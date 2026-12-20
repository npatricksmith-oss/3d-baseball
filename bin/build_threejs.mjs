// Let the launcher create and track every file. Vite neither empties a
// directory nor copies any files from the checkout's public/ folder.
import { constants, readFile } from 'node:fs/promises'
import { createRequire } from 'node:module'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const require = createRequire(resolve('package.json'))
const { build } = await import(pathToFileURL(require.resolve('vite')))
const { output } = await build({
  root: process.argv[2],
  configFile: false,
  publicDir: false,
  // An older launcher can build this viewer before it knows POST /league.
  define: { 'import.meta.env.THREEJS_LAUNCHER': 'true' },
  logLevel: 'error',
  resolve: {
    alias: [
      { find: /^three$/, replacement: resolve('node_modules/three/build/three.module.js') },
      { find: 'three/addons', replacement: resolve('node_modules/three/examples/jsm') },
    ],
  },
  build: { write: false, assetsDir: '' },
})
for (const asset of output) {
  const content = asset.type === 'chunk' ? asset.code : asset.source
  console.log(JSON.stringify([asset.fileName, Buffer.from(content).toString('base64')]))
}

// GLTFLoader and TextureLoader fetch these at runtime. Send only the roster
// assets to the private session, leaving public/replay.json out of the build.
const textures = ['eyes', 'brows', 'hair', ...Array.from({ length: 8 }, (_, i) => 'skin' + i)]
for (const file of ['athlete.glb', ...textures.map((name) => name + '.webp')]) {
  const name = 'models/' + file
  const bytes = await readFile(resolve(process.argv[2], 'public', name), {
    flag: constants.O_RDONLY | constants.O_NOFOLLOW,
  })
  console.log(JSON.stringify([name, bytes.toString('base64')]))
}
