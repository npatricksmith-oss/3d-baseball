# Player model and texture credits

The fictional players share one adapted MakeHuman character. The source data below is **CC0 1.0**. Credit goes to the MakeHuman Team and MakeHuman Community, including the MPFB contributors. The source mesh and material headers name Data Collection AB, Joel Palmius and Jonas Hauquier as copyright holders at release to CC0 in September 2020.

- [MakeHuman licensing](https://static.makehumancommunity.org/about/license.html), [core asset policy](https://static.makehumancommunity.org/mpfb/faq/build_other_chargen.html), [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
- [MakeHuman system assets](https://static.makehumancommunity.org/assets/assetpacks/makehuman_system_assets.html) and the [CC0 asset pack](https://files.makehumancommunity.org/asset_packs/makehuman_system_assets/makehuman_system_assets_cc0.zip). The individual accessory and material files carry the CC0 release. No third-party community uploads are included.

| Viewer file in `public/models/` | Source and changes | Author | License |
| --- | --- | --- | --- |
| `athlete.glb` body | [hm08 base](https://github.com/makehumancommunity/mpfb2/blob/232321450cb8f1090efb30dd70465c6749dc94d6/src/mpfb/data/3dobjs/base.obj), [shape targets](https://github.com/makehumancommunity/mpfb2/tree/232321450cb8f1090efb30dd70465c6749dc94d6/src/mpfb/data/targets). Blended adult male, athletic build, proportion, facial and blink shapes, with a viewer-specific beard contour. Split at the uniform and glove boundaries, repacked UVs, triangulated and converted to metres. | MakeHuman Community | CC0 |
| `athlete.glb` skeleton | [Game engine rig](https://github.com/makehumancommunity/mpfb2/blob/232321450cb8f1090efb30dd70465c6749dc94d6/src/mpfb/data/rigs/standard/rig.game_engine.json) and [skin weights](https://github.com/makehumancommunity/mpfb2/blob/232321450cb8f1090efb30dd70465c6749dc94d6/src/mpfb/data/rigs/standard/weights.game_engine.json). Evaluated 53 joints on the shaped body. Kept up to four weights per vertex and normalized them to bytes. | MakeHuman Community | CC0 |
| `athlete.glb` accessories, `eyes.webp`, `brows.webp`, `hair.webp` | [System pack](https://static.makehumancommunity.org/assets/assetpacks/makehuman_system_assets.html) entries `eyes/low-poly`, `eyes/materials/brown`, `eyebrows/eyebrow001` and `hair/short04`. Fitted to the head and resized maps to 256 or 384 pixels. Converted the eyebrow strands to a tintable mask. | MakeHuman Team | CC0 |
| `skin0.webp` through `skin8.webp` | [System pack](https://static.makehumancommunity.org/assets/assetpacks/makehuman_system_assets.html) diffuse maps in `skins/`, listed below. Packed the head, neck, arms and hands into 1024×1024 WebP maps. Added original facial hair, eye black and shading for the brim, sockets, jaw and collar. Number 8 is number 4 without the moustache. | MakeHuman Team | CC0 |

| Skin numbers | Original material |
| --- | --- |
| 0 | `middleage_african_male` |
| 1, 4, 8 | `young_asian_male` |
| 2, 5 | `young_african_male` |
| 3 | `young_caucasian_male` |
| 6, 7 | `middleage_caucasian_male` |

The GLB contains geometry, skinning, face shapes and lower-detail geometry derived from the same model. The Field mesh uses 1,726 triangles, a fitted cap and a uniform panel index for wide shots. The viewer loads the WebP maps separately so the roster shares textures. Uniforms, equipment, team marks, poses and camera work are original to this viewer. The gameplay references supplied no assets, textures or animation data. Walking, jogging and throwing use angles averaged from motion capture (see below).

The catcher replaces the Field cap with a helmet. Both camera distances use the same protective gear outlines. The chest pads bend with the jersey, the shin guards run from ankle to knee, and only the mask comes off on a playable pop-up. The wide view skips small details such as vents and rivets. To compare, switch between Broadcast and Fielder → Catcher during a foul chase.

`surfaces.js` generates the original knit in memory. Both clubs share three 256 × 256 tiles for colour, surface normals and combined occlusion and roughness. The viewer drives the skeleton from replay events and movement curves, some of them averaged from motion capture (below). It downloads no additional textures or motion clips for these effects.

The score box is lettered in **Barlow Condensed** Bold (`fonts/barlow-condensed-700.woff2`), Copyright 2017 The Barlow Project Authors, under the SIL Open Font License 1.1 (`fonts/OFL.txt`). It is the Latin file from the `@fontsource/barlow-condensed` 5.3.1 package, unchanged.

The walk, the jog and the throwing arm (`stride.js`, `throw-arm.js`) use joint angles that we measured and averaged from the **CMU Graphics Lab Motion Capture Database**. No capture file is in this repository. The data used in this project was obtained from [mocap.cs.cmu.edu](http://mocap.cs.cmu.edu). The database was created with funding from NSF EIA-0196217. The data may be used in commercial projects ([CGPress](https://cgpress.org/archives/carnegie-mellon-university-motion-capture-database.html)).
