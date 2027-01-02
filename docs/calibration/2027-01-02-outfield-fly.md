# An outfielder's own body under a fly ball (#857)

**This is an opt-in study. The standard game does not change.** With `--physical-outfield`, an outfielder who chases an open fly ball uses the Rust body from the first-base work (PR #1133): its skeleton, its strides and its glove. He reads the ball from what he sees, turns, runs, brakes, reaches and catches or misses in the live play. The rules engine then gets timed touches from the glove.

**How to use the comparison.** The tables below compare shares of balls caught with MLB's. A gap is a reason to look at the plays, not a number to tune toward. The settings here were chosen on 2024 balls and then checked once on 2023 balls that were not looked at before.

## 1. Results in short

- **The baseline is reproduced.** On current `main` the outfielder covers 32.2 ft toward the ball in the first 3 s (240 games, 1,411 balls). MLB covers 33.5 ft. The study in #857 found 31.5 ft on 120 games.
- **The changing angle of the ball cannot replace `line_loss` by itself.** If he waits to run on his line of sight until he can see the angle bend, he sees it a median 2.25 s after contact at the laboratory threshold, and he loses 9 to 61 points of catches. See [section 4](#4-can-the-changing-angle-replace-line_loss).
- **The angle can say when his doubt ends.** The setting that is on by default in the mode keeps the fitted loss only until he sees the bend. After that his own body limits him. On 2024 all six difficulty groups are within 3 points of MLB (worst −2.7). On 2023 three of six are (worst +4.7, −3.3, −3.1). The standard game has one group outside on 2023 (+4.1).
- **Better:** balls hit straight in at him of medium difficulty (50–75%): −11.5 → +1.0 points in 2024 and −19.4 → −5.0 in 2023. Hard balls to the side (25–50%): +8.1 → +0.9 and +7.7 → +2.2.
- **Worse, and the reason the mode stays opt-in:**
  1. Hard balls straight back (under 75%): he catches 21 to 34 points more than MLB. He runs back too freely once his doubt ends.
  2. Balls to the side of medium and easy difficulty: he catches 4 to 8 points fewer than MLB. His feet and his glove both cost him there.
  3. The glove holds about 96.5% of the balls it reaches. MLB outfielders hold more than 99% of routine balls.
- **`easy_fly` does not slow him twice.** With it off, the catch shares move by 0.7 points at most ([section 5](#5-easy_fly-he-does-not-slow-down-twice)).
- Recording on and off give identical games. With the mode off, every replayed ball of both years has the same result as `main`.

## 2. What he does, and which shortcuts it replaces

The mode covers one case: an outfielder, a fly ball he can take in the air, and nothing in his way. He gives the chase back to the ordinary model when the ball will come down within 4 m of the wall, when he dives, when his read puts the ball down before he can be there, and when he has no chance (`Handback::{Wall, Dive, Hop, LongShot}`). A ball that another fielder touched first is also ordinary. Each hand-back is recorded.

| Step | Ordinary game | With `--physical-outfield` |
| --- | --- | --- |
| Read | Noisy reads of the flight every 0.1 s near the ball (`close_reads`), plus a fixed speed loss on his line of sight (`line_loss`: 1.1 m/s in, 2.9 m/s back) for the whole chase | The same reads. The fixed loss lasts only until he sees the ball's angle bend. He sees the ball 0.1 s late. |
| Turn and run | `step_within`: his velocity can turn at once, within an acceleration limit | `Man::limited`: his hips limit his speed (sideways 62%, backward 70% of forward). A cut waits for a shoe on the ground. In the air he carries on. The outside foot gives the push. His trunk must lean before he can cut hard. |
| Brake | The same acceleration limit | The same limit, through planted shoes only. |
| Reach | A ball within 1.0 m of his body point (1.4 m stretched, 2.4 m high) is "reached" | `Reach` moves the glove arm at the first-base joint speeds toward where he judges the ball will be at arm's length. His judgment uses the ball as seen 0.1 s ago and his own planned steps. |
| Catch or miss | One keyed roll: a muff when his hands error is larger than the pocket | `sweep_gloved` tests the ball's path against the moving glove opening each tick. Pocket entry starts a 25 ms closure, then he has control. A rim hit is a live deflection and a recorded muff. A ball that passes his glove is not touched and stays live. |

His attributes still decide: his speed, first step, reaction, hands (`glove_sigma_mult`), height (his arm length follows from it) and throwing hand. He never gets the true future flight.

**The optical read.** The tangent of the angle from his eyes up to the ball is `(ball height − eye height) / distance`. For a ball that will come down at his spot, this value rises at a steady rate. It bends up for a ball that goes over him and bends down for one that falls in front ([McLeod & Dienes 1996](https://users.sussex.ac.uk/~dienes/McLeod%20&%20Dienes%201996.pdf)). He compares the rate over two windows of his last 0.6 s. He sees the bend when the change is larger than a set share of the rate (`weber_pct`).

## 3. The baseline, in four parts

Statcast's Outfielder Jump, balls that MLB catches 90% of the time or less. Feet.

| | Balls | Reaction (0–1.5 s) | Burst (1.5–3 s) | Route lost | Jump | Burst straight in | Burst to the side | Burst straight back |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| MLB 2022–2025 | | 6.5 | 29.6 | 2.8 | 33.5 | | | |
| Study in #857 (120 games) | | | | | 31.5 | | | |
| `main`, binary built from `main` | 1,411 | 6.3 | 28.1 | 2.1 | 32.2 | 27.6 | 29.3 | 25.1 |
| This branch, mode off | 1,411 | 6.3 | 28.1 | 2.1 | 32.2 | 27.6 | 29.3 | 25.1 |
| No loss, ordinary feet and catch | 1,421 | 6.4 | 28.5 | 2.3 | 32.6 | 28.2 | 29.4 | 26.1 |
| No loss, his body | 1,433 | 6.2 | 28.2 | 2.4 | 32.0 | 28.1 | 29.1 | 25.8 |
| No loss, his body and glove | 1,424 | 6.2 | 28.3 | 2.4 | 32.1 | 28.0 | 29.2 | 25.9 |
| Loss for the whole chase, body and glove | 1,401 | 6.1 | 27.9 | 2.2 | 31.9 | 27.5 | 29.0 | 25.0 |
| **The mode (`default`)** | 1,426 | 6.2 | 28.1 | 2.3 | 32.0 | 27.7 | 29.1 | 26.0 |
| The mode with `easy_fly` off | 1,425 | 6.2 | 28.2 | 2.3 | 32.0 | 27.7 | 29.2 | 25.9 |

240 games a row (seeds 0–119 and 1000–1119, average players, `examples/of_jump`). The mode-off files are byte-for-byte the files from `main`.

**The mode does not close the jump gap.** The jump is 32.0 ft with the mode on and 32.2 ft with it off. The parts:

- **Reaction.** 6.3 ft against MLB's 6.5 ft. He first moves 0.32 s after contact. This part is 0.2 ft short.
- **Acceleration (burst).** 28.1 ft against 29.6 ft. This is 1.5 ft short and is the larger part of the gap. To the side it is 29.3 ft. Straight in it is 27.6 ft and straight back 25.1 ft. MLB publishes no split by direction.
- **Route.** He loses 2.1 ft against MLB's 2.8 ft. His line is straighter than a real outfielder's, which gives 0.7 ft back.
- **`line_loss` is not the main cause.** With the loss off and nothing else changed the jump is 32.6 ft. So the loss costs 0.4 ft of the 1.3 ft. The other 0.9 ft is in his start and his acceleration in every direction. His best one-second speed on these balls is 22.6 ft/s. MLB's is 23.8 ft/s.
- **His body costs what the loss gave.** Hips and planted feet take 0.6 ft of jump (32.6 → 32.0). This is why the mode ends at the same jump as the standard game.


**Braking.** Statcast's split has no braking part, so it is measured here on the same fly with the mode off and on (`examples/outfield_fly_pairs`, 120 games, 1,634 chases, 685 balls caught in both). Speeds are over 0.25 s.

| Balls caught in both | Balls | Top speed, m/s | Speed at the ball, m/s | Braked, m/s | Path, m | Straight line, m | Catch, s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary game | 685 | 5.31 | 2.32 | 2.99 | 17.30 | 16.69 | 5.625 |
| The mode | 685 | 5.39 | 2.26 | 3.14 | 17.50 | 16.69 | 5.651 |
| Ordinary game, 20 m and more to run | 232 | 6.50 | 3.14 | 3.37 | 24.71 | 24.83 | 5.984 |
| The mode, 20 m and more to run | 232 | 6.63 | 2.92 | 3.71 | 24.91 | 24.83 | 6.014 |

On a ball he catches he sheds about 3 m/s before it arrives, in both games. One in four arrives at less than 1 m/s and one in ten at more than 5 m/s. The mode adds 0.2 m of path, 0.15 m/s of braking and the 25 ms that the glove takes to close. Of the 1,634 chases, the man caught the ball in both games on 953, only with the mode on on 22 and only with the mode off on 44. His glove decided 12 of those 44 (11 rim hits and 1 miss). The others were at the wall (11), on dives (9) and on balls his read gave up (12).

## 4. Can the changing angle replace `line_loss`?

**No, not alone.** People need the rate of change to differ by about 25% before they see an acceleration ([Brouwer, Brenner & Smeets 2002](https://personal.fgb.vu.nl/~jsmeets/2002/Acceleration-P%26P02.pdf); about 20% in [Babler & Dannemiller 1993](https://doi.org/10.1037//0096-1523.19.1.15)). At that threshold, over a 0.3 to 0.6 s window and 0.1 s late ([Brenner & Smeets 2018](https://journals.physiology.org/doi/full/10.1152/jn.00517.2018)), the game's outfielder sees the bend a median 2.25 s after contact at MLB distances (10th to 90th percentile 1.57 to 3.47 s, 60% of the hang time). A man who waits for that before he runs in or back is far too late.

Catch share minus MLB's, points, 2024 balls (8,072 to 8,374 balls a setting):

| MLB chance | MLB | Ordinary game | No loss, ordinary feet and catch | + his body | + his glove | + loss for the whole chase | Wait for the bend, 25% | Wait, 10% | Wait, 5% | **Loss until the bend, 5% (the mode)** | Loss until the bend, 25% |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 3–25% | .112 | −1.0 | +5.3 | +1.9 | +1.4 | −3.8 | −8.8 | −2.8 | −1.4 | **+0.5** | −3.7 |
| 25–50% | .397 | +1.2 | +14.6 | +9.4 | +8.3 | −3.7 | −29.4 | −14.3 | −8.3 | **+2.5** | −3.3 |
| 50–75% | .652 | −0.7 | +11.1 | +5.2 | +3.8 | −7.8 | −49.5 | −26.1 | −18.1 | **0.0** | −6.8 |
| 75–90% | .861 | −1.6 | +3.6 | −1.3 | −2.7 | −8.8 | −60.4 | −28.8 | −19.8 | **−2.8** | −7.6 |
| 90–95% | .949 | −0.2 | +2.1 | −0.9 | −2.0 | −4.7 | −61.2 | −16.0 | −8.6 | **−2.1** | −4.3 |
| 95% and more | .977 | +0.1 | +0.6 | −1.5 | −3.2 | −2.5 | −48.4 | −10.4 | −4.5 | **−2.7** | −2.8 |

Settings, left to right: `no-caution,no-body,no-glove`; `no-caution,no-glove`; `no-caution`; `no-caution,line-loss`; `optical,no-caution,weber=25`; `…weber=10`; `…weber=5`; `default`; `weber=25`. A softer wait (`soft`: he moves in proportion to how clear the bend is) gave −8.6 to −54.9 at 25% and −2.4 to −24.6 at 10%.

What this shows:

1. **The body explains part of `line_loss`, mostly going back.** With no loss, the ordinary feet catch 4 to 15 points too many hard balls. His body (hips, planted feet) takes back 3 to 6 of those points. The handicap straight in (0–30°) is −1.4 ft with no loss and −0.5 ft with his body (MLB +2.6, ordinary game +3.2). Straight back (165° and more) it is +1.3 ft and +4.8 ft (MLB +9.6, ordinary game +8.4). So his body gives about 1 ft of the 4.6 ft straight in and 3.5 ft of the 7.1 ft straight back.
2. **The loss and the body together are too much** (−3.7 to −8.8 points). So the loss cannot stay for the whole chase: he would slow down twice.
3. **Waiting for the bend is too slow at every threshold**, also at 5%, which is sharper than the laboratory results.
4. **The loss until he sees the bend fits 2024** at a 5% threshold (`SEEN_PCT`). This is a fitted value. At 5% his doubt ends a median 0.70 s after contact (10th to 90th percentile 0.60 to 2.20 s). Balls hit on his line show the bend latest, so they keep the loss longest. This is why the medium balls straight in improve.

**Why 5% and not 25%.** The laboratory thresholds are for a spot on a screen. A fielder also has the sound, the swing, the ball's size and two eyes, and fielders start to run the correct way within about 0.5 s ([McLeod & Dienes 1996](https://users.sussex.ac.uk/~dienes/McLeod%20&%20Dienes%201996.pdf), [Fink, Foo & Warren 2009](https://pmc.ncbi.nlm.nih.gov/articles/PMC3816735/)). The model has only the angle. The 5% value stands in for the other cues. It is marked `[E]` in the code.

## 5. `easy_fly`: he does not slow down twice

`easy_fly` holds his speed when he is early, so that he arrives with the ball and does not wait under it. The optical read in the mode does not set his speed. It only ends his doubt. So there is one pacing rule, not two. Measured on 2024 with his body and glove and no loss: with `easy_fly` off (`no-pacing`) the six groups moved by 0.0, −0.2, −0.1, 0.0, +0.2 and −0.7 points.

The jump is the same with `easy_fly` off: 32.0 ft, burst 28.2 against 28.1 ft ([section 3](#3-the-baseline-in-four-parts)).

## 6. Both years, by route

Bold marks a gap of more than 3 points. "Ordinary game" is `main`. "Physical outfielder" is `--physical-outfield default`. The direction is the way he must run: 0° is straight in, 180° straight back. Balls that an infielder caught are left out, as in the [catch-chance note](2026-12-25-catch-chance-gate.md).

### 2024

| Route | MLB chance | Balls | MLB | Ordinary game | Physical outfielder | Ordinary − MLB | Physical − MLB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 3–25% | 998 | 0.112 | 0.102 | 0.117 | -1.0 | +0.5 |
| All | 25–50% | 516 | 0.397 | 0.409 | 0.422 | +1.2 | +2.5 |
| All | 50–75% | 1,076 | 0.652 | 0.645 | 0.652 | -0.7 | +0.0 |
| All | 75–90% | 1,962 | 0.860 | 0.845 | 0.833 | -1.6 | -2.7 |
| All | 90–95% | 2,131 | 0.948 | 0.948 | 0.927 | -0.1 | -2.1 |
| All | 95% and more | 1,413 | 0.977 | 0.978 | 0.950 | +0.1 | -2.7 |
| Straight in (under 45°) | 3–25% | 221 | 0.086 | 0.000 | 0.005 | **-8.6** | **-8.1** |
| Straight in (under 45°) | 25–50% | 104 | 0.212 | 0.067 | 0.106 | **-14.5** | **-10.6** |
| Straight in (under 45°) | 50–75% | 212 | 0.509 | 0.390 | 0.519 | **-11.5** | +1.0 |
| Straight in (under 45°) | 75–90% | 361 | 0.759 | 0.801 | 0.831 | **+4.0** | **+7.2** |
| Straight in (under 45°) | 90–95% | 282 | 0.883 | 0.952 | 0.926 | **+6.0** | **+4.3** |
| Straight in (under 45°) | 95% and more | 274 | 0.956 | 0.985 | 0.974 | +2.9 | +1.8 |
| Gap, to the side (60–120°) | 3–25% | 374 | 0.123 | 0.139 | 0.088 | +1.6 | **-3.5** |
| Gap, to the side (60–120°) | 25–50% | 210 | 0.529 | 0.610 | 0.538 | **+8.1** | +0.9 |
| Gap, to the side (60–120°) | 50–75% | 435 | 0.733 | 0.770 | 0.678 | **+3.7** | **-5.5** |
| Gap, to the side (60–120°) | 75–90% | 772 | 0.915 | 0.881 | 0.832 | **-3.4** | **-8.3** |
| Gap, to the side (60–120°) | 90–95% | 642 | 0.970 | 0.956 | 0.913 | -1.4 | **-5.7** |
| Gap, to the side (60–120°) | 95% and more | 505 | 0.986 | 0.982 | 0.950 | -0.4 | **-3.6** |
| Straight back (150° and more) | 3–25% | 111 | 0.054 | 0.036 | 0.306 | -1.8 | **+25.2** |
| Straight back (150° and more) | 25–50% | 59 | 0.136 | 0.254 | 0.475 | **+11.8** | **+33.9** |
| Straight back (150° and more) | 50–75% | 97 | 0.320 | 0.433 | 0.608 | **+11.3** | **+28.8** |
| Straight back (150° and more) | 75–90% | 237 | 0.764 | 0.700 | 0.772 | **-6.4** | +0.8 |
| Straight back (150° and more) | 90–95% | 530 | 0.925 | 0.926 | 0.942 | +0.1 | +1.7 |
| Straight back (150° and more) | 95% and more | 173 | 0.965 | 0.983 | 0.942 | +1.8 | -2.3 |

Handicap, ft (extra distance that makes a run to the side as hard):

| Way he runs | MLB | Ordinary game | Physical outfielder |
| --- | ---: | ---: | ---: |
| 0–30° | +2.5 | +3.2 | +2.3 |
| 30–60° | +0.4 | +1.2 | +1.0 |
| 60–90° | -1.5 | -2.4 | -0.4 |
| 90–120° | -3.5 | -3.0 | -0.4 |
| 120–150° | -2.8 | -2.7 | -2.1 |
| 150–165° | +7.0 | +7.7 | +3.6 |
| 165–181° | +9.6 | +8.4 | +5.1 |

### 2023

| Route | MLB chance | Balls | MLB | Ordinary game | Physical outfielder | Ordinary − MLB | Physical − MLB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 3–25% | 1,005 | 0.095 | 0.136 | 0.142 | **+4.1** | **+4.7** |
| All | 25–50% | 496 | 0.401 | 0.405 | 0.419 | +0.4 | +1.8 |
| All | 50–75% | 1,071 | 0.658 | 0.629 | 0.634 | -2.9 | -2.4 |
| All | 75–90% | 1,941 | 0.876 | 0.855 | 0.845 | -2.1 | **-3.1** |
| All | 90–95% | 2,113 | 0.950 | 0.934 | 0.917 | -1.5 | **-3.3** |
| All | 95% and more | 1,442 | 0.963 | 0.975 | 0.938 | +1.0 | -2.5 |
| Straight in (under 45°) | 3–25% | 186 | 0.054 | 0.000 | 0.000 | **-5.4** | **-5.4** |
| Straight in (under 45°) | 25–50% | 116 | 0.284 | 0.086 | 0.129 | **-19.8** | **-15.5** |
| Straight in (under 45°) | 50–75% | 237 | 0.527 | 0.331 | 0.477 | **-19.4** | **-5.0** |
| Straight in (under 45°) | 75–90% | 350 | 0.777 | 0.799 | 0.823 | +2.3 | **+4.6** |
| Straight in (under 45°) | 90–95% | 255 | 0.910 | 0.940 | 0.941 | **+3.6** | **+3.1** |
| Straight in (under 45°) | 95% and more | 276 | 0.920 | 0.985 | 0.942 | **+5.6** | +2.2 |
| Gap, to the side (60–120°) | 3–25% | 376 | 0.144 | 0.194 | 0.157 | **+5.0** | +1.3 |
| Gap, to the side (60–120°) | 25–50% | 183 | 0.508 | 0.585 | 0.530 | **+7.7** | +2.2 |
| Gap, to the side (60–120°) | 50–75% | 418 | 0.778 | 0.799 | 0.701 | +2.1 | **-7.7** |
| Gap, to the side (60–120°) | 75–90% | 715 | 0.927 | 0.899 | 0.846 | -2.8 | **-8.1** |
| Gap, to the side (60–120°) | 90–95% | 597 | 0.966 | 0.935 | 0.901 | **-3.1** | **-6.5** |
| Gap, to the side (60–120°) | 95% and more | 509 | 0.982 | 0.974 | 0.937 | -0.8 | **-4.5** |
| Straight back (150° and more) | 3–25% | 117 | 0.034 | 0.111 | 0.316 | **+7.7** | **+28.2** |
| Straight back (150° and more) | 25–50% | 59 | 0.169 | 0.288 | 0.492 | **+11.9** | **+32.3** |
| Straight back (150° and more) | 50–75% | 114 | 0.386 | 0.412 | 0.596 | +2.6 | **+21.0** |
| Straight back (150° and more) | 75–90% | 235 | 0.787 | 0.706 | 0.791 | **-8.1** | +0.4 |
| Straight back (150° and more) | 90–95% | 569 | 0.933 | 0.905 | 0.912 | -2.8 | -2.1 |
| Straight back (150° and more) | 95% and more | 194 | 0.964 | 0.974 | 0.943 | +1.0 | -2.1 |

Handicap, ft (extra distance that makes a run to the side as hard):

| Way he runs | MLB | Ordinary game | Physical outfielder |
| --- | ---: | ---: | ---: |
| 0–30° | +2.2 | +3.8 | +2.5 |
| 30–60° | +0.9 | +1.2 | +1.4 |
| 60–90° | -1.6 | -2.1 | -0.0 |
| 90–120° | -4.3 | -3.8 | -1.4 |
| 120–150° | -2.4 | -2.4 | -1.5 |
| 150–165° | +6.1 | +7.1 | +3.2 |
| 165–181° | +8.6 | +8.8 | +6.0 |

**Straight in, hard and easy.** On the hardest balls straight in (3–25%) he catches 1 of 221 in 2024 and 0 of 186 in 2023. MLB catches 8.6% and 5.4%. The ordinary game catches none. These are dives and shoestring catches, and the mode gives dives back to the ordinary model. On the 25–50% balls he catches 10.6% and 12.9% (MLB 21.2% and 28.4%, ordinary 6.7% and 8.6%). On easy balls straight in he is 2 to 7 points above MLB, as the ordinary game is.

**`catch_chance_gate`.** The gate passes in the standard game (1 test, 915 balls). With `BB_OUTFIELD_FLY=default` it fails on its first check: the routine group is caught 94.1% of the time and the gate asks for 97%. This is the glove gap in [section 8](#8-known-gaps). The gate runs in the standard game only, so GitHub's check is not affected.

## 7. What decided each ball

| | 2024 | 2023 |
| --- | ---: | ---: |
| Balls replayed | 8,374 | 8,300 |
| Decided by his glove | 3,422 | 3,414 |
| … caught (pocket, then closed) | 3,298 (96.4%) | 3,295 (96.5%) |
| … off the rim, ball live | 88 (2.6%) | 83 (2.4%) |
| … past his glove, not touched | 36 (1.1%) | 36 (1.1%) |
| Rim balls caught after all (by him or another fielder) | 15 | 19 |
| Given back at the wall | 1,651 | 1,675 |
| Given back, ball down before he is there | 1,246 | 1,206 |
| Given back, no chance | 849 | 880 |
| Given back to dive | 309 | 333 |
| Another fielder's ball, or he was not the one | 897 | 792 |

## 8. Known gaps

- **Hard balls straight back are too easy.** His handicap straight back is +3.6 and +5.1 ft in 2024 (MLB +7.0 and +9.6). A real outfielder turns, runs with his head over his shoulder and must find the ball again. The model charges 0.28 m/s for the head turn and has no cost to find the ball again.
- **Balls to the side are too hard.** His handicap to the side is −0.4 ft (MLB −1.5 to −3.5). The hip limits (62% sideways) may be too strict for a man who has turned to run, or the turn itself is too slow.
- **The glove drops too many routine balls.** About 2.5% of reached balls hit the rim. The arm is the first-base arm: it swings around his body when the ball crosses his midline late, and lags 4 to 10 cm. Hands errors of 2.5σ and more also hit the rim.
- **No body contact.** The sweep tests the glove opening only. A ball cannot hit his chest or his arm in this mode.
- **He sees position and speed exactly**, 0.1 s late. Only his landing-point reads have noise.
- **Walls, dives, leaps, hops, deflected balls and two fielders on one ball** stay with the ordinary model.
- **The viewer** draws the Rust skeleton as a plain capsule figure while he is measured. It changes to the ordinary figure at the hand-over, with a visible jump in pose.

## 9. Checks

- **Recording on and off.** `whole_games_are_the_same_with_recording_on_and_off` plays three whole games both ways with the mode on. Facts, calls, evidence and the final digest are equal pitch by pitch. `recording_does_not_change_the_play` does the same on 96 set flies.
- **Mode off.** `of_chance_replay` on the 2024 and 2023 balls gives the same ten result columns as the binary built from `main`. `the_mode_is_off_unless_chosen` finds no outfield track in an ordinary game.
- **A success and a possible failure for each shortcut.** Catch: `a_catch_is_a_pocket_entry_then_a_closed_glove`. Rim: `a_ball_off_the_rim_stays_live`. Miss: `a_ball_past_his_glove_is_not_touched`. Late read: `a_late_read_costs_catches_he_otherwise_makes`. Feet: `his_feet_cost_catches_the_ordinary_step_makes`, `a_cut_waits_for_a_shoe_on_the_ground`. None of these names a seed, a play or a player.

## Clips

All four are from the regular Three.js viewer at quarter speed, with Broadcast on the left and the **Fielder** view on the right. Both games use average players and the same seed, and they are in the same state when the pitch is thrown. The ruling is not shown.

- **A ball straight in that he now reaches.** A 91 mph liner at 18° straight at the centre fielder, down in 3.6 s. [Before](../media/motion/857-straight-in-before.mp4): he dives and the ball lands in front of him. [After](../media/motion/857-straight-in-after.mp4): he sees the bend 1.0 s after he starts, runs in with no loss after that, gets low and takes the ball at his shins on his feet. Pocket entry is at 3.573 s and control at 3.598 s.
- **A miss.** An 89 mph fly at 27° to centre, down in 5.0 s. [Before](../media/motion/857-miss-before.mp4): a routine catch above his head. [After](../media/motion/857-miss-after.mp4): he is under the ball with his glove up and the ball passes 18 cm from the pocket at 4.904 s. It is not touched. It lands next to him and the batter has a single. Misses of this kind are possible, but the mode has too many of them on routine balls ([section 8](#8-known-gaps)).

What to look for in the after clips, frame by frame:

- The measured outfielder is a plain capsule figure in the team's colours. He has no face, hands or cloth.
- At the catch the usual player takes over in one frame. His glove is in the same place, and his body changes from the capsule pose to the usual pose.
- After the miss the capsule figure stays for 0.75 s and then changes to the usual player. His pose jumps when the reach ends.
- On the run his arms swing only a little. The first-base stride was made for short moves.


## 10. How to repeat

```bash
cd sim
cargo run --locked --release -p bb_cli -- game --seed 0 --physical-outfield --pbp
cargo run --locked --release -p bb_cli -- games --n 300 --seed 0 --physical-outfield
# Statcast balls (see the catch-chance note for balls.csv and in.csv):
BB_OUTFIELD_FLY=default cargo run --release -p bb_game --example of_chance_replay < in.csv > game.csv
python3 -I ../analysis/statcast/outfield_chances.py compare balls.csv in.csv game.csv
# The jump, and the same fly with the mode off and on:
BB_OUTFIELD_FLY=default cargo run --release -p bb_game --example of_jump -- 0 30
cargo run --release -p bb_game --example outfield_fly_pairs -- 0 120 default
# The viewer:
cd ../threejs && npm run export -- --average-players 10 --physical-outfield default --inning 3 bottom
```

Settings are words with commas: `caution`, `line-loss`, `optical`, `pacing`, `body`, `glove`, `soft`, each with an optional `no-`, and `weber=N`.

## 11. Sources

- McLeod & Dienes 1996, J. Exp. Psychol. HPP 22:531: fielders run so that the tangent of the ball's angle rises at a steady rate. <https://users.sussex.ac.uk/~dienes/McLeod%20&%20Dienes%201996.pdf>
- Fink, Foo & Warren 2009, J. Vision 9(13):14: fielders in a virtual field follow the optical acceleration, not a predicted landing point. <https://pmc.ncbi.nlm.nih.gov/articles/PMC3816735/>
- Brouwer, Brenner & Smeets 2002, Percept. Psychophys. 64:1160: about 25% change in speed is needed to see an acceleration. <https://personal.fgb.vu.nl/~jsmeets/2002/Acceleration-P%26P02.pdf>
- Babler & Dannemiller 1993, J. Exp. Psychol. HPP 19:15: about 20%. <https://doi.org/10.1037//0096-1523.19.1.15>
- Zaal, Bongers, Pepping & Bootsma 2012, Atten. Percept. Psychophys. 74:1488. <https://pmc.ncbi.nlm.nih.gov/articles/PMC3447139/>
- Brenner & Smeets 2018, J. Neurophysiol.: visual information acts on a movement at least 100 ms later. <https://journals.physiology.org/doi/full/10.1152/jn.00517.2018>
- Weyand et al. 2010, J. Appl. Physiol. 108:950: backward top speed 6.42 against 9.10 m/s forward (0.71). <https://journals.physiology.org/doi/full/10.1152/japplphysiol.00947.2009>
- Arata: backward 5.1 against 7.3 m/s (0.70, range 0.60 to 0.79). <https://pages.uoregon.edu/btbates/backward/alan2.htm>
- Petriello 2017, MLB.com: catch probability takes 1 ft/s off within 30° of straight back. <https://www.mlb.com/news/catch-probability-updated-to-include-direction-c232532408>
- MLB data: Baseball Savant catch probability and Outfielder Jump, as in the [catch-chance note](2026-12-25-catch-chance-gate.md) and the [jump note](2026-12-07-outfield-jump.md).
