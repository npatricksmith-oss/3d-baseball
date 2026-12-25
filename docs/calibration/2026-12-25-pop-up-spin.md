# The spin of a pop-up that comes back (2026-12-25, #137)

**In short.** Players guessed the spin of a batted ball from the way it travels *now*. A high pop-up bends, and some turn back toward the plate, so the guess bent with it and at last had the spin the wrong way round. Now a player keeps the way the ball left the bat, as he first saw it. Fielders read pop-ups much better. Scoring stays almost the same, because fielders already caught nearly all of these balls.

## 1. The issue, and what was already done

[#137](https://github.com/npatricksmith-oss/3d-baseball/issues/137) comes from a [review of 2026-12-04](../reviews/2026-12-04-opus-believed-launch-review.md) (P3-1): with no error in what he sees, a player believed an 80° pop-up would land 7 to 8 m short. No merged PR had fixed it. The work of 2026-12-11 (the fielder learns extra spin while he watches) had made it smaller, because he slowly corrected the wrong guess.

The physics of the ball itself was right. [McBeath, Nathan, Bahill and Baldwin 2008](https://arxiv.org/abs/0803.4357) show that the strong backspin of a pop-up pushes it mainly sideways, not up. The push slows its level travel on the way up, can turn it back toward the plate, and pushes it forward again on the way down. The spin itself keeps its direction.

## 2. How large the fault was

`examples/popup_belief.rs`, 100 games (seeds 5000–5099): the true position and speed of the ball, flown on with the spin a player believes in. The distance from the true landing spot, middle value, m:

| Launch | 3 s before: old → new | 2 s before: old → new | 1 s before: old → new |
| --- | --- | --- | --- |
| 10–35° | 5.36 → 5.48 | 3.07 → 3.25 | 0.94 → 1.02 |
| 35–50° | 2.73 → 2.76 | 1.58 → 1.58 | 0.48 → 0.52 |
| 50–65° | 2.18 → 1.68 | 1.66 → 1.15 | 0.54 → 0.42 |
| 65–75° | 2.69 → 1.19 | 2.22 → 1.06 | 0.68 → 0.42 |
| 75° and up | 3.57 → 1.15 | 3.33 → 0.93 | 1.08 → 0.47 |

- A ball that has fully turned across or back is rare: one in these 100 games, 3 s before it landed. The usual harm was on the many pop-ups that only bend.
- On liners the new guess is a little worse (up to 0.2 m). Those balls curve because of side spin, which players do not expect. The old axis bent with the curve and hid a small part of that. See §5.

## 3. The change

- The backspin a player believes in is about the level line across the way the ball *left the bat*, for the whole first flight (`believed_flight`).
- A fielder takes that way from his first look at the ball, with the error of that look, and keeps it (`Track::way`). A runner takes it from his first catch look.
- `LaunchTable::solve` can now also find the launch of a ball that has turned back.
- No new number was added.

Other ways were tried on the fielders, 150 games each (seeds 6000–6149). Mean miss of the reads of fielders going for the ball, m, 3 s before it lands:

| Launch | Before | Way from the plate to the ball | Way of his first look (built) |
| --- | --- | --- | --- |
| 35–50° | 2.45 | 2.23 | 2.11 |
| 50–65° | 2.09 | 1.60 | 1.28 |
| 65–75° | 1.03 | 0.69 | 0.61 |
| 75° and up | 1.19 | 0.94 | 0.38 |

The first look is best because the direction then stays fixed. What the fielder learns about the spin while he watches adds to it, and he does not have to learn it again as the ball bends.

## 4. What it does in games

`examples/popup_reads.rs`, the final build against the old belief, the same 150 games. Mean miss, m:

| Launch | 3 s before | 2 s before | 1 s before | 0.5 s before |
| --- | --- | --- | --- | --- |
| 20–35° | 5.04 → 4.91 | 2.15 → 2.13 | 0.80 → 0.79 | 0.41 → 0.41 |
| 35–50° | 2.45 → 2.10 | 1.22 → 1.10 | 0.51 → 0.50 | 0.26 → 0.26 |
| 50–65° | 2.09 → 1.29 | 0.93 → 0.68 | 0.34 → 0.30 | 0.18 → 0.16 |
| 65–75° | 1.03 → 0.59 | 0.44 → 0.34 | 0.23 → 0.13 | 0.13 → 0.05 |
| 75° and up | 1.19 → 0.38 | 1.04 → 0.26 | 0.31 → 0.15 | 0.17 → 0.08 |

Pop-ups of 50° and up were caught 471 of 473 times before and 472 of 474 after. The 300-game sets are in the [metrics ledger](../metrics-ledger.md): runs 3.86 → 3.83 [3.90 → 3.86], which is inside the difference between two sets.

Tests in `live.rs`: `a_pop_up_that_comes_back_is_still_read_with_the_spin_it_left_with` (three pop-ups in three directions, read every 0.1 s: under 0.5 m now, over 4 m short before), and three launches that turn back in `the_believed_launch_is_the_one_his_own_physics_flies_from`.

One older test was changed: `infielders_take_routine_grounders_under_control_and_step_into_the_throw`. It asked for half of 66 ground balls to be taken under control, and main had exactly 33. With this change one of the 71 balls it hits is taken at 3.8 m/s and not at 3.0, so it had 32. On more balls the share is the same before and after (107 and 106 of 217, 49%). The test now hits twice as many balls, asks for two in five, and also asks that the infielders are at least 1.5 m/s slower at the ball on average (they are about 2 m/s slower).

## 5. Open

- **Side spin** ([#807](https://github.com/npatricksmith-oss/3d-baseball/issues/807)). Balls toward left field usually have about 2,500 rpm of side spin that curves them toward the left-field line, and balls toward right field the mirror of it (500 games). Players expect none of it. Their guess on 10–35° balls is 3 m off, 2 s before they land.
- **Pop-ups to the side and behind the plate** (#807 too). Their spin axis stays across the field, not across their own line. Players are about 2 m off on them, 2 s before they land, and 3.7 m on the few that pop back over the plate.
- **Pop-ups fall in too seldom.** .001 to .003 of them are hits, against about .02 in MLB. This change does not cause that and does not fix it.
- **The runners' doubt tables** (`RUNNER_CURVE_FIRST_M`, `RUNNER_CURVE_SEEN_M`) were fitted with the old axis. They were not fitted again. #807 asks for that together with the side spin.
