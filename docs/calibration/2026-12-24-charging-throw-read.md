# The runner sees that a charging outfielder is still coming in (2026-12-24, #130)

**In short.** A runner thought that a hard throw by an outfielder who was running in would arrive about 0.1 to 0.2 s later than it did. He timed it from the place where he saw the fielder, or where he expected the ball to be picked up. The fielder runs on 2 to 4 m before he lets go. Now the runner and the third-base coach expect that. In the test plays the error is gone.

This note also closes #129: the batter needs 0.25 s to see that a ball is down before he follows a runner past second, as every other runner did already.

## 1. The issue

[The two-out send note §2a](2026-11-23-two-out-send.md#2a-the-runners-read-of-the-throw-home-review-p2-1) found in November that a runner at third read a charging outfielder's throw home about 0.2 s slow (10 throws). It asked for a new fit of the runners' caution once that was corrected.

## 2. What it is today

`examples/held_throw_read_probe.rs` lists each decision on a base while an outfielder holds the ball, or before he picks it up, when his next throw goes straight to that base. It compares the runner's idea of the throw with the throw. Before is #766 at `165b678a`, 480 games from seed 0. Only throws of 80 mph or more are counted: on a softer throw the fielder sees that nobody runs and lobs it, and a runner is right to expect a hard one.

| Hard throws, fielder coming in at 3 m/s or more | Throws | Whole error, mean | Error of the flight, mean (middle) | He runs on before he lets go |
| --- | --- | --- | --- | --- |
| Ball held, throw home | 21 | +0.12 s | +0.13 s (+0.17) | 2.7 m |
| Ball held, throw to third | 14 | +0.05 s | +0.08 s (+0.06) | 3.8 m |
| Ball loose, throw home | 11 | +0.18 s | +0.24 s (+0.38) | 4.3 m |
| Ball loose, throw to third | 29 | +0.20 s | +0.22 s (+0.20) | 4.2 m |
| Ball loose, throw to second | 96 | +0.01 s | +0.15 s (+0.20) | 4.2 m |

Plus means that he expects the ball too late. With the fielder coming in slower than 3 m/s, the flight is read right (−0.04 to +0.01 s, where there are 5 throws or more). For a loose ball the whole error also holds his doubt about when it is picked up, which is large and is not the subject here.

So the error is part of the flight, and it comes from two things:

- **The distance.** The fielder pulls up while he gets ready, and lets go from nearer.
- **The run.** Coming in, he throws up to 2.1 m/s harder (agent-models §5.5). The runner counted that on a ball already held, not on a loose one.

## 3. The change

`live/expected_throw.rs` holds both reads now, for the runner and the third-base coach.

- **Ball held.** The throw leaves from where the fielder will have pulled up to at his release, from the speed the runner sees now and the one stopping law of the game (4.75 m/s², agent-models §5.3).
- **Ball loose, outfield.** The runner expects the outfielder to be at the speed his legs give him when he gets to the ball. A slow ball that does not come at him he takes nearly at a stop. That run adds to the throw, and he comes in on it for the 1.0 s of the pickup.
- **The coach** now also counts what the run adds to a throw, and an infielder's usual share of his arm.

No new number was added.

**#129.** `base_uncleared_ahead` lets the batter follow a runner through second once the ball is down. It now waits `RUNNER_CATCH_CALL_REACT_S` (0.25 s) after the ball is down. The rest of #129, a turn at first on a ball in the air, was built earlier.

## 4. Checks

A right fielder takes a grounder 60, 67 or 74 m from home, moving in at 0, 2, 4, 5.5 or 7 m/s, with a close play at home; 60 throws each. The runner's idea of when the ball gets home, less the real time, is −0.02 to −0.05 s at every speed, and −0.08 s at 74 m and 7 m/s. Without the new distance it grows to more than +0.08 s at 5.5 m/s. This is the test `he_reads_a_charging_outfielders_throw_as_well_as_a_standing_ones`.

In games, 200 from seed 0, with the fielder coming in at 3 m/s or more: the flight of a hard throw to second on a loose ball +0.14 → −0.03 s (44 and 46 throws). The other groups have only 3 to 5 throws after the change.

## 5. How sure he must be

The runners' caution was fitted while they read these throws late. A correct read alone made them hold more. 600 games each (`extra_base_rates`, seeds 0–299 and 1000003000–1000003299):

| Caution for third | First to third on a single | Put out on it | Second to home on a single | First to home on a double | Runs per team-game |
| --- | --- | --- | --- | --- | --- |
| Before, 0.5 | 580 of 2,018 (28.7%) | 68 | 59.2% | 42.9% | 3.92 |
| New read, 0.5 | 493 of 2,034 (24.2%) | 45 | 56.1% | 43.2% | 3.88 |
| New read, 0.25 (a) | 520 of 2,030 (25.6%) | 50 | 56.7% | 42.9% | 3.90 |
| New read, 0 (b) | 541 of 2,021 (26.8%) | 55 | 56.2% | 43.5% | 3.87 |
| **New read, −0.25 (c)** | 573 of 2,032 (28.2%) | 64 | 56.2% | 43.1% | 3.87 |
| MLB 2024 | 31.7% | 1.1% of chances | 61.7% | 38% | |

The two-out caution for home was also changed: (a) −0.8, (b) −0.5, (c) −0.35.

- **First to third: 0.5 → −0.25.** It gives back the 28% that Nathan's bolder runners had. Of the 99 more runners who go than with the new read at 0.5, 81% are safe. By the run table that pays with none or one out (76%, 74%), not with two (90%).
- **The two-out send home stays at −0.2.** The issue asked for a new fit. With two out, runners from second score on 69.4% of singles at −0.2, 69.5% at −0.5 and 70.6% at −0.8 (71.4% before). The value makes no real difference.
- **Tried and not kept: a general caution of 0.5** in place of 1.0 (with 0 for third). Second to home goes back to 59.2%, but first to home on a double rises to 49.3%, and 80 runners are put out going for third.

These are fits to outcomes, not measurements of how a runner thinks.

## 6. Open

- **Second to home on a single fell from 59.2% to 56.1%** (MLB 61.7%). It is with none or one out: 48.6% → 44.4%. Of 288 sends then, 1 was put out; MLB's rate is about 2.4% of sends. These runners and the coach are now too careful, and the late read was hiding it. The general caution is the wrong tool (§5). Issue [#781](https://github.com/npatricksmith-oss/3d-baseball/issues/781).
- Runners who go for third are still put out about 10% of the time.
- Pickup times of loose balls are read with a wide error (the middle is right). Not studied here.

## 7. Full games

300 games a set, before is #766 at `d2c8d119`. Second set in brackets. Runs per team-game 3.92 → 3.84 [3.92 → 3.90], inside the noise between sets (0.1–0.2). Strikeouts, walks and hits by type do not move ([ledger](../metrics-ledger.md)). No rules warnings.
