# 3D Baseball

## Change of direction — simulate the players, then score the play

**Put players with different bodies, skills and judgment on a 3D field and watch them play baseball.**

**What happens on the field determines the outcome.** Never pick a result and work backward to make the players act it out.

Every player occupies space on the same field as the ball, the bases, the ground, the walls and the other players. Each player reads the play, makes a decision and moves within the limits of his own body.

- **Pitch.** The pitcher drives off the rubber and turns his body. The ball leaves his hand where and when he lets go. Its speed, direction and spin at release shape its flight.
- **Swing.** The batter decides whether to swing. His hands carry the bat. Contact depends on where the bat and ball are at the same instant.
- **Field.** The fielder reads the flight, runs, plants and reaches. His glove goes where his hand goes. If the ball passes beyond his reach, it keeps going.

**The throw to first is wide.** Can he keep a foot on first and still catch it? His reach, footwork and timing decide. If he steps off to secure the ball, he still has to touch the base or tag the batter-runner in time for the out. Stretching his arm to preserve an out would erase the play we want to see.

This is the design goal for the simulation and the viewer. Some existing systems still approximate these movements. The [owner’s decision in the master plan](PLAN.md#0-purpose) takes precedence wherever older designs conflict.

[Read the design guides](docs/README.md) · [Run the Three.js viewer](threejs/README.md#run-the-viewer) · [Contributor instructions](AGENTS.md)
