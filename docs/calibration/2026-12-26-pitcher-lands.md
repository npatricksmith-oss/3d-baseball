# Where the pitcher starts to field (2026-12-26, #984)

**Result.** When the ball is hit, the pitcher now starts from where his delivery ends, 1.25 m nearer home than before. He gets to fewer medium and hard balls up the middle, as in MLB, and to a slow roller 0.1 s sooner. Runs do not change.

Before, he stood on the rubber until he moved to a ball or a base. The viewer had to walk him back there first.

## 1. Where he is

- His front foot lands 85% of his height in front of the rubber, 1.5 m: 20 college pitchers ([Kageyama et al. 2014](https://pmc.ncbi.nlm.nih.gov/articles/PMC4234942/), Table 2).
- 82% for US professionals (Oi et al. 2019, PMC6512154, Table 2; number from the viewer's notes for #230, not read again).
- The animation thread names a third study with 78.5% (Manzi et al. 2026, PMC13770099). I could not open it, so nothing here rests on it.
- With his trunk bent forward, his hips stay a little behind that foot: 1.2 to 1.3 m in front in the viewer's delivery. The game uses 1.25 m [E].

**When he can move.** This did not change:
- He starts to run 0.25 s after contact. In MLB clips the back foot lands 0.6 to 1.05 s after the release, middle about 0.75 s (#230), so about 0.3 s after contact. The two agree.
- `PITCHER_RECOVER_S` = 0.7 s after contact is only for dives. It has no source of its own.

## 2. The change

`play::after_the_pitch` gives the fielders once the pitch is on its way: only the pitcher moves. It is used for balls in play, steals and pitches that get away. Before the pitch, and on a pickoff, he is on the rubber. A man with no play still trots the ball in to the mound.

## 3. MLB's own ground balls

27,626 MLB ground balls of 2024 with the bases empty ([Baseball Savant](https://baseballsavant.mlb.com/statcast_search)), played by the game's fielders (`mlb_bip_replay`). Up the middle is within 8 degrees of second base, 3,733 balls. Nothing was fitted to these numbers.

| Up the middle, exit speed | MLB: pitcher first to touch it | Game before | Game now |
| --- | ---: | ---: | ---: |
| under 70 mph | 63% | 84% | 82% |
| 70 to 85 | 34% | 45% | 34% |
| 85 to 95 | 16% | 26% | 17% |
| 95 and more | 12% | 10% | 7% |
| **All directions, all speeds** | **6.7%** | **6.9%** | **5.9%** |

The batter is safe as often as before (within 0.5 points in each group), because the middle infielders take the balls that the pitcher now misses.

Limit: the directions are Savant's published ones with a mean correction ([note, section 2](2026-12-26-on-his-way-to-first.md)). A ball near the edge of the 8 degrees can be in the wrong group.

## 4. The game's own games

600 games (first seeds 0 and 1000), `examples/pitcher_start_probe.rs`:

| | Before | Now |
| --- | ---: | ---: |
| Pitcher first to touch a ground ball | 10.9% | 9.0% (MLB 6.9%) |
| Ground balls he fields | 1,778 | 1,480 |
| ...batter out | 89.4% | 89.4% |
| Slow ones (under 70 mph): time to the ball, middle | 1.30 s | 1.20 s |
| Slow ones: batter out | 84.5% | 84.5% |
| Batter out on all slow ground balls | 85.0% | 85.8% |
| Batter out on all ground balls | 68.6% | 69.1% |
| Throws he takes at first | 591 | 600 |
| ...batter out | 97.1% | 96.3% |
| Runs on balls in play, a team and game | 4.68 | 4.69 |

The game has no bunts, so there is nothing to measure there.

## 5. What is left

- He still gets to too many slow balls up the middle (82% against 63%), and the batter is out too often on them (safe 1% against 10%).
- On balls of 95 mph and more he now gets a glove on too few (7% against 12%). A pitcher who is hit by the ball, or who only deflects it, counts in MLB's 12%.
- He is on his line to home. Many pitchers finish a step to one side.
