# Flies are caught over the cap, not in front of the face (2026-12-28)

**Result.** A man under a fly took it at the height of his eyes, so the glove was in front of his face. Now he takes it in a glove that he holds up over his cap, a little out in front of him, as real fielders do. Hits and runs do not move. Play report #1049.

## 1. The fault

The owner's play report (#1049, a fly to an outfielder at the wall): "have the outfielders and infielders catch the ball higher with the glove out away from their bodies a bit."

Since [2026-12-27](2026-12-27-fly-at-the-eyes.md) a man took a fly where it passed nearest to his eyes, 1.7 m up for every man (`PLAN_CATCH_Z`). That is where he *plans* to be: McLeod & Dienes 1996 say that he runs to where the ball comes down to his eyes. But the glove does not wait at his eyes. It is up between his eyes and the ball, and the ball goes into it before it comes to his face:

- Coaches teach: "we want to catch the ball right above our eyes/head to track the ball all the way to the glove" ([outfield coaching article](https://cdn1.sportngin.com/attachments/document/0147/3170/Outfield_Article.pdf), "Fly Balls").
- Two MLB replays of easy flies in 2024 ([Orioles](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/20/8989b5da-7d0a5af6-39690f5d-csvm-diamondx64-asset_1280x720_59_4000K.mp4), catch at 0:06; [Giants, Caratini's sacrifice fly](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/10/72f78909-936110d7-ee963f72-csvm-diamondx64-asset_1280x720_59_4000K.mp4), catch at 0:05): the pocket is from the height of the top of the cap to about 0.2 m above it at the catch, on the glove side of the face. Measured **by eye** against the man's own height.

## 2. What changed

In `try_captures` (`live.rs`), a batted ball that has not come down is taken where it passes nearest to the glove that he holds up, with its height counted (`from_his_glove`; agent-models §5.4, "How high he takes a fly"). The glove is up at `GLOVE_UP_SHARE` = 1.12 [E] of his height: 2.08 m for a man of 1.86 m. A tick is 1/60 s and a steep ball falls 0.3 to 0.5 m in it, so the middle catch is lower than that: 1.93 m (§3).

Where he plans to stand does not change (`PLAN_CATCH_Z`, his eyes). Balls on the ground, throws, dives and stretches are as before.

## 3. Numbers

Tries on his feet, 100 games (seeds 0 to 99), `examples/fly_catch_probe.rs`. Before is the [note of 2026-12-27](2026-12-27-fly-at-the-eyes.md):

| Who, and how steeply the ball comes down | Middle height | Lowest tenth | Highest tenth |
| --- | --- | --- | --- |
| Outfielders who stand, 45 to 65° | 1.63 → 1.93 m | 1.74 m | 2.10 m |
| Outfielders at 1 to 3 m/s, 45 to 65° | 1.64 → 1.91 m | 1.75 m | 2.09 m |
| Outfielders who run faster, 45 to 65° | 1.65 → 1.92 m | 1.74 m | 2.13 m |
| Infielders who stand, 45 to 65° | 1.68 → 1.92 m | 1.77 m | 2.09 m |
| Infielders who stand, steeper | 1.67 → 2.03 m | 1.87 m | 2.18 m |

A cap's top is at about 1.88 m on a man of 1.86 m, so the middle catch is about 5 cm above it. Of the 948 tries in this table, 3 were not held (2 by outfielders, 1 by an infielder); before, each one was held.

Standard runs, 300 games each. Before is the newest row of the [ledger](../metrics-ledger.md) (PR #1034, the same game code):

| | Seeds 0–299 | Seeds 1000–1299 |
| --- | --- | --- |
| Runs a team-game | 4.38 → 4.38 | 4.39 → 4.38 |
| Strikeouts | 19.8% → 19.8% | 19.4% → 19.4% |
| Walks | 9.9% → 9.9% | 9.8% → 9.8% |
| Home runs per plate appearance | 2.57% → 2.57% | 2.54% → 2.54% |
| Reached on a ball in play | 32.4% → 32.4% | 32.1% → 32.0% |
| Hits on ground balls | .247 → .247 | .240 → .240 |
| Hits on fly balls | .104 → .104 | .102 → .102 |

No rules warning in either set.

## 4. The drawing

The viewer must keep the glove on the recorded ball, so the higher catch moves the glove up by itself. The drawing changes with it (`threejs/MOTION-REFERENCES.md`, "Outfielders taking a fly"): the glove waits beside his head and not in front of his face, it is still on its way up when the ball comes into it, it gives down beside his cheek after the catch, his head comes down at once, and with both hands up his elbows are in front of his shoulders.

## 5. Limits

- The height is one share of his height for every man and every fly [E]. Real men differ: of the two men on the films one took it at the top of his cap and one 0.2 m above it.
- A tick is 1/60 s, so a steep ball is still caught up to about 0.2 m above or below the middle.
- With the bases empty an outfielder throws the ball in 0.75 to 0.9 s after an easy fly. Real men take about 2 s. Not changed here.

## 6. To repeat it

```
cargo run --release -p bb_game --example fly_catch_probe -- 100 0 list
```

Test: `he_takes_a_high_fly_over_his_cap` in `live/tests/easy_fly_tests.rs`.
