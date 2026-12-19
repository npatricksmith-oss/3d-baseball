# 3D Baseball (Three.js) launcher

One click in the laptop's app menu plays a new game and opens it in the browser. It is the Three.js
sibling of the Unreal launcher (`bin/launcher.py`) and uses the same update check.

## Install (once)

From the main copy of the game:

```sh
cd ~/Projects/"3D Baseball" && git pull && bin/install_launcher.sh
```

This adds **3D Baseball (Three.js)** next to **3D Baseball** in Activities. Remove both with
`bin/install_launcher.sh --uninstall`. The installer leaves matching shortcuts in place on
reinstall. If either name belongs to a different shortcut or a symbolic link, it stops and
leaves both alone.

## Daily use

1. Open **3D Baseball (Three.js)**. It checks for updates first. It moves a clean `main` copy straight
   forward and otherwise says why it kept your version.
2. Leave the seed blank for a new random game, or type a seed. Under **Watch**, choose the six-play
   reel, one inning (both halves, top or bottom) or the whole game. Inning and whole-game replays
   include pickoff attempts between pitches. Whole games include extra innings.
   If the game is still tied after the simulator's 99-inning limit, the launcher reports it as unfinished.
3. **Watch a new game** shows plain-words progress (the first simulator build
   can take a few minutes), then opens the viewer in the default browser at a
   `127.0.0.1` address. The page is only reachable from this laptop.
4. Close the launcher window, or press **Stop and close**, to stop the local server.

Each game gets a private replay and viewer. The launcher leaves `threejs/public/replay.json` alone
and reuses a working `threejs/node_modules` if available. Otherwise it installs a separate copy
of the dependencies under the launcher's state folder for reuse. If that copy is damaged,
the launcher installs and checks a fresh copy, then reuses it on later launches. It leaves
the damaged folder alone.

When a new build starts, the launcher checks earlier sessions by process number and start time.
Once the old launcher has exited, it removes only the files recorded for that game and the
empty folders it created. An unexpected file, a missing or changed file, or a symbolic link
leaves the entire session untouched.

## League menu

Open **League** in a new game to pause the replay. Choose a saved league or give a new
league a name and a seed. The first league may take a few minutes to build. Every new
league has 30 clubs and a 162-game schedule. **Back to game** returns to the same
paused play and camera. The replay is separate from the league schedule.

- In **My club**, choose a team and confirm. You can change it later.
- The **Hub** shows the next games and most recent results. **Play day** simulates
  the whole league and saves automatically after confirmation. Keep the launcher
  open while it runs. This can take a couple of minutes.
- **Standings** groups clubs by division. **Schedule** shows the last day and the
  next day. **Lineups** shows the orders against lefties and righties. **Stats**
  shows regular season batting for those players. Both screens are read-only.
- **Leagues** switches saves. Reopen a league if another window has changed it.

League files live in `$XDG_STATE_HOME/3d-baseball/threejs-leagues/`, normally
`~/.local/state/3d-baseball/threejs-leagues/`. They are separate from the saved
replays below. Archived viewer pages and standalone Vite builds have no league access.
Copying leagues, editing lineups, watching a scheduled game, advancing by week and
starting another season are still open work.

## Saving and reopening

- **Save this game** asks for a short note and stores the seed, date, note, the exported replay file
  (`replay.json`) and the built viewer in `~/3D Baseball Saved Games/<date time> seed <N> - <note>/`.
  New saves include the player model and all 11 textures.
  Each save appears under a new name only when complete. An interrupted save can leave a hidden
  `.saving-` folder that the list skips.
- **Open a saved game…** lists saves newest first by date and note. It skips unreadable saves,
  damaged file lists and missing or changed replays. It checks the replay again when you open it.
  - **Open exactly as it was saved** serves the saved viewer with the saved replay, so it looks and plays
    as it did even after the game code has changed. If any part of the saved viewer is missing or damaged,
    the launcher builds a new viewer for the saved replay. A changed replay is refused.
  - **Re-simulate with today's code** plays the same seed again with the current simulator and viewer.
    It does not change the save.
- The same seed and simulator version export the same replay (`Determinism` in `bin/test_threejs_launcher.py`).

## From a terminal

```sh
bin/threejs_launcher.py --serve 42 --open            # a seed; blank --serve for a random game
bin/threejs_launcher.py --serve 42 --inning 3 --half top
bin/threejs_launcher.py --serve 42 --whole-game --save "watch the 4th"
bin/threejs_launcher.py --list-saved
bin/threejs_launcher.py --open-saved "<folder name>" [--resimulate]
```

It prints `URL http://127.0.0.1:<port>/` and runs until its input closes or it is stopped.
Ctrl-C also stops a build in progress and its child processes.

## Tests

`python3 bin/test_threejs_launcher.py` covers seed and argument handling, the update check, saving and
listing, serving and stopping. With Rust installed, it checks that one seed exports identical bytes
twice. After `npm ci` in `threejs/`, it also checks that the model and textures load after reopening a save.
Run `cargo test --manifest-path sim/Cargo.toml --release -p bb_game --example three_replay` to check
the exporter, including seed 7's 287 pitches and 3–2 walk-off in the 11th, the pickoff ending the sixth
in seed 98 and a game starting in inning 31.
Set `BB_SKIP_SLOW=1` to skip the export check.
