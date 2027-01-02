# 3D Physics-Based Baseball Management Game: Master Plan

**Put players with different bodies, skills and judgment on a 3D field and watch them play baseball.**

[Owner direction](#0-purpose) · [Six principles](#six-principles-for-physical-play) · [What runs today](#2-architecture) · [Phase 5](#phase-5-in-live-games) · [Open work](https://github.com/npatricksmith-oss/3d-baseball/issues)

**Status · 2026-12-31.** Rust plays full games. Three.js supports exhibitions, live management, league play and replays. The simulation still approximates the body in several places. The articulated Rust player described below is the goal. Unreal development is paused.

**Sources:** [brainstorming note (2026-10-26)](./2026-10-26--physics-based-baseball-game__note.docx) · [Pass 1, Gemini](./docs/archive/PLAN-pass1-gemini.md) · [Pass 2, Claude](./docs/archive/PLAN-pass2-claude.md)

This is the single living plan. It merges Passes 1 and 2 and the owner's answers. The archived passes are kept for history only. Where they disagree with this file, this file wins.

---

## 0. Purpose

**Owner decision D28 · 2026-12-30, clarified 2026-12-31.** What happens on the field determines the outcome. Never pick a result and work backward to make the players act it out.

### Six principles for physical play

1. **Every player has his own body and abilities in Rust.** Use his proportions, fixed bone lengths, joint limits, handedness and equipment. Model every joint and surface that can affect play. The hands carry the bat, glove and held ball. Grip and motion determine release.
2. **Rust simulates the whole game in one 3D world.** All players, the ball and the field share a clock and coordinates. A free ball follows physics until contact changes its path. After a miss, the ball keeps moving and the other players can react. Watched and background games use the same simulation.
3. **Attributes shape decisions and movement.** Each player acts on what he can perceive. Reaction time and judgment affect when and where he moves. His build, skill, speed and footing limit what he can achieve. He can revise a reach as he learns more and still miss.
4. **The rules engine judges what happened.** Rust measures contact, deflection, possession, releases, base touches and tags in time order. To retire the batter-runner on a grounder, the receiver must have control while touching first or tagging the runner before he reaches the bag.
5. **Rust produces the timeline that Three.js displays.** Record the motion and exact events needed to explain the play from any camera. Three.js may interpolate between samples. It must preserve contacts, gaps and their timing without using the ruling to pose a player or steer the ball.
6. **Rust and Three.js share one physical geometry specification.** Use the same dimensions, attachment points and contact surfaces for bodies, equipment, the ball, bases and field. Visual detail is welcome wherever it preserves those surfaces. A sculpted cleat must show a gap whenever the simulated cleat clears the bag.

**The same test applies with the screen off.** The simulation must be able to explain how the player got there and what he touched, even in a background game. Computing a play ahead of playback (D8) is fine. Choosing an out first and then stretching an arm, moving a glove independently or redirecting the ball to make it fit violates D28.

The human is the **manager**. They pick lineups, tactics, pitching changes, and positioning while watching the game live in 3D. Autonomous players perceive, decide, and act. Physics resolves what actually happens. Season statistics are an *output* of that process, never a target, and the league does not have to match MLB.

**Who decides.** The owner sets direction. [Section 1](#1-decision-log) records those decisions. A proposed implementation in the roadmap remains a proposal until accepted.

---

## 1. Decision Log

| ID | Decision | Status | Rationale (short) |
| :--- | :--- | :--- | :--- |
| D1 | **No outcome rolls.** Randomness enters only as physical/physiological noise on inputs, and as a player mixing his own choices (which pitch, where), as real players do so they cannot be predicted. Agents may hold probabilistic *beliefs*; the world never consults them and never draws an outcome. | **Decided**; the mixed choices added on the owner's Q29 (a), 2026-11-18 | Core purpose. §4.1 |
| D2 | Headless simulation core, fully separate from presentation | **Decided** | Fast unattended games; engine independence |
| D3 | One simulation for watched and background games; no "quick-sim" approximation | **Decided** | Background results must mean the same thing as live ones |
| D4 | The simulation resolves how each player moves, what he touches and how the ball responds. The viewer shows that play. | **Decided** (clarified by D28) | The same physical limits apply with the screen off. |
| D5 | **Sim core language: Rust** | **Decided** (owner delegated "best") | §3 |
| D6 | Unreal Engine 5 was selected in November. Three.js is the active viewer and Unreal work is paused. | Owner Q31, 2026-11-18, updated by the [client instructions](AGENTS.md) on 2026-12-18 | The [Unreal spike](docs/unreal-spike.md) records the original hardware test. |
| D7 | No general rigid-body physics library in the sim core | **Decided** | Baseball physics is an ODE plus an analytic collision against static geometry. §6 |
| D8 | The simulation can compute a play before showing it. It records the resulting motion and events in a `PlayTimeline`. | **Decided** | Computing ahead preserves the order of cause and effect. Managers act between pitches. |
| D9 | Replays store recorded timelines, not seeds. All stats derive from the per-game event log. A saved play stores the build's commit and the recorded play itself, so the client shows it exactly as seen on any later build (owner, Q30 (b), 2026-11-18) | **Built** in both viewers (Three.js: #208, #210) | Re-simulation drifts as code changes. §4.3 |
| D10 | **Universal DH. Classic extra innings** (no automatic runner) | **Decided** (owner) | |
| D11 | Strike zone: 2D plane at the plate's midpoint depth, top and bottom scaled to batter height (ABS-style), judged exactly | **Proposed** | Simple, testable, modern. Human-umpire mode later |
| D12 | **Primary experience: managing live games.** League/season play is secondary | **Decided** (owner) | Manager layer (M6) comes before league (M7) |
| D13 | Work on the park, field, players and game graphics proceeds alongside gameplay. | **Decided** (owner revision, 2026-11-15) | See the [park](docs/park-visuals.md) and [players](docs/player-visuals.md). |
| D14 | A crude but rule-honest full game ("walking skeleton") at M4, before deepening each subsystem | **Adopted** | Catches integration and "fun to watch?" problems early |
| D15 | Rerun (rerun.io) as the physics/AI debug visualizer until the Unreal client exists, and as a lab tool afterward | **Proposed** | Zero engine commitment; time-scrubbable 3D logs |
| D16 | **Defensive shifts allowed** (no positioning restrictions beyond rulebook basics) | **Decided** (owner) | More managerial depth |
| D17 | **Three-batter minimum enforced** for relievers (completes three batters or the half-inning; injury exception) | **Decided** (owner) | Adds weight to bullpen timing decisions |
| D18 | **Injuries: later**, after M8, and only physically grounded (§11) | **Decided** (owner) | |
| D19 | **Swing v2** (kinematic double pendulum, agent-models §3.6; **flat planar geometry superseded by D23 Swing v3**, while the `BatSpeed` draw and collision efficiency `q` still stand). Recalibrate through a per-player `BatSpeed` population draw (Statcast between-batter SD 2.8 mph) and a re-authored `aim_offset_z` / launch-angle check; collision efficiency: the sourced sweet-spot value q ≈ 0.215 (range 0.21–0.23; `e_ref` 0.460), together with the mechanism that gives real hitters more poor contact than the sim's, decided by the owner on 2026-11-15 (Q6, option c; it was q = 0.20 until then) on branch `work/collision-q`, which merges only when home runs and runs are both in range (docs/calibration/2026-11-15-collision-efficiency-sources.md, 2026-11-15-q-counterfactual.md, 2026-11-15-collision-q-and-poor-contact.md). Merged into main on the owner's Q7 (2026-11-15, `f01dd3e`): he accepted the run and home-run levels of the combined branches (3.88 [3.92] runs against 4.39) as close enough | **Decided** (owner, 2026-11-14); **merged** (owner, Q7, 2026-11-15); geometry superseded by D23 | docs/calibration/2026-11-14-swing-model.md §6 |
| D20 | **The bat–ball collision off a sloped barrel is reopened as a sourced physics question** (D19's "D" reopened only in this form): direction and sidespin of an undercut contact on a barrel sloped about 28° down. Spec and oracle first, from published measurements; no tuning of q or any other parameter toward a run total. Swing v2 waited for this work and was merged with it on the owner's Q7 (2026-11-15) | **Decided** (owner, 2026-11-14: "do what you recommend"). **Spin, ruled (owner, 2026-11-14: Option A):** tangential restitution depends on the normal impact speed, KNS 2017's tee value 0.405 up to 34 m/s and falling to 0 at 65 m/s, where Statcast's game backspin puts it (physics-spec §8.2). Runs, HR and K are then refit through ability distributions and noise scales only. The direction gap (spray − attack direction: about 12° level offset plus excess slope) stays a known, unexplained gap; nothing is changed for it | docs/calibration/2026-11-14-swing-recalibration.md §3.1; docs/calibration/2026-11-14-bat-angle-at-contact.md §3; docs/calibration/2026-11-14-collision-sloped-barrel.md §5.2, §7 |
| D21 | **The base swing's numbers rest on Fortenbaugh 2011 (33 AA pros, live pitching) and Welch et al. 1995 (7 pros, off a tee), plus MLB Statcast.** Driveline OpenBiomechanics is cross-check only (CC BY-NC-SA 4.0); none of its numbers or data are shipped in game code or assets, and raw datasets stay out of git (internal cross-check notes under `docs/research/` are allowed). | **Decided** (owner Q41, 2026-11-23; narrowed to "not shipped in game code/assets", owner 2026-11-29) | [docs/swing-references.md](docs/swing-references.md); [docs/research/swing/swing-synthesis.md](docs/research/swing/swing-synthesis.md) |
| D22 | **Load, inward coil, stride, and early hip turn happen on every pitch (swing or take) and are held up cleanly on takes**, so nothing before the decision telegraphs whether the batter will swing. | **Decided** (owner Q42, 2026-11-23) | Prevents pre-decision telegraphing in both sim bat load and client body motion. |
| D23 | **Swing v3: continuous per-batter 3D Stance → Load → Slot → Contact → Follow-Through swing** (supersedes D19's flat 2D Swing v2 geometry, archived Q37 client-only stances, and archived Q43's +0.03 s track cut; implements owner Q44 = (b) and per-batter variation). Each batter carries a deterministic `StanceStyle` (stance knob, barrel elevation/azimuth, load shift, launch orientation, finish pose) so no two batters start flat or share an identical early path. The existing model emits one continuous 3D bat trajectory from static stance through decelerating follow-through (`t_c + follow_s`), with Fortenbaugh/Welch 3D barrel elevation and wrap (keeping the full ~10.4 ft 150 ms 3D launch-to-contact arc and Statcast's outside-vs-inside gap; owner 2026-11-29), a closed-form launch speed budget (`launch_speed_budget`) so even slow/quick-hands/extreme-stance swings never surge mid-swing, contact-window kinematics aligned to Statcast, time-warp check-swing braking, and full recalibration/ledger verification. The trajectory must remain achievable through the batter’s movement and grip (D28). | **Decided** (owner, 2026-11-29: Option #2 / full Q44 = b, full arc kept) | Replaces Swing v2's flat backward-integrated plane (`agent-models §3.6`, `rules-spec §4.5`, [geometry note](docs/calibration/2026-11-29-swing-v3-geometry.md)). |
| D24 | **Fielding with no play and the double-play turn (owner Q76–Q80, 2026-11-30).** Q76: with no play on, an outfielder throws to the cutoff man even when a direct throw would reach second sooner. Q77 (c): a lower pivot gate on a close double play and a real low, soft underhand flip on short feeds (the excess double plays, 13.0% vs MLB 9.8%, fixed separately). Q78: on an infield throw to second the right fielder backs up second and the pitcher backs up first. Q79: an infielder with no play runs the ball in to the pitcher, no distance limit. Q80 (b): runners' primary and shuffle leads shrink to tracking size; any missing extra bases are looked for in the runner's read and the throws, not in bigger leads | **Decided** (owner, 2026-11-30); built 2026-12-01 (agent-models §5.5–§5.7, §6.1) | [fielding diagnosis review](docs/reviews/2026-11-30-sonnet-fielding-diagnosis-review.md); observations plays 58, 73, 89, 97 |
| D25 | **A fielder's jump at contact leans on the evidence only (owner Q84, 2026-12-01).** He leans by how far his reads (pitch location, the bat, the swing's timing) move the expected direction from the batter's average, not by where that average lies against his own line; with no useful read he stays set. Before, middle infielders leaned toward second on nearly every ball in play (play 86) | **Decided** (owner, 2026-12-01); built 2026-12-01 (agent-models §5.10). Q85 (owner, 2026-12-01): kept as built: every fielder leans the way his reads move the expected direction, so on a "pulled" read the corner outfielders lean toward the line | observations play 86 |
| D26 | **A tag at home takes 0.3 s longer (owner Q86, 2026-12-01).** A tag on a runner going home takes the catcher 0.55 s from securing the ball (0.25 s at the other bases): a long throw taken often off line, and a tag swept on a sliding runner. Runners and fielders know it. Unsourced; a measurement replaces it | **Decided** (owner, 2026-12-01); built 2026-12-01 (agent-models §6.4, `HOME_TAG_EXTRA_S`) | [extra-base race note](docs/calibration/2026-12-01-extra-base-race.md) |
| D27 | **League layer (owner, 2026-12-12): decisions L1–L28 in [docs/league-spec.md](docs/league-spec.md) §1.1.** 30 teams in two leagues of 15 (3 divisions of 5), MLB-style interleague; 162 games with MLB's series mix; 8-team playoffs; the human is manager and GM with per-job auto switches, no firing; an equal $100M hard cap, no revenue; cut players keep half of what is owed on the cap and enter free agency; rookie deals 3 years at the $0.5M minimum from big-league debut, clock forced at the 4th organization season; potential fixed at creation, development once a season, no rolls (D1); scouting fog with exact measurables; players-only trades first; one 20-man farm club per team with 60 real games (D3); no age-forced retirement; each CPU club's GM has his own personality (L28, owner, 2026-12-14); league state saved in one SQLite file per league with day-barrier commits and resume at the last pitch | **Decided** (owner, 2026-12-12) | docs/league-spec.md |
| D28 | **[Players create the play](#six-principles-for-physical-play).** Rust moves individual players in one world. The rules judge physical facts. Three.js shows the recorded play using the same contact surfaces. | **Decided** (owner, 2026-12-30, clarified 2026-12-31) | Clarifies D1–D4 and D8. [Remaining approximations](#2-architecture) and [Phase 5](#phase-5-in-live-games). |

---

## 2. Architecture

### What runs today

Rust can play an entire game without a renderer. It already checks whether the moving bat meets the moving ball. At first base it can credit a touch without knowing where the player’s shoe was.

| Action | What decides it today | What D28 still requires |
| --- | --- | --- |
| Pitch | [Pitcher](sim/crates/bb_agents/src/pitcher.rs) estimates the release point from height, arm slot, extension and pitch. [Motor execution](sim/crates/bb_agents/src/motor.rs) adds error before flight. | Move the throwing hand through release. Take the ball's initial state from that action and grip. |
| Swing | [Swing model](sim/crates/bb_agents/src/swing.rs) plans a 3D bat path with height-based reach limits. [Collision detection](sim/crates/bb_physics/src/contact.rs) tests the bat against the actual pitch. | Let the motion of the hands determine the actual path. Keep the collision and flight calculations. |
| Fielding | With `--physical-first-base`, Rust checks [eligible throws to first](docs/first-base.md#2-let-the-attempt-change-the-game) against the moving mitt and both bodies. Pocket entry starts closure. A deflection or clean miss leaves the ball live. | Extend physical receiving to pickups, short hops, other fielders and other game situations. These still use estimates of reach and placement. |
| Race to first | With physical receiving enabled, the [live race](sim/crates/bb_game/src/live/first_base_race.rs) sends timed shoe contacts, control and held tags to [rules](sim/crates/bb_rules/src/engine.rs). A catch off first can leave time for a return or tag. | Replace the 60 cm holder test and runner progress checks outside this first group of races. Verify every transition in playback. |
| Playback | On [measured first-base races](docs/first-base.md#3-verify-the-live-play-and-its-recording), Three.js draws Rust’s two bodies and the ball on the pitch clock. It reconstructs other players and older recordings from tracks and events. | Extend the measured motion through pickups, subsequent throws and other roles. |
| Contact surfaces | [Rust geometry v1](sim/crates/bb_game/src/body/geometry.rs) and the [Three.js reader](threejs/physical-geometry.js) share a 76.2 mm high bag and fitted cleats. The [game viewer](threejs/physical-model.js) uses that geometry during the race and compares visible surfaces at exact event times. | Preserve those checks as the collision shapes and visible players gain detail. |

### How a play should work

```mermaid
flowchart LR
    subgraph Sim["Rust • same with or without a viewer"]
        A["Read and decide"] -->|"attempt"| B["Move body and equipment"]
        B --> C["Resolve flight, contact and possession"]
        C -->|"observations"| A
        C -->|"timed facts"| R["Apply baseball rules"]
    end
    M["Manager orders"] --> A
    P["Player attributes"] --> A
    P --> B
    G["Shared physical geometry"] --> B
    G --> C
    R --> E["Event log → statistics"]
    C --> T["Optional recording"]
    R --> T
    T --> V["Three.js playback"]
    G --> V
```

**Live management.** The [launcher](docs/threejs-launcher.md) connects the browser to Rust. The manager gives [orders between plays](docs/data-formats.md#61-decision-points-and-timing). Rust can compute the next play before the viewer shows it. That preserves cause and effect as long as the players' actions produce the call.

**Background play.** Turning off recording may save time and space. It must leave decisions, movement, calls and statistics unchanged for the same build, seed, initial state and orders.

**Replay.** The recording is evidence of what that version simulated. An old recording may contain a catch marker but no glove position. Preserve the call, identify the missing evidence and fix the cause for future games.

---

## 3. Technology Stack

### 3.1 Choices

| Layer | Choice | Why |
| :--- | :--- | :--- |
| Sim core | **Rust** (stable, Cargo workspace) | One simulation for watched games, headless games and the command-line lab. |
| Deterministic math | `libm` crate (pure-Rust math functions); `f64` throughout | Same transcendental results on every platform. Rust never fuses multiply-adds implicitly. Together these make cross-platform determinism *achievable* rather than just hoped for. |
| Simulation and viewer | [FlatBuffers timelines](sim/schemas/timeline.fbs), [Three.js replay JSON](sim/crates/bb_game/examples/three_replay.rs) and [live orders](sim/crates/bb_league/examples/three_league.rs) | The browser consumes Rust exports. The native C ABI remains for the paused client and parity checks. |
| Presentation | **Three.js** | [Browser viewer](threejs/README.md) for the same game that runs headless. Unreal work is paused. |
| Debug visualization | **Rerun** (Rust SDK) | Log pitch trajectories, swings, beliefs, and fielder routes from the CLI and scrub through them in 3D, without involving the game engine |
| Persistence | SQLite (`rusqlite`) | Single-file saves, queryable stats |
| CLI | `clap`-based `sim-cli` | Cage lab, sweeps, games, seasons |
| Testing | [Focused Rust checks](docs/rust-testing.md) and [viewer checks](AGENTS.md#tests) | Test the physical play headlessly and check its playback separately. GitHub runs the full suites. |
| Calibration analysis | CLI writes Parquet/CSV; Python (`uv` + Polars + plotting) for notebooks and reports | Fast exploratory analysis; optional |
| Version control | Git and [pull requests](AGENTS.md#branching--git-workflow) | GitHub Issues tracks open work. |

### 3.2 Alternatives considered

Historical engine evaluation. The active viewer is Three.js. Sections 3.3 and 3.4 apply only to the paused Unreal project.

| Option | Verdict |
| :--- | :--- |
| C# core + Godot 4 (Pass 1's pick) | Fast to iterate and very AI-friendly (text scenes). But Godot's rendering and animation ceiling for realistic athletes is the "subpar engine" risk the owner wants to avoid, and a C# core only fits naturally in Godot or Unity. |
| C# core + Unity 6 | Capable middle ground, but it ties the core to Unity's runtime. Unreal has the higher ceiling and Unity has no compensating advantage here. |
| C++ core | Integrates natively with Unreal, but more memory and undefined-behavior hazards and a heavier build system. Rust has the same reach via the C ABI and is safer. |
| Bevy (Rust game engine) | Elegant, but no editor and an immature high-fidelity character pipeline. |
| Jolt/PhysX/Chaos for ball and bat | Rejected (D7). Unreal's Chaos may still drive *cosmetic* effects in presentation, like a dropped bat or a flying helmet. |

### 3.3 Hardware note (owner's machine)

The machine has an AMD RX 6700S/6800S-class GPU (8 GB, Vulkan via Mesa), 16 threads, and **14 GiB usable RAM**. Plenty for the Rust sim, Rerun, and simple Unreal scenes. **Epic recommends 32 GB for UE5 development.** The owner is not upgrading RAM for now, possibly later. Fedora is not one of Epic's primary test distros.

The following hardware notes document the paused Unreal project.

**Low-RAM working rules:**
- Use Epic's **precompiled Linux engine binaries**. Never build the engine from source, which is the most memory-hungry step.
- Cap Unreal build parallelism (`BuildConfiguration.xml`: limit parallel compile actions / memory per action) so compiles don't run out of memory.
- Keep the project minimal: no starter content, unused plugins disabled.
- Enable a generous swap/zram allowance as a safety net.
- Avoid running the Unreal editor, a C++ build, and large sim sweeps at the same time.

**M0 spike pass criteria:** editor opens and plays a capsule timeline smoothly (≥ 60 fps); an incremental rebuild of the client's C++ module completes without running out of memory in a few minutes or less; an edit → compile → play loop doesn't cause sustained heavy swapping.

### 3.4 Unreal usage rules (paused)

- Unreal presentation code lives in **C++**. Game logic lives in the Rust simulation. Blueprints only for thin visual wiring. Blueprint and animation-graph assets are binary and hard for AI to edit or review.
- Asset setup (materials, levels, animation-blueprint scaffolding) is scripted with **Unreal's editor Python API** where possible, so it is reproducible and diffable.
- Automated **screenshot and video capture** from scripted playback, so AI agents can visually check rendering changes.
- The sim runs off the game thread. Unreal never steps physics for gameplay.

---

## 4. Core Invariants

### 4.1 Beliefs versus world (enforces D1)

| Layer | May use probabilities? | Contents |
| :--- | :--- | :--- |
| **World** | **Never** to decide outcomes. Randomness only as noise on physical inputs: release angles, swing-plane error, glove-placement error, perceptual samples, bounce-surface normals. | Ball flight, contact, capture, arrival timestamps, fair/foul, strike-zone geometry |
| **Agents** (players, managers) | **Yes.** Beliefs, expected values, learned tables | "P(strike) = 0.62", "P(I beat the throw) = 0.4", run-expectancy tables |

- Agents receive only noisy **observations**. They never hold world-state types. This is enforced by the crate dependency graph (§15): `bb_agents` cannot depend on `bb_world`.
- Agents may use the *same physics equations* as internal prediction models, fed with their noisy estimates. Wrong inputs give wrong predictions, and that is how deception, misreads, and bad routes emerge.
- The official scorer's counterfactuals (hit versus error) are bookkeeping. They never change what happened.

### 4.2 Determinism

- **Guaranteed:** same build plus same seed gives the same game. Cross-platform identity is a goal supported by `libm` and the no-FMA policy. D9 specifies recorded timelines for durable replays.
- **Keyed counter-based RNG:** `rng(gameSeed, playIndex, agentId, purpose, subIndex)` (layout fixed in [data-formats.md §2.3](docs/data-formats.md#23-rng-key-layout)). Adding a random draw anywhere never shifts unrelated draws. Any single pitch can be re-run with one noise source changed.
- No hash-map iteration order in sim logic (use ordered maps or index vectors).
- Each game's seed derives from `(seasonSeed, gameId)`. League days run in parallel. Fatigue, injuries, and standings merge at day barriers.

### 4.3 Event sourcing

Every statistic (box score, leaderboard, Statcast metric) is a **pure function of the event log**. Nothing increments counters during simulation. New stats can be back-filled; accounting identities become simple tests (`PA = AB + BB + HBP + SF + SH + CI`); scorer fixes need no re-simulation.

The statistics engine (owner's ask, 2026-12-14) is specified in [docs/stats-engine-spec.md](docs/stats-engine-spec.md): the stat set, rate and advanced statistics with constants computed from the league itself, levels and splits, the cache in the league save, the viewers and queries, and how statistics feed the clubs' valuations and, later, managers' decisions.

---

## 5. Coordinates and Units

- **SI inside the sim:** m, kg, s, rad, rad/s. mph, ft, rpm only at UI and report boundaries.
- **Sim frame (right-handed, matches Statcast):** origin at the rear point of home plate at ground level; **+Y** toward the pitcher's rubber (18.44 m) and center field; **+Z** up; **+X** toward the first-base side (catcher's right).
- **Three.js** uses metres and maps `(x, y, z) → (x, z, −y)` once at the display boundary. Apply the same basis to orientations, velocities and cameras. See [playback design](docs/threejs-spec.md#playback-design).
- **Paused Unreal client** uses centimetres and maps `(x, y, z) → 100 × (y, x, z)`.

---

## 6. World Physics

> See [world physics](docs/physics-spec.md) for equations, parameters, sources and tests. D28 governs which movements supply the inputs to those equations.

### 6.1 Ball flight
- Track position, velocity and spin. Integrate gravity, drag and Magnus force. The [physics specification](docs/physics-spec.md#3-atmosphere) covers weather, air density, wind and the numerical method.
- Detect contacts along the path between samples. A miss leaves the trajectory unchanged. Seam-shifted wake is deferred.

### 6.2 Bat
- An axisymmetric profile along its axis `u` (knob → handle → taper → barrel → endcap), with mass, center-of-mass position, and moment of inertia `I_cm`.
- While a batter holds the handle, his grip and movement determine the bat pose and velocity (§8.3). Use `v + Ω × r` for the velocity at any point on the moving bat.

### 6.3 Bat-ball contact
- **Detection.** Find the first instant when the surfaces meet. The [current search](sim/crates/bb_physics/src/contact.rs) uses a window around the planned contact time. The planned time cannot guarantee a hit.
- **Impulse.** For the roughly 1 ms impact, approximate the bat as free. The normal impulse affects exit speed and the tangential impulse affects direction and spin. See [collision parameters](docs/physics-spec.md#82-bat-ball-parameters) and [Rust defaults](sim/crates/bb_physics/src/bat.rs).
- **Check.** Run the [cage sweeps](sim/crates/bb_game/tests/cage_m2.rs) to isolate timing, vertical offset and distance along the barrel. These tests start with a bat path. They cannot show that a player's joints could produce it.

- Foul tips and grazes emerge from large offsets. A bat-to-body contact while bunting or squaring is a hit-by-pitch rules question.

### 6.4 Field and stadium
- **Ground:** a height function (flat, plus mound cone and minor grading). Surfaces are regions (infield dirt, grass, warning track, foul territory), each with its own bounce COR, friction, rolling resistance, and roughness. Roughness sets a **small** random tilt of the bounce normal, the only source of bad hops.
- **Walls:** vertical polyline segments with height, padding COR, and a home-run rule for the top edge. **Foul poles** are cylinders. **Bases, rubber, plate** are simple solids. **Stands** are approximated by out-of-play volumes.
- Specialized analytic queries (sphere against plane, polyline, cylinder). No triangle mesh or bounding-volume tree in v1.
- **Bodies.** The current [hit-by-pitch check](sim/crates/bb_game/src/pa.rs) uses a single torso capsule. Derive contact shapes from the moving skeleton as the [player model](#0-purpose) reaches each action.

---

## 7. Player Attributes: Physical and Mental

Every attribute has a **physical or cognitive meaning, a unit, and one owning mechanism**. Attributes are added only when a mechanism needs one. The UI shows them on a 20–80 scouting scale (with scouting uncertainty later).

### 7.1 Physical (body and execution)
| Role | Attribute | Meaning | Mechanism |
| :--- | :--- | :--- | :--- |
| All | `Height`, `Mass`, `Handedness` (bats L/R/S, throws L/R) | m, kg | Zone bounds, reach, swing and throw templates |
| Pitcher | `ArmSpeed` | Fastball release speed | Release velocity |
| | `SpinCapacity` | Spin rate at a given speed | Arsenal spin |
| | `Command` | Release angular σ | Location noise |
| | `Arsenal[]` | Per pitch: speed ratio, spin axis, spin efficiency, own command | Pitch definitions |
| | `Extension`, `ArmSlot`, `DeliveryTime` | m, rad, s | Release point; perceived velocity; stolen-base timing |
| | `Stamina`, `Recovery` | Pitch budget before degradation; days to recover | Fatigue |
| Batter | `BatSpeed` | Peak sweet-spot speed | Swing profile |
| | `QuickHands` | Swing duration | Commit time |
| | `BatControl` | Swing-plane σ | Execution noise |
| | `Timing` | Temporal σ | Execution noise |
| | `Adjustability` | Mid-swing correction rate | Late swing changes |
| Fielder/Runner | `Speed`, `Acceleration`, `Agility` | m/s, m/s², turn rate | Movement |
| | `Reaction` | ms after contact | Fielding perception |
| | `Anticipation` | Reads of the pitch location and the swing before the ball is off the bat | The jump (agent-models §5.10; owner request 2026-11-12) |
| | `Hands` | Glove-placement σ | Capture |
| | `ArmStrength`, `ArmAccuracy`, `Transfer` | m/s, angular σ, s | Throws |
| Catcher | `Blocking` (pop time is derived from `Transfer` and `ArmStrength`) | Glove/body reach on balls in dirt | Wild pitches, passed balls; steals via transfer and throw |

### 7.2 Mental (perception, judgment, temperament)
| Attribute | Meaning | Mechanism |
| :--- | :--- | :--- |
| `Vision` | Precision of angular ball tracking | Batter observation noise (§8.1) |
| `SpinRecognition` | How quickly spin and seam cues reveal pitch type | Batter hypothesis posterior |
| `Discipline` | Calibration of the swing/take threshold to what the batter believes | Swing decision |
| `ReadSkill` | How fast a fielder's landing-point estimate sharpens | Fielder perception, routes |
| `JumpRead` | How early a runner detects the pitcher's commitment to home | Steal jumps, leads |
| `BaserunningIQ` | Accuracy of a runner's own arrival-versus-throw estimates; risk calibration | Advance/hold decisions |
| `FieldingIQ` | Accuracy of choosing a throw target and cutoff | Throw decisions |
| `PitchCraft` | How well a pitcher models the batter's expectations when sequencing | Pitch selection (§8.4) |
| `Composure` | How much perceptual and motor noise widen under perceived pressure | Noise scaling by leverage (§8.6) |
| `Adaptation` | How fast a batter's priors learn this pitcher's arsenal during a game | In-game learning (§8.6) |

Mental attributes act **only on beliefs and decisions**, or on noise scales, through physiological mechanisms. None of them flips an outcome directly.

---

## 8. Agents

The movement descriptions below give the intended behavior. Use the [implementation map](#2-architecture) to distinguish working mechanics from the joint and contact checks still needed.

### 8.1 Batter perception: a hypothesis bank
1. A **prior over pitch types** `π_k` comes from the pitcher's arsenal and usage by count, pitches already seen this at-bat and game, and the manager's sign. "Sitting on" a pitch deliberately sharpens the prior.
2. **For each hypothesis `k`:** from the noisy estimate of release state, predict the trajectory with type `k`'s expected spin, plus a Gaussian for within-type variation.
3. **Observations every ~10 ms:** angular ball position from the batter's eyes (σ from `Vision`); time-to-arrival from optical expansion (Weber noise); a spin cue (σ shrinks with `SpinRecognition` and viewing time).
4. **Posterior:** a Gaussian mixture over (plate x, plate z, arrival time).
5. **Commit** at about (estimated arrival − swing duration − decision latency). Swing or take uses P(strike), the expected value of contact at the aim point (§8.5), the count, and the manager directive, filtered through `Discipline`. **The aim point is the dominant mode, not the mean.** That is why tunneling works.
6. **After commit:** keep updating; adjust within limits or check the swing (§8.3).

Emergent results: tunneling, sitting on pitches, sequencing effects, the value of spin recognition, fooled check swings, and changeups playing off fastballs (perceptual anchoring through the velocity prior). Cost: tens of microseconds per pitch.

### 8.2 Pitcher execution
- Height, arm slot and extension guide the delivery. The ball starts its free flight at the throwing hand when the fingers let go. The grip and motion at that instant supply its position, velocity and spin.
- **Aiming inverse solve:** find release direction and speed so the *intended* pitch reaches the target, using a precomputed table plus Newton refinement.
- **Execution noise** on release angles, speed, spin rate, and spin axis. σ comes from `Command` and per-pitch command, and widens with fatigue and `Composure` under pressure.

### 8.3 Swing model
- The batter chooses when and where to try to meet the pitch. His stance, stride, hip turn, shoulders, arms and grip drive the swing. The contact window is a chance to hit the ball. It can pass without contact.
- **Timing profile** `s(t)` comes from `QuickHands` and `BatSpeed`.
- **Placement** `θ = (planeTilt, verticalOffset, reach, tStart)` describes intent. He can take an inside pitch out front and let an outside pitch travel deeper. His stance and joint limits constrain the reach he achieves.
- **Aim.** Use the perceived pitch and predicted arrival time to plan the swing. Test the resulting bat path against the actual flight (§6.3).
- **Noise:** Gaussian on θ from `BatControl` and `Timing`.
- **Adjustment:** θ moves toward the updated target at a bounded rate (`Adjustability`) until a cutoff 150 ms before contact (a parameter; owner Q105, 2026-12-03: Higuchi et al. 2016, Nasu 2018).
- **Check swing:** brake the phase rate before `s_abort`. Whether it counts as a swing is judged geometrically.
- **Bunt.** The [bunt model](sim/crates/bb_agents/src/bunt.rs) has a separate grip and bat path. Apply the same hand and joint constraints.
- The [swing equations](docs/agent-models.md#36-swing-model) describe the existing approximation. Check that the hitter can produce the path while maintaining his grip.

### 8.4 Pitcher decisions
- Choose (pitch type, target) to maximize *believed* value: learned run-value tables (§8.5) plus a model of the batter's current priors, with an entropy term to avoid predictability. `PitchCraft` sets how accurately the pitcher models the batter's expectations.
- Manager directives (attack the zone, work the edges, pitch around, intentional walk, induce grounders) reshape the target distribution.
- Pickoffs and step-offs are decisions against runner leads (M5).

### 8.5 Learned beliefs
Agents need beliefs such as "value of a slider low and away at 1–2" or "P(out) for this throw against this runner."
1. **Bootstrap** with hand-written heuristics.
2. **Learn tables from the sim's own Monte Carlo output**, offline, and ship them as data.
3. **Iterate** until roughly stable. Regenerate per league environment (M7).

This is allowed under D1 because the tables are beliefs. It also stops AIs from exploiting each other's blind spots forever.

### 8.6 Temperament and learning
- **Composure:** each agent perceives game leverage from its own beliefs. Noise scales widen by `(1 − Composure) × leverage`. This is physiological stress on execution, not a "clutch" outcome modifier.
- **In-game adaptation:** batters' priors and trajectory models for a pitcher improve with exposure, at a rate set by `Adaptation`. The **times-through-the-order penalty emerges** from this rather than being scripted. Pitch fatigue compounds it.

### 8.7 Fielders, runners, and coordination
- **Fielder perception:** after `Reaction`, a noisy estimate of the landing or intercept point that sharpens at a rate set by `ReadSkill`. Bad first steps and imperfect routes emerge from it.
- **Movement:** acceleration- and turn-limited kinematics toward the current estimate, re-planned at 20–50 Hz.
- **Capture.** The fielder moves toward his predicted interception point. Footing, body position and arm motion limit where his glove can go. Apply execution error to the attempt (§5.4 of the [agent model](docs/agent-models.md#54-capture)). Check the moving ball against the actual pocket, rim and body. A deflection keeps the ball live. A catch requires control.
- **First base.** A step and a lean can bring the glove closer to the throw. Check possession and actual contact with the bag separately. A receiver pulled off first has to get back or tag the batter-runner in time.
- **Throws.** A fielder aims at his estimate of where the receiver will be. His transfer, footing and arm motion affect release. `ArmAccuracy` and a rushed transfer affect execution. The receiver must intercept the resulting flight.
- **Coordination.** Players use their own reads and calls to choose who fields the ball, backs up, covers a base or cuts off the throw. See [defensive coordination](docs/agent-models.md#57-defensive-coordination).
- **Runners:** leads and secondary leads; jumps read from the pitcher's move (`JumpRead`); advance or hold from their own noisy arrival-versus-throw estimates (`BaserunningIQ`); tag-up and halfway decisions; base-coach sends under the manager's aggressiveness setting.

---

## 9. Rules, Umpire, Scorer

**League rules:** universal DH; classic extra innings (D10); defensive shifts allowed (D16); three-batter minimum for relievers (D17).

Three-batter-minimum details: a reliever must face three batters or finish the half-inning before being removed, except for injury (once injuries exist). It is enforced by the rules engine's substitution legality check, arrives with substitutions in M6, and is respected by the AI manager's bullpen planning.

**v1 scope (M4):** balls and strikes (D11 zone); fouls including two-strike fouls and foul tips; walks; strikeouts; uncaught third strike; hit by pitch (body capsules plus a simple evasion reaction); fair/foul; force and tag outs; caught flies with tag-up; runs including time plays on third outs; inning and game flow; extra innings; ground-rule doubles; home runs; substitution legality including the DH.

**M5 additions:** infield fly, balks (if pickoff moves exist), catcher's interference, obstruction basics.

**Deferred:** appeals, batting out of order, manager challenges, pitch clock. Pacing is a presentation concern; the sim has no clock between pitches.

**Testing:** a **scenario corpus** of data files, each a scripted event sequence plus the expected resulting state. The rules state machine is tested with no physics involved.

**Official scorer:** hits versus errors versus fielder's choice via counterfactual thresholds (e.g. would an ordinary clean play have retired the runner?), plus full Statcast-style telemetry: exit velocity, launch angle, spray, spin, induced vertical/horizontal break, contact offset, hang time, sprint speed, throw speed, route efficiency.

---

## 10. Manager Layer (primary experience, D12)

### 10.1 Levers
Every lever adjusts **agent decision policies**, never physics.
- **Pre-game:** lineup, defensive alignment, starting pitcher, bench and bullpen roles.
- **Pitching:** normal, attack the zone, work the edges, pitch around, intentional walk, induce grounders, pickoff/step-off, mound visit.
- **Batting:** normal, take, patient, ambush (sit on a pitch), protect, elevate, sacrifice bunt, hit-and-run, safety and suicide squeeze.
- **Defense:** infield (normal, corners in, all in, double-play depth, guard lines, full shifts); outfield (shallow, normal, deep, no-doubles, shade left/right).
- **Running:** straight steal, delayed steal, base-coach aggressiveness.
- **Bullpen:** **physical warm-up**. Relievers need simulated time and pitches to go from cold to ready, and overwarming tires them. Plus pinch hitters, pinch runners, double switches.

### 10.2 Live pacing modes
Watch every pitch ↔ watch balls in play and high-leverage pitches only ↔ sim to end of half-inning, to a chosen inning, or to the end of the game. All modes run the same simulation.

### 10.3 Causal play explanations (core feature)
Timelines record agent belief snapshots, so the game can explain **why** a play happened:

> "Read fastball (78% at commit). The slider broke 11 cm under his swing plane; topped to short, 71 mph."

> "The center fielder's first step was in. The initial depth read was 9 m short, cost about 0.4 s, and the ball landed 1.2 m past his reach."

This makes the physical depth visible, and shows the manager whether tactics worked.

### 10.4 AI manager
Uses the identical command API. Driven by win- and run-expectancy beliefs (§8.5), matchup and archetype reasoning, observed fatigue, and personality profiles (analytics-driven, small-ball, quick hook).

---

## 11. League and Season (secondary)

**Specified in [docs/league-spec.md](docs/league-spec.md) (D27), which governs the league layer.** The sketch below is kept for history.

A procedural world generator (league, divisions, schedule, **parametric ballparks** with dimensions, wall heights, foul territory, altitude, and surface speed, giving emergent park factors, and correlated player populations); multi-day fatigue and recovery; SQLite saves; standings, leaderboards, player cards; a parallel day-slate simulator; regenerated learned-belief tables per league. **Injuries (D18, after M8)** must be physically grounded, never a random injury roll. Sketch: each player has a hidden physical *tissue tolerance* set at generation. The sim accumulates physical load (pitch counts and high-effort pitches, sprint and collision loads, hit-by-pitch impact energy). An injury occurs when load crosses that tolerance. The uncertainty lives in the hidden attribute, the same way the rest of the game keeps randomness in noise on inputs. Fatigue tracking from M6 should therefore record cumulative physical load in a form this model can use later.

---

## 12. Presentation

- **Replay.** Interpolate recorded motion at the display rate. Preserve the order and timing of release, contact, possession and base touches. A replay can explain a call. It cannot change the call.
- **Player bodies.** Each player keeps his proportions through the play and across camera distances. Equipment follows the body. A held ball follows the grip until release.
- **Contact surfaces.** Version the shared geometry with the recording so a new sculpt cannot change the appearance of an old touch. Compare the posed meshes with Rust in the [same coordinate frame](#5-coordinates-and-units). Test both contact and clearance at asset import and in playback. Checking joint positions alone would miss an oversized shoe.
- **Movement.** Use joint rotations and footwork to reproduce the player’s action. Keep contacts consistent with joint limits and simultaneous constraints. If a recording asks for an impossible pose, report the discrepancy with the player, time and measured gap.
- **Cameras:** broadcast center-field and behind-plate views, a tracking camera on balls in play, a replay director.
- **Overlays:** Statcast panel, pitch tunnels, spin axes, swing path, fielder routes, explanation cards (§10.3).
- **Manager controls.** See the [viewer guide](threejs/README.md) for the current interface.
- **Audio (M8):** bat crack driven by exit speed and sweet-spot offset; crowd reacting to leverage.

---

## 13. Calibration and Verification

### 13.1 Two separate targets
| Tier | Must match reality? | Examples | Method |
| :--- | :--- | :--- | :--- |
| **A. Physics validation** | **Yes** | Pitch break versus spin; carry (100 mph / 30° / 2500 rpm reaching 406 ft in 5.6 s, Nathan's reference case); q ≈ 0.2 at the sweet spot; spin versus undercut | Golden tests against Nathan's trajectory calculator and published collision results. **Tested, never tuned toward stats.** |
| **B. Playability envelope** | **No.** Distinct league allowed; must still be watchable baseball | Runs/game, K%, BB%, batting average on balls in play, HR/game, steals, errors, pitches per game | Tuned **only** through ability distributions and noise scales |

### 13.2 Method
- A small set of **global knobs**: perceptual noise scale, command scale, swing-plane scale, fielder reaction scale, bat-speed distribution.
- `sim-cli sensitivity` varies one attribute at a time and compares grades 30, 50 and 70 on paired seeds. It reports the slope and flags a change in the wrong direction.
- If no knob setting reaches the envelope, **a model is wrong**. Fix the model; never add a fudge factor.

### 13.3 CLI lab

From `sim/`, build with `cargo build --locked -p bb_cli --no-default-features` to skip the optional Rerun visualizer. Use `target/debug/sim-cli --help` to see the available commands. For example, `target/debug/sim-cli game --seed 1` runs one game with no viewer. [Choose a measurement](docs/calibration-targets.md#91-run-types) for the question under test. The cage isolates contact with perfect pitch knowledge. Use `pa` to include the batter's perception and decision.

### 13.4 Performance budget

The original goal was 200 ms per headless game on one core. The [December 14 measurement](docs/calibration/2026-12-14-game-speed.md) was about 1.5 seconds on a cloud core. Measure the cost of each new movement calculation with recording off. Use the same contact checks in background and watched games.

---

## 14. Roadmap

### First test · a wide throw to first

**Can the first baseman control the throw and touch the bag at the same time?** This one play exercises the legs, trunk, arms, glove, ball, runner and rules. It also gives us a way to tell a simulation improvement from a better picture. [GitHub Issues](https://github.com/npatricksmith-oss/3d-baseball/issues) tracks work and priorities.

**Live play at first.** [Step 1](docs/first-base.md#1-start-before-the-throw) runs both bodies on the game clock from bat contact. In games that select [Step 2](docs/first-base.md#2-let-the-attempt-change-the-game) before the first pitch, their actions decide the initial race on direct throws to the first baseman after a fair grounded ball with the bases empty. The original drills and exhibition comparison remain separate diagnostics.

**Phases 1–4 · completed in isolation.** The [first-base drills](docs/first-base.md) cover reach, footwork, glove contact, two moving players, collisions, balance, recovery and the decision to leave first or try a swipe tag. The [play inspector](docs/play-inspector.md) shows their recorded movement. Those drills remain useful for testing individual mechanisms.

**Existing baseline.** The `take_wide_throw_at_first` helper in [live.rs](sim/crates/bb_game/src/live.rs) measures distance from first. It stops at the catch, fails on a miss and does not advance the runner. The experiment reuses both throw distances and speeds, follows a loose ball and continues through the race.

Run the two current checks from `sim/` to see what the distance model covers.

```sh
cargo test --locked -p bb_game --lib -- \
  first_baseman_keeps_his_foot_on_for_a_throw_only_the_stretch_can_reach \
  first_baseman_leaves_for_a_throw_beyond_his_stretch
```

### Phase 5 in live games

**Goal.** Give the existing first baseman and batter-runner physical bodies inside the live Rust game. The game advances from one sequence of physical events and rulings. The physical result can change the inning and everything that follows.

**Baseline collected.** The [exhibition comparison](docs/first-base.md#phase-5--throws-from-exhibition-games) captured 393 throws in 24 games. The separate model could attempt 16, with one catch and 15 misses. It used one observation, a fixed stance and an estimated sprint. The live receiver kept watching. He was still approaching or braking on 202 of 242 otherwise eligible throws. Use these differences to find missing capabilities. Judge progress by the range of live plays explained by physical evidence.

The [implementation plan](docs/first-base.md#phase-5-implementation-plan) breaks the work into four steps.

1. **Live movement and geometry implemented.** Rust advances the two active players’ bodies from contact, including approach, turns, support and the receiver’s reach. The [live sample](docs/first-base.md#1-start-before-the-throw) now covers all 242 initial races in the baseline, including the 202 moving starts. The diagnostic recording includes the geometry used for those poses. No physical catch or out is inferred from a sampled distance.
2. **Physical decisions available for the initial race.** Use `--physical-first-base` for a full game or batch. The live inspector export enables this choice for the whole game. Keep the launcher and leagues on their existing rules until scoring and playback have been checked. Select the direct throw at release. Glove contact, possession, touches and tags determine what [the rules](docs/rules-spec.md#55-tags-and-touching-bases) can call. A loose ball can lead to a recovery, advance, award or later throw. Inspect [the measured effects and remaining approximations](docs/first-base.md#2-let-the-attempt-change-the-game) before expanding the scope.
3. **Inspect the recorded race.** The [whole-game export](docs/play-inspector.md#inspect-an-actual-game) carries optional [physical evidence](docs/data-formats.md#53-tracks) for each eligible pitch. Three.js and the inspector can stop between ticks with the ruling hidden. Compare Rust’s distances with the rendered meshes before, at and after contact. Older recordings still use reconstructed poses.
4. **Expand coverage.** Count every throw to first and document which cases still use an approximation. Extend to other approaches, backhands, short hops, covering fielders, relays and additional runners. Index the recorded plays by game, inning and pitch so an entire game can be inspected as coverage grows.

**Acceptance checks for each live case**

| Vary the throw while holding the starting situation fixed | What the test must be able to show |
| --- | --- |
| Within reach with a foot planted | Control and bag contact overlap. Moving the runner's arrival across that instant changes the call. |
| Reachable only by stepping off | The catch alone cannot retire the runner. The first baseman can still reach the bag again or tag the runner in time. |
| Beyond his reach | A clean miss leaves the ball in flight. A glancing contact may deflect it without giving him possession. |

**Check both sides of the play.** Vary reach, throwing side and arrival time. Include a foot that lifts just before control and a foot that lands just after control. Verify identical game logs with recording on and off for the same build and inputs. Compare gameplay changes across builds using [both calibration sets](docs/rust-testing.md#when-gameplay-can-change). Explain changed outcomes from the physical evidence.

**Implementation choices remain open.** The [body research](docs/research/body/README.md) covers joint ranges, segment dimensions and strength. D28 specifies what determines contact. It leaves the method for solving joint motion and the number of simulation bones open.

**Then reuse the same body.** Extend it to other catches, tags and running, to throwing and pitching from the hand, and to a two-handed swing. Keep perception, decisions, execution errors, free flight, bat collision and scoring wherever they already model the right part of the play.

### Original milestones

M0–M8 describe the original scope and exit criteria. Features from several milestones run together today. The old M4 term “walking skeleton” meant an end-to-end game. It said nothing about simulating bones and joints.

| Milestone | Scope | Exit gate |
| :--- | :--- | :--- |
| **M0: Foundations** | Cargo workspace and schemas (§15), keyed RNG (`sim/crates/bb_math/src/rng.rs`), deterministic event log (`sim/crates/bb_schema/src/log.rs`), and the [Unreal spike](docs/unreal-spike.md). | Deterministic event-log hash across runs. The offscreen spike passed; the desktop portion of §3.3 and formal D6 sign-off were tracked in the [November task list](docs/archive/TASKS-history-2026-11.md) (Unreal is paused). |
| **M1: Pitch flight** | RK4 flight (`FlightEnv::step`), pitch shapes and aim solve (`sim/crates/bb_physics/src/pitch.rs`), release noise (`motor::execute_release`), and Rerun pitch/tunnel views (`sim/crates/bb_cli/src/pitch_lab.rs`). | Tier A pitch goldens; fastball and slider visibly share early flight. |
| **M2: Bat and contact** | Swing, swept contact, impulse collision and batted-ball flight. Timing, placement and reach sweeps are in `sim/crates/bb_game/tests/cage_m2.rs`; the [M2 contact map](docs/m2-contact-map.md) is a historical baseline. | Tier A collision tests; early pulls, late goes opposite field, undercut gives backspin, overcut gives topspin, and off-barrel contact is weak. |
| **M3: Batter vs pitcher** | Hypothesis-bank perception, swing/take, check swing, heuristic pitch selection and adaptation (`sim/crates/bb_game/src/pa.rs`); CLI cage, sensitivity and archetype reports. | Keep distinct archetype profiles, monotonicity, rough Tier B plate-appearance bands and the performance budget. [`sim` issues](https://github.com/npatricksmith-oss/3d-baseball/issues?q=is%3Aopen+label%3Asim) track composure ([#332](https://github.com/npatricksmith-oss/3d-baseball/issues/332)), dead attributes and calibration gaps. |
| **M4: Full game** | `Game::step_pitch` ties fielding, running and rules to the event log and box score. Watch in [Three.js](threejs/README.md) or run from the CLI. | End-to-end play, accounting over 1,000 games and owner review of watchability. |
| **M5: Deepen the field** | Bounces, rolls and wall caroms use `bb_physics::ground::batted_path`. `bb_game::live` handles fielding, relays, cutoffs, leads and tag-ups. [`sim` issues](https://github.com/npatricksmith-oss/3d-baseball/issues?q=is%3Aopen+label%3Asim) track the mound, surface layout, catcher, running and rules work. | 10,000 balls in play, no stuck states; routine-play success above threshold; error and extra-base rates in envelope |
| **M6: Live management** (primary experience) | Command API; human manager HUD; AI manager; pacing modes; fatigue; bullpen warm-ups; substitutions; causal explanations; first learned-belief tables | Human-vs-AI game is fun to manage; A/B sims show each tactic changes outcomes in the expected direction |
| **M7: League** (spec: docs/league-spec.md, build steps B0–B9) | Generator, schedules, parametric parks, recovery, saves, standings, leaderboards, parallel seasons, per-league belief tables | Full season playable; managed live games interleave with instant background days |
| **M8: Presentation** | Player appearance, playback of recorded poses, broadcast cameras, replays and audio | Owner review of the picture and motion against the recorded play |

**Originally deferred past M8** — seam-shifted wake, human-umpire mode and framing, further gameplay effects of swing styles, evolving mechanics, scouting inferred from behavior, injuries and online human-vs-human play. [Weather and wind](docs/physics-spec.md#3-atmosphere) are already in the simulation.

---

## 15. Repository Layout

```text
3D Baseball/
├── PLAN.md                         # this file
├── docs/
│   ├── physics-spec.md             # equations, parameters + citations, golden cases
│   ├── agent-models.md             # perception, swing, decisions, learned beliefs
│   ├── data-formats.md             # event log, PlayTimeline, commands (FlatBuffers)
│   ├── calibration-targets.md      # Tier A values, Tier B envelopes
│   ├── rules-spec.md               # rules FSM, umpire, scorer, scenario corpus
│   ├── stats-engine-spec.md        # stat set, advanced stats, league constants, viewers, decisions
│   └── archive/                    # earlier plan passes
├── sim/                            # Cargo workspace
│   ├── schemas/                    # *.fbs
│   └── crates/
│       ├── bb_math/                # vectors, units, keyed RNG, libm wrappers
│       ├── bb_physics/             # PURE models: flight, bat profile, collision, surfaces
│       ├── bb_observe/             # observation types (the only window agents get)
│       ├── bb_world/               # true world state + resolution (uses bb_physics)
│       ├── bb_agents/              # players + managers (bb_physics, bb_observe; NOT bb_world)
│       ├── bb_rules/               # rules FSM, umpire, scorer
│       ├── bb_game/                # orchestrator: world <-> agents <-> rules, timeline recorder
│       ├── bb_stats/               # event log -> box scores, player lines, rates, league constants
│       ├── bb_league/              # generator, schedule, season runner, SQLite
│       ├── bb_schema/              # generated FlatBuffers types and log support
│       ├── bb_ffi/                 # native client interface and parity checks
│       └── bb_cli/                 # sim-cli (+ Rerun logging)
├── threejs/                        # active browser viewer, manager controls and league screens
├── bin/                            # launchers, viewer bridge and project checks
├── saved-plays/                    # recorded examples for replay and inspection
├── analysis/                       # calibration studies and reference checks
└── client/                         # paused Unreal project
```

The `bb_agents` ↛ `bb_world` dependency rule makes D1's belief/world split a **compile-time guarantee**.

---

## 16. AI-Driven Development Workflow

- **Every change must be checkable headlessly:** unit, golden, property, and snapshot tests; CLI distribution reports; viewer footage for motion checks as described in [AGENTS.md](AGENTS.md).
- **[GitHub Issues](https://github.com/npatricksmith-oss/3d-baseball/issues) is the live to-do list.** Close an issue with `Fixes #<N>` in the pull request that finishes it.
- **This decision log is binding.** Reopening a decided item requires the owner.
- **Specs before code** for the risky subsystems (§19). Implementation then follows the spec, and tests come from the spec's golden cases.
- **Small milestones with explicit exit gates.** The owner reviews at gates, not line by line.

---

## 17. Risks

| Risk | Likelihood | Impact | Mitigation |
| :--- | :--- | :--- | :--- |
| Emergent stats land outside the playability envelope | High | High | Tier A first; sensitivity elasticities; unreachable envelope means a model bug (§13.2) |
| Manager choices feel weak or opaque | Medium | **High** (primary experience) | A/B tactic gates at M6; causal explanations (§10.3) |
| Viewer hides an impossible play | High | High | Check movement with the screen off. Compare the recorded contacts against the rendered grip, glove and cleats. |
| Body calculations slow down seasons | Medium | High | Measure cost per headless game alongside contact accuracy (§13.4). Keep the same physics when skipping playback. |
| AI-vs-AI degenerate strategies | Medium | Medium | Sequence-aware priors; iterated learned tables (§8.5) |
| Statistical fallbacks creep in | Medium | High | Compile-time crate split; review rule "every outcome traces to geometry or a timestamp" |
| Scope | High | High | Prove a single play from decision through replay before expanding to other actions (§14). |
| Replays drift as code changes | High if done naively | Medium | Store timelines (D9) |

---

## 18. Open Questions

See [GitHub Issues](https://github.com/npatricksmith-oss/3d-baseball/issues) for pending decisions and checks (label `needs-decision`).

## 19. Specifications

- [Physics](docs/physics-spec.md), [data formats](docs/data-formats.md), [agent models](docs/agent-models.md), [calibration targets](docs/calibration-targets.md), and [rules](docs/rules-spec.md).
