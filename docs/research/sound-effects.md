# Sound effects: what the game needs and where the sounds can come from

**Date:** 2026-12-09. **Status:** research only; no sound is built. **Q123 ruled 2026-12-09 (owner chose the recommendation in §5):** bat, glove, mitt and bounce sounds made in C++ from the physics; crowd and umpire clips kept outside the public repository, loaded if present. The build: [../sound.md](../sound.md).

## 1. What the game has now

- The client has no sound. No source file in `client/Source/` uses audio, and the client module does not load an audio module (`client/Source/BaseballClient/BaseballClient.Build.cs`).
- PLAN §12 sets the target for M8: "bat crack driven by exit speed and sweet-spot offset; crowd reacting to leverage".
- The timeline already has the moments a sound needs. `MarkerKind` in `sim/schemas/timeline.fbs` has `Release`, `PlateCross`, `Contact`, `Bounce`, `WallHit`, `Catch`, `ThrowRelease`, `BaseTouch`, `SlideStart`, `Tag`, `RunScores` and `UmpireCall` (with `margin_s`, how close the play was). The ball and bat tracks give the speeds at contact. So the client can play each sound at the correct time with no sim change.
- Two rules limit how sounds are kept:
  - AGENTS.md: the client is "C++ only, no binary assets". Sound files are binary.
  - The repository is public (GitHub, checked 2026-12-09). A sound library licence that forbids passing the files to others forbids a public repository too.

## 2. Sounds the game needs

| Sound | Plays on | Varies with |
| :-- | :-- | :-- |
| Bat on ball | `Contact` | exit speed, distance from sweet spot (PLAN §12); foul tip; broken bat later |
| Ball into catcher's mitt | `Catch` by the catcher | pitch speed |
| Ball into fielder's glove | `Catch` | ball speed |
| Ball on grass, dirt, wall | `Bounce`, `WallHit` | ball speed, surface |
| Throw, base touch, slide, tag | `ThrowRelease`, `BaseTouch`, `SlideStart`, `Tag` | small sounds, low priority |
| Umpire calls | pitch result, `UmpireCall` | "Strike", "Ball", "Out", "Safe", "Foul", "Fair"; how close the play was |
| Crowd bed and reactions | always; big plays, runs | leverage of the play (PLAN §12) |

## 3. Seed Audio (ByteDance)

- **What it is.** "Seed audio" is ByteDance Seed's audio generation model. Seed Audio 1.5 came out on 2026-11-30. It makes voice, sound effects, ambience and music from a text prompt, reference audio or reference video, up to 6 minutes per request, with time stamps for each sound, and it can split a clip into separate tracks. [Seed Audio 1.5 page](https://seed.bytedance.com/en/seedaudio1_5); [BytePlus tutorial](https://docs.byteplus.com/en/docs/modelark/seed-audio-1-5).
- **Price.** BytePlus ModelArk: text-to-audio $0.15 per minute of output; track separation $0.05 per track. Failed or blocked clips are not billed. [ModelArk pricing](https://docs.byteplus.com/en/docs/modelark/model-pricing). Output is WAV at 44.1 kHz. The `watermark` option adds "an audio rhythm identifier to the end of the audio"; it is off by default.
- **Problem 1: not in the United States.** BytePlus terms: "The BytePlus Model Services are not available in the United States." [Service Specific Terms](https://docs.byteplus.com/en/docs/legal/docs-service-specific-terms). The country list does not include the United States. [Availability](https://docs.byteplus.com/en/docs/ModelArk/availability). The other way in is Dreamina (CapCut). We found no clear US terms for audio made there.
- **Problem 2: every prompt must have speech.** The tutorial says for text-to-audio: "Standalone instrumental music generation is not currently supported. Include the exact dialogue in the prompt; otherwise, the request returns an error." A clean bat crack or glove pop then needs a spoken line and a track separation step. Umpire calls fit the model well, because they are speech.
- **Problem 3: licence for a game.** The Playground terms say "private and non-commercial use". The paid API terms do not say plainly that output can go in a sold game. [Playground terms](https://docs.byteplus.com/en/docs/legal/tos_modelark_playground).
- **Quality.** ByteDance's own tests compare 1.5 with 1.0 and with ElevenLabs on dubbing and track separation. We found no independent test of short sound effects. Not checked by listening.

## 4. Other ways to get the sounds

- **ElevenLabs Sound Effects API.** $0.12 per minute; output MP3 44.1 kHz or WAV 48 kHz; called "royalty-free". [ElevenLabs API pricing](https://elevenlabs.io/pricing/api). Third-party guides say only paid plans give commercial rights (not checked on the official terms). Works in the United States; makes sound effects with no speech.
- **Sonniss GDC bundles (free).** Professional recorded libraries. Licence: commercial use in games, no attribution, but you may not "distribute, publish, sub-license or otherwise supply the sound effects as sound effects to any other person". [Sonniss licence](https://sonniss.com/gdc-bundle-license). So the files must stay out of the public repository.
- **Make the sound in C++ from the physics.** A bat crack, a glove pop and a ball bounce are short impact sounds. A small synthesizer (a few decaying tones plus a noise burst) can take exit speed, sweet-spot distance and ball speed from the timeline. This meets PLAN §12, keeps the "no binary assets" rule, and costs nothing. It needs listening and tuning. Crowd and umpire voices are hard to make this way.

## 5. Recommendation (Q123, chosen by the owner 2026-12-09)

- Bat, glove, mitt and bounce sounds: make them in C++ from the physics.
- Crowd and umpire voices: generated or recorded clips, kept outside the public repository (a private folder or a private asset store), loaded by the client if present, silent if absent.
- Use Seed Audio only if the owner is outside the United States; then use it for the umpire calls. Otherwise use ElevenLabs for voices and crowd (paid plan needed for commercial rights), or Sonniss files for the crowd.
- Nothing was paid for or signed up for.
