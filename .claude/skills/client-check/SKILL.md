---
name: client-check
description: Building the Unreal client and checking how the game looks without opening it - headless screenshots of a game, the fixed picture sets (park, figures, motions, slides, dives, crew), the frame-by-frame strip of the pitcher's delivery, and opening or checking saved plays. Load before building the client or judging any change to how the game looks or moves.
---

# Building and checking the client

The engine is at `~/UnrealEngine/5.8.4` (AGENTS.md, "Toolchain"). Run everything from the checkout or worktree that holds the change.

## Build

```bash
~/UnrealEngine/5.8.4/Engine/Build/BatchFiles/Linux/Build.sh BaseballClientEditor Linux Development -project=<abs path>/client/BaseballClient.uproject
```

About 6 s incremental, about 1 min from scratch; add `-MaxParallelActions=4` on a full build (14 GiB of RAM).

## Pictures of a game

```bash
client/run.sh 7 -RenderOffscreen -BbShots=6
```

Then read the PNGs the run leaves in `client/Saved/Shots`.

## Fixed picture sets, without a game

`-BbParkShots`, `-BbFigureShots`, `-BbMotionShots`, `-BbSlideShots=<n>`, `-BbDiveShots=<n>`, `-BbDiveBackShots=<n>`, `-BbCrewShots`. What each one shows is in docs/park-visuals.md §4 and docs/player-visuals.md §6–§12.

## A motion, frame by frame

Look at a motion every 10 ms from several sides before reporting its numbers.

```bash
client/run.sh 7 -RenderOffscreen -BbPitchStrip -BbPitchStripStep=10 -BbStagingLog
```

About 40 s. It leaves `pitchstrip_<side|front|back|top>_*.png` and `BB_PITCHPOSE` lines in the log. In the side view from third base the plate is on the right, as in the owner's third-base-side videos.

- Tile the frames with `magick montage`; crop each first with `magick ... -crop` (montage has no `-undercolor`).
- For a video, this machine's ffmpeg has no libx264: use `-c:v libopenh264`.

## Saved plays

- Open one: `client/run.sh -BbSavedPlay="<path to .toml>"` (quote the path; it may have spaces).
- Headless check, which saves and reopens plays through the viewer's own loader and exits 1 on any failure: `client/run.sh 7 -RenderOffscreen -BbSavedPlayCheck`.
- `-BbSavedPlayCheckFile="<toml>"` only tries to open one file (exit 1 if the viewer would refuse it or no file is given).
