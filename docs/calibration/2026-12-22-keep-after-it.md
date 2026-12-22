# An infielder keeps after a ball he might get (2026-12-22, #158)

Nathan's ruling on play 86 ([fielding-decisions note §5](2026-11-30-fielding-decisions.md)): "yes he must dive if he thinks he might get it." Before, an infielder whose read put the ball just past his dive stopped where he stood.

## What he does now

- He works out, from his own read of the ball and his own running, how near his glove comes to it at full stretch.
- He knows that his reads are not exact. If he gives himself at least a 20% chance, he runs at the ball's line and dives as it passes.
- He leaves a ball that he thinks is hopeless, a ball that he can run down on his feet, and a ball that another infielder fields.
- A missed dive costs him 1.5 s on the ground, as before, so he is later to his next job.

The rule is in agent-models §5.3, "Keeping after a ball". The code is `sim/crates/bb_game/src/live/keep_after.rs`.

## How far off his reads are

50 games (seeds 5000–5049). Each infielder's estimate of how far short he comes, against the same estimate on the ball's true path, for balls within 3 m of his full stretch with no play for him in the infield:

| Time to go (s) | Half the 16–84% spread (m) |
|---|---|
| 0.3–0.5 | 0.19 |
| 0.5–0.75 | 0.53 |
| 0.75–1 | 0.99 |
| 1–1.5 | 1.50 |
| 1.5–3 | 2.15 |

About 1.2 m for each second to go (`PASS_SIGMA_MPS`). This is measured in the game, not in real fielders.

The 20% (`MIGHT_GET_P`) has no source. The number of dives does not depend much on it. In 60 games the second baseman dove 0.90, 0.88, 0.82 and 0.63 times a game at 10, 20, 30 and 50%.

## Results

Balls that went by an infielder who had started for them (`keep_after_probe`, 50 games from seed 1000):

| Passed him at | Balls before | He dove | Balls now | He dives |
|---|---|---|---|---|
| 1–2 m | 15 | 12 | 18 | 17 |
| 2–3 m | 13 | 3 | 28 | 24 |
| 3–4 m | 14 | 0 | 15 | 8 |
| 4–5 m | 17 | 0 | 14 | 1 |
| 5–6 m | 21 | 0 | 20 | 0 |

Dives (`dive_probe`, 300 games, seeds 1000–1299):

| | Before | Now | Real games (SIS) |
|---|---|---|---|
| All, a game | 1.7 | 3.1 | about 2 to 3 (our estimate) |
| Shortstop, a game | 0.39 | 0.68 | 0.44 |
| Shortstop, ball in the glove | 52% | 35% | 22% are outs (not the same measure) |

The SIS figures and links are in the [dive-rate note](2026-11-13-dive-rate.md).

Full games: runs 3.55 → 3.34 [3.49 → 3.38], ground-ball hits .235 → .222 [.224 → .217], MLB about .24. He now also gets to balls near the end of his full dive. His plan counts only 0.6 of the dive, so he left those before.

## The viewer

A dive that did not get the ball was never drawn: the viewer knew only dives that ended with the ball in the glove. The exporter now lists the others (`missedDives`), and the player lays out, stays down and gets up.

The changed games also showed an older drawing fault: on a scoop on the run, the glove arm went through the rising knee in some plays (`defense.js`). The elbow now tucks inside that knee. In 346 pickups from 36 games none goes through. In one play (seed 34, inning 2, play 47) that elbow still moves too fast for one frame.

## After the merge

The automatic review of PR 585 found that, with a force at second, a middle infielder judged his partner's chance with the partner's private dive clock. Now he uses only what he can see (`seen_pass`), and a test holds it. 600 games gave the same statistics as before. Two tests that needed one particular ball now check every matching ball.

## Open

- Infielders dive more often than SIS counts, and ground-ball hits are now about .02 below MLB. The sim's lunge on the run is generous ([reach-and-dive note §5](2026-12-07-reach-and-dive.md), "Dive on the run"). *Tried the same day: corrected by itself it almost stops the dives and does not bring ground-ball hits up ([note](2026-12-22-dive-on-the-run.md)). No change.*
