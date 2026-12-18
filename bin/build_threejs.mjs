// Let the launcher create and track every file. Vite neither empties a
// directory nor copies any files from the checkout's public/ folder.
import { createRequire } from 'node:module'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const require = createRequire(resolve('package.json'))
const { build } = await import(pathToFileURL(require.resolve('vite')))
const { output } = await build({
  root: process.argv[2],
  configFile: false,
  publicDir: false,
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
