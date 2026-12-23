# Coming into second and third: brake or slide (issue #119)

## What was wrong

A runner who meant to stop at second or third ran onto the bag at full speed
and was still from the next tick: about 8 m/s to rest in 1/60 s. He took his
look for the next base on the bag, so he had to arrive at speed to keep that
choice. His time of arrival was that of a man who runs through the base.

In 30 whole games (seeds 1–30) on main `ed04ae48`, runner tracks lost speed
faster than 12 m/s² between two 0.1 s samples 454 times at second and 248
times at third. The simulation made no slide on a ball in play.

## What changed

The model is in [agent-models §6.2](../agent-models.md), "Coming into a base".
In short:

- **Nothing on him.** He brakes onto the bag on his feet and steps on it at
  walking speed. He touches about 0.9 s later than before.
- **A play may be made on him, or he may yet go on.** He keeps his speed and
  takes his look 0.42 s short of the bag. If he stays, he slides feet first.
  His foot touches about 0.02 s later than a run through, and he is up 0.6 s
  after his body stops on the bag.
- **Ball still in the air.** No play can be made on him yet. If he would not
  go on, or the runner ahead has not cleared the next base, he brakes in. He
  does not slide on a foul fly, a pop out or a home run.

A steal, a pickoff return, a dive back, first base and home keep their models.

**Added 2026-12-22: a turn past the bag.** With the ball beyond the infield and
time to get back, he rounds the bag by up to 3 m, looks again, and goes on or
comes back.

## With the turn past second and third (2026-12-22)

"Main" is `521473fc` (its game numbers are the same as `77725a34`). "No turn"
is this branch before the turn. "With turn" is `43c66604`. Second seed set in
brackets. The extra-base rows are from `--example extra_base_rates`, counted
on the same turn code just before that commit.

| Measure | Main | No turn | With turn |
|:---|:---|:---|:---|
| Runs per team-game | 3.55 [3.49] | 3.44 [3.35] | 3.52 [3.46] |
| K% | 19.1% [19.3%] | 19.0% [19.5%] | 18.9% [19.5%] |
| BB% | 11.9% [12.0%] | 11.9% [12.0%] | 11.9% [11.9%] |
| HR/PA | 2.41% [2.30%] | 2.33% [2.23%] | 2.39% [2.28%] |
| Reached on BIP | 27.7% [27.3%] | 27.5% [27.5%] | 27.7% [27.5%] |
| First to third on a single | 31.7% [28.6%] | 22.3% [19.1%] | 28.4% [26.1%] |
| Second to home on a single | 64.2% [60.9%] | 66.0% [62.0%] | 64.4% [60.3%] |
| First to home on a double | 40.5% [35.5%] | 33.0% [28.4%] | 41.8% [33.5%] |
| Thrown out on those three | 44 [52] | 30 [36] | 33 [46] |
| Rules warnings | 0 [0] | 0 [0] | 0 [0] |

The turn gives back about two thirds of the lost first-to-third advances and
most of the lost advances home from first. Runs are 0.03 below main in both
sets, which is inside the noise. In 300 games a runner went past second or third
and came back 426 [398] times, and was tagged out off the bag 7 [14] times.

