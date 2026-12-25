# How a fielder reads a ball after it bounces (2026-12-25, #143)

**Result.** A fielder who watches a ball bounce now expects a hard ground ball to skid before it rolls, knows how little he can see of a ball's spin, and sees the mound. Two seconds after the bounce an outfielder's error on a ground ball, along his line of sight, falls from 1.9 m to 1.05 m, and an infielder's from 0.37 m to 0.30 m. Both are now about as sure of the ball as they should be. Games change little: runs per team-game 4.44 → 4.41 [4.37 → 4.43].

Issue #143 is the list that the [bounce-track review](../reviews/2026-11-21-opus-bounce-track-review.md) left open. Spec: agent-models §5.1, *Across the bounces*. Code: `Track::bounce`, `Slide` and `Track::roll_to` in `live.rs`.

## 1. The list, on today's main

Measured on the head of PR #833 (`3da01acb`), 60 games, seeds 0–59, average fielders (`examples/bounce_read_probe.rs`).

| Item | State |
| --- | --- |
| P3-1: the spin a fielder cannot see at a bounce, 1,000 rpm, has no source | Sourced (§2) |
| P3-1: then count again how often a look does not fit his estimate | 249 → 88 in the same 60 games (§2 to §4) |
| P3-3: outfielders too sure after the bounce | Cause found: the slide (§3) |
| P3-4: the drift of a roll acts across it too | Tried, no effect, left (§5) |
| A ball at rest at the wall read beyond the wall | Already right: 0.01 m off at most, 203 reads |

"Too sure" is measured by error²/σ²: his squared error over the variance he gives himself. An honest fielder has 1.

## 2. The spin he cannot see

At each bounce his track adds the spin he cannot know. The probe compares the spin he believes in with the ball's own. RMS difference for the infielders, rpm:

| | About the axis along its way (gyro, side) | About the axis across it (topspin, backspin) | n |
| --- | --- | --- | --- |
| First bounce, ground ball | 1,701 | 637 | 3,741 |
| First bounce, liner | 1,358 | 213 | 2,478 |
| First bounce, fly | 1,269 | 405 | 588 |
| Later bounce, ground ball | 906 | 656 | 3,413 |
| Later bounce, liner | 382 | 471 | 2,232 |

So one number for both axes was wrong in both directions: too small for the gyro and side spin, twice too large for the topspin, which is the one that decides how fast the ball comes off the ground. The constants are now `BOUNCE_SPIN_RPM` = 1,550 and 500 (first bounce), 750 and 500 (later), and `BOUNCED_SPIN_RPM` = 800, 500 and 1,450 (about the vertical) for the spin a bounce leaves.

These are a count in the game's own world, as the typical-spin tables are: they say how well a man who knows the game's typical spins can know the spin of one ball. They follow the contact model and must be counted again when it changes.

## 3. The slide

Since 2026-12-09 a ball that comes to roll still slipping slides first and slows at μ·g, 4.4 m/s² on grass, against about 1 m/s² for a roll (air drag left out). A fielder did not expect it. The probe splits the rolls by whether the ball slid for more than 0.1 s. Error²/σ² of the ball's speed along the infielder's line of sight, with the RMS error of that speed in brackets:

| Time from the start of the roll | Rolls at once | Slides, before | Slides, now |
| --- | --- | --- | --- |
| 0.2 s | 1.0 | 4.8 (0.52 m/s) | 0.8 (0.25 m/s) |
| 0.4 s | 0.9 | 9.7 (0.64 m/s) | 0.8 (0.20 m/s) |
| 1.0 s | 1.1 | 6.1 (0.35 m/s) | 0.7 (0.16 m/s) |
| 1.5 s | 1.0 | 15.0 (0.50 m/s) | 0.9 (0.13 m/s) |
| 2.0 s | 1.0 | 9.7 (0.38 m/s) | 0.9 (0.12 m/s) |

Balls that roll at once were read honestly all the time. The whole fault is the slide. While the ball slid he had it 0.6–0.7 m/s too fast. He learned that as extra slowing, kept it when the slide had ended, and then had the ball 0.4 m/s too slow.

**The change.** He cannot see the slip, but he has a belief of it already: his own bounce law gives the spin the ball left the ground with, and every hop he follows uses that spin. His track now slides for as long as that spin says. How long is open by the topspin he cannot see (600 rpm for ground balls) and by his read of the speed. While it is open, his ball slows between the two rates, by the chance that it still slides, and his doubt of its speed grows.

