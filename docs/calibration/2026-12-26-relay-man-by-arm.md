# The relay man goes by the outfielder's arm (2026-12-26, #153)

**Result.** The infield now lines up for an outfielder's throw home by how strong his arm is. A strong arm throws home through the cutoff man from deeper. A weak arm uses a relay man from closer in. The cutoff man also goes to his spot while the fly is in the air, so he is there when the throw comes.

Issue #153 has two parts, both from [an old review](../reviews/2026-11-20-opus-catch-throw-fix-review.md) (P3-2, P3-3). Both were still true on main `58b90afb`.

## 1. What was wrong

**One distance for every arm.** A relay man went out on each ball fielded more than 80 m (262 ft) from home. For a strong arm, one long throw through the cutoff man is 0.1–0.2 s quicker at 270–295 ft. Runners saw the relay and scored. Thus a strong arm did not hold runners on third.

**A late cutoff man.** On a fly he started to run at the catch. The outfielder lets the ball go about one second later. On catches at 225–250 ft the cutoff man was then 15 m from his spot.

## 2. The change

- **`relay_depth_m(arm)`** (`live/relay_depth.rs`). It finds the nearest distance at which the relay is the better route home. It uses the rule that the outfielder already uses to choose his throw: the time of each route, what its throws are likely to miss by, and 0.12 s in favour of the relay from deep. There is no new number to tune.

  | Arm | Relay man from |
  | --- | --- |
  | 75 mph | 72 m (235 ft) |
  | 80 mph | 77 m (253 ft) |
  | 85 mph | 84 m (275 ft) |
  | 90 mph | 92 m (300 ft) |
  | 95 mph | 99 m (326 ft) |
  | Average left / centre / right fielder | 80 / 83 / 84 m (263 / 272 / 275 ft) |

  Nathan's own write-up says a relay man from about 280 ft ([baseball-throw.md](../baseball-throw.md)). These arms are the speeds of usual full throws in the game, which are lower than Statcast's figure for a player's hardest throws.
- **`fly_cutoff`** (`live/fly_cutoff.rs`). With a runner on third and fewer than two out, the first baseman (the third baseman on a ball to left) goes to his spot while the ball is in the air. He goes only if no infielder can make the play.
- **No late trade.** Near the limit the two men could trade the job as the outfielder stepped to the catch. The man who is already out now keeps it through 5 m either way (`PAST_OF_M`, an existing number).

## 3. Flies with a runner on third

`examples/relay_probe.rs`, 2,000 made-up flies, one out, average fielders, runners of mixed speed. "Late" is a man more than 5 m from his spot when the outfielder throws home. The MLB numbers are in [the tag-up note](2026-11-14-tag-ups.md) §2.

| Catch, average arms | Runner sent | Safe when sent | Throws home with a late man | MLB sent / safe |
| --- | --- | --- | --- | --- |
| 225–250 ft | 36% → 47% | 89% → 94% | 8 of 8 → 0 of 8 | 41% / 90% (225–275 ft) |
| 250–275 ft | 86% → 87% | 98% → 98% | 43 of 212 → 9 of 166 | about half / 83% or more |
| 275–300 ft | 100% → 100% | 100% → 100% | 0 → 0 | about 90% / 95% |

| Catch, arms 6 mph stronger | Runner sent | Safe when sent |
| --- | --- | --- |
| 225–250 ft | 12% → 14% | 92% → 93% |
| 250–275 ft | 70% → 56% | 99% → 95% |
| 275–300 ft | 100% → 96% | 100% → 99% |

| Catch, arms 6 mph weaker | Runner sent | Safe when sent |
| --- | --- | --- |
| 225–250 ft | 74% → 75% | 99% → 100% |
| 250–275 ft | 96% → 99% | 99% → 100% |

A strong arm now holds more runners, as in MLB. With average arms, runners go a little more on the shortest flies. A cutoff man at his spot makes the outfielder keep his throw low, which costs a few hundredths of a second, and the runner sees him there.

## 4. Games

STDTABLE

## 5. Not solved

- With average arms, runners on third still go too often at 250–300 ft (87% and 100%; MLB about half and 90%).
- The rule uses the throw home for every base. A relay toward third uses the same depth.
- The rule for a strong arm is the same in wind. The outfielder's own choice of throw does use the wind.
