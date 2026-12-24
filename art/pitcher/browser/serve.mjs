// The browser viewer with BASE 05 on the mound, for the comparison only.
//   node art/pitcher/browser/serve.mjs      then open the address it prints
// Needs `npm ci` and `npm run export` in threejs/, and gltf.py's output in out/pitcher/browser.
import { createReadStream, existsSync, readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { dirname, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const repo = resolve(here, '../../..')
const viewer = resolve(repo, 'threejs')
const models = resolve(repo, 'out/pitcher/browser')
const require = createRequire(resolve(viewer, 'package.json'))

export async function serve(port = 0) {
  if (!existsSync(resolve(models, 'base05-100.glb'))) throw new Error('Run gltf.py first (see README.md).')
  const { createServer } = await import(pathToFileURL(require.resolve('vite')))
  const server = await createServer({
    root: viewer,
    configFile: false,
    logLevel: 'error',
    cacheDir: resolve(repo, 'out/pitcher/browser/.vite'),
    server: { host: '127.0.0.1', port, hmr: false, fs: { allow: [repo] } },
    resolve: {
      alias: [
        { find: /^three$/, replacement: resolve(viewer, 'node_modules/three/build/three.module.js') },
        { find: 'three/addons', replacement: resolve(viewer, 'node_modules/three/examples/jsm') },
      ],
    },
    plugins: [
      {
        name: 'base05',
        enforce: 'pre',
        resolveId(id, from) {
          if (from?.split('?')[0] === resolve(viewer, 'scene.js') && (id === './rig.js' || id === './camera.js'))
            return resolve(here, id)
        },
        configureServer({ middlewares }) {
          middlewares.use('/base05', (request, response, next) => {
            const name = request.url.split('?')[0].slice(1)
            if (name === 'guides.json') {
              const { guides } = JSON.parse(readFileSync(resolve(repo, 'art/player-master-05/player.json')))
              return response.end(JSON.stringify({ guides }))
            }
            if (!/^base05-\d+\.glb$/.test(name)) return next()
            createReadStream(resolve(models, name)).pipe(response)
          })
        },
      },
    ],
  })
  await server.listen()
  return { server, url: server.resolvedUrls.local[0] }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { url } = await serve(5199)
  console.log(`${url}\nBASE 05 pitches. In the browser's console, base05.on = false shows the viewer's own pitcher.`)
}
