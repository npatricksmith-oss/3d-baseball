# Doubled off by first, third and shortstop (2026-12-23, #490, PR #681)

[PR #650](2026-12-23-liner-freeze.md) left three groups off: the third baseman and the runner on first, the shortstop and the runner on second, and the first baseman. This note traces each one, fixes two causes, and says what is left.

## Which gaps are bigger than chance

`doubled_off_probe -- 420 5 why` and `400` games of sets 6, 7 and 8 (1,620 games, average fielders, balls below 25° caught by an infielder, 0-1 out), on main `c63d705`. The major-league count (`analysis/retrosheet/doubled_off.py`, 2022-24) leaves out runners who were going on the pitch. The old game count did not: 9 such runners were in it, all doubled off. They are the ones more than 8 m off the base at contact. All numbers below leave them out.

| Caught by, runner on | MLB | Game | Chance of a gap this big if there is none |
|---|---|---|---|
| Third baseman, first | 7% | 13 of 101 (13%) | .10 |
| Shortstop, second | 23% | 23 of 64 (36%) | .04 |
| First baseman, first; only first occupied | 69% | 26 of 56 (46%) | .004 |
| First baseman, first; first and second occupied | 20% | 17 of 33 (52%) | .002 |

The two first-base gaps are real. The other two could be chance: with about ten groups to look at, one gap as unlikely as the shortstop's is no surprise.

## The causes

The probe now also prints the throw, who had the ball at the base and when, when the runner was back, and each of his looks at the ball.

1. **Some runners broke for the next base.** A runner averages eight paths he can see the ball taking. If the average chance of a catch was 0.2 or less at his first look, he went, even when an infielder could reach one of the paths. When the ball was caught he was nearly always out: 4 of the 13 at third base, 5 more at first. The freeze of #650 did not cover him, and neither did the runner on second's rule to go straight back.
2. **The first baseman was slow to turn back.** With only first occupied he starts at the bag, and at the catch he is often moving away from it at up to 3 m/s. He took about 0.6 s to stop, at the rate of a man stopping out of a sprint. The runner got back in about 1.5 s and just beat him.
3. **First and second occupied:** the first baseman is about 9 m from the bag and tags the runner on his way there. The race is a coin flip (both about 1.7 s). In the majors he gets the runner on first 14 times and the runner on second 15 times in 71, 41% in all. Our runner on second goes straight back and is home in about 1.35 s, too soon for a throw, so all our outs are at first. 17 of 32 against 29 of 71 is within chance (.3).
4. **The shortstop and the runner on second:** the runner is still shuffling away at 3.0 m/s at contact. He starts back 0.57 s after contact, about 6 m off the base. The shortstop throws after 0.52-0.65 s and the ball is at second after 0.85-0.98 s. In replays of the same liners (sets 7 and 8) with the runner standing still at contact, from the same spot, the shortstop got 0 of 29 instead of 13 of 29. So the moving lead makes this group. That is #487 (the secondary lead should land as the pitch arrives); it changes every play with a runner on, so it is not changed here.

## What changed

- **Runner** (agent-models §6.3): from first and third he freezes on any liner that an infielder may catch on one of the paths he sees, and stays frozen while that is so. From second he goes back on such a liner instead of breaking for third. No new number.
- **Infielder with a runner to double off** (agent-models §5.3): turning straight back to the bag out of a step or two (3.0 m/s or less) he stops at 10.2 m/s², the value the runners already have for the same move (Han et al. 2026, [stop note](2026-12-23-stop-out-of-the-shuffle.md)). His estimate of the run uses it too. The measurement is of men at 1.84 m/s, so 3.0 is beyond it. Not fitted to double-offs.

## Results

Main `c63d705` before and after, the same 1,620 games:

| Caught by | Runner on | MLB 2022-24 | Before | After | Chance of a gap this big if there is none |
|---|---|---|---|---|---|
| Pitcher | First | 33 of 51 (65%) | 12 of 18 (67%) | 13 of 20 (65%) | 1.000 |
| First baseman | First | 144 of 271 (53%) | 44 of 93 (47%) | 50 of 91 (55%) | 0.809 |
| First baseman, only first occupied | First | 117 of 169 (69%) | 26 of 56 (46%) | 32 of 56 (57%) | 0.105 |
| First baseman, first and second | First | 14 of 71 (20%) | 17 of 33 (52%) | 17 of 32 (53%) | 0.001 |
| Second baseman | First | 81 of 469 (17%) | 14 of 97 (14%) | 14 of 99 (14%) | 0.553 |
| Third baseman | First | 26 of 363 (7%) | 13 of 101 (13%) | 9 of 99 (9%) | 0.523 |
| Shortstop | First | 30 of 497 (6%) | 5 of 113 (4%) | 4 of 115 (3%) | 0.369 |
| Second baseman | Second | 56 of 251 (22%) | 9 of 61 (15%) | 9 of 61 (15%) | 0.222 |
| Shortstop | Second | 57 of 252 (23%) | 23 of 64 (36%) | 25 of 66 (38%) | 0.017 |
| Third baseman | Second | 14 of 162 (9%) | 7 of 47 (15%) | 4 of 45 (9%) | 1.000 |
| First baseman | Second | 20 of 166 (12%) | 3 of 55 (5%) | 0 of 53 (0%) | 0.005 |
| All infielders | All | 502 of 2,924 (17%) | 132 of 727 (18%) | 129 of 726 (18%) | 0.701 |

The groups #650 got right stay: pitcher 65% (MLB 65%), second baseman and the runner on first 14% before and after (MLB 17%). The third baseman and the lone runner on first are now within chance of MLB. Scoring did not change ([ledger](../metrics-ledger.md)).

**Together with #680** (`58e0dfca`, not merged when this was written; it slows every infielder's start), same games: first baseman with only first occupied 24 of 45 → 36 of 47 (77%), with first and second 6 of 17 → 5 of 18 (28%), third baseman 2 of 87 → 1 of 90 (1%), shortstop with a runner on second 10 of 49 → 10 of 48 (21%), second baseman with a runner on first 14 of 113 → 12 of 111 (11%), all 93 of 683 → 99 of 686 (14%). So #680 alone closes the shortstop's gap and most of the first baseman's with two on, and takes the third baseman below MLB.

## Tried and left out

- **Looking more often.** A runner looks at the ball every 0.5 s (`RUNNER_FLY_LOOK_S`, no source). A frozen runner often sees at 0.75 s that it will be caught and still leaves only after the catch. Looks every 0.1 or 0.3 s cut the second baseman's share from 15% to 2-8% in replays of the same liners (sets 5 and 6), so they break a group that is right.
- **Running through the bag.** A fielder carrying the ball to a bag slows to stop on it, about 0.3 s later than his own estimate. With that fixed, one first-base play in 47 changed (replays, sets 5 and 6). It is a real fault and is left open.
- **A diver's transfer.** After a diving catch he lies still through his transfer as well as his get-up. No effect on these groups.

## Open

- **First baseman with first and second occupied**, 53% against 20%, and **the shortstop with the runner on second**, 38% against 23%. Causes 3 and 4 above. #680 moves both to within chance.
- **Third baseman** too low if #680 lands as it was (1 of 90 against 7%).
- **First baseman and the runner on second:** 0 of 53 against 12%. The runner on second goes straight back, by Nathan's rule.
- **The moving lead** (#487). The thread on leads (#695) tried a runner who has stopped at contact in full games: all infielders fell to 6%, so a full stop is too much.
- The simulator picks liners by launch angle and the major-league count by the scorer's label.
