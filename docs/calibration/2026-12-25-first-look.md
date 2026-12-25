# A fielder trusts the speed he sees at his first look (2026-12-25, #147)

**Result.** A fielder now knows how good his first look at a batted ball is. Before, he doubted the speed he saw on a short ground ball far too much, and then corrected his picture of the ball in the wrong direction. While a low ball is in the air he now places it better: an outfielder's error along his line of sight, just before a ground ball that is up 1 to 2 s lands, falls from 1.48 m to 1.05 m. The results of games do not change.

Issue #147 comes from the review of the [track-bias change](2026-11-17-track-bias.md). Spec: agent-models §5.1, *What the first look leaves open*. Code: `Sim::take_looks` in `live.rs`.

All tables: `examples/flight_read_probe.rs`, 60 games at seeds 0–59 [60 other games, seeds 300–359, that were not looked at while this was built], average fielders. "Ground balls" are balls hit below 10°, before they first come down. "Along" is along the fielder's level line of sight.

Honesty is error²/σ²: his squared error over the variance he gives himself. An honest fielder has 1. Over 1 he is too sure, under 1 he is not sure enough.

## 1. The list, on today's main

| Item | State |
| --- | --- |
| A shortstop is too sure of a liner's speed (honesty 3.9 in November) | Already right: 0.55 to 1.22 in all directions. Since 2026-12-11 a fielder learns the spin and the drag of a ball while he watches |
| Very short ground balls are read with too much doubt | Still so: down to 0.07 at the first look. Corrected here (§2) |

The shortstop's liners, honesty of the speed:

| | Along | Across | Up |
| --- | --- | --- | --- |
| 0.17 s after contact | 0.90 → 1.07 [0.81 → 0.94] | 0.59 → 0.94 [0.55 → 0.89] | 0.55 → 0.95 [0.58 → 0.91] |
| 0.25 s after contact | 1.06 → 1.09 [0.86 → 0.87] | 0.88 → 0.89 [0.88 → 0.96] | 1.00 → 0.97 [0.86 → 0.83] |
| 0.35 s after contact | 0.96 → 0.97 [0.86 → 0.86] | 0.89 → 0.90 [0.84 → 0.85] | 0.99 → 0.94 [1.03 → 0.93] |
| 0.50 s after contact | 0.90 → 0.89 [0.91 → 0.86] | 0.91 → 0.86 [0.79 → 0.77] | 1.19 → 1.07 [1.03 → 0.90] |
| Just before it lands, up 1 to 2 s | 0.94 → 0.83 [0.98 → 0.83] | 0.88 → 0.84 [0.85 → 0.73] | 1.11 → 0.99 [1.22 → 1.05] |
| Just before it lands, up over 2 s | 0.88 → 0.83 [0.97 → 0.93] | 1.11 → 1.04 [1.00 → 0.89] | 0.88 → 0.91 [1.02 → 1.00] |

## 2. The cause

A fielder cannot see a ball's spin or its drag exactly, so he allows for some extra of each. The game started his estimate as if he had known the ball's velocity at contact and had carried it forward: the unseen spin then makes the velocity now uncertain. But that is not how he reads it. He sees the velocity as it is **now**, and works out from it where the ball is, back to the plate. What the unseen spin did since contact is already in the velocity he sees.

So with s the time since contact, G the effect of the extra spin on the acceleration, and σ its spread:

- The doubt of the velocity is the error of the look alone. The old code added s²·G·σ²·Gᵀ.
- An extra acceleration a puts the ball a·s²/2 **behind** the place he works out. So the place and the extra spin go together with −½·s²·G·σ². The old code had a plus sign, and tied the velocity to the spin as well.
- The same holds for the extra drag.

The wrong sign made each later look push his idea of the spin the wrong way. That fits the errors on balls that stay up longer (§3), which fell as well.

## 3. What it does to the read of a ground ball

Honesty of the speed:

