# 3D Baseball design guides

## Change of direction — simulate the players, then score the play

**Put players with different bodies, skills and judgment on a 3D field and watch them play baseball.**

**What happens on the field determines the outcome.** Never pick a result and work backward to make the players act it out.

## How to read these documents

Start with [the owner’s decision in the master plan](../PLAN.md#0-purpose). It applies to watched games, background games and replays. Older specifications describe parts of the game at different stages of development. Where they conflict with this direction, the decision governs.

| Question | Where to look |
| --- | --- |
| What does each player see, decide and try to do? | [Player decisions and skills](agent-models.md) |
| How does each player move his body, bat and glove? | [Player movement](player-visuals.md) and [throwing](baseball-throw.md) |
| Where does the ball go after release, contact or a bounce? | [World physics](physics-spec.md) |
| What call follows from the actual sequence of touches and possession? | [Baseball rules](rules-spec.md) |
| What does the game record and what does the viewer show? | [Data formats](data-formats.md) and [Three.js viewer](../threejs/README.md) |

## A test for any proposed design

Imagine the same fly ball with two different center fielders. One reads it early and gets his glove under it. The other takes a false step and arrives late. **Can the ball fall untouched in front of the second fielder?** Trace the difference from the read to the first step, the route, the reach and the position of the glove as the ball passes. A design that guarantees both catches before either player moves fails this test.
