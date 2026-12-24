# BASE 05 beside the browser's pitcher (#225)

Compared on 2026-12-24, on main `218d618`. Both models were drawn by the real Three.js viewer, in the same game, at the same moments, on the same joints and in the same mitt. The game is not changed.

## Result

**Keep the model the game has now.** BASE 05 may be used and it works in the browser. Its shoulder and sleeve look better. Its grip, its face and its size are worse, and from the Broadcast camera the two look almost the same.

| Question in #225 | Answer |
| --- | --- |
| May we distribute it? | Yes for the body and the uniform. One gap for its mitt, which the browser does not need. |
| Does its skeleton work in glTF? | Yes. All 34 joints convert. |
| Ball grip | Worse. The index finger stands about 11 mm or more off the ball. |
| Seams | Better at the shoulder and the sleeve. No holes at full arm length. |
| Distant view | Almost the same. |
| Pause on the first pitch | None found. The model loads before the first picture. Not timed on a real graphics card. |

## Permission

- **Body.** It is the MakeHuman base mesh. Its 13,378 faces are the same, one for one, as the faces of the `body` group in MakeHuman's [`base.obj`](https://github.com/makehumancommunity/mpfb2/blob/232321450cb8f1090efb30dd70465c6749dc94d6/src/mpfb/data/3dobjs/base.obj). That file says it was released as CC0 in September 2020. MakeHuman also says that [all core assets, the base mesh and targets included, are CC0](https://static.makehumancommunity.org/mpfb/faq/build_other_chargen.html). CC0 allows changes and distribution without conditions ([licence page](https://static.makehumancommunity.org/about/license.html)).
- **Uniform and cap.** Made by code in this repository (`art/pitcher/uniform11.py`). It loads no outside model or picture. The letters use DejaVu fonts, whose licence is in `art/pitcher/DejaVu-license.txt`.
- **Skeleton weights and motion.** Made by code in this repository (`prepare.py`, `sample.h`).
- **Mitt.** `mitt.npz` was taken from a Blender scene that is not in the repository. `extract_mitt.py` calls it the project's own glove, but no file states who made it. The browser has its own mitt, so the conversion leaves this one out. State its origin before anyone ships it.

This is a check of the records, not legal advice. The repository is public, so these files are already distributed.

## Conversion

`art/pitcher/browser/gltf.py` writes binary glTF with the same four levels of detail as Unreal.

| Level | Triangles | File |
| --- | ---: | ---: |
| Full | 801,738 | 26.4 MB |
| 25% | 200,377 | 6.8 MB |
| 8% | 63,846 | 2.2 MB |
| 2% | 16,028 | 0.6 MB |
| The game's pitcher as drawn, with clothes and mitt | 46,422 | 0.9 MB, and clothes made in code |

- 3,000 points of the skin at release are at most 1.0 mm from the source. The difference comes from weights stored as bytes.
- The browser poses BASE 05 with a copy of the Unreal client's own code. Over 492 poses, right- and left-handed, the copy and the original differ by less than 0.001 mm (`check.mjs`).

## What the pictures and measurements show

**Grip.** The gap is from the nearest skin of each finger to the ball, 0.1 s before release.

| | Thumb | Index | Middle | Ring |
| --- | ---: | ---: | ---: | ---: |
| The game's model | 0.7 mm | 0.5 mm | 1.1 mm | 0.8 mm |
| BASE 05 on a 188 cm man, the size it was made for | 0.3 mm | 10.8 mm | 0.2 mm | 12.1 mm |
| BASE 05 on this pitcher, 10% bigger | 4.0 mm | 15.5 mm | 3.8 mm | 16.9 mm |

BASE 05 bends its four fingers as one. The index finger cannot lie beside the middle finger on the seams. The game's model has three joints in every finger. For a pitcher of another size BASE 05 also needs a new grip, because the hand grows and the ball does not.

**Mitt.** BASE 05's glove hand comes through the back of the mitt. Its hand is part of one mesh, so the viewer cannot hide it as it hides its own.

**Seams.** BASE 05's shirt is one piece. The shoulder, the sleeve and the collar stay smooth when the arm is back, at release and in the finish. Its arm is stretched up to 12% at release and I saw no torn cloth. The pictures also show two faults in the game's model from very close: the front of the shirt pokes out below the belt at release, and the shirt colour bleeds into the dark undershirt at the neck.

**Face.** BASE 05 has fixed eyes, one skin colour and no brows, hair or beard. The game draws a different face for each player and makes him blink.

**Uniform.** BASE 05 wears one club's shirt, with LARKS and 27 built into the mesh. Every club and number would need work.

**Distance.** From the Broadcast camera a man is about 336 drawn pixels for each metre. The pictures use the 25% level there (200,377 triangles). Unreal uses the 8% level for its own TV view, and that is still more triangles than the game's pitcher. I saw no gain over the game's model at that size.

**First pitch.** The viewer draws the pitcher in its first picture, so his model is ready before the first windup. In 24 drawings of the first pitch the slowest was the first one, for both models. This machine has no graphics card (0.4 to 0.9 s for each drawing), so these times say nothing about speed on a laptop.

## Not checked

- A left-handed pitcher in the browser. The code for his pose agrees with the client.
- Frame rate on a real graphics card.
- Batters, runners and fielders as BASE 05.

## Try it

See [the pitcher's README](../../art/pitcher/README.md#in-the-browser-for-comparison).
