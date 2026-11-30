# Three fielder animation notes from seed 58186 (2026-11-30)

Worker `work/fielder-anim`. The owner's three notes on his saved plays; for each, whether the fault is the client's drawing or the sim's own track, with times and positions read from the saved timelines (sampled through `bb_timeline_sample`, sim frame, metres: +X first base, +Y centre field; the saved plays are in `saved-plays/`). A dated record: current client behaviour is in [player-visuals.md](../player-visuals.md) §10.

## 1. Shortstop's throw on the run (play 89, `seed58186-play89-20261130-122559`)

Fielder's choice to short, runner out at second. Home team batting, away team in the field: SS = agent 0x86, 2B = 0x84.

- 2.20 s: SS takes the ball at (-8.7, 40.0), running 6.4 m/s toward the bag (heading −157°).
- He holds it 0.65 s, slowing 6.4 → 3.6 m/s, and releases at about 2.85 s from (-9.9, 37.2), the ball let go at 1.80 m (the timeline's release height).
- 3.20 s: 2B takes it at (0.3, 38.8), on the bag. The feed is about 10 m, ball speed 37 m/s (83 mph), read from the timeline's ball positions 0.04 and 0.08 s after the release (`-BbStagingLog` prints it as `BB_TOSSSPEED`). The catch time of 3.20 s is the sampled step after the ball arrives, so dividing 10 m by the interval gives too low a speed.

**Client.** The client drew the full fielder's throw for every throw: turn side on, step, arm cocked and laid back, three-quarter delivery, and a sink of the body to bring the hand to the sim's release height. For a 10 m feed that is the "full overhand throw on the run" the owner saw. Fixed in the client: a short feed (to the next man to take the ball at a base, 12 m or less; fading out by 19 m) is drawn as a quick snap throw: square to the target, ball to the ear, a short flick of the forearm, no wind-up or stride. The sim's release point is 1.80 m up (read from the timeline, release at 2.83 s), so the hand still ends overhead (invariant 4); the owner's underhand flip cannot be drawn without a lower release in the sim.

**Sim, not fixed (for the next sim job).** A 10 m feed at 37 m/s (83 mph) is a hard throw; a real flip from the shortstop to the bag is 15–20 m/s. The sim's throw speed does not fall with the distance of a feed, and its release point is the same 1.8 m overhand slot for a feed as for a long throw. The timing is also long: the ball is held 0.65 s after the pick-up before it leaves.

## 2. Outfielder "had to jump" for an easy fly ball (play 83, `seed58186-play83-20261130-122339`)

Left fielder 0x87 (Fujita), no one on, "Fly out to left", contact at 0.46 s, the ball peaks near 45 m and comes down on him. He stands at (-44.2, 76.5), walks about 5 m, and the ball drops through his reach at (-41.9, 80.6).

- The ball falls at 21.8 m/s until 6.83 s. At 6.83 it is 2.36 m up, then slows (1.90 m at 6.84, 1.42 m at 6.85) and sits at 1.20 m in his hand from 6.86. The sim has his glove take it at about 2.1–2.4 m. He is moving at 1.7 m/s and is under it.

**Sim (the cause, not fixed).** The catch rule takes the ball the first instant it is within `CATCH_MAX_Z` = 2.4 m and 1 m of the body (`sim/crates/bb_game/src/play.rs:197`, checked at `:438`). A fielder who is early under a fly ball catches it at the top of his reach, overhead, instead of letting it come down to the chest or face. A man with no one on base would take it lower. Needs a sim job: when he is under it with time to spare, the catch height is where he chose, not the ceiling.

**Client (fixed).** The glove was at 2.1 m, 8 cm short of the 2.12 m height where `JumpForCm` starts, but the reach routine in `BbMotion::Field` raised the pelvis and lifted **both feet off the ground** by the whole shortfall, so frames 6.8–7.0 show him in the air with the glove high. Now he rises on his toes (feet stay on the ground) for the first 10 cm of it; only a ball past that takes his feet off the ground.

## 3. Outfielder circles and spins before running (play 83, `seed58186-play83-20261130-122246`)

Same play, same fielder (0x87). Sampled every 0.1 s:

| t (s) | position (x, y) | speed (m/s) | heading of the track |
|---|---|---|---|
| 0.8 | (-44.19, 76.55) | 0.1 | |
| 1.0 | (-44.02, 76.60) | 1.2 | 74° |
| 1.2 | (-43.67, 76.66) | 1.8 | 86° |
| 1.4 | (-43.48, 76.52) | 1.1 | 146° |
| 1.5 | (-43.48, 76.41) | 1.1 | −179° |
| 1.7 | (-43.64, 76.32) | 1.0 | −97° |
| 1.9 | (-43.90, 76.45) | 1.6 | −61° |
| 2.1 | (-44.23, 76.45) | 1.6 | −100° |
| 2.4 | (-44.49, 76.35) | 0.5 | −111° |
| 2.6–3.4 | (-44.50, 76.34) | 0.0 | still |
| 4.0 | (-43.88, 76.93) | 1.6 | 48° (the real walk to the ball) |

**Sim (the cause, not fixed).** From 0.8 s to 2.4 s the fielder's track makes a loop of under a metre across, at 1–1.8 m/s, whose heading turns through about 400° (east, then back, then southwest), then he stands for a second (2.6–3.4) before setting off toward the ball at 4.0 s. The ball is 40+ m up and comes down 4 m from him, so the first steps are re-aimed repeatedly as his estimate of where it will land changes; he does not make one committed first step. Nothing in this is a route a real fielder runs.

**Client (fixed).** The client turned the figure to the track's heading whenever it moved faster than 0.9 m/s and back to the plate whenever it was slower than 0.4 m/s, so that loop was drawn as a spin and a turn back to the plate before the real walk. Now a man who is to take a batted ball, from 0.3 s after contact, faces the spot where he will take it, and keeps his own heading only above 2.5 m/s. The loop is still in the track (his feet shuffle about a little) but he no longer spins.

## Pictures

`client/run.sh -BbSavedPlay="saved-plays/<file>.toml" -RenderOffscreen -BbFielderShots=<agent hex>:<from s>:<to s>:<every s>:<side>` (new; side 0 from home plate, 1 from the right of the line out from home, 2 from the left, 3 from behind) writes one picture per step to `client/Saved/Shots/fielder_<agent>_<side>_<ms>.png`.