| | Along | Across | Up |
| --- | --- | --- | --- |
| Infielder, first look (0.17 s) | 0.34 → 0.95 [0.33 → 0.98] | 0.17 → 0.81 [0.14 → 0.76] | 0.07 → 0.73 [0.07 → 0.72] |
| Infielder, just before it lands, up less than 0.25 s | 0.06 → 0.92 [0.06 → 0.93] | 0.04 → 0.63 [0.04 → 0.73] | 0.03 → 0.71 [0.05 → 0.77] |
| Outfielder, up less than 0.25 s | 0.04 → 0.84 [0.04 → 1.14] | 0.04 → 0.56 [0.04 → 0.75] | 0.02 → 0.60 [0.02 → 0.78] |
| Pitcher, up 0.6 to 1 s | 1.28 → 0.85 [1.25 → 0.76] | 4.01 → 1.29 [4.10 → 1.23] | 1.25 → 0.85 [1.42 → 0.91] |
| Outfielder, up 1 to 2 s | 1.34 → 1.02 [1.28 → 1.04] | 2.29 → 1.21 [2.20 → 1.16] | 1.06 → 1.03 [0.91 → 0.89] |

Error (RMS) just before the ball lands, place in m and speed in m/s:

| | Place, along | Place, across | Speed, along | Speed, across |
| --- | --- | --- | --- | --- |
| Infielder, up 0.6 to 1 s | 0.32 → 0.24 [0.30 → 0.22] | 0.12 → 0.10 [0.12 → 0.11] | 0.53 → 0.44 [0.47 → 0.42] | 0.37 → 0.30 [0.36 → 0.30] |
| Infielder, up 1 to 2 s | 0.31 → 0.25 [0.30 → 0.24] | 0.14 → 0.14 [0.13 → 0.15] | 0.31 → 0.31 [0.35 → 0.32] | 0.30 → 0.25 [0.29 → 0.25] |
| Pitcher, up 0.6 to 1 s | 0.26 → 0.16 [0.24 → 0.14] | 0.08 → 0.07 [0.08 → 0.08] | 0.47 → 0.35 [0.43 → 0.31] | 0.53 → 0.32 [0.53 → 0.33] |
| Outfielder, up 0.6 to 1 s | 0.80 → 0.54 [0.76 → 0.48] | 0.64 → 0.33 [0.66 → 0.33] | 0.92 → 0.78 [0.92 → 0.77] | 0.83 → 0.54 [0.84 → 0.56] |
| Outfielder, up 1 to 2 s | 1.48 → 1.05 [1.41 → 1.05] | 1.03 → 0.69 [1.03 → 0.70] | 0.95 → 0.81 [0.94 → 0.82] | 0.82 → 0.57 [0.83 → 0.56] |

Still not honest: outfielders place a ground ball with too much doubt in its first 0.6 s (honesty 0.2 to 0.4). That was so before. It is not corrected here.

## 4. What it does to games

- **300 games per set:** runs per team-game 4.65 → 4.43 at seed 0 and 4.50 → 4.50 at seed 1000. Hits on ground balls .275 → .271 [.268 → .267]. All rows: [metrics ledger](../metrics-ledger.md) §3.
- **The same balls:** 23,237 balls of MLB games (Statcast, 1–20 May and 1–20 June 2024, no bunts), each played once by both versions (`examples/mlb_bip_replay.rs`). The batter reaches 8,810 → 8,821 times: 99 only before, 110 only after. Doubles 1,222 → 1,227, triples and more 92 → 104 (9 only before, 21 only after). An infielder picks the ball up at the same time (0.0005 s sooner), an outfielder 0.005 s later.

So this makes the fielders' reads right, and it is not a cause of the gaps that are left in hits. The same balls do not show the fall of the runs at seed 0 either.

## 5. Tests

`an_infielder_is_as_sure_of_a_low_ball_in_flight_as_he_should_be` (`live/tests/first_look_tests.rs`) hits low liners and ground balls with a spin of their own past the infield and wants an honesty of 0.5 to 1.6 for place and speed in each direction. On the old code it stops at the first speed it looks at: 0.32.
