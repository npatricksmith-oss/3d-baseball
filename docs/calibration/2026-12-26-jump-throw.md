# The jump throw (2026-12-26)

**In short.** An infielder who takes a ground ball deep and still runs, not toward his base, when he must throw now jumps and throws from the air: from about 2.4 m high and 13% softer than usual. It happens about once in 20 games, as in the major leagues.

## 1. What real infielders do

A shortstop who goes far to his right has two ways to throw. With time he stops, plants his feet and throws. With no time he runs on for a stride or two, takes off from his glove-side foot, turns in the air and throws over the top.

Source: MLB's own clips of 2024. In the clips of 2,421 games, 28 have a title or text that speaks of a jump throw. For 17 of them Baseball Savant has the path of the throw to first ([First Base Receiving](https://baseballsavant.mlb.com/leaderboard/first-base-scoops-receiving)); `analysis/statcast/jump_throws.py` finds and measures them.

| 17 jump throws | Middle | Range |
| --- | ---: | ---: |
| Length | 43.6 m | 30 to 48 m |
| Speed | 29.9 m/s (67 mph) | 27 to 34 m/s |
| Speed, as a part of what the same man throws over that length | .87 | .81 to 1.03 |
| Height of the hand | 2.40 m | 1.6 to 3.1 m |
| Caught on a bounce or scooped | 8 of 17 | |

The highest values, 2.6 to 3.1 m, are probably errors of the measurement: in the films of Lindor and Peña the hand is at the height of the cap or a little above it.

**How long.** On seven of these clips I read the time from the ball in the glove to the release, by eye, at 30 frames a second: 0.75 to 0.9 s, about 0.82 s in the middle. All seven men ran on to the take-off and drifted on after it.

**How often.** A throw let go above 2.2 m is nearly always a jump: 121 of 20,387 throws to first in 2024, or one in 20 games. Among shortstops' throws, 4% of those of 40 to 44 m and 15% of the longer ones leave from above 2.15 m; under 35 m it is 0.3%.

**Where it goes.** Throws of 38 m or more by shortstops and third basemen:

| Let go | Throws | Bounce or scoop | High | Wide | Low | On target | Out |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| above 2.2 m | 73 | 49% | 5% | 21% | 5% | 19% | 49% |
| lower | 3,576 | 17% | 8% | 7% | 5% | 63% | 89% |

A man in the air throws low on purpose: a bounce can be caught, a high throw cannot.

## 2. What the game did

A man who had no time and ran away from his base braked, and threw off balance with his feet on the ground: from his normal height, with 95% of his arm, as soon as 0.57 s after the pickup.

## 3. The change

`live/jump_throw.rs`. An infielder is in a spot for a jump when he fielded a ground ball with his glove, on his feet, and

- the base is 35 m away or more [S: 16 of the 17];
- he took the ball while he ran, and not toward the base, faster than he can stop in one exchange (`PLANT_FREE_MPS`, 3.2 m/s): deep in the hole he runs across the line to first more than straight away from it.

If he believes that a throw with his feet set comes too late, and an earlier one gains time, he runs on at his speed. He lets go 0.82 s after the pickup [E, the film above], at 0.87 of his usual speed over that length, from 1.29 of his height (spread 0.15) [S] and no higher than 1.37, or 2.5 m for a man of 1.83 m [E], and slows down over a few strides after that. If the runner gives him the time after all, he stops and plants as before.

He throws to the ground 2.4 m in front of the bag, where the middle one of the real throws lands. He is wholly off balance, as he does not brake, so the throw misses by as much as a hurried one can.

## 4. What it does in games

`first_throw_probe`, 153 games: 8 jump throws, one in 19 games, by shortstops and third basemen. In 160 games of a version that jumped more often there were 23. All 31 together, against the real ones:

| | Ours (31) | MLB |
| --- | ---: | ---: |
| Length, middle | 40.8 m | 43.6 m |
| Speed, middle | 29.2 m/s | 29.9 m/s |
| Height of the hand, middle | 2.39 m | 2.40 m |
| Bounce or scoop | 48% | 49% |
| High | 3% | 5% |
| Out | 42% | 49% |

MLB's first three rows are the 17 clips, the last three the 73 throws let go above 2.2 m. After this count the highest release came down to 2.5 m; the count was not repeated.

The standard games, with the arm slots, are in the [arm-slot note](2026-12-26-arm-slot.md) §6: runs do not change.
