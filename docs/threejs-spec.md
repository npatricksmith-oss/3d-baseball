# Three.js baseball client

**Draft for the `threejs` branch · 2026-12-14 · Planning only**

Build a second way to watch and manage the same baseball game in a desktop browser. The Rust simulation still decides what happens. Three.js shows the play and lets the manager control the broadcast, review a close call and eventually make decisions between pitches. Unreal remains the reference client.

## First demo

Open the browser to **Hall batting in the top of the second**. The game is tied 0–0 with one out, an 0–1 count and the bases empty. Start the pitch from center field, cut high behind home at contact, and follow the ball into right field. Hall reaches first. The score stays tied, the visitors have their first hit and the caption reads “Hall: Single to right”.

Pause at contact, drag back before release, then watch again at quarter speed. The ball, bat, runners, camera and score display should all return to the same moment. Rewinding should hide the result. The viewer should be able to tell where the ball went and why Hall was safe even with simple figures.

This play is already in the repo as a [save description](../saved-plays/seed10701-play24-20261212-163058.toml) and [recorded timeline](../saved-plays/seed10701-play24-20261212-163058.timeline). Using the same recording in both clients makes a mirrored field, a late camera cut or an early score change easy to spot. The first demo needs no live server beyond static file hosting and no Unreal installation.

## What stays shared

| Responsibility | Source of truth | Browser work |
| --- | --- | --- |
| Pitch selection, ball flight, contact, fielding, runners and rulings | [Rust simulation](../sim/crates/) | Play the recorded tracks and calls. Never roll an outcome or run a second physics simulation. |
| Park, players and scoreboard | Recorded game context for replays, Rust exports for live games | Build the field from its dimensions. Match batting and fielding IDs to the same player. Show only the state the viewer has reached. |
| Statistics | Rust event log and box score | Read the supplied totals. Replaying a hit must never add a hit. |
| Animation, camera, controls and graphics | [Unreal director](../client/Source/BaseballClient/BbDirector.cpp) and the visual specs | Rebuild the presentation for the browser. Adjust hands and feet to the play while preserving the recorded ball path and player positions. |

The [master plan](../PLAN.md) governs the game, especially D1–D5, D8–D9 and D12. This branch adds a presentation option alongside D6. Keep future browser files under a proposed `web/` directory, with their own build and tests. Leave the Unreal project, simulation, schemas and original saves intact for the replay milestones. Track any later shared interface change separately.

## Milestones and review criteria

