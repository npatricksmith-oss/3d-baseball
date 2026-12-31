# Three.js baseball client

**[Physical play (D28)](../PLAN.md#0-purpose).** Rust must be able to explain a play without the viewer. Three.js shows the recorded motion, presents the calls and sends the manager's orders.

**Current limitation.** A [player track](data-formats.md#53-tracks) describes where the player moved across the field. Today Three.js still supplies much of the movement of his limbs. The poses help us see a play but cannot prove that his glove reached the ball or his shoe touched the base. See [the first-base example](../PLAN.md#14-roadmap).

## Replay example

Open the browser to **Hall batting in the top of the second**. The game is tied 0–0 with one out, an 0–1 count and the bases empty. Start the pitch from center field, cut high behind home at contact, and follow the ball into right field. Hall reaches first. The score stays tied, the visitors have their first hit and the caption reads “Hall: Single to right”.

Pause at contact, drag back before release, then watch again at quarter speed. The ball, bat, runners, camera and score display should all return to the same moment. Rewinding should hide the result. The viewer should be able to tell where the ball went and why Hall was safe even with simple figures.

This play is already in the repo as a [save description](../saved-plays/seed10701-play24-20261212-163058.toml) and [recorded timeline](../saved-plays/seed10701-play24-20261212-163058.timeline). Using the same recording in both clients makes a mirrored field, a late camera cut or an early score change easy to spot. The first demo needs no live server beyond static file hosting and no Unreal installation.

## What stays shared

| Responsibility | Source of truth | Browser work |
| --- | --- | --- |
| Pitch selection, ball flight, contact, fielding, runners and rulings | [Rust simulation](../sim/crates/) | Play the recorded tracks and calls. Never roll an outcome or run a second physics simulation. |
| Park, players and scoreboard | Recorded game context for replays, Rust exports for live games | Build the field from its dimensions. Match batting and fielding IDs to the same player. Show only the state the viewer has reached. |
| Statistics | Rust event log and box score | Read the supplied totals. Replaying a hit must never add a hit. |
| Player movement and equipment | [Rust movement and contacts](../PLAN.md#2-architecture) | Map recorded poses to the [visual skeleton](player-visuals.md). Keep bones fixed and equipment attached. Report impossible contacts with player, time and gap. |

The [Three.js viewer guide](../threejs/README.md) covers setup and controls. The [launcher](threejs-launcher.md) connects the browser to a game. Unreal development is paused.

## Playback design

**Display.** Keep decoding and time sampling independent of the scene so they can be tested without a GPU. Replay controls must support inspecting both sides of a close play.

**Input.** Use the [saved-play format](data-formats.md#51-purpose-and-lifetime) and [recorded tracks](../threejs/README.md#replay-boundaries). Older recordings omit some contacts. The current [runner adjustment](../threejs/tracks.js) can use the credited advance to draw a route to the bag. Keep this limitation explicit. When Rust records the touch, use the recorded motion and bypass any adjustment based on the result.

**Space.** Keep metres. Convert simulation coordinates to Three.js once as **(x, y, z) → (x, z, −y)**. Home stays at the origin, the rubber is about 18.44 m along negative Z, first base has positive X and height is positive Y. Apply the same basis to orientations, velocities and cameras. Check the camera framing at a common aspect ratio because Unreal and Three.js use different field-of-view conventions.

**Time.** Use one clock in seconds with release at zero. Start earlier for the windup with empty bases or the stretch with runners aboard. Follow [Rust’s timeline reader](../sim/crates/bb_ffi/src/lib.rs) for segment boundaries, Hermite interpolation of ball flight, linear player positions, bat samples and possession. On seek, rebuild the frame from the chosen time. Do not integrate motion frame by frame.

**Outfield camera.** When two outfielders chase a rolling ball, Broadcast keeps both in view as the ball leaves the infield. It eases in on the player making the pickup and opens up again for his throw. The recording determines who fields it and where he throws.

**Home runs.** Broadcast and Action cam follow the flight to the last recorded ball position. They hold there for 2.25 seconds, then follow the batter around the bases. Older recordings can end the flight at the wall. A ball that rebounds into play stays with the fielders.

**What the viewer knows.** Start with the saved count and runners. Reveal pitch information at the plate or contact, outs at the umpire’s signals and the result at the call time from `bb_timeline_info`. Keep the [score graphic](hud.md) and stadium board in sync. Reading the final state on load must never spoil the play.

**Look and movement.** Follow the [park](park-visuals.md) and [player](player-visuals.md) designs. Start with afternoon light, striped grass, dirt, chalk, bases and a dark outfield wall. Draw the ball at its real 7.4 cm diameter (Nathan, 2026-12-15; the Unreal client no longer enlarges it) and give it a short fading white trail in flight: after contact and on throws in every camera, and on the pitch too except in Action cam and Broadcast (Nathan, 2026-12-21). A far ball keeps a small glint (about 2.5 pixels on a large screen) that fades as the ball comes closer. A fly ball keeps a contrast edge against the sky. Scale the glint, trail and shadow with the field in smaller views while keeping the ball visible at lower drawing resolutions. Distinguish the visiting Colliers and home Larks at broadcast distance. Match release, contact and glove arrival before adding detail. The [BASE 05 pitcher](../art/pitcher/README.md) was converted to glTF and [compared with the current model](reviews/2026-12-24-base05-browser-comparison.md) on 2026-12-24. Keep the current model: BASE 05 has the smoother shirt, but a worse ball grip, no face details, one club's uniform and more triangles.

## How we will check it

These saved recordings illustrate playback checks. For automated gameplay tests, find the situation by what the players do. A new simulation may produce a different outcome.

| Recording | Check |
| --- | --- |
| [24 · Single to right](../saved-plays/seed10701-play24-20261212-163058.toml) | Empty bases, windup, contact, correct side of the field, one new visiting hit and no run. |
| [15 · Fly out to left](../saved-plays/seed10701-play15-20261212-162910.toml) | Keep the fielder and ball visible through the catch. Check glove alignment and the timing of the second out. |
| [27 · Runner on first](../saved-plays/seed10701-play27-20261212-163204.toml) | Start from the stretch with a 2–0 count. Seek before release and check the runner’s lead and base display. |
| [40 · Hit by pitch](../saved-plays/seed10701-play40-20261212-163411.toml) | Show the recorded award without a batted-ball camera cut or an extra hit. |

Compare the browser and simulation immediately before, at and after each event. Check the actual bat surface, pocket, hand, shoe and base involved. Repeat after seeking and at different playback speeds. Check a missed catch and a swing and miss as well as successful plays. Preserve player identities, calls and score.

## Live play

**Decided 2026-12-22 for the first live game.** A small Rust process holds the game and the launcher talks to it. Each request names the pitch it was made for, so a retry returns the same play. When the answer to an order is lost, the viewer asks how the game stands before it shows or asks for another pitch. The next pitch is computed after the wait between pitches. Until it leaves the pitcher's hand on screen, the manager can still give an order: the pitch is taken back and played again with that order. The first order is a pitching change.

- **When the game advances.** Keep one authoritative session and identify each pitch request so retries return the same play. Keep replay history separate from the live cursor. Wait for any pending manager decision before solving the next pitch.
- Show available manager actions from the [command catalog](data-formats.md#63-command-catalog) only when the game supports them.
