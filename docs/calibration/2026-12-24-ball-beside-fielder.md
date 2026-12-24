# The runner sees the ball beside the fielder (2026-12-24, #128)

**In short.** Runners from first who turned back at full speed more than 3 m past second: 25 before, 2 after, in 600 games. None of the 2 was tagged. Runners from first put out on singles went from 92 to 66 (4.6% to 3.3% of chances; MLB 1.1%). First to third fell from 30.8% to 28.2% (MLB 31.7%), the level the owner chose on 2026-12-23. Runs did not move.

Two things were wrong. The runner often thought that a ball at an outfielder's glove was already past him. And he saw too late that the runner ahead had stopped past third.

## 1. The issue

#128: a runner from first goes for third, turns back on the throw 7 m past second, and is tagged. In December's first count this was about 20 of 57 runners put out in 600 games ([extra-base-race note §7](2026-12-01-extra-base-race.md#7-first-to-third-on-a-single-where-the-shortfall-is-traced-2026-12-01)). The rundown, the turn at the bag and the look before it have since made the tag rare. The run and the turn back were still there.

`examples/turn_back_probe.rs` lists each runner who turns back between bases, each runner tagged, and each look at third by a runner from first: when he believes the ball gets there, and when it does.

## 2. The cause

In the plays traced, the runner decided for third just before second base. He believed the ball would be at third 7 to 9 s later. It was there in 3 to 3.8 s. Then the throw went, he saw his mistake, and he turned back about 5 m past the bag.

His look at a loose ball has an error of about 4 m along his line of sight at 50 m. The game added it to the ball alone. The fielder stood where he really was. So a ball half a metre in front of an outfielder's glove was often read as past him:

| Seed, play | Ball to outfielder | His look puts the ball | He believes it is picked up |
| --- | --- | --- | --- |
| 83, 86 | 0.5 m | 1.5 m off | 4.1 s later, at the wall |
| 97, 242 | 2.2 m | 2.8 m off | 5.3 s later, at the wall |
| 58, 93 | 1.2 m | 3.5 m off | 2.9 s later |
| 39, 57 | 1.8 m | 3.1 m off | 4.8 s later |

A real runner does not judge the two apart. He sees the ball reach the man.

### 2.1 The second cause: the runner ahead

With the first cause fixed, most of the tags left at second were one play: a single with men on first and second and a throw home. The runner from second rounds third, sees the throw and stops. The runner from first goes for third on the same throw. He saw that third was taken only when the runner ahead ran backward, 0.9 to 1.7 s after that man began to stop. By then he was 4 to 11 m past second at full speed.

## 3. The source

McCann, Hayhoe & Geisler 2018, [*Journal of Vision* 18(4):12](https://pmc.ncbi.nlm.nih.gov/articles/PMC5901372), measured how well people tell which of two points in photographs of outdoor scenes is farther away. With two eyes the threshold is under 1% of the distance for points 2° apart, and under 4% at 10°. With one eye it is worse near by, and the same from 15 to 20 m on. Four subjects, both points in view for as long as they liked, distances up to about 30 m. A runner has less time and a ball at 40 to 60 m, so his error could be larger; I found no measurement at that range.

## 4. The change

- **The ball beside a fielder** (agent-models §6.3). Once the ball has been down, the runner weighs his direct look with how he sees the ball against the nearest fielder. The third-base coach does the same.
- **A throw between bases** (§6.4). He acts on a throw 0.25 s after it leaves the hand, as he already did in a rundown. Before, he turned in the same tick.

- **The runner ahead** (§6.4). See §2.1. A runner sees the man ahead slow down past a base, after 0.2 s of it, and gives up that base. Before, he waited until the man ran backward.

The catch read of a ball on its first flight is not changed.

## 5. Results

600 games, the same seeds before and after (seeds 0–299 and 1000003000–1000003299; `extra_base_rates`, `turn_back_probe`). Before is this work's base: main with PR #761 as of `53f5afa2`, before its rule for going for the lead runner. The standard games on the final version are in the [ledger](../metrics-ledger.md).

| Measure | Before | After | MLB 2024 |
| --- | --- | --- | --- |
| Runner from first turned back at 4 m/s or more, over 3 m past second | 25 | 2 | |
| Of these, tagged at second | 3 | 0 | |
| Runner from first tagged at second after a hit | 5 | 2 | |
| Runner from first tagged at third on a hit | 50 | 29 | |
| First to third on a single | 611 of 1,985 (30.8%) | 562 of 1,994 (28.2%) | 31.7% |
| Put out on that play | 92 (4.6%) | 66 (3.3%) | 1.1% |
| Second to home on a single | 58.6% | 58.8% | 61.7% |
| First to home on a double | 44.3% | 43.0% | 38% |
| Runs per team-game | 3.92, 3.94 | 3.96, 3.93 | |

The two tags at second that are left (seed 174 play 190, seed 1000003154 play 456) are other plays: the runner had not gone on past the bag at speed.

**The read by itself.** A test rolls a ball at the center fielder and takes 2,000 looks from second base. Share of looks that read the ball as past everybody:

| Ball to fielder | Before | After |
| --- | --- | --- |
| 0.5 m | 58% | 5% |
| 1 m | 53% | under 8% |
| 2 m | 44% | under 8% |
| 4 m | 27% | under 8% |

**Bolder runners, tried and not kept.** With the better read, the caution for third (`first_to_third_z` 0.5) could go. At 0 the runners take third 31.6% of the time, as in MLB, but 88 are put out (4.4%), as many as before this work. (Measured with the first fix only.)

**A mistake on the way.** The first version of the second fix took any slowing at the base as a stop. A runner who turns at third on his way home slows before the bag too, and the runner behind then turned back for nothing: 20 turn-backs in 600 games. Now the slowing must go on past the bag. The test `a_runner_behind_sees_the_runner_ahead_pull_up_past_the_base` covers both.

## 6. Open

- Runners from first are still put out three times as often as in MLB (3.3% against 1.1%), and take third a little less often. That points to a race to third that is too close, more than to a runner too bold or too careful. Not traced.
- The study's distances end at about 30 m. The runner's balls are 40 to 60 m away.