| Step | What we will deliver | Ready to review when |
| --- | --- | --- |
| **1. Read one play** | Load Hall’s save, inspect the tracks and markers, and draw the ball and players on an overhead diamond. | The bases line up, the hit goes to right, and browser samples agree with Rust at release, contact and the end. A mismatched save reports an error. |
| **2. Watch the broadcast** | Deliver the first demo above. Add a daylight field, team colours, articulated figures, bat, glove, ball shadow, two camera angles, score graphic and replay controls. | The single is easy to follow at normal speed. Pause, seek, restart and 0.25× playback reproduce the same play with no early result. Review matched stills and a short clip against Unreal. |
| **3. Cover more plays** | Add a recording picker, overhead inspection, pitch speed and type, strike zone, base runners, outs and line score. Refine delivery, swing, catches, throws and running. | The cases below pass in succession. Opening a different recording clears the previous players, score, camera and playback state. |
| **4. Watch a full game** | Connect the same viewer to Rust for an AI game, one pitch at a time. Add next pitch, instant replay, inning changes and a final box score. | For a fixed build, seed and settings, the play sequence and final lines match a headless game. Replay and retry never advance the game twice. |
| **5. Manage between pitches** | Add the first supported tactical decision, then expand toward the [manager plan](../PLAN.md#10-manager-layer-primary-experience-d12). | Rust accepts or rejects a command at a decision point. The browser shows which pitch it applies to. Watching a replay cannot submit it again. |

**Stop after the first demo for a visual review.** Decide whether the next priority is the look and movement of players or getting through a full game. League screens, multiplayer, mobile controls, final character art and stadium crowds are outside the first demo.

## Playback design

**Proposed stack.** TypeScript, Three.js with WebGL 2, Vite and an HTML/CSS overlay. Keep decoding and time sampling independent of the scene so they can be tested without a GPU. Start with desktop Chromium and keyboard plus pointer controls. Include visible play, pause, restart, speed and seek controls. Space toggles playback. Pause when the tab is hidden.

**Input.** Read the [saved-play format](data-formats.md#51-purpose-and-lifetime) and generate TypeScript readers from the existing [FlatBuffers schema](../sim/schemas/timeline.fbs). Use the TOML for the pre-pitch board, roster and park, and the paired `BBTL` bytes for motion, markers, telemetry, summary and post-play state. Check the recorded checksum, file identifier, play index, finite positions and duration in (0, 120] seconds. Explain missing, damaged or unsupported saves and allow another selection. A seed alone cannot reproduce an old recording reliably.

**Space.** Keep metres. Convert simulation coordinates to Three.js once as **(x, y, z) → (x, z, −y)**. Home stays at the origin, the rubber is about 18.44 m along negative Z, first base has positive X and height is positive Y. Apply the same basis to orientations, velocities and cameras. Check the camera framing at a common aspect ratio because Unreal and Three.js use different field-of-view conventions.

**Time.** Use one clock in seconds with release at zero. Start earlier for the windup with empty bases or the stretch with runners aboard. Follow [Rust’s timeline reader](../sim/crates/bb_ffi/src/lib.rs) for segment boundaries, Hermite interpolation of ball flight, linear player positions, bat samples and possession. On seek, rebuild the frame from the chosen time. Do not integrate motion frame by frame.

**Outfield camera.** When two outfielders chase a rolling ball, Broadcast keeps both in view as the ball leaves the infield. It eases in on the player making the pickup and opens up again for his throw. The recording determines who fields it and where he throws.

**Home runs.** Broadcast and Action cam follow the flight to the last recorded ball position. They hold there for 2.25 seconds, then follow the batter around the bases. Older recordings can end the flight at the wall. A ball that rebounds into play stays with the fielders.

**What the viewer knows.** Start with the saved count and runners. Reveal pitch information at the plate or contact, outs at the umpire’s signals and the result at the call time from `bb_timeline_info`. Keep the [score graphic](hud.md) and stadium board in sync. Reading the final state on load must never spoil the play.

**Look and movement.** Follow the [park](park-visuals.md) and [player](player-visuals.md) designs. Start with afternoon light, striped grass, dirt, chalk, bases and a dark outfield wall. Draw the ball at its real 7.4 cm diameter (Nathan, 2026-12-15; the Unreal client no longer enlarges it) and give it a short fading white trail in flight: after contact and on throws in every camera, and on the pitch too except in Action cam and Broadcast (Nathan, 2026-12-21). A far ball keeps a small glint (about 2.5 pixels on a large screen) that fades as the ball comes closer. A fly ball keeps a contrast edge against the sky. Scale the glint, trail and shadow with the field in smaller views while keeping the ball visible at lower drawing resolutions. Distinguish the visiting Colliers and home Larks at broadcast distance. Match release, contact and glove arrival before adding detail. The [BASE 05 pitcher](../art/pitcher/README.md) was converted to glTF and [compared with the current model](reviews/2026-12-24-base05-browser-comparison.md) on 2026-12-24. Keep the current model: BASE 05 has the smoother shirt, but a worse ball grip, no face details, one club's uniform and more triangles.

## How we will check it

Use these recorded plays from seed 10701. Expected results come from the timeline and board. The save comments describe issues to inspect.

| Recording | Check |
| --- | --- |
| [24 · Single to right](../saved-plays/seed10701-play24-20261212-163058.toml) | Empty bases, windup, contact, correct side of the field, one new visiting hit and no run. |
| [15 · Fly out to left](../saved-plays/seed10701-play15-20261212-162910.toml) | Keep the fielder and ball visible through the catch. Check glove alignment and the timing of the second out. |
| [27 · Runner on first](../saved-plays/seed10701-play27-20261212-163204.toml) | Start from the stretch with a 2–0 count. Seek before release and check the runner’s lead and base display. |
| [40 · Hit by pitch](../saved-plays/seed10701-play40-20261212-163411.toml) | Show the recorded award without a batted-ball camera cut or an extra hit. |

For each play, compare the browser with `bb_timeline_sample` at fixed timestamps and immediately around key markers. Proposed tolerance is **1 cm** for sampled ball and player positions, with exact agreement on player IDs, calls and score. Check the same timestamps after seeking and at different playback speeds. Capture the pitch and field views at 720p and 1080p. Target smooth 60 fps at 1080p on the agreed desktop GPU and report measured frame times and hardware with the demo. Cloud software rendering can check correctness but cannot establish that GPU target.

## Decisions before live play

**Decided 2026-12-22 for the first live game.** A small Rust process holds the game and the launcher talks to it. Each request names the pitch it was made for, so a retry returns the same play. When the answer to an order is lost, the viewer asks how the game stands before it shows or asks for another pitch. The next pitch is computed after the wait between pitches. Until it leaves the pitcher's hand on screen, the manager can still give an order: the pitch is taken back and played again with that order. The first order is a pitching change.

- **Where Rust runs.** Prefer a small native Rust service for the first live game. The current [C interface](../sim/crates/bb_ffi/include/bb_ffi.h) is native. A browser needs a bridge. If offline live games are a priority, evaluate Rust compiled to WebAssembly in a worker against the same recordings, game results, startup time and memory use before choosing.
- **When the game advances.** Keep one authoritative session and identify each pitch request so retries return the same play. Keep replay history separate from the live cursor. When manager controls arrive, wait for the decision before solving the next pitch.
- **Which decision comes first.** Pick one command that Rust supports and can validate. The [command catalog](data-formats.md#63-command-catalog) describes planned capabilities. Leave unavailable tactics out of the UI.

**Next work once implementation is requested** — establish the reference samples for play 24 and complete step 1. No package installation, scaffolding or source changes are part of this draft.
