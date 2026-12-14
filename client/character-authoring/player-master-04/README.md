# 3D Baseball | Player Master 04 — Proportions

Build the game’s editable player-proportions master using the steps below. This is a source asset for character authoring; the live game still uses its existing procedural Unreal figures and poses.

Open Player-Master-04.blend in Blender 4.3+. Select **PLAYER | Body controls** in the Outliner and open **Object Properties → Custom Properties**. The body is still in its neutral A-pose. Use **Save As** to keep the master intact.

| Control | Default | Tested slider range | What changes |
| --- | ---: | ---: | --- |
| Height cm | 188 | 177–197 | Adds height through the legs and trunk rather than scaling the whole object |
| Leg balance cm | 0 | −5 to +5 | Moves the hip height by this amount at fixed stature: longer legs mean a shorter trunk, and vice versa |
| Upper arm length cm | 0 | −3 to +3 | Changes shoulder-to-elbow length, carrying the rest of the arm with it |
| Forearm length cm | 0 | −3 to +3 | Changes elbow-to-wrist length without scaling the hand |
| Trunk fullness | 0 | −1 to +1 | Independently narrows or fills out the waist and abdomen |
| Muscularity | 0.52 | 0–1 | Independent soft-tissue shape weight |
| Adiposity | 0.32 | 0–1 | Independent soft-tissue shape weight, not measured body-fat percentage |

The height control leaves the head and foot dimensions out of the stature change. The visible front lineup uses a fixed camera scale. The build extremes are illustrative, not labels or claims of measured MLB percentiles. Dimensions are anchored to the original anthropometry-referenced adult master; the slider bounds are authoring choices, not a joint population model. This is an editable geometry asset, not a generated roster.

## Why the skeleton comes later

Use the shape controls now to set each player's rest dimensions. The neutral mesh, existing UVs, vertex order, and 105 proportional landmark guides are kept. The guides move with the shapes, making them candidate inputs for fitting a future skeleton to each body. A pose rig is better evaluated once the rest geometry is settled; bone scaling alone would not independently represent soft tissue. No armature, weights, posing, apparel fitting, or Unreal import was added. Static geometry checks don't prove pitching deformation.

## Reproduce

Install Blender 4.3+ and NumPy for the host Python (tested with Blender 4.3.2 and NumPy 2.3.5). From the repository root:

```sh
python3 client/character-authoring/player-master-04/rebuild.py out/player-master-04
```

The command fetches the pinned CC0 MakeHuman base and targets, verifies their SHA-256 hashes, builds the Blender master, and runs both validation suites before copying the asset to the output directory. For an offline rebuild, pass `--inputs` with the `source/authoring` folder from the delivered package. No generated geometry or Blender binary is tracked in Git.

For front/profile renders after the build:

```sh
blender -b out/player-master-04/Player-Master-04.blend --python-exit-code 1 \
  -P client/character-authoring/player-master-04/lineup.py -- out/player-master-04/plates
```

The viewport-density check includes 44 settings: six examples, 32 sampled extreme combinations, and six single-control endpoint checks. It checks the connected oriented quad cage, guide placement, floor, exact height, symmetry, mesh overlaps, and independent joint-span changes at fixed height. The render-density check repeats the six examples.

## Source and license

The upstream geometry and morph inputs are the MakeHuman HM08 base and four macro targets. Each original file header identifies it as CC0. The pinned revision, names, and content hashes are listed in `rebuild.py`. The neutral asset uses the original mesh topology and UV coordinates, with project-specific shape corrections and joint guides. Gordon et al., *2012 Anthropometric Survey of U.S. Army Personnel* (NATICK/TR-15/007), served as a general sizing reference rather than an MLB roster standard.
