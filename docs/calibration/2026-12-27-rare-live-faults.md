# Rare faults in live plays (2026-12-27, #173, #174)

**Result.** The [review of live plays of 2026-11-14](../reviews/2026-11-14-codex-live-play-review.md) left ten smaller findings open. Five were already right on main. The other five are corrected here. Runs do not change.

## 1. What was wrong

| Finding | Before | Now |
| --- | --- | --- |
| P2-1: a throw that bounces into the dugout | It was alive until it came down inside, up to 0.5 s later. In that time a runner could still score or be put out | Dead as it goes over the edge of the field |
| P2-4: noise of a bounce after a ball met a wall | The next path of the ball could use the same random numbers again | Each contact has its own |
| P2-5: an infielder tries for an out, is too late, then throws the ball away | Two bases from the time of the pitch | Two bases from the time of the throw. The try was the first play ([OBR 5.06(b)(4)(G)](https://mktg.mlbstatic.com/mlb/official-information/2026-official-baseball-rules.pdf)) |
| P2-8: a ball out of play ends the game with the bases loaded | Only the winning run moved | The batter and each forced runner get one base (OBR 5.08(b)) |
| P3-1: a throw waits for the thrower's set-up | One tick (1/60 s) too long at some times of the play, from rounding | The same number of ticks at each time |

## 2. Effect on games

600 games of average players (seeds 0 to 599), main 93294fd0 against this change:

| | Before | After |
| --- | --- | --- |
| Runs a club in a game | 4.768 | 4.777 (paired difference +0.008 ± 0.010) |
| Balls in play and fouls hit, all games | 51,734 | 51,746 |
| Throws out of play | 16 | 17 |

- 322 of the 600 games differ in at least one fact of a play; one tick (P3-1) is enough for that. Five have another score.
- All 16 throws out of play had bounced first, so P2-1 touched each of them: about one in 37 games.
- P2-5 and P2-8 are rarer than these games can count. Scenarios awards-025 to 027 hold them.

## 3. A fielder's read at the edge of the dirt (#174)

A fielder works out how sure he is of a rolling ball by moving his estimate a tenth of a millimetre each way. Beside an edge of the dirt, one of these rolled on the grass, and his doubt of the ball's speed jumped from 0.28 to 9.8 m/s for one step. Now all of them roll on the ground under his estimate (`Track::roll_to`, test `an_edge_of_the_dirt_does_not_shake_his_estimate`). The 600 games above do not have this change; the review put it at about one crossing in 10,000.
