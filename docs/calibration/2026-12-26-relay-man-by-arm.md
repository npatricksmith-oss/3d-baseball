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

The standard run, 300 games each, seeds 0 [1000], against main `5e07f2be`. The change does not move the game totals; the differences are chance.

| | Before | After | MLB |
| --- | --- | --- | --- |
| Runs per team-game | 4.44 [4.53] | 4.42 [4.51] | about 4.4 |
| K% | 19.7 [19.4] | 19.7 [19.4] | |
| BB% | 11.8 [12.0] | 11.8 [12.0] | |
| HR/PA | 2.28% [2.41%] | 2.27% [2.42%] | |
| Reached on a ball in play | 31.0% [30.6%] | 31.1% [30.7%] | |
| Hits on ground balls | .239 [.234] | .241 [.236] | .242 |
| Hits on line drives | .689 [.676] | .689 [.675] | about .68 |
| Hits on fly balls | .109 [.103] | .108 [.101] | .129 |
| Hits on pop-ups | .004 [.004] | .004 [.004] | about .02 |

Plate appearances per team-game 39.4 [38.9] before and 39.5 [38.9] after; pitches per game 291 [287] and 292 [287]. There are no rules warnings. All players in these games are average. In a league, the arms differ, and there the change shows.

## 5. Not solved

- With average arms, runners on third still go too often at 250–300 ft (87% and 100%; MLB about half and 90%).
- The rule uses the throw home for every base. A relay toward third uses the same depth.
- The distance does not change with the wind. The outfielder's own choice of throw does use the wind.

## Viewer: men who rush to a base

The changed games gave the viewer tests a new play (game 11, play 39). There a shortstop was drawn at 9.1 m/s on his way to a base with a runner on it. The recording had him at 6.4 m/s. `threejs/bag-room.js` moves such a man to a spot beside the base, and it pulled him toward that spot from several metres away. Now the pull is never longer than the distance from the base to the spot. In games 1 to 48 this part of the viewer drew 16 of 125 such men faster than 8.5 m/s and faster than recorded. Now it is 3.
