# Infielders under control on routine grounders (2026-12-22, #308)

Nathan reported that fielders reach a grounder at full run and then stand still to throw. He asked for the fix after the viewer's catches were redone (#607): at a full run, moving across, a fielder can only use one hand.

## Why they ran flat out

An infielder chose the take that got the ball to the base soonest. Slowing from 6 to 3 m/s costs about 0.16 s, so he never did it, even with a second to spare on the batter. Then he braked to a stop while he got set.

## What he does now

- With time to spare, he waits for the hop that lets him slow to about 2.5 m/s. "Time to spare" means a set throw still beats the runner by 0.25 s, the same safe margin that already lets him ease his throw.
- On slow rollers, close plays and most double-play balls he charges as before.
- He steps toward the base while he gets set, at 1.5 to 3.0 m/s, and lets go moving.

The rules are in agent-models §5.2 ("Under control") and §5.5 ("Stepping into the throw").

## Results

Grounders fielded and thrown by the first, second and third basemen and shortstop, 16 whole games (seeds 1–16), 10th/50th/90th percentile:

| | Before | Now |
|---|---|---|
| Speed at the take, m/s | 3.3 / 5.4 / 6.9 | 2.3 / 3.4 / 6.1 |
| Taken faster than 4 m/s | 75% | 36% |
| Speed at the release, m/s | 0.0 / 0.9 / 3.3 | 1.3 / 2.2 / 3.1 |
| Let go at under 1 m/s | 52% | 6% |
| Take to release, s | 0.63 / 0.93 / 1.33 | 0.77 / 0.90 / 1.33 |
| Ahead of the batter at first, s | 0.34 / 0.61 / 1.14 | 0.34 / 0.55 / 1.08 |

In the viewer, grounders picked up with two hands and thrown went from 180 of 283 to 216 of 291.

Full games, 300 per set, seeds 0 and 1000, with the two parts apart:

| | Runs/team-game | GB hit rate |
|---|---|---|
| Before | 3.34 [3.38] | .222 [.217] |
| Slowing only | 3.40 [3.46] | .219 [.216] |
| Slowing and stepping (built) | 3.26 [3.45] | .213 [.211] |

Slowing costs no outs. Stepping brings him a metre or two nearer the base before he lets go, which gets a few more. About .24 of MLB grounders are hits, so this moves the game a little further from it. The change is about as large as the noise between sets.

## Open

- The 2.5 m/s has no source beyond coaching ("Slow down the last two steps before fielding").
- About a third of thrown grounders are still taken faster than 4 m/s: balls at the edge of his range, slow rollers and double-play balls.
