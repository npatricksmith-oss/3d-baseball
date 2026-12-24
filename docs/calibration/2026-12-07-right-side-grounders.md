# Runner on second on ground balls to the right side (2026-12-07)

Branch `claude/project-thread-if9xqy` from main `3d30cf5`. Review: [Opus, 2026-12-07](../reviews/2026-12-07-opus-right-side-grounders-review.md). Task: the gap left open by the [caught-runners note](2026-12-06-caught-runners.md) §5 (review 2026-12-06 P2-2).

## 1. Result

Runner on second, first and third open, 0–1 out, ground ball first played by an infielder. `caught_probe`, seed sets 0 and 1000 (600 games), by the fielder who first played the ball. Batter out and runner to third / batter out and runner stays / runner out at third (share of that fielder's plays):

| Fielder | MLB 2024 | Before (`3d30cf5`) | After |
|---|---|---|---|
| First baseman | 64 / 1 / 0.3 (351) | 63 / 24 / 9 (76) | 76 / 4 / 15 (75) |
| Second baseman | 76 / 3 / 0.2 (475) | 68 / 25 / 0 (75) | 84 / 7 / 1 (76) |
| Pitcher | 49 / 28 / 8 (109) | 2 / 68 / 19 (53) | 2 / 69 / 17 (52) |
| Third baseman | 12 / 58 / 2 (381) | 12 / 69 / 2 (94) | 11 / 70 / 2 (94) |
| Shortstop | 34 / 31 / 8 (472) | 11 / 61 / 10 (101) | 11 / 61 / 10 (101) |

MLB from `analysis/retrosheet/runner_on_second_grounders.py` on the 2024 Chadwick files. The left side and the pitcher do not change. *Runner on third* (first base open, 0–1 out, infield grounder; review P3-2): advance / stay / out ahead 55.2 / 36.5 / 8.3% → 58.2 / 33.2 / 8.6% (MLB 56.7 / 31.3 / 11.6), toward MLB; fly balls, liners, forced runners and two-out plays do not change. Standard run: runs 3.77 → 3.76 [3.70 → 3.71], no rules warnings (ledger row).

## 2. Cause and fix

At his first look, `RUNNER_CONTACT_REACT_S` (0.25 s) after contact, the runner runs the defense's play rule (agent-models §6.3, `with_expected_play`) on what he sees. The batter was still at his box: in traced plays about 0.7 m behind the plate at 0.5 m/s. `visible_target` gives a base only to a runner past a base line coordinate of 0 and moving at 0.5 m/s or more, so the batter had none. The runner saw no play at first, took the straight throw to third as his to beat, and with about 0.3 s of margin and his caution he stayed (traced: seed 85 play 12, seed 154 play 179, seed 106 play 43). After the fix seed 154 play 179 is one of the throws of §3: the first baseman throws to third ahead of the runner, the throw goes past the bag and the run scores (the probe counts it as runner to third; review P2-2). By the next look, when the ball was fielded, he had braked back and the throw to third was then a real threat.

Fix: `expected_target`. In the runner's play rule the batter-runner counts as going to first until he reaches it (OBR 5.05(a), 5.09(b): he must run). Test `a_runner_on_second_counts_on_the_batter_running_from_his_box` sets the batter where the game has him at contact.

## 3. Open

- **Outs at third on balls at the first baseman, 9% → 15% (MLB 0.3%).** The runner now goes at his first look, as MLB runners do. On a hard ball right at the first baseman, he fields it about 0.8–1.3 s after contact, hurries his throw (let go about 0.4 s after the catch, the earliest the throw model allows) and the throw beats the runner by a few tenths. Traced: seeds 79/325, 34/92, 138/219, 1000003174/30. In two of these the runner read the ball as going through to right field. In MLB 2024 the runner from second was put out at third on 1 of 351 such plays. The first baseman can see the runner (he is 45–70° from the line to home plate from where the first baseman fields), so a view limit is not the cause. *Sharper cause (review P2-1):* the runner times the throw to third with a typical catch-to-throw of 0.75 s (`TYPICAL_TRANSFER`), but the first baseman with a close play lets go in 0.38–0.42 s (the hurried throw, 0.6 of his 0.65 s). On the hard balls at him (secured 1.15–1.27 s after contact) the runner's race is about 0.35 s too hopeful. Of the 15 holds the fix frees on balls to the first baseman, 5 end with the runner out at third and 1 with a throw ahead of him that went past third. The runner's distance off second at contact does not change with the fix, so it cannot explain the rise. Two possible fixes, each needing a source: the runner allows for a hurried throw when his race is close, or he waits a moment on a ball behind him and goes when the fielder commits to first (Roberts). The same mismatch gives 1 new out on a ball to the second baseman. Next step (owner Q114 A, 2026-12-07).
- **Going on the throw across (pitcher 2%, shortstop 11%; MLB 49%, 34%).** *2026-12-24: the runner now counts the out at first when he weighs staying; balls to the shortstop are repaired, the pitcher's are not ([note](2026-12-24-stay-costs-the-out-at-first.md)).* At the throw to first the runner believes the first baseman will throw on to third `RELAY_READ_S` (0.6 s) after the catch and beat him. MLB 2024: after taking a throw at first, first basemen put out a runner at third once in the season (`63/G6/DP.2X3(35)`); on `13/G` plays the runner from second went to third 100 times and was never put out by the first baseman. In the sim he also goes back to the bag while he waits for the throw, so he is far from third when it is made.
