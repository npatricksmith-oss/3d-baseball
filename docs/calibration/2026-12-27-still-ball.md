# Infielders who run over a ball that lies still (2026-12-27)

**Result.** Now and then an infielder ran over a ball that lay still, and it took 2 to 3 seconds more to get it. The cause was his bare hand. He used it whenever he had no time for a throw from his glove, also when the batter had been at first for a long time. Now he uses the bare hand only when it can still get an out. Runs and hits do not move.

## 1. The fault

Example: seed 29, play 291. The batter has been at first for some seconds. The first baseman runs at 7.6 m/s at a ball that rolls at 3.4 m/s, tries for it with his bare hand, and misses. The shortstop has it 2.7 s later.

Every try at a ball slower than 1.5 m/s in 100 games (seeds 0 to 99): with the glove 190 of 190 are held, also by men on the run. With the bare hand 17 of 26 are held. So the speed of the man is not the fault, and he does not need another way to slow down.

All tries with the bare hand, at a ball of any speed, in 200 games (seeds 0 to 99 and 1000 to 1099):

| When | Tries | Outs later in the play |
| --- | --- | --- |
| The batter is on his way to first | 113 | 45 |
| The batter is at first already | 65 | 0 |
| The ball is in foul ground | 145 | 0 |

Two of three tries had nothing to win.

## 2. What coaches say

- Doug Bernier: "You should only attempt a bare hand play when the ball is rolling slowly or stopped. This is a do or die situation and is your only chance at getting an out" ([Pro Baseball Insider](https://probaseballinsider.com/baseball-instruction/third-base/third-base-unique-fielding-plays/)). "If you have time, the safest way to make the play is with your glove" ([same site](https://probaseballinsider.com/baseball-instruction/on-the-run-plays-slow-rollers/)).
- "Using the glove to field is safer but it does require a little more time" ([Baseball By The Yard](https://www.baseballbytheyard.com/the-slow-roller-part-1/)).

## 3. What changed

`goes_bare_handed` in `live/pickup.rs` (agent-models §5.4, "The pickup"). By his own read he compares his throw with each runner who must go to the next base:

- At one of these bases a throw from his glove is in time: he uses the glove. Before, he looked only at the lead runner with fewer than two out, and hurried for second when he had a sure out at first.
- At none of them is even a hurried throw in time: he uses the glove.
- The ball is in foul ground and not yet fair: his touch makes it foul, so there is no hurry. He uses the glove.
- In all other cases he uses the bare hand, as before.

"In time" has the same margin on both sides, `SAFE_MARGIN_S` = 0.25 s. There is no new number. How often the bare hand fails (`K_BARE`) is the same.

## 4. Numbers

200 games (seeds 0 to 99 and 1000 to 1099), `examples/still_ball_probe.rs`:

| | Before | After |
| --- | --- | --- |
| Tries with the bare hand | 323 | 65 |
| Tries with an out later in the play | 45 (14%) | 30 (46%) |
| Not held, and nobody has the ball for more than 1.5 s | 41 | 16 |

Sports Info Solutions counts an out on 38% of the bare-hand tries of third basemen (2013 to 2019; see the [fielding note](2026-12-26-fielding-techniques.md)). With 65 tries, 46% is not different from that beyond chance.

Standard runs, 300 games each, on the [change for throws to second](2026-12-27-throws-to-second.md) (`2e21e767`):

| | Seeds 0–299 | Seeds 1000–1299 |
| --- | --- | --- |
| Runs a team-game | 4.81 → 4.79 | 4.83 → 4.81 |
| Hits on ground balls | .247 → .248 | .242 → .241 |
| Reached on a ball in play | 31.6% → 31.6% | 31.4% → 31.3% |

## 5. Still open

- The 16 long waits that are left come after a bare-hand try that could still get an out. A man who misses at a full run needs time to stop and come back.
- With a runner on third who goes home without a force, an infielder does not think of a bare-hand throw home. That was so before.

## 6. To repeat it

```
cargo run --release -p bb_game --example still_ball_probe -- 100 0 list
```

Tests: `live/tests/pickup_tests.rs`.