*Built first:* a sharp end to the slide with the spin alone (500 rpm) as its doubt. Outfielders 60–80 m away who had the slide too long then learned that the ball slows less than it does; their error²/σ² 3 s into the roll was 12.

*Then:* the open end above, but with the time of the slide from the ground's friction alone. The air slows a fast ball too, so its slip is gone sooner: a ball without spin at 30 m/s on grass slides 1.4 s, not 1.9 s. The review of the pull request found this. An outfielder's error²/σ² 3 s into the roll of a sliding ball was still 4.6 (mean; median 0.4). His slide now ends by the world's own law (`ground::slide_time`), and it is 1.05. On the 60 other games it goes from 2.1 to 1.0.

**Not changed.** Reads without a track (the snapshot read, runners, a path foreseen while the ball is still in the air) do not expect a slide. They carry no belief of the spin after a bounce.

## 4. The mound

The ground has had a mound since the park was built, but a fielder's track took it for flat ground: a ball that bounced on it was believed up to 25 cm lower, and its hop missed the slope. A moment after the bounce his error²/σ² for the height was 4.8 on ground balls. With the ground's height and slope at the place where he believes the ball is, it is 1.0. He does not know exactly where on the slope the ball is, so he does not know its height exactly, and his track keeps that doubt (also from the review).

This was not on the list. The measurement showed it.

## 5. Tried and left

**The drift across the roll (P3-4).** With the drift along the roll only, no number in the table of §6 moves by more than 0.05. The allowance across the roll stays.

**What is left.** An outfielder is still 5–15% too sure of where the ball is along his line of sight (error²/σ² 1.1–1.3), as he is before the bounce (1.1).

## 6. Before and after

Error²/σ² along the line of sight (RMS error), all balls, 60 games:

| From the first bounce | Outfielders, before | Outfielders, now | Infielders, before | Infielders, now |
| --- | --- | --- | --- | --- |
| −0.05 s (in the air) | 1.13 (1.12 m) | 1.12 (1.12 m) | 1.05 (0.30 m) | 1.05 (0.30 m) |
| +0.05 s | 1.03 (0.98 m) | 1.01 (0.98 m) | 1.03 (0.27 m) | 0.97 (0.27 m) |
| +1 s | 1.77 (1.31 m) | 1.23 (1.10 m) | 1.68 (0.33 m) | 1.12 (0.31 m) |
| +2 s | 2.88 (1.78 m) | 1.30 (1.10 m) | 2.04 (0.39 m) | 1.18 (0.34 m) |

The constants were chosen on these seeds. On 60 other games (seeds 300–359) the new version gives, at +1 s and +2 s, 1.31 and 1.39 for outfielders and 1.12 and 1.13 for infielders; for the speed of a sliding ball (the table of §3) it gives 0.7–0.9. So the result holds on games that did not choose it. There, 112 looks did not fit the estimate.

**The same MLB balls.** 24,318 balls in play (Savant, 1–20 May and 1–20 June 2024, no bunts), played by the game's fielders with a runner on first and one out (`examples/mlb_bip_replay.rs 1 1`). Each ball has the same random draws in both versions.

| | Before | After |
| --- | --- | --- |
| Batter reached | 9,550 | 9,555 |
| Doubles | 1,219 | 1,202 |
| Triples | 81 | 88 |
| Runner from first to third or home | 3,856 | 3,824 |
| Runner from first put out | 5,202 | 5,230 |
| Outfield pickup of a ground ball | | 0.004 s sooner |

One play in ten changes, nearly all by hundredths of a second. The outfielder gets to the ball at the same time because he already ran to about the right place: his error was largest late, when the ball was close or he was not the one who fielded it.

**Games.** The standard run, 300 games per set, seeds 0 and [1000]. Before is PR #833.

| Measure | Before | After |
| --- | --- | --- |
| Runs per team-game | 4.44 [4.37] | 4.41 [4.43] |
| Reached on balls in play | 31.1% [30.4%] | 30.9% [30.6%] |
| Ground-ball hits | .272 [.269] | .270 [.269] |
| Line-drive hits | .691 [.662] | .692 [.669] |
| Fly-ball hits | .110 [.106] | .115 [.104] |

All of it is inside the spread between two sets of games. No rules warnings.
