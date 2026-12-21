# Unreal spike (M0.8) and client v0: result, 2026-11-11

**Result: every check that could be run unattended passes.** Unreal Engine 5.8.4 (Epic's precompiled Linux build) runs on Fedora with 14 GiB of RAM and the Radeon RX 6700S, loads the Rust sim through the C ABI, and plays full AI-vs-AI games with capsule players, rendered offscreen. The game subsequently ran in a desktop window and the owner watched the spectator build. The editor’s desktop play loop and formal D6 sign-off were tracked in the [November task list](archive/TASKS-history-2026-11.md). Unreal is paused.

![Pitch view](img/client-v0-pitch.jpg)
![Ball in play](img/client-v0-play.jpg)

## Measurements

| PLAN §3.3 criterion | Measured |
|---|---|
| Plays a capsule timeline at ≥ 60 fps | 290–310 fps at 1280×720, rendered offscreen (Vulkan, RADV). Worst single frame after warm-up 110–130 ms (a hitch, not sustained) |
| Incremental C++ rebuild in a few minutes or less, without running out of memory | 6 s after a one-file edit, 0.65 GB peak. First build of the module: 50 s, 2.1 GB peak |
| Edit → compile → play without sustained heavy swapping | Game process peaks at 2.4 GB; start to first frame about 12 s. No swapping attributable to it |
| Editor opens | Headless editor launch initializes in about 17 s and peaks at 3.5 GB over 2.5 minutes. **Not checked:** the editor's window on the desktop (nobody was at the machine) |

Build parallelism is capped at 6 actions in `~/.config/Unreal Engine/UnrealBuildTool/BuildConfiguration.xml`. Nothing was installed on the host: the engine brings its own .NET and clang.

## Spike build

- `client/`: a C++-only Unreal project. **No binary assets**, so Git LFS is still not needed. The field (grass, infield dirt, mound, bases, foul lines and poles, the outfield wall on the sim's fence curve) is built at start-up from the engine's basic shapes; players are a cylinder and a sphere each, colored by team; the ball is drawn at its real size with a short white trail while in play (see below).
- The sim is loaded at run time (`libbb_ffi.so`, `client/Source/BaseballClient/BbSim.cpp`) and runs on a worker thread, one pitch ahead of what is on screen. Since 2026-11-13 the first pitch does too: the park stands empty, the scoreboard reading "Warming up", until the worker has it. The client decides nothing about the game.
- `client/Source/BaseballClient/BbFrame.h` is the only place sim coordinates become Unreal coordinates (`ue = 100 × (y, x, z)`).
- A text scoreboard (score, inning, outs, count, pitch speed, exit speed and launch angle).
- Sim side (`bdd1e43`): timelines carry the realized ball (fielded, held, thrown) and a root track for every fielder, runner and the batter; `bb_timeline_info` and `bb_timeline_sample` let a client play a timeline without a FlatBuffers parser.

## Running it

```bash
client/run.sh            # builds the sim library and the client, plays seed 7 in a window
client/run.sh 11 -BbSpeed=2
```

Unattended: add `-RenderOffscreen -BbShots=6` (screenshots to the generated Shots folder, then quit) or `-RenderOffscreen -BbBenchSeconds=60` (logs a `BB_RESULT` line with frame rate and memory, then quits). `-BbStagingLog` adds a line per reset (`BB_RESET`), per player who walks off (`BB_EXIT`, with how far short of his dugout he was when removed) and per throw (`BB_THROW`, with the clip time first drawn, or `MISSED`), and a `BB_STAGING` count at the end; `exits_cut` should be 0. `-BbClipSpeeds` logs the ground speed each gait clip is animated for (`BB_CLIP`: how far its root bone travels per loop, with how fast its planted feet pass under the root and slide), to match staging speeds and play rates to the clips. The engine is expected at `~/UnrealEngine/5.8.4` (`UE_ROOT` overrides).

## Added after the spike (same day)

- A line of play-by-play for every pitch ("Called strike", "Ground out to short", "Double to right, 1 run scores"), built in the sim (`bb_game::describe`) and shown when the viewer would know it.
- The bat: the executed swing is in the timeline and the client draws it; the batter stands in his box until contact.
- Two cameras cut like a broadcast: the pitch from beyond center field through a long lens (5° horizontal field of view at 16:9 on the first pitch and each cut back, about 1.7 times the previous image scale for the closer matchup requested on seed 7855 play 2), the play from behind home. Since 2026-12-05 (owner) that one sits above the plate umpire, inside the net (15 m behind the plate, 12 m up; `HomeCam*` in `BbDirector.h`), wide enough for the plate and all four bases, and following a ball up the field it never tilts the plate out of the bottom of the picture. On a ball past the infield dirt the lens closes on the ball and the nearest outfielder at the normal zoom-out rate (to a picture 22 m across at the ball, requested on seed 7855 play 42, never tighter than holds them both) and opens again as the ball comes back in. On an outfield return the camera frames the ball and the live runner farthest along the diamond, with the same margins and minimum view width as for a catch. It returns to the usual framing when no runner remains. A damped pan follows directions so a nearby target and a distant one carry equal weight. It uses only where the ball, fielders and runners are at that moment and the outs already called. `-BbStagingLog` logs it as `BB_CAM` four times a second of play.
  **Nothing may show the outcome before the viewer sees it (owner, 2026-11-20, seed 51001 play 112).** The director holds the whole timeline, so every outcome-driven cut, HUD figure, signal or card is gated on the play clock reaching the sim's own moment for it: the follow-view cut on `contact_s` (it was `T > 0.35 s` with the ball short of the plate, 0.048 s early in play 112; `BB_INPLAY` logs the cut against the contact under `-BbStagingLog`), the exit speed and zone mark on `contact_s`, the call text on `call_s`, outs and the home-run card on their times, umpires' signals after the event. Checked 2026-11-20; the park has no crowd reaction.

- Stands as plain blocks, a runners-on diamond, and keys: Space pauses, `-` and `=` change speed, C cycles cameras (broadcast, behind home, overhead).
- Run in a window on the desktop (`client/run.sh 7 -BbBenchSeconds=25`): 328 fps at 1600×900, worst frame 7.5 ms.

- After the owner's first watch: human figures (the engine's mannequin, copied into the client’s generated Content folder by `client/run.sh`, with idle, walk and jog picked by speed, facing, and a team tint), and Esc or Q to quit.

## Current client

- [Park](park-visuals.md), [player visuals](player-visuals.md) and [HUD](hud.md) document the generated stadium, coded motions and presentation. The sim exports the park via `bb_game_park` and the line score via `bb_game_box_score`.
- `client/Source/BaseballClient/BbDirector.cpp` stages resets and changes of sides, keeps the ball with its holder, cuts away at dead balls, stays on a home run ball for 2.5 s after it clears the wall (`HrLingerS`; the ball lies where it comes down in the bank, the benches or a bullpen, by `FBbGround::BeyondFence`, and is gone if it reaches the batter's eye) and then switches to the center-field view for the trot. Space pauses, C cycles cameras, R and F step through instant replays, Enter fast-forwards to the next pitch, and Esc or Q quits. Keys 1–5 set 1×, 2×, 4×, 6× and 10×. Minus and equals adjust by 0.25×.
- The ball is drawn at its real size, 7.4 cm across (`BallDiameterM` in `client/Source/BaseballClient/BbDirector.h`; Nathan, 2026-12-15, replacing the earlier 1.5625× `BallDrawnScale`). After contact and on throws it leaves a thin, short, fading white trail (`UpdateBallTrail`); the pitch has none. Its ground shadow helps show where a fly is coming down.
- `client/Source/BaseballClient/BbSim.cpp` reads FlatBuffers timelines through the C ABI’s summary and frame samplers. See data-formats §6.4 for the interface.