**The same check on the newest main.** Main then gained infielders who keep after
a ball (#585), which changes the ground balls that reach the outfield. "Main" is
`c310e44a`, "this branch" is `34a7154b`. This is the comparison to use.

| Measure | Main | This branch |
|:---|:---|:---|
| Runs per team-game | 3.34 [3.38] | 3.29 [3.35] |
| First to third on a single | 28.1% [27.2%] | 24.1% [24.8%] |
| Second to home on a single | 58.3% [55.7%] | 57.0% [54.9%] |
| First to home on a double | 40.5% [35.1%] | 41.5% [35.2%] |
| Thrown out on those three | 48 [47] | 31 [43] |
| Past second or third and back | 61 [60] | 369 [389] |
| Tagged out off the bag after that | 9 [4] | 9 [13] |
| Rules warnings | 0 [0] | 0 [0] |

I did not measure the branch without the turn on this main.

**How far he goes, and why 3 m.** I found no measurement of the turn at second
or third. The two lengths are choices. Three versions, 300 games a set:

| Longest / shortest turn | First to third | Out on the three plays | Tagged after a turn |
|:---|:---|:---|:---|
| 6 m / 3 m | 27.0% [24.6%] | 31 [44] | 11 [18] |
| 6 m / 2 m | 28.9% [26.8%] | 39 [57] | 13 [26] |
| **3 m / 2 m (kept)** | 28.4% [26.1%] | 33 [46] | 7 [14] |

**Slides with the ball far away remain.** In 60 games, slides that started with
the ball more than 30 m away fell from 137 to 107, and those with the ball
loose from 35 to 9. All slides hardly changed (513 → 502). In most of the 107 a
fielder holds the ball or a throw is in the air, and the runner believes that
the ball can get to his base in time.

## Numbers before the turn, on main of 2026-12-22

Main gained slower starts for runners (#443) and the mound and surface layout
(#560) after the first runs below. "Before" is main `77725a34`, "after" is this
branch merged with it (`6fb97671`). Second seed set in brackets.

| Measure | Before | After |
|:---|:---|:---|
| Runs per team-game | 3.55 [3.49] | 3.44 [3.35] |
| K% | 19.1% [19.3%] | 19.0% [19.5%] |
| BB% | 11.9% [12.0%] | 11.9% [12.0%] |
| HR/PA | 2.41% [2.30%] | 2.33% [2.23%] |
| Reached on BIP | 27.7% [27.3%] | 27.5% [27.5%] |
| First to third on a single | 31.7% [28.6%] | 22.3% [19.1%] |
| Second to home on a single | 64.2% [60.9%] | 66.0% [62.0%] |
| First to home on a double | 40.5% [35.5%] | 33.0% [28.4%] |
| Thrown out on those three | 44 [52] | 30 [36] |
| Rules warnings | 0 [0] | 0 [0] |

Runs now fall in both sets. **The cost is larger than in the first runs:** first
to third falls by 9 points, not 7. On this main, first to third and first to home
on a double were close to the MLB rates (about 28–34% and 38% in our notes). With
this change both are below them. That is why the turn was built (above).

Mean times from contact (`base_times 300 0`): batter to second on a double
8.50 → 8.85 s, first to second (stays) on a single 3.55 → 3.89 s, first to third
on a single 7.09 → 7.61 s, second to home on a single 6.88 → 6.88 s.

The counts of hard stops and slides, and the versions not kept, were not run again.

## First numbers (before #443 and #560)

All runs use the locked release build. "Before" is main `ed04ae48` (its sim
code is the same as `ca247752`). The second value in brackets is the second
seed set.

**The two 300-game sets** (`sim-cli games --n 300`, `--seed 0` [`--seed 1000`]):

| Measure | Before | After |
|:---|:---|:---|
| Runs per team-game | 3.54 [3.42] | 3.59 [3.29] |
| PA per team-game | 37.9 [38.1] | 38.2 [37.8] |
| Pitches per game | 280 [280] | 282 [279] |
| K% | 19.0% [19.5%] | 19.1% [19.4%] |
| BB% | 11.9% [12.0%] | 11.9% [12.1%] |
| HR/PA | 2.44% [2.33%] | 2.45% [2.26%] |
| Reached on BIP | 28.2% [28.0%] | 28.5% [27.9%] |
| GB hit / FC / 2+ outs | .237 / .055 / .071 [.226 / .058 / .072] | .239 / .055 / .072 [.227 / .060 / .072] |
| LD / FB / PU hit | .608 / .067 / .001 [.616 / .075 / .000] | .609 / .069 / .001 [.610 / .074 / .000] |
| SB / CS | 407 / 88 [393 / 96] | 406 / 89 [389 / 99] |
| Extra-inning games / walk-offs | 35 / 33 [39 / 26] | 36 / 31 [38 / 28] |
| Rules warnings | 0 [0] | 0 [0] |

Runs moved up in one set and down in the other. The two sets differ from
each other by 0.1–0.2 runs, so this is not a clear effect either way.

**Extra bases** (`--example extra_base_rates 300 <first seed>`, first seeds 0
[1,000,003,000]; chances, taken, thrown out):

| Chance | Before | After |
|:---|:---|:---|
| First to third on a single | 1062, 281, 28 = 26.5% [1022, 251, 19 = 24.6%] | 1111, 222, 23 = 20.0% [1017, 178, 21 = 17.5%] |
| Second to home on a single | 624, 365, 6 = 58.5% [619, 355, 11 = 57.4%] | 653, 387, 4 = 59.3% [629, 347, 7 = 55.2%] |
| First to home on a double | 231, 84, 1 = 36.4% [216, 52, 0 = 24.1%] | 229, 72, 1 = 31.4% [205, 37, 2 = 18.0%] |

**This is the cost.** First to third on a single falls by about 7 points, and
it was already under MLB (about 28%). First to home on a double falls by
about 5 points. Second to home does not change. Outs on the bases do not
change (hits, seed 0: batter tagged out 43 → 37, other runners 35 → 28).

The cause: he can no longer decide on the bag at full speed. He commits about
0.4 s earlier with a less sure read, and a runner who stops must start again
from rest.

**Times** (`--example base_times 300 0`, mean seconds from contact):

| Run | Before | After |
|:---|:---|:---|
| Batter to second on a double | 8.57 | 8.91 |
| First to second (stays) on a single | 3.71 | 4.04 |
| First to third on a single | 7.35 | 7.95 |
| Second to home on a single | 7.15 | 7.17 |
| Batter to first on a single | 4.53 | 4.53 |

**Stops and slides in 30 whole games** (seeds 1–30, the same measure as
above): hard stops at second 454 → 77, at third 248 → 10. Slides: 0 → 252
(8.4 a game). The 87 hard stops left at second and third are:

- 50 steals (and bases taken on defensive indifference);
- 23 runners going back to a base at a run, which this change does not touch;
- 11 losses of speed on the turn at third with no stop;
- 2 runners who eased in, saw a throw, hurried, and stepped on the bag at
  less than slide speed (5 m/s);
- 1 runner stopped by the home-run call before his trot.

Of the 252 slides, the ball was within 4 m of the bag by the touch in 45,
within 1 s after it in 3, later in 12 and never in 192. Most of the 192 are
runners forced to the next base on an infield ball that is thrown somewhere
else. A real runner also slides there when a force is possible. No slide is
left on a foul ball, a pop out or a home run. Before the rule for a ball
still in the air there were 46 of those in the same 30 games.

## Versions I measured and did not keep

First to third on a single in the seed-0 probe (before: 281 of 1062 taken,
28 out):

| Version | Taken | Out |
|:---|:---|:---|
| One look at the braking point (6.7 m out), no second look | 212 of 1110 | 22 |
| The same, with a second look when he has braked to turning speed | 232 of 1078 | 41 |
| He watches the ball all through his braking and can change his mind | 242 of 1094 | 64 |
| **Kept:** he looks 0.42 s out, then stays or goes | 222 of 1111 | 23 |

The versions that keep more extra bases do it with late changes of mind, and
those put many more runners out.

## What is open

- **The length of the turn** at second and third has no source.
- **First to third** was 2 to 4 points below main. *Done 2026-12-23:* runners
  need less in hand for third ([note](2026-12-23-first-to-third-caution.md)).
- A steal still ends with a stop on the bag (its slide is drawn by the
  viewer). A runner going back to his base at a run still stops dead on it.
- A runner who eases in and then sees a throw can slide late, a step from
  the bag. This is rare (2 of 327 slides in an earlier count). The viewer
  draws a slide that starts less than 1.5 m from the bag on his feet.
