# An outfielder's own body under a fly ball (#857)

**This is an opt-in study. The standard game does not change.** With `--physical-outfield`, an outfielder who chases an open fly ball uses the Rust body from the first-base work (PR #1133): its skeleton, its strides and its glove. He reads the ball from what he sees, turns, runs, brakes, reaches and catches or misses in the live play. The rules engine then gets timed touches from the glove.

**How to use the comparison.** The tables below compare shares of balls caught with MLB's. A gap is a reason to look at the plays, not a number to tune toward. No value in the mode's default is fitted to catches. One fitted value (`weber=5`) is reported as an experiment and is marked each time.

**Second version (2027-01-02, after the review of PR #1136).** The review found that the first version's default used a 5% threshold that was fitted to MLB's 2024 catches. The default is now the laboratory figure of 25%, and all results below are measured again with it. The review's other findings are fixed too: [section 9](#9-what-the-review-changed) lists them.

## 1. Results in short

- **The baseline is reproduced.** On current `main` the outfielder covers 32.2 ft toward the ball in the first 3 s (240 games, 1,411 balls). MLB covers 33.5 ft. The study in #857 found 31.5 ft on 120 games.
- **The changing angle of the ball does not replace `line_loss` at the laboratory threshold.** There are two ways to use it, and both fail:
  1. If he waits to run on his line of sight until he sees the angle bend, he is far too late ([section 4](#4-can-the-changing-angle-replace-line_loss)).
  2. If the fitted loss lasts only until he sees the bend (the mode's default), he sees it a median 2.98 s after contact, which is 75% of the hang time. So the loss stays for most of the chase, and the limits of his body come on top of it.
- **The mode does not meet the 3-point aim.** With the default he catches fewer balls than MLB in every difficulty group of 2024 (−3.3 to −7.9 points; 0 of 6 groups within 3 points) and in five of six groups of 2023 (−3.4 to −11.5; the hardest group is +1.7). The standard game is within 3 points in 6 of 6 groups in 2024 and 5 of 6 in 2023.
- **Experiment, not the default:** with a 5% threshold (`weber=5`, a value that was fitted to the 2024 catches) the groups are +0.5, +2.5, −0.2, −3.2, −2.6 and −3.4 in 2024, and +4.8, +1.8, −2.8, −3.3, −3.5 and −3.3 in 2023.
- **Better with the default:** easy balls straight in at him (75% and more), where the standard game catches too many: +4.0 → −1.1, +6.0 → +2.6 and +2.9 → +1.1 in 2024; +2.3 → −0.9, +3.6 → +2.8 and +5.6 → +1.5 in 2023. Hard balls to the side (25–50%): +8.1 → +1.9 and +7.7 → +1.1.
- **Worse, and the reasons the mode stays opt-in:**
  1. Medium balls straight in (50–75%) do not improve: −11.5 → −12.9 in 2024 and −19.4 → −24.5 in 2023.
  2. Balls to the side of medium and easy difficulty: he catches 3.6 to 9.5 points fewer than MLB.
  3. Balls straight back that MLB catches 75% of the time or more: he catches 3.4 to 16.1 points fewer.
  4. The glove holds about 96% of the balls that it decides. MLB outfielders hold more than 99% of routine balls.
  5. `catch_chance_gate` fails with the mode on ([section 6](#6-both-years-by-route)).
- **`easy_fly` does not slow him twice** ([section 5](#5-easy_fly-he-does-not-slow-down-twice)). But the fitted loss and his body together do: see [section 8](#8-known-gaps).
- Recording on and off give identical games. With the mode off, every replayed ball of both years has the same result as `main`, and 60 standard games have the same digests as `main`.

## 2. What he does, and which shortcuts it replaces

The mode covers one case: an outfielder, a fly ball he can take in the air, and nothing in his way. He gives the chase back to the ordinary model when the ball will come down within 4 m of the wall, when he dives, when his read puts the ball down before he can be there, and when he has no chance (`Handback::{Wall, Dive, Hop, LongShot}`). A ball that another fielder touched first is also ordinary. Each hand-back is recorded with its time.

| Step | Ordinary game | With `--physical-outfield` |
| --- | --- | --- |
| Read | Noisy reads of the flight every 0.1 s near the ball (`close_reads`), plus a fixed speed loss on his line of sight (`line_loss`: 1.1 m/s in, 2.9 m/s back) for the whole chase | The same reads. The fixed loss lasts only until he sees the ball's angle bend. He sees the ball 0.1 s late, and not at all while the sun hides it. |
| Turn and run | `step_within`: his velocity can turn at once, within an acceleration limit | `Man::limited`: his hips limit his speed (sideways 62%, backward 70% of forward). A cut across his path waits for a shoe on the ground. In the air he carries on. The outside foot gives the push. His trunk must lean before he can cut hard. |
| Brake | The same acceleration limit | The same limit along his path, as an average over the stride. It acts in the air too. See the note below. |
| Reach | A ball within 1.0 m of his body point (1.4 m stretched, 2.4 m high) is "reached" | `Reach` moves the glove arm at the first-base joint speeds toward where he judges the ball will be at arm's length. His judgment uses the ball as he last saw it and his own planned steps. |
| Catch or miss | One keyed roll: a muff when his hands error is larger than the pocket | `sweep_gloved` tests the ball's path against the moving glove opening each tick. Pocket entry starts a 25 ms closure, then he has control. A rim hit is a live deflection and a recorded muff. A ball that passes his glove is not touched and stays live. |

His attributes still decide: his speed, first step, reaction, hands (`glove_sigma_mult`), height (his arm length follows from it) and throwing hand. He never gets the true future flight.

**Braking is a stride average, by decision.** The ordinary model's acceleration limit was fitted to tracked speeds, so it is already an average over the stride, with the time in the air included. If the mode applied the same limit only while a shoe is down, his change of speed would come later in each stride, and the fitted limit does not have that delay. So the mode keeps the average along his path. Only the sideways cut waits for a planted shoe (`a_cut_waits_for_a_shoe_on_the_ground`). The first version of this note said that braking needs a planted shoe. That was wrong.

**The optical read.** The tangent of the angle from his eyes up to the ball is `(ball height − eye height) / distance`. For a ball that will come down at his spot, this value rises at a steady rate. It bends up for a ball that goes over him and bends down for one that falls in front ([McLeod & Dienes 1996](https://users.sussex.ac.uk/~dienes/McLeod%20&%20Dienes%201996.pdf)). He compares the rate over two windows of his last 0.6 s of unbroken sight. He sees the bend when the change is larger than a set share of the rate (`weber_pct`, 25%).

**The sun.** The game's glare test (`sun_glare::hides`) is applied to his eyes each tick. While the sun hides the ball he gets no new sight. A bend is judged only over an unbroken stretch of sight, and his arm goes to where his last sights and his landing read put the ball. When his last sight is older than 0.12 s (`HAND_DELAY_S`, the standard game's value) the glove follows his belief of the flight, not the ball. On a test grid of flies with a low sun behind the plate he loses 19 of 300 catches that he makes in shade. The standard player loses 13 of 310.

**His own glove, or a recorded hand-back.** While his glove is up and the ball is within its reach, the ordinary reach test does not take the ball for him: the glove decides. If his read changes in the same tick in which the ball reaches him, the ordinary test takes it and the play records `Handback::Late`.

**Two men under one fly.** Each man's glove is swept against the same flight in the tick. If more than one meets the ball, the earliest contact has it, and the others find the ball gone. In the tests two bodies chased the same ball on 92 of 108 flies between two fielders, but the ordinary call-off always left one glove up, so two contacts in one tick did not occur. The rule is tested directly (`the_earliest_glove_has_the_ball`).

**Time order for the rules.** A glove meets the ball at its own time inside a tick. The rules engine hears of the contact, and of control 25 ms later, before it hears of the base touches that the runners make at the end of the same tick (`the_rules_hear_of_the_glove_before_a_later_base_touch`).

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
| No loss, his body and glove | 1,441 | 6.3 | 28.3 | 2.4 | 32.2 | 28.0 | 29.2 | 26.0 |
| Loss for the whole chase, body and glove | 1,470 | 6.2 | 28.0 | 2.2 | 31.9 | 27.6 | 29.1 | 25.2 |
| **The mode (`default`)** | 1,470 | 6.2 | 27.9 | 2.3 | 31.8 | 27.5 | 29.0 | 25.3 |
| The mode with `easy_fly` off | 1,454 | 6.2 | 28.0 | 2.4 | 31.7 | 27.6 | 29.1 | 24.9 |
| Experiment: 5% threshold (`weber=5`) | 1,432 | 6.2 | 28.2 | 2.4 | 32.1 | 27.7 | 29.1 | 26.2 |

240 games a row (seeds 0–119 and 1000–1119, average players, `examples/of_jump`). The mode-off files are byte-for-byte the files from `main`. All mode rows are measured with this version of the code.

**The mode does not close the jump gap.** The jump is 31.8 ft with the mode on and 32.2 ft with it off. The parts:

- **Reaction.** 6.3 ft against MLB's 6.5 ft. He first moves 0.32 s after contact. This part is 0.2 ft short.
- **Acceleration (burst).** 28.1 ft against 29.6 ft. This is 1.5 ft short and is the larger part of the gap. To the side it is 29.3 ft. Straight in it is 27.6 ft and straight back 25.1 ft. MLB publishes no split by direction.
- **Route.** He loses 2.1 ft against MLB's 2.8 ft. His line is straighter than a real outfielder's, which gives 0.7 ft back.
- **`line_loss` is not the main cause.** With the loss off and nothing else changed the jump is 32.6 ft. So the loss costs 0.4 ft of the 1.3 ft. The other 0.9 ft is in his start and his acceleration in every direction. His best one-second speed on these balls is 22.6 ft/s. MLB's is 23.8 ft/s.
- **His body costs what the loss gave.** Hips and planted feet take 0.6 ft of jump (32.6 → 32.0). With the loss for most of the chase too, the mode ends 0.4 ft under the standard game.

**Braking.** Statcast's split has no braking part, so it is measured here on the same fly with the mode off and on (`examples/outfield_fly_pairs`, 120 games with average players).

- **Rows.** One row is one man who chased one ball with his own body. There are 1,594 rows on 1,277 balls, because two men can chase one ball.
- **Clock.** Routes and speeds start when his body took the chase (after his reaction), not at contact. They end when he has the ball. Speeds are over 0.25 s.
- **"Caught".** He was the first to have the ball, before the time at which the untouched ball comes down. This counts his own glove and the ordinary reach test after a hand-back.

| The same man caught the ball in both games | Rows | Top speed, m/s | Speed at the ball, m/s | Braked, m/s | Path, m | Straight line, m | Catch, s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary game | 914 | 5.60 | 2.68 | 2.92 | 17.85 | 17.55 | 5.458 |
| The mode | 914 | 5.64 | 2.70 | 2.94 | 18.00 | 17.55 | 5.480 |
| Ordinary game, 20 m and more to run | 353 | 6.69 | 3.31 | 3.38 | 25.01 | 25.36 | 5.912 |
| The mode, 20 m and more to run | 353 | 6.75 | 3.28 | 3.47 | 25.15 | 25.36 | 5.934 |

The straight line is from where he stood to where the ball would land. He takes the ball at arm's length before that point, so a path can be shorter than the line.

On a ball he catches he sheds about 3 m/s before it arrives, in both games. One in five arrives at less than 1 m/s and 15% at more than 5 m/s. The mode adds 0.15 m of path, almost no braking and about 22 ms, which is the time that the glove takes to close.

Of the 1,594 rows:

| | Rows |
| --- | ---: |
| The same man caught it in both games | 914 |
| … with his own glove in the mode | 721 |
| … by the ordinary model after a recorded hand-back (wall 121, late 28, no chance 25, dive 11, hop 8) | 193 |
| Caught only with the mode on | 5 |
| Caught only with the mode off | 60 |
| … his glove decided: off the rim 17, past the glove 11 | 28 |
| … after a hand-back: wall 9, no chance 7, dive 6, hop 5, late 1 | 28 |
| … he gave the chase up | 4 |
| Caught in neither game | 615 |

The 5 "only with the mode on" rows do not show a better route. In 3 of them another outfielder caught the ball in the ordinary game. One is a catch by the ordinary model after a hand-back. One, a high fly to right, is a new catch by his own glove.

## 4. Can the changing angle replace `line_loss`?

**No, not at the threshold that people are measured to have.** People need the rate of change to differ by about 25% before they see an acceleration ([Brouwer, Brenner & Smeets 2002](https://personal.fgb.vu.nl/~jsmeets/2002/Acceleration-P%26P02.pdf), with presentations of 0.3 to 0.9 s; about 20% in [Babler & Dannemiller 1993](https://doi.org/10.1037//0096-1523.19.1.15)). The model applies that threshold over a 0.3 to 0.6 s window, 0.1 s late ([Brenner & Smeets 2018](https://journals.physiology.org/doi/full/10.1152/jn.00517.2018)).

**Way 1: he waits for the bend before he runs on his line of sight.** At 25% the waiting outfielder sees the bend a median 2.25 s after contact at MLB distances (10th to 90th percentile 1.57 to 3.48 s, 60% of the hang time). He is far too late, and he stays too late at 10% and at 5%.

**Way 2: the fitted loss lasts until he sees the bend (the default).** Here he runs at once, with the loss. Because he runs toward the ball's landing point, the angle changes more steadily and he sees the bend later: a median 2.98 s after contact (1.98 to 4.07 s, 75% of the hang time). The result is almost the same as the loss for the whole chase.

Catch share minus MLB's, points, 2024 balls (7,932 to 8,152 balls a setting; balls that an infielder caught are left out):

| MLB chance | MLB | Ordinary game | No loss, ordinary feet and catch | + his body | + his glove | + loss for the whole chase | Wait for the bend, 25% | Wait, 10% | Wait, 5% | **Loss until the bend, 25% (the default)** | Experiment: loss until the bend, 5% |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 3–25% | .112 | −1.0 | +5.3 | +1.9 | +1.4 | −3.8 | −8.8 | −2.8 | −1.4 | **−3.7** | +0.5 |
| 25–50% | .397 | +1.2 | +14.6 | +9.4 | +8.3 | −3.7 | −29.6 | −14.5 | −8.3 | **−3.3** | +2.5 |
| 50–75% | .652 | −0.7 | +11.1 | +5.2 | +3.6 | −8.1 | −49.6 | −26.3 | −18.5 | **−7.1** | −0.2 |
| 75–90% | .861 | −1.6 | +3.6 | −1.3 | −3.3 | −9.0 | −60.4 | −29.0 | −20.0 | **−7.9** | −3.2 |
| 90–95% | .949 | −0.2 | +2.1 | −0.9 | −2.5 | −4.9 | −61.3 | −16.5 | −9.1 | **−4.5** | −2.6 |
| 95% and more | .977 | +0.1 | +0.6 | −1.5 | −4.1 | −2.9 | −48.5 | −10.8 | −5.3 | **−3.3** | −3.4 |

Settings, left to right: `no-caution,no-body,no-glove`; `no-caution,no-glove`; `no-caution`; `no-caution,line-loss`; `optical,no-caution,weber=25`; `…weber=10`; `…weber=5`; `default`; `weber=5`. All columns are measured with this version of the code.

What this shows:

1. **The body explains part of `line_loss`, mostly going back.** With no loss, the ordinary feet catch 4 to 15 points too many hard balls. His body (hips, planted feet) takes back 3 to 6 of those points. The handicap straight in (0–30°) is −1.4 ft with no loss and −0.5 ft with his body (MLB +2.7, ordinary game +3.2). Straight back (165° and more) it is +1.3 ft and +4.8 ft (MLB +9.6, ordinary game +8.4). So his body gives about 1 ft of the 4.6 ft straight in and 3.5 ft of the 7.1 ft straight back.
2. **The loss and the body together are too much** (−2.9 to −9.0 points). The loss was fitted to a player without a body, so with the body the same cost is charged twice.
3. **Waiting for the bend is too slow at every threshold**, also at 5%, which is sharper than the laboratory results.
4. **At the laboratory threshold the bend comes too late to end the loss.** The default is within 1.1 points of "loss for the whole chase" in all six groups.
5. **A 5% threshold fits 2024, but it is a fitted value.** At 5% his doubt ends a median 0.70 s after contact (0.60 to 2.20 s). This column is an experiment. It was chosen by its result on MLB's 2024 catches, which is why it is not the default.

**What the sources say about the threshold.** Brouwer, Brenner & Smeets measured about 25% on a screen. The same paper looked again at expert outfielders and found that their feet moved before the ball's acceleration could have been seen at that threshold. Fielders start to run the correct way within about 0.5 s ([McLeod & Dienes 1996](https://users.sussex.ac.uk/~dienes/McLeod%20&%20Dienes%201996.pdf), [Fink, Foo & Warren 2009](https://pmc.ncbi.nlm.nih.gov/articles/PMC3816735/)). So real outfielders have an early cue that this model does not have: the sound, the swing, the ball's first rise, two eyes. The honest conclusion is that the angle alone does not explain when their doubt ends. A measured model of that first read is the work that is not done. A sharper threshold only stands in for it.

## 5. `easy_fly`: he does not slow down twice

`easy_fly` holds his speed when he is early, so that he arrives with the ball and does not wait under it. The optical read in the mode does not set his speed. It only ends his doubt. So there is one pacing rule, not two.

Measured on 2024 with his body and glove and no loss: with `easy_fly` off (`no-caution,no-pacing` against `no-caution`) the six groups moved by 0.0, −0.2, −0.2, +0.1, +0.1 and −0.8 points.

## 6. Both years, by route

Bold marks a gap of more than 3 points. "Ordinary game" is `main`. "Physical outfielder" is `--physical-outfield default`. The direction is the way he must run: 0° is straight in, 180° straight back. Balls that an infielder caught are left out, as in the [catch-chance note](2026-12-25-catch-chance-gate.md). The replay has no sun.

### 2024

| Route | MLB chance | Balls | MLB | Ordinary game | Physical outfielder | Ordinary − MLB | Physical − MLB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 3–25% | 998 | 0.112 | 0.102 | 0.075 | -1.0 | **-3.7** |
| All | 25–50% | 516 | 0.397 | 0.409 | 0.364 | +1.2 | **-3.3** |
| All | 50–75% | 1,074 | 0.652 | 0.645 | 0.581 | -0.7 | **-7.1** |
| All | 75–90% | 1,955 | 0.861 | 0.845 | 0.782 | -1.6 | **-7.9** |
| All | 90–95% | 2,118 | 0.949 | 0.948 | 0.904 | -0.1 | **-4.5** |
| All | 95% and more | 1,411 | 0.977 | 0.978 | 0.944 | +0.1 | **-3.3** |
| Straight in (under 45°) | 3–25% | 221 | 0.086 | 0.000 | 0.000 | **-8.6** | **-8.6** |
| Straight in (under 45°) | 25–50% | 104 | 0.212 | 0.067 | 0.067 | **-14.5** | **-14.5** |
| Straight in (under 45°) | 50–75% | 210 | 0.505 | 0.390 | 0.376 | **-11.5** | **-12.9** |
| Straight in (under 45°) | 75–90% | 356 | 0.761 | 0.801 | 0.750 | **+4.0** | -1.1 |
| Straight in (under 45°) | 90–95% | 270 | 0.889 | 0.952 | 0.915 | **+6.0** | +2.6 |
| Straight in (under 45°) | 95% and more | 272 | 0.956 | 0.985 | 0.967 | +2.9 | +1.1 |
| Gap, to the side (60–120°) | 3–25% | 374 | 0.123 | 0.139 | 0.086 | +1.6 | **-3.7** |
| Gap, to the side (60–120°) | 25–50% | 210 | 0.529 | 0.610 | 0.548 | **+8.1** | +1.9 |
| Gap, to the side (60–120°) | 50–75% | 435 | 0.733 | 0.770 | 0.678 | **+3.7** | **-5.5** |
| Gap, to the side (60–120°) | 75–90% | 772 | 0.915 | 0.881 | 0.820 | **-3.4** | **-9.5** |
| Gap, to the side (60–120°) | 90–95% | 642 | 0.970 | 0.956 | 0.914 | -1.4 | **-5.6** |
| Gap, to the side (60–120°) | 95% and more | 505 | 0.986 | 0.982 | 0.950 | -0.4 | **-3.6** |
| Straight back (150° and more) | 3–25% | 111 | 0.054 | 0.036 | 0.036 | -1.8 | -1.8 |
| Straight back (150° and more) | 25–50% | 59 | 0.136 | 0.254 | 0.220 | **+11.8** | **+8.4** |
| Straight back (150° and more) | 50–75% | 97 | 0.320 | 0.433 | 0.320 | **+11.3** | +0.0 |
| Straight back (150° and more) | 75–90% | 237 | 0.764 | 0.700 | 0.603 | **-6.4** | **-16.1** |
| Straight back (150° and more) | 90–95% | 530 | 0.925 | 0.926 | 0.875 | +0.1 | **-5.0** |
| Straight back (150° and more) | 95% and more | 173 | 0.965 | 0.983 | 0.931 | +1.8 | **-3.4** |

Handicap, ft (extra distance that makes a run to the side as hard):

| Way he runs | MLB | Ordinary game | Physical outfielder |
| --- | ---: | ---: | ---: |
| 0–30° | +2.5 | +3.2 | +4.1 |
| 30–60° | +0.4 | +1.2 | +2.3 |
| 60–90° | -1.5 | -2.4 | -0.2 |
| 90–120° | -3.5 | -3.0 | -0.4 |
| 120–150° | -2.8 | -2.7 | -0.1 |
| 150–165° | +7.0 | +7.7 | +10.0 |
| 165–181° | +9.6 | +8.4 | +11.1 |

### 2023

| Route | MLB chance | Balls | MLB | Ordinary game | Physical outfielder | Ordinary − MLB | Physical − MLB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 3–25% | 1,005 | 0.095 | 0.136 | 0.112 | **+4.1** | +1.7 |
| All | 25–50% | 496 | 0.401 | 0.405 | 0.367 | +0.4 | **-3.4** |
| All | 50–75% | 1,070 | 0.658 | 0.629 | 0.543 | -2.9 | **-11.5** |
| All | 75–90% | 1,939 | 0.876 | 0.855 | 0.805 | -2.1 | **-7.1** |
| All | 90–95% | 2,108 | 0.950 | 0.934 | 0.896 | -1.5 | **-5.4** |
| All | 95% and more | 1,433 | 0.965 | 0.975 | 0.927 | +1.0 | **-3.8** |
| Straight in (under 45°) | 3–25% | 186 | 0.054 | 0.000 | 0.000 | **-5.4** | **-5.4** |
| Straight in (under 45°) | 25–50% | 116 | 0.284 | 0.086 | 0.078 | **-19.8** | **-20.6** |
| Straight in (under 45°) | 50–75% | 236 | 0.525 | 0.331 | 0.280 | **-19.4** | **-24.5** |
| Straight in (under 45°) | 75–90% | 348 | 0.776 | 0.799 | 0.767 | +2.3 | -0.9 |
| Straight in (under 45°) | 90–95% | 250 | 0.908 | 0.940 | 0.936 | **+3.6** | +2.8 |
| Straight in (under 45°) | 95% and more | 267 | 0.929 | 0.985 | 0.944 | **+5.6** | +1.5 |
| Gap, to the side (60–120°) | 3–25% | 376 | 0.144 | 0.194 | 0.157 | **+5.0** | +1.3 |
| Gap, to the side (60–120°) | 25–50% | 183 | 0.508 | 0.585 | 0.519 | **+7.7** | +1.1 |
| Gap, to the side (60–120°) | 50–75% | 418 | 0.778 | 0.799 | 0.684 | +2.1 | **-9.4** |
| Gap, to the side (60–120°) | 75–90% | 715 | 0.927 | 0.899 | 0.848 | -2.8 | **-7.9** |
| Gap, to the side (60–120°) | 90–95% | 597 | 0.966 | 0.935 | 0.901 | **-3.1** | **-6.5** |
| Gap, to the side (60–120°) | 95% and more | 509 | 0.982 | 0.974 | 0.931 | -0.8 | **-5.1** |
| Straight back (150° and more) | 3–25% | 117 | 0.034 | 0.111 | 0.094 | **+7.7** | **+6.0** |
| Straight back (150° and more) | 25–50% | 59 | 0.169 | 0.288 | 0.288 | **+11.9** | **+11.9** |
| Straight back (150° and more) | 50–75% | 114 | 0.386 | 0.412 | 0.307 | +2.6 | **-7.9** |
| Straight back (150° and more) | 75–90% | 235 | 0.787 | 0.706 | 0.651 | **-8.1** | **-13.6** |
| Straight back (150° and more) | 90–95% | 569 | 0.933 | 0.905 | 0.852 | -2.8 | **-8.1** |
| Straight back (150° and more) | 95% and more | 194 | 0.964 | 0.974 | 0.881 | +1.0 | **-8.3** |

Handicap, ft (extra distance that makes a run to the side as hard):

| Way he runs | MLB | Ordinary game | Physical outfielder |
| --- | ---: | ---: | ---: |
| 0–30° | +2.2 | +3.8 | +4.1 |
| 30–60° | +0.9 | +1.2 | +2.7 |
| 60–90° | -1.6 | -2.1 | +0.1 |
| 90–120° | -4.3 | -3.8 | -1.2 |
| 120–150° | -2.4 | -2.4 | -0.0 |
| 150–165° | +6.1 | +7.1 | +8.8 |
| 165–181° | +8.6 | +8.8 | +11.7 |

**Straight in, hard and easy.** On the hardest balls straight in (3–25%) he catches 0 of 221 in 2024 and 0 of 186 in 2023. MLB catches 8.6% and 5.4%. The ordinary game catches none. These are dives and shoestring catches, and the mode gives dives back to the ordinary model. On the 25–50% balls he catches 6.7% and 7.8% (MLB 21.2% and 28.4%, ordinary 6.7% and 8.6%). On the 50–75% balls he catches 37.6% and 28.0% (MLB 50.5% and 52.5%, ordinary 39.0% and 33.1%). On easy balls straight in (75% and more) he is 0.9 to 2.8 points from MLB in all six groups, which is closer than the ordinary game (+2.3 to +6.0).

**Straight back.** His handicap straight back is +10.0 and +11.1 ft in 2024 (MLB +7.0 and +9.6, ordinary +7.7 and +8.4). The fitted loss of 2.9 m/s and his hips (70% backward) now both act for most of the chase.

**`catch_chance_gate`.** The gate passes in the standard game (1 test, 915 balls). With `BB_OUTFIELD_FLY=default` it fails on its first check: the routine group is caught 94.9% of the time and the gate asks for 97%. This is the glove gap in [section 8](#8-known-gaps). The gate runs in the standard game only, so GitHub's check is not affected.

**Experiment: the 5% threshold (`weber=5`), all routes.** This value was fitted to the 2024 catches, so only 2023 is a check of it.

| MLB chance | 2024, experiment − MLB | 2023, experiment − MLB |
| --- | ---: | ---: |
| 3–25% | +0.5 | **+4.8** |
| 25–50% | +2.5 | +1.8 |
| 50–75% | −0.2 | −2.8 |
| 75–90% | **−3.2** | **−3.3** |
| 90–95% | −2.6 | **−3.5** |
| 95% and more | **−3.4** | **−3.3** |

With this setting the medium balls straight in improve (−11.5 → +0.9 in 2024, −19.4 → −5.1 in 2023), and the hard balls straight back are caught 18 to 34 points too often (for example +25.2, +33.9 and +28.9 in 2024 below 75%).

## 7. What decided each ball

The man is the outfielder who has the position that fielded the ball in MLB's data.

| | 2024 | 2023 |
| --- | ---: | ---: |
| Balls replayed | 8,374 | 8,300 |
| Decided by his glove | 3,748 | 3,746 |
| … caught (pocket, then closed) | 3,604 (96.2%) | 3,590 (95.8%) |
| … off the rim, ball live | 93 (2.5%) | 110 (2.9%) |
| … past his glove, not touched | 51 (1.4%) | 46 (1.2%) |
| Rim balls caught after all (by him or another fielder) | 19 | 24 |
| Given back at the wall | 1,791 | 1,792 |
| Given back, ball down before he is there | 1,294 | 1,205 |
| Given back, no chance | 593 | 642 |
| Given back to dive | 278 | 292 |
| Taken by the ordinary reach test when his read changed in the last tick (`Late`) | 230 | 212 |
| Another fielder's ball, or he was not the one | 440 | 411 |

Of the 5,661 balls that an outfielder caught in the 2024 replay, this man's own glove caught 3,604.

## 8. Known gaps

- **The aim of 3 points is not met.** See [section 1](#1-results-in-short).
- **The fitted loss and his body together are too much.** At the laboratory threshold the loss ends a median 2.98 s after contact. It was fitted to a player with no hip or foot limits, so with the body it charges the same cost a second time. To take the loss away needs a measured model of his first read of the ball's depth. The model has only the angle, and the angle alone is seen too late ([section 4](#4-can-the-changing-angle-replace-line_loss)).
- **Balls to the side are too hard.** His handicap to the side is −0.2 to −0.4 ft in 2024 (MLB −1.5 to −3.5). The sideways share (62%) is from one sideways technique with no crossover step ([sources](#12-sources)), and the shares between the measured directions are an estimate.
- **The glove drops too many routine balls.** About 2.5% of the balls it decides hit the rim and 1.4% pass it. The arm is the first-base arm: it swings around his body when the ball crosses his midline late, and lags 4 to 10 cm. Hands errors of 2.5σ and more also hit the rim.
- **`Late` hand-backs.** On 230 balls of 2024 (2.7%) the ordinary reach test still takes the ball, because his read changed in the tick in which the ball reached him. Each is recorded, but his glove did not decide them.
- **The sun costs him more than it costs the standard player** (19 of 300 against 13 of 310 on the test grid). The standard player's hands follow a fitted rule. No measurement was found to say which is nearer to real outfielders.
- **The head-turn cost is an estimate.** 0.28 m/s is from a 9.1 m sprint with the head held on a target at the side ([Dysterheft et al. 2013](https://doi.org/10.70252/ynnt5855)). The mode charges it for a whole run with the ball behind him.
- **No body contact.** The sweep tests the glove opening only. A ball cannot hit his chest or his arm in this mode.
- **A glove crossed just before a bounce.** The ground is handled first in a tick. If the ball meets the ground and his glove in the same tick, the ground has it, also if the glove was first by a few milliseconds. The review named this case and could not produce it. It is not fixed.
- **Fact times.** The rules engine takes facts in time order. If a fact from the decisions of the same tick (a throw, a tag) has a later time than the glove contact inside that tick, the contact is given that later time. The shift is less than one tick (1/60 s). Base touches by runners are not affected: they are heard after the glove.
- **He sees position and speed exactly**, 0.1 s late, when the sun does not hide the ball. Only his landing-point reads have noise.
- **Walls, dives, leaps, hops and deflected balls** stay with the ordinary model.
- **The viewer** draws the Rust skeleton as a plain capsule figure while he is measured. It changes to the ordinary figure at the hand-over, with a visible jump in pose. PR #1125's uniformed player can replace the capsule figure when it is merged.

## 9. What the review changed

The review of PR #1136 gave three blocking findings, seven that should be fixed and two small ones. All are addressed. One is addressed in this note and not in the code (braking, [section 2](#2-what-he-does-and-which-shortcuts-it-replaces)).

| Finding | What was wrong | Now | Test |
| --- | --- | --- | --- |
| Runner facts before the glove | Base touches of the same tick reached the rules before the glove contact, and the glove times were moved to the tick's end | The glove sweep runs before the runners' touches. Contact and control keep their measured times | `the_rules_hear_of_the_glove_before_a_later_base_touch`, `a_catch_is_a_pocket_entry_then_a_closed_glove` |
| He saw through the sun | The bend and the arm used the true ball while the sun hid it | No sight while it is hidden. The arm uses his last sights and his belief | `he_cannot_read_a_ball_the_sun_hides` |
| The viewer lost the exact contact | The ball track kept no sample at the contact, frames ended before control, and missing poses were bridged | The export keeps the contact and control instants and every tick. The viewer draws the ball from those frames and draws nothing across a gap | `whole_games_are_the_same_with_recording_on_and_off`, `a_measured_outfielder_ends_when_the_ordinary_player_has_the_ball`, `outfield-play.test.js` |
| Two men, one flight | Each man's sweep could take the same ball | The earliest contact in the tick has it | `the_earliest_glove_has_the_ball`, `two_men_under_one_fly_give_one_first_touch` |
| Rim rebound with the loss still lent | The next ball's chase began with his fitted speeds changed | His speeds are restored before any new free ball | `a_ball_off_his_glove_finds_his_fitted_speeds_restored` |
| A missed fly scored as a ground ball | The miss was noted at the landing, on the ground | A miss and a rim hit are noted in flight at their own times | `a_ball_past_his_glove_is_not_touched`, `a_ball_off_the_rim_stays_live` |
| The shade comparison left the mode | The "what if the sun were not there" replay used the ordinary player | It uses the same players as the play | `the_play_in_shade_keeps_the_same_players` |
| The figure hid the player who caught the ball | After a hand-back the capsule figure stayed for 0.75 s | The figure ends when Rust's measurement ends (`until`) | `a_measured_outfielder_ends_when_the_ordinary_player_has_the_ball`, `outfield-play.test.js` |
| A fitted threshold as the default | 5% was fitted to MLB's 2024 catches | The default is the laboratory 25%. 5% is an experiment | `the_settings_parse_from_words`, `the_fitted_line_loss_ends_when_he_sees_the_bend` |
| The ball in a closing glove | His looks and re-plans used the untouched path while the recorder followed the pocket | All of the play reads the ball in his pocket | `a_ball_in_a_closing_glove_is_seen_in_the_pocket` |
| Tests with quotas and no failed closure | Fixed minimum counts; no test of a glove that does not close; the ground-ball test skipped chased balls | The tests need one case or more of each kind. A failed closure and a chase that ends at the landing are tested | `a_glove_that_never_closes_lets_the_ball_go`, `his_chase_ends_when_the_ball_comes_down` |
| Unclear groups in this note | Rows, balls and clocks were mixed; one regression was missing; braking was described wrongly | [Section 3](#3-the-baseline-in-four-parts) defines them. The 75–90% straight-in result is in [section 6](#6-both-years-by-route) | |

Found during this work, not in the review: the ordinary reach test took about one catch in four at the last instant while his glove was up. His glove now decides those, and the rest are recorded as `Late`.

## 10. Checks

- **Recording on and off.** `whole_games_are_the_same_with_recording_on_and_off` plays three whole games both ways with the mode on. Facts, calls, evidence and the final digest are equal pitch by pitch. `recording_does_not_change_the_play` does the same on set flies.
- **Mode off.** `of_chance_replay` on the 2024 and 2023 balls gives the same ten result columns as the binary built from `main`. 60 standard games have the same digests as `main` (`digest_sets 30`). `the_mode_is_off_unless_chosen` finds no outfield track in an ordinary game.
- **A success and a possible failure for each shortcut.** Catch: `a_catch_is_a_pocket_entry_then_a_closed_glove`. Rim: `a_ball_off_the_rim_stays_live`. Miss: `a_ball_past_his_glove_is_not_touched`. No closure: `a_glove_that_never_closes_lets_the_ball_go`. Late read: `a_late_read_costs_catches_he_otherwise_makes`. Feet: `his_feet_cost_catches_the_ordinary_step_makes`, `a_cut_waits_for_a_shoe_on_the_ground`. Sun: `he_cannot_read_a_ball_the_sun_hides`. None of these names a seed, a play or a player.

## Clips

All four are from the regular Three.js viewer at quarter speed, with Broadcast on the left and the **Fielder** view on the right. Both games use average players and the same seed, and they are in the same state when the pitch is thrown. The ruling is not shown. The clips were recorded again with this version. The "after" clips show the mode at its default.

- **The liner straight in: no better route at the default.** A 91 mph liner at 18° straight at the centre fielder, down in 3.6 s. [Before](../media/motion/857-straight-in-before.mp4): he dives and the ball lands in front of him. [After](../media/motion/857-straight-in-after.mp4): his own body runs in with the fitted loss, he sees the bend 2.59 s into the play, his read then says that only a dive gets the ball, and the ordinary model takes the chase back at 3.156 s (`Handback::Dive`). The dive and the result are the same as before: a single. In the first version of this note he caught this ball. He did so only because the 5% threshold ended the loss 0.9 s sooner, and that value was fitted. In 120 paired games the default shows no ball that a better route reaches ([section 3](#3-the-baseline-in-four-parts)).
- **A miss.** An 89 mph fly at 27° to centre, down in 5.0 s. [Before](../media/motion/857-miss-before.mp4): a routine catch above his head. [After](../media/motion/857-miss-after.mp4): he is under the ball with his glove up and the ball passes 18 cm from the pocket at 4.904 s. It is not touched. It lands next to him. The scorer now gets the miss as a ball in the air, and the play is an error on the centre fielder. Misses of this kind are possible, but the mode has too many of them on routine balls ([section 8](#8-known-gaps)).

What the frame-by-frame check of the after clips found:

- The measured outfielder is a plain capsule figure in the team's colours. He has no face, hands or cloth.
- On the run in, his arms stay low and swing only a little. The first-base stride was made for short moves.
- At the hand-back the usual player takes over in one frame and dives. His body changes from the capsule pose to the usual pose in that frame. The capsule figure no longer stays over the player who has the ball.
- After the miss the capsule figure stays for 0.75 s while he turns on the spot, and then changes to the usual player. His pose jumps at that change.
- In Rust's frames of both plays a planted shoe does not move (0.0 mm between ticks), the thigh and the shin keep their lengths, and no tick is without a pose. In the frames that were checked by eye, no limb passes through another limb.


## 11. How to repeat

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

Settings are words with commas: `caution`, `line-loss`, `optical`, `pacing`, `body`, `glove`, `soft`, each with an optional `no-`, and `weber=N`. `default` is `caution,pacing,body,glove,weber=25`. `weber=5` is the fitted experiment.

## 12. Sources

- McLeod & Dienes 1996, J. Exp. Psychol. HPP 22:531: fielders run so that the tangent of the ball's angle rises at a steady rate. <https://users.sussex.ac.uk/~dienes/McLeod%20&%20Dienes%201996.pdf>
- Fink, Foo & Warren 2009, J. Vision 9(13):14: fielders in a virtual field follow the optical acceleration, not a predicted landing point. <https://pmc.ncbi.nlm.nih.gov/articles/PMC3816735/>
- Brouwer, Brenner & Smeets 2002, Percept. Psychophys. 64:1160: "A change of about 25% was needed to detect acceleration", at presentations of 0.3, 0.6 and 0.9 s. The paper also finds that expert outfielders began to move before that threshold could have been reached. <https://personal.fgb.vu.nl/~jsmeets/2002/Acceleration-P%26P02.pdf>
- Babler & Dannemiller 1993, J. Exp. Psychol. HPP 19:15: about 20%. <https://doi.org/10.1037//0096-1523.19.1.15>
- Zaal, Bongers, Pepping & Bootsma 2012, Atten. Percept. Psychophys. 74:1488. <https://pmc.ncbi.nlm.nih.gov/articles/PMC3447139/>
- Brenner & Smeets 2018, J. Neurophysiol.: visual information acts on a movement at least 100 ms later. <https://journals.physiology.org/doi/full/10.1152/jn.00517.2018>
- Weyand et al. 2010, J. Appl. Physiol. 108:950: backward top speed 6.42 against 9.10 m/s forward (0.71), 7 subjects on a treadmill. <https://journals.physiology.org/doi/full/10.1152/japplphysiol.00947.2009>
- Arata: backward 5.1 against 7.3 m/s (0.70, range 0.60 to 0.79). <https://pages.uoregon.edu/btbates/backward/alan2.htm>
- Postma, Wieling, Lemmink & Zaal 2022, Ecol. Psychol. 34:133: peak speed 5.20 backward against 7.63 m/s forward (0.68), peak acceleration 3.35 against 4.58 m/s² (0.73), 31 players. <https://www.tandfonline.com/doi/full/10.1080/10407413.2022.2120397>
- Gulin & Vučetić 2023, "Analysis of sprinting speed in different directions" (a conference abstract; only the abstract was read): 30.5 km/h forward, 19.0 sideways and 19.3 backward over 40 m, 11 students. This gives 0.62 sideways. The same authors' 2024 paper (12 soccer players) gives 0.63 and says that a crossover step may give another result. <https://croris.hr/crosbi/publikacija/resolve/croris/797457>, <https://www.kif.unizg.hr/_news/18434/Proceedings.pdf>
- Dysterheft et al. 2013, Int. J. Exerc. Sci.: the mean speed of a 9.1 m sprint from a 90° start to the right was 0.28 m/s lower with the head held on a target at the side (0.18 m/s to the left, not significant). 19 subjects. It is not a measurement of a long run with the ball behind the runner. <https://doi.org/10.70252/ynnt5855>
- Petriello 2017, MLB.com: catch probability takes 1 ft/s off within 30° of straight back. <https://www.mlb.com/news/catch-probability-updated-to-include-direction-c232532408>
- MLB data: Baseball Savant catch probability and Outfielder Jump, as in the [catch-chance note](2026-12-25-catch-chance-gate.md) and the [jump note](2026-12-07-outfield-jump.md).
