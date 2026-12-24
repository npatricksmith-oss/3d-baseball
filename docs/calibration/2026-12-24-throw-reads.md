# Runners' reads of a throw in the air (2026-12-24, #124)

**In short.** Runners misplaced a throw by about 3 m, and they did not expect the cutoff man to take it. A batter who went to second on a throw to another base was often put out. Both reads are fixed. A man who takes a throw at a base now needs 0.73 s to throw on, a measured time; he needed 0.47 s. In 600 games the batters put out at second through a cutoff man fall from 17 to 6. The major-league rate gives 8. Runs do not change.

Issue #124 had three parts: where a runner's look puts the ball, `RELAY_READ_S` against the quick return, and held runners who start from rest. It also settles #154 (a base receiver's catch and throw had no source).

## 1. How it was measured

- `examples/throw_read_probe.rs`: each runner decision while a throw is in the air (how far his look is off, the base he takes it to be for, his times and the true ones), and how long each man who took a throw at a base held it.
- `examples/single_batter_second.rs` and `analysis/retrosheet/single_batter_second.py`: the batter on an outfield single, in the game and in Retrosheet 2024 (2,429 games, [Chadwick mirror](https://github.com/chadwickbureau/retrosheet)).
- Seeds 0–299 and 1000003000–1000003299, average fielders.
- The games in §3 and §6 were played again after PR #714 (#123) merged: main `1ca618b4` before, this change with that main after. The tables in §2 and §5 are from main `919d36d`.

## 2. Where the ball is

After the release the runner placed the ball by one direct look. Its error along his line of sight had only one limit, the distance the ball had flown. But he saw the ball leave the hand of a man he was watching. So he also knows where a ball that fast must be after that time. The game already used this for a ball off the bat (agent-models §5.1). It now does the same for a throw, with the same function and no new number.

| Look on a base, 300 games | Before, m (median, 90%, largest) | After |
| --- | --- | --- |
| under 0.5 s after the release | 2.8, 9.5, 29 | 0.3, 0.9, 2.4 |
| 0.5 to 1 s | 3.3, 9.0, 29 | 0.9, 1.8, 4.1 |
| 1 to 1.5 s | 2.5, 6.2, 11 | 1.2, 2.3, 4.6 |

## 3. The cutoff man

A batter on first who saw a throw go home gave the ball this way to second: to the plate, then a throw from there. That is about 4.4 s from the release. But the cutoff man stood 14 m in front of the plate. He took the ball at about 2 s and had it at second at 3.3 s. The batter needed 3.5 s.

The runner now looks for a man in the throw who shows the cutoff job. If he reads the ball passing that man at 3.0 m or lower, the man can take it and throw to the runner's base. If the ball goes over the man, or is already past him, only the longer way is left. Coaches teach this read: "find the cutoff man, determine the height of the ball, and aggressively take second base when it is available" ([Softball Tutor](https://softballtutor.com/softball-drills/softball-baserunning-drills/), read in a search excerpt; the page itself did not open). [Human Kinetics](https://us.humankinetics.com/blogs/excerpt/three-drills-to-enhance-baserunning-skills) has the runner read the cutoff man's place, then the arc of the throw out of the outfielder's hand.

The batter on an outfield single with men on base:

| | Before, 600 games | After | MLB 2024 |
| --- | --- | --- | --- |
| Singles | 1,693 | 1,711 | 9,573 |
| Out at second through another man | 17 (1.00%) | 6 (0.35%) | 46 (0.48%) |
| Out at second, straight from the outfielder | 18 (1.06%) | 19 (1.11%) | 67 (0.70%) |
| Took second, no error | 12 (0.7%) | 10 (0.6%) | 279 (2.9%) |

*Tried and not kept:* the runner counts on the man letting a low throw go when he sees a close play behind him. In 200 games the runners who went on a throw from a base to second or third were put out 9 times, not 8. They took the same 11 bases.

## 4. How soon the next throw goes

A man who took an outfielder's throw at a base and threw on to the next one held it 0.47 s in nearly every case. That was 0.7 of his transfer time, with no source. Runners expected 0.6 s. The average catcher takes 0.73 s to catch a pitch and throw to second ([Statcast 2017](https://www.mlb.com/news/statcast-adds-pop-time-exchange-arm-strength-c268064274)), 0.74 s in [2016](https://www.mlb.com/news/how-catcher-arm-strength-affects-stolen-bases-c211080126). An elite one takes 0.64 s ([coaching sheet on Statcast 2017](https://cdn1.sportngin.com/attachments/document/6cfa-3026833/Catching_Module.pdf)). That is the nearest measured play, so every base receiver now takes 0.73 s at an average grade, and 0.64 s when he hurries. Runners expect the same two times. The double-play pivot (0.80 s) and the relay man (0.75 s) keep their own.

This is a stand-in: no source times a man on a bag who takes an outfielder's throw and throws on.

## 5. Held runners start from rest

Since the issue was written, runners who hold take a turn past the bag (#119). The rest stand on it. In 300 games, runners on a bag looked again 2,876 times and went 20 times. A start half a second better would bring at most 56 more looks past even: 0.2 a game. No source gives how a held runner stands or moves, so nothing is changed.

## 6. The whole game

600 games, main `1ca618b4` against this change, no rules warnings: runs 3.36 → 3.37 [3.19 → 3.26]. The full table is in the [ledger](../metrics-ledger.md). Extra bases (`extra_base_rates`, 150 games on each of seeds 0 and 1000):

| | Before | After | MLB |
| --- | --- | --- | --- |
| First to third on a single | 249 of 802 (31.0%) | 249 of 807 (30.9%) | 31.7% |
| Out on those plays | 30 (3.7%) | 36 (4.5%) | 1.1% |
| Second to home on a single | 267 of 488 (54.7%) | 275 of 506 (54.3%) | 61.7% |
| First to home on a double | 73 of 237 (31%) | 85 of 239 (36%) | 38% |

All four changes are inside the noise.

**With PR #680** (infielders speed up more slowly, so more ground balls get through) in both versions, `ff7d4a6a` with main `555c42ac`, the result holds. Batters put out at second through a cutoff man fall from 22 of 2,094 singles to 9 of 2,071 (the major-league rate gives 10). Runs are 3.81 → 3.72 [3.76 → 3.75], inside the noise. First to third is 29.7 → 29.1%, second to home 58.5 → 56.4%, first to home on a double 33 → 36%, also inside the noise.

## 7. Open

- Batters take second on a throw to another base about 5 times less often than in the major leagues (0.6% against 2.9% of singles with men on). They were as rare before (0.7%). Not traced.
- Outs from first to third are too many, as before.
