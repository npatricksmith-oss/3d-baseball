# Flies are caught at the eyes (2026-12-27)

> **Revised 2026-12-28:** he now takes it over his cap, in the glove that he holds up ([note](2026-12-28-fly-above-the-eyes.md)). The function and the test named here have new names.

**Result.** A man who stood and waited under a fly often caught it at his chest or belly. Now he catches it at his eyes, as real fielders do. Hits and runs do not move.

## 1. The fault

The game plans a catch at the eyes, 1.7 m up (`PLAN_CATCH_Z`, agent-models §5.2). The source is McLeod & Dienes 1996 (J. Exp. Psychol. Hum. Percept. Perform. 22:531): skilled fielders take a high ball just in front of the eyes, and stretch only for a last correction.

But the catch itself did not follow the plan. The glove met the ball where it passed nearest to the man on the ground plan, and its height did not count. A steep ball comes a few centimeters nearer in each tick (1/60 s) and falls 0.3 to 0.5 m in the same time. So he let it go past his face. The thread on player animations found this.

## 2. What changed

In `try_captures` (`live.rs`), a batted ball that has not come down is taken where it passes nearest to his eyes, with its height counted (`from_his_eyes`; agent-models §5.4, "How high he takes a fly"). There is no new number. Balls on the ground, throws, dives and stretches are as before.

## 3. Numbers

Tries on his feet at a ball that comes down at 45 to 65 degrees, 100 games (seeds 0 to 99), `examples/fly_catch_probe.rs`:

| Who | Middle height | Under 1.4 m |
| --- | --- | --- |
| Outfielders who stand | 1.50 → 1.63 m | 34% → 3% |
| Outfielders at 1 to 3 m/s | 1.50 → 1.64 m | 34% → 2% |
| Outfielders who run faster | 1.58 → 1.65 m | 34% → 4% |
| Infielders who stand | 1.51 → 1.68 m | 23% → 0% |
| Infielders who stand, steeper balls | 1.50 → 1.67 m | 34% → 0% |

Men who run catch fewer balls overhead too: the highest tenth of the outfielders' catches on the run went from 2.25 m to 1.94 m. Every one of these tries was held, before and after, so drops do not change.

Standard runs, 300 games each, on the [change for the bare hand](2026-12-27-still-ball.md) (`12831878`):

| | Seeds 0–299 | Seeds 1000–1299 |
| --- | --- | --- |
| Runs a team-game | 4.79 → 4.80 | 4.81 → 4.82 |
| Hits on fly balls | .114 → .114 | .093 → .092 |
| Hits on pop-ups | .005 → .005 | .004 → .004 |
| Hits on line drives | .677 → .677 | .684 → .685 |
| Hits on ground balls | .248 → .249 | .241 → .239 |
| Reached on a ball in play | 31.6% → 31.6% | 31.3% → 31.2% |

A runner who tags up can leave a tick or two (0.02 to 0.03 s) sooner, or later after a catch that was overhead. That is too little to see in the games.

## 4. Limits

- A tick is 1/60 s, so a steep ball is still caught up to about 0.25 m above or below the eyes.
- Every man has his eyes at 1.7 m (`EYE_H` [E]), whatever his height.

## 5. To repeat it

```
cargo run --release -p bb_game --example fly_catch_probe -- 100 0 list
```

Test: `he_takes_a_high_fly_at_his_eyes` in `live/tests/easy_fly_tests.rs`.
