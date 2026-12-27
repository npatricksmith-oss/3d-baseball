# First base, then second (2026-12-26, follow-up of #159)

**Result.** The first baseman can now step on first with the ball and throw to second for the tag on the runner from first. Before, he never threw after he touched first. The play stays rare: 1 of 161 ground balls in 300 games. MLB has 6%. The cause of the rest is known (section 4), and it is not the choice.

## 1. What MLB does

Ground balls to the first baseman with a runner on first and fewer than two out, 2024, Savant's `statcast_search`: 959 balls.

| He first | Share |
| --- | --- |
| throws to second | 46% (30% one out, 16% double play) |
| steps on first, no more outs | 23% |
| tosses to the pitcher | 7% |
| **steps on first, then the tag at second** | **6%** |

2022–2026 (`analysis/statcast/first_base_double_plays.py`): 288 of these double plays for each 2,307 throws to second first. With first and second occupied there is 1. Then he plays back, far from the base.

**On video.** Highlight clips from MLB's public game feed (`analysis/video/find_first_base_dp_clips.py`), 16 plays seen, times read in steps of 0.1 to 0.15 s:

- In 11 of 16 the runner slides into second and is tagged. In 5 he stops and is run down.
- From the touch of first to the throw: about 0.45 s in the middle (10 plays, 0.25 to 1.0 s). His rear foot is on the base and he steps toward second.
- From the hit (6 plays): the throw leaves after 1.7 to 2.4 s, the ball is at second after 2.6 to 3.1 s, and the runner needs about 2.9 to 3.5 s.
- He takes the ball about 1 to 2 m from the base (by eye).

These are plays that worked, so they are not a fair sample.

## 2. What was wrong

The fielder with the ball compares the outs he can get (agent-models §5.6). For a throw to second he counted the second out at first. For a step on first he counted no second out. So near the base he threw to second first, and he stepped on first only when he was too late for second.

## 3. What changed

1. **A step on first counts the tag at second** (`Sim::tag_after_first`): the touch, the step and throw, the flight, the catch and the tag, against the runner he sees run. The two outs are worth the same in either order. With one out and a runner on his way home, the run is saved only if the tag comes before he is home (OBR 5.08(a)).
2. **He plants to turn back to the base for a force.** Out of a step or two he now stops at 10.2 m/s², as a man does who doubles a runner off (Han et al. 2026, [stop note](2026-12-23-stop-out-of-the-shuffle.md)). Before, he braked at 4.75 m/s², the rate for a run. From 2.5 m/s the turn is about 0.4 s quicker. This holds for each infielder with the ball and a force to make.

After the touch nothing new was necessary: the low throw for a tag and the rundown do the rest.

## 4. In games

`examples/first_then_second.rs`, 300 games, seeds 0–299, 161 balls, on PR 972 (`f1e8ff34`):

| He first | Before | Now | MLB |
| --- | --- | --- | --- |
| throws to second, one out | 31% | 32% | 30% |
| throws to second, two outs | 15% | 14% | 16% |
| steps on first, one out | 17% | 17% | 23% |
| tosses to a man at first | 20% | 20% | 7% |
| **first, then second, two outs** | 0 | 1 ball | 6% |

**Why it is rare.**

- Our runner needs 3.2 to 3.3 s to second, as on video.
- Our throw leaves about 0.25 s later than on video. He takes the ball at a run of 2 to 3 m/s and needs about 0.7 s to touch the base from 1.5 m. On video that is about 0.3 s.
- Few balls come to him close to the base: 2% of them less than 2 m away, against 11% in MLB (Savant's spot is rough). (Later the same day: Savant's published spot is also wrong on the right side, see [the next note](2026-12-26-on-his-way-to-first.md), section 2.)
- We gave him 0.4 s more as a trial. Then he tried it on 3 of 88 balls and got two outs on 1.

So his choice is not what holds the play back.

**Standard run** (300 games each, seeds 0 and 1000, on PR #972): runs per team-game 4.58 → 4.58 [4.65 → 4.65], ground balls with two outs or more 5.7 → 5.7% [6.0 → 6.0%]. These do not move.

## 5. Open

- He plans his way to the ball for a throw to second. Near first he could take it on his way back to the base.
- Balls hit close to first are too few (direction of batted balls).
- He still tosses to the pitcher too often (20% against 7%).
