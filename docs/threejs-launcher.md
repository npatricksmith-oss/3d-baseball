# 3D Baseball (Three.js) launcher

One click in the laptop's app menu plays a new game and opens it in the browser. It is the Three.js
sibling of the Unreal launcher (`bin/launcher.py`) and uses the same update check.

## Install (once)

From the main copy of the game:

```sh
cd ~/Projects/"3D Baseball" && git pull && bin/install_launcher.sh
```

This adds **3D Baseball (Three.js)** next to **3D Baseball** in Activities. Remove both with
`bin/install_launcher.sh --uninstall`.

## Daily use

1. Open **3D Baseball (Three.js)**. It checks for updates first. It moves a clean `main` copy straight
   forward and otherwise says why it kept your version.
2. Leave the seed blank for a new random game, or type a seed. After the in-game inning mode is merged
   (PR 72) a **Watch** choice appears: the six-play reel, one inning (both halves, top or bottom) or the
   whole game. Before that, only the reel is offered.
3. **Watch a new game** shows plain-words progress (the first run installs the viewer's files and builds
   the simulator, which takes a few minutes), then opens the viewer in the default browser at a
   `127.0.0.1` address. The page is only reachable from this laptop.
4. Close the launcher window, or press **Stop and close**, to stop the local server.

## Saving and reopening

- **Save this game** asks for a short note and stores the seed, date, note, the exported replay file
  (`replay.json`) and the built viewer in `~/3D Baseball Saved Games/<date time> seed <N> - <note>/`.
- **Open a saved game…** lists saves newest first by date and note.
  - **Open exactly as it was saved** serves the saved viewer with the saved replay, so it looks and plays
    as it did even after the game code has changed. A save whose replay file was altered is refused.
  - **Re-simulate with today's code** plays the same seed again with the current simulator and viewer.
    It does not change the save.
- The same seed always exports the same replay (`Determinism` in `bin/test_threejs_launcher.py`).

## From a terminal

```sh
bin/threejs_launcher.py --serve 42 --open            # a seed; blank --serve for a random game
bin/threejs_launcher.py --serve 42 --inning 3 --half top
bin/threejs_launcher.py --serve 42 --whole-game --save "watch the 4th"
bin/threejs_launcher.py --list-saved
bin/threejs_launcher.py --open-saved "<folder name>" [--resimulate]
```

It prints `URL http://127.0.0.1:<port>/` and runs until its input closes or it is stopped.

## Tests

`python3 bin/test_threejs_launcher.py` covers seed and argument handling, the update check, saving and
listing, serving and stopping, and (with Rust installed) that one seed exports identical bytes twice.
Set `BB_SKIP_SLOW=1` to skip the export check.
