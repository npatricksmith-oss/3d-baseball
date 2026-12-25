# The ball on the ground slows down as on a major-league field (2026-12-25, #136)

**In short.** Hard, low hits kept too much speed on the grass. They got to the outfielders too soon, and too many went past them to the wall. The ground is now as soft as the major-league fields in the Penn State survey, and a ball that rolls or slides near its top speed meets more air. Runs per team-game go 3.86 → 3.72 [3.90 → 3.65] and hits on ground balls .264 → .245 [.253 → .239] (MLB .242). With two outs, a runner on first still scores on a double too often. The cause of that is where doubles land, which is a batting question (#167).

## 1. The issue, and what was already done

[#136](https://github.com/npatricksmith-oss/3d-baseball/issues/136) is from December: runners from first scored on 53% of doubles (MLB 38%), and outfielders picked balls up about 0.45 s early. Main `cb47277a` and its merged work already have most of it: the runner looks before he gets to the bag, holds on balls in the air, and reads the relay. What is left, `extra_base_rates`, against Retrosheet 2024:

| Runner on first scores on a double | None out | One out | Two out |
| --- | --- | --- | --- |
| Main | 31% | 32% | 64% |
| MLB | 29% | 32% | 52% |

- **None and one out** match MLB. Nothing to repair.
- **Two out** is too high. When the sim plays MLB's own doubles (`mlb_bip_replay`), its runners score on 63% of them with two outs (MLB 55%) and 33% with none out (MLB 31%). The larger part of the rest is where the sim's doubles land: too few in the corners and too many to the wall in the gaps. That is the direction of the batted ball (#166, #167).
- **The pickup.** Hard balls almost straight at an outfielder were still picked up about 0.3 s earlier than on MLB video ([note](2026-12-13-hard-grounder-pickup.md)). This is the ball, not the fielder. It is the fault repaired here.

## 2. The cause

Two numbers for the ground had weak sources:

| Number | Before | Now | Why |
| --- | --- | --- | --- |
| Loss at a bounce, dirt | 0.0092 s/m | 0.0114 s/m | The fit used the mean of all 15 skinned infields in the survey, high-school fields included. The four major-league infields are softer to the ball: they return 0.539 of its speed, not 0.562. |
| Loss at a bounce, grass | 0.0173 s/m | 0.0218 s/m | The same: 0.430 on the two natural major-league fields, not 0.479 on all nine. The major-league field with artificial turf (0.518) is left out. |
| Air drag on a ball on the ground (C_D) | 0.45 | 0.7 | 0.45 is for a ball in free flight. A sphere that rolls on a plane has more: about 1, measured at lower flow speeds than ours ([Nanayakkara et al. 2024](https://flair.monash.edu/publications/pdfs/NaZhTeThHo_jfm_2024b.pdf), §4). A ball that skips is between the two. |

The survey is [Brosnan & McNitt 2005](../research/ball-contact-measurements.md), Tables 1 and 9. The model does not aim at the other speeds and angles in the survey, but it stays near them (`examples/plough_fit.rs`): on grass the ball keeps 0.863 of its share when it is 31.0 m/s and not 40.2 m/s (measured 0.881).

**The drag value is an estimate.** No measurement of a baseball that skips on grass was found. 0.7 is the middle of the two known cases. MLB hits agree with 0.6 as well as with 0.7 (§3).

## 3. Check against MLB hits

`analysis/statcast/ball_on_the_ground.py` gives the launch of each MLB hit to the sim, with nobody on base, and compares the result of the same balls. Set A (7,593 hits, May to August 2024) was used to choose between values. Set H (3,942 hits, March, April and September) was not looked at until the values were set.

Share of hits for extra bases, 90 mph or more:

| Launch | Kind | A: MLB | A: sim | H: MLB | H: sim |
| --- | --- | --- | --- | --- | --- |
| Under 8° | in the gap | 8% | 13% → 8% | 8% | 17% → 7% |
| 8–15° | in the gap | 26% | 29% → 22% | 23% | 28% → 20% |
| Under 8° | near a line | 46% | 47% → 41% | 46% | 42% → 36% |
| 8–15° | near a line | 44% | 62% → 56% | 50% | 60% → 58% |

The error of each figure is about 3 points. The low balls in the gaps were the clear fault, and they now match in both sets. Low balls near the lines are now a little short, and the 8–15° balls there are still too long.

- **How deep** singles under 8° and 95 mph or more are picked up: 3.5 m too deep → 2.3 m [H: 3.9 → 2.3].
- **When** an outfielder picks up such a ball hit almost straight at him: 3.10 → 3.25 s [3.12 → 3.27]. This is half of the 0.3 s gap to MLB video.

| Drag, with the new bounce (set A) | Under 8°, gap | 8–15°, gap | Under 8°, line | 8–15°, line |
| --- | --- | --- | --- | --- |
| 0.45 | 13% | 24% | 49% | 58% |
| 0.6 | 9% | 23% | 43% | 57% |
| **0.7** | 8% | 22% | 41% | 56% |
| 0.9 | 8% | 21% | 30% | 55% |
| MLB | 8% | 26% | 46% | 44% |

## 4. What it does to games

The standard run, before is the ledger row of PR #797. No rules warnings after.

| Measure | Seed 0 | Seed 1000 |
| --- | --- | --- |
| Runs/team-game | 3.86 → 3.72 | 3.90 → 3.65 |
| K% | 19.7 → 19.5 | 19.2 → 19.6 |
| BB% | 11.9 → 11.6 | 11.9 → 11.9 |
| HR/PA | 2.32 → 2.32 | 2.37 → 2.30 |
| Reached on BIP | 28.7 → 27.9 | 28.0 → 27.0 |
| GB hit (MLB .242) | .264 → .245 | .253 → .239 |
| LD hit | .629 → .635 | .622 → .613 |
| FB hit | .077 → .075 | .070 → .072 |
| PU hit | .001 → .002 | .003 → .001 |
| GB fielder's choice | .032 → .030 | .035 → .032 |
| PA/team-game | 38.1 → 38.2 | 38.4 → 37.9 |
| Pitches/game | 282 → 282 | 282 → 279 |

Runners and extra bases, `extra_base_rates`, 600 games (seeds 0–599):

| Measure | Before | After | MLB |
| --- | --- | --- | --- |
| First to third on a single, safe | 26.0% | 28.7% | 31.7% |
| First to third on a single, out | 3.0% | 3.2% | 1.1% |
| Second to home on a single | 57.0% | 60.3% | 61.7% |
| First to home on a double | 45.0% | 41.8% | 38% |
| Doubles a team-game | 1.68 | 1.51 | about 1.6 |
| Triples a team-game | 0.09 | 0.07 | 0.14 |
| Runs a team-game | 3.95 | 3.74 | |
| Games with a play that did not end | 2 | 0 | |

A slower ball gives the runners on singles more time, and they take the extra base more often, closer to MLB on both. Runners from first now score on a smaller share of doubles, also closer to MLB. The cost: there are fewer doubles and triples, and both are now under MLB (§8).

## 5. A ball that went through the ground

On main, about one play in 600 games timed out: a ball that came down the back of the mound could go through the ground where the slope ends (seed 1000003102, play 143). After a bounce on the last bit of the slope the ball still moves down, but away from the slope. The next landing was only looked for on balls that move up. Now a ball that moves away from the slope counts as clear of it (`flight.rs`, `ground/terrain.rs`). A test bounces balls all along the foot of the mound; it fails without the repair.

## 6. The viewer

The new games gave the viewer tests other plays, and 13 checks failed. Main has the same faults at the same rates on other plays, so these were old:

- **Repaired poses** (`defense.js`, `field-slide.js`): the first baseman's glove and hips on a throw from the infield side; a short man goes up on his toes for the longest throws; a man comes down after a leaping catch that ends the play; the whole turn before a soft throw; still shoulders when he takes a feed at a base; the glove arm no longer goes through his chin on a wide feed; the knee on a long sideways stride; the bare hand stays above the dirt on a short dive.
- **Tests that needed rare plays** (steals with the runner out, a steal on a strikeout) now read more games until they find one.
- **Tests that measured the wrong thing**: the shoe on the bag, the lean at first, and the last part of the throwing arm's whip.

## 7. Game tests

Nine game tests looked for a play that the slower ball no longer gives. Six of them now strike the same balls harder, turn them, or read more of them. The test of the outfielder's gather sets its own rolling ball. Two limits are wider: an infielder counts as under control at 3.5 m/s or less (3.1 before), because he charges slower balls more, and the belief table for a throw home may miss by 0.055 s (0.03 before). The belief table for a throw home through a cutoff man is less exact than before: worst 0.051 s (0.020 s before), 0.010 s on average, because its 5-m steps are coarse where a throw bounces.

One old fault showed there: an outfielder who runs down a ball that dies as he comes (1 to 3 m/s) does not allow for its slowing, so he takes it at a run and not from the gather.

## 8. Open

- Doubles (1.51 a team-game, MLB about 1.6) and triples are low. Hits into the corners are where the sim is short.
- Two-out runs from first on doubles, and doubles down the lines: the direction of batted balls (#167).
- Hits of 8–15° near the lines still go for extra bases too often (56–58%, MLB 44–50%).
- The pickup of hard balls is still about 0.15 s early.
- Infielders' reach on ground balls is #139. Some of the lower hit rate on ground balls comes back if it changes.
- A measurement of a baseball that rolls and skips on grass at 20–35 m/s would replace the estimated drag.
