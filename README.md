# 3D Baseball

**Put players with different bodies, skills and judgment on a 3D field and watch them play baseball.**

You manage the club. The players read the play and decide how to act. The same Rust simulation runs whether you watch in Three.js or skip ahead through a league day.

## What decides the play?

A throw pulls the first baseman toward right field. Can he secure the ball while keeping a foot on first? If he has to step off, can he get back or tag the runner in time?

**Today**, Rust simulates the throw, the race and the call. It estimates how far the fielder can stretch and uses his distance from the bag to credit a touch. Three.js draws his feet and glove from the recording. The cleat you see can disagree with the call.

**The goal** is for Rust to move that player's skeleton, with fixed bone lengths and limited joints. To get the out at the bag he must control the ball and touch first before the runner arrives. If he misses the throw, the ball stays live. The call should make sense even with the screen off.

[What Rust simulates today](PLAN.md#2-architecture) · [Watch the footwork in the play inspector](docs/play-inspector.md) · [Run the Rust skeleton test](docs/first-base.md) · [Owner decisions](PLAN.md#1-decision-log)

## Start here

| I want to… | Where to start |
| --- | --- |
| Watch a game or manage a club | [Three.js launcher](docs/threejs-launcher.md) · [Try a scheduled game](docs/threejs-launcher.md#try-a-scheduled-game) |
| Run the viewer from source | [Viewer setup and controls](threejs/README.md#run-the-viewer) |
| Run a game without graphics | From `sim/`, run `cargo run --locked -p bb_cli --no-default-features -- game --seed 1` |
| Understand or change the game | [Design guides](docs/README.md) · [Contributor instructions](AGENTS.md) · [Open work](https://github.com/npatricksmith-oss/3d-baseball/issues) |
