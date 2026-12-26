# The cutoff man steps to the throw (2026-12-26, #155)

**Result.** When there is nobody to put out at the base, the cutoff man now takes nearly every throw that he can reach. Before, he stood on his spot, and about one such throw in six went past him. In 100 games, 23 of 131 went by; now 6 of 131 do, and those are too high for him.

The issue (from play 116 of seed 2, 2026-12-01): "the cutoff man lets some no-play throws go through to second".

## 1. What was already fixed

On 2026-12-17 the cutoff man got his own decision (`should_cut`, agent-models §5.5). At glove range he lets a throw through only if it is on line and can still beat a runner who is seen to run to that base. This part is right on main. In every one of the 23 throws, he wanted the ball if it came within his reach.

## 2. What was wrong

An outfielder often throws to second to stop a batter who rounds first. The batter goes back while the ball is in the air, so there is no play when the ball gets to the cutoff man. The throw does not come exactly to him. A throw misses its line and its height a little, and the man is not always on his spot yet.

He did nothing about that. For 1 to 2 s he watched the ball come, and did not move his feet:

| Where the throw passed him, no play at the base (100 games, seeds 0–99) | Throws | He took it |
| --- | --- | --- |
| Less than 1.5 m to his side, no higher than 2.6 m | 106 | 105 |
| Less than 1.5 m to his side, higher than 2.6 m | 16 | 3 |
| 1.5 m or more to his side | 9 | 0 |

## 3. The change

While a throw to a base behind him is in the air, he watches it and goes to where he believes he can take it (`live/step_to_cut.rs`). This is the same noisy read that the man at the base uses (`receiver_read`): first after his reaction time, then again every 0.25 s. He steps no farther than 5 m, the distance at which he still counts as in the throw. For a throw that is too high he goes back to where it comes down to his glove. He also goes to a throw that he then lets through.

Nothing else changed: the decision to cut, the outfielder's throw, and what the runners expect.

## 4. What it does in games

Seeds 0–99, throws straight to a base that pass a cutoff man:

| | Before | After |
| --- | --- | --- |
| No play at the base when the ball gets to him | 131 | 131 |
| … he takes it | 108 | 125 |
| … it goes past him | 23 | 6 |

Of the 6, he could not reach 5: they were 2.8 m to 4.0 m up as they passed. One was a throw to second past a shortstop who was lined up for third.

The rest of the game does not move. In 300 games, runs a team-game stay at 4.50 [4.56], and hits on ground balls at .242 [.236] (MLB .242). Only 4 of the first 100 games end with a different set of plays.

To see each throw: apply `docs/calibration/patches/2026-12-26-cut-trace.patch` and run `BB_CUT_TRACE=1 cargo run --release -p bb_game --example cut_trace -- 0 100`.

## 5. Not sourced

There is no public measurement of how often MLB's cutoff men miss a throw. The 5 m limit is an estimate. The step itself has no new number: it uses the read, the reaction time and the running of the man who receives a throw.
