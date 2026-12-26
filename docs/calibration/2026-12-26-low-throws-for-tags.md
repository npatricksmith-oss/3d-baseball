# Low throws for tags, and long throws on one hop (2026-12-26, #337)

**In short.** Fielders now throw low where a runner must be tagged, and outfielders bring a long throw in on one hop. The man at the bag takes such a ball at his knees and not at his chest, as in the major leagues. Outs on the bases after a ball to the outfield stay near MLB's number.

## 1. What real fielders do

- **Low for a tag.** Lund, Ficklin and Reilly-Boccia timed the tag on steals of second in high-school softball ([The Sport Journal](https://thesportjournal.org/article/temporal-description-of-the-stolen-base-in-high-school-softball/), 300 Hz video). From catch to glove on the ground it took 0.21 s after a throw below the waist on the runner's side, 0.40 s after one above the waist, and 0.45 s after one in the dirt. The game has used this for steals since [2026-12-13](2026-12-13-steal-tag.md).
- **One hop from the outfield.** Perry Hill, who coached infielders in MLB, tells the outfielder who throws home: "a good one-hop throw. No short hops" ([Infield System Training Manual](https://goldglovedefense.com/wp-content/uploads/2020/04/Perry-Hills-Infield-System-Training-Manual.pdf)). A [coach's answer](https://theoleballgame.com/what-is-the-advantage-to-one-hop-a-ball-to-home-plate-vs-a-direct-throw-to-the-catcher.html) says why: the ball comes to the catcher between knee and waist, ready for the tag, and the cutoff man can reach it on the way.

## 2. What the game did

- Every throw in live play was meant to arrive 1.3 m up (to first for a force 1.05 m), whether the runner was forced or had to be tagged.
- A tag took 0.25 s (0.55 s at home) from the catch, wherever the glove had caught the ball.
- A man at a base who saw a throw for a tag coming down in front of him ran out to meet it.

## 3. Why one long hop

The game's own flight, bounce and throwing errors (a set outfielder: 1.2° to the side, 0.7 of that up and down, 3% of speed) give the coach's rule. Each row is one way to aim a long throw. A good arrival is at most 1.1 m up and no short hop (at least 0.15 s after it came off the ground).

| Length, speed | Meant to | Good | Too high | Short hop | Flight |
| --- | --- | --- | --- | --- | --- |
| 45 m, 36 m/s | arrive 0.5 m up | 57% | 21% | 22% | 1.46 s |
| | land 6 m before the bag | 83% | 0% | 17% | 1.50 s |
| 60 m, 37 m/s | arrive 0.5 m up | 50% | 29% | 21% | 2.01 s |
| | land 6 m before the bag | 86% | 0% | 13% | 2.06 s |
| 75 m, 38 m/s | arrive 0.5 m up | 45% | 35% | 20% | 2.63 s |
| | land 6 m before the bag | 86% | 1% | 13% | 2.70 s |
| 88 m, 39 m/s | arrive 0.5 m up | 46% | 38% | 16% | 3.23 s |
| | land 6 m before the bag | 88% | 2% | 10% | 3.31 s |

A hop costs 0.04 to 0.08 s and nearly doubles the good throws. Aiming farther out than 6 m gains a little more, but then more balls roll the last part of a long throw.

## 4. What changed in the games

200 games on the same seeds, before and after. The "after" games also have the other changes of the same pull request (errors, release heights, wider turns), so the last column of outs is the sum of them all.

| Throw for a tag at | Middle height of the catch | Taken on a hop | Out / safe |
| --- | ---: | ---: | ---: |
| second | 1.24 → 1.00 m | 1 → 6% | 13/80 → 4/79 |
| third | 1.37 → 0.23 m | 7 → 36% | 10/4 → 11/3 |
| home | 1.14 → 0.46 m | 0 → 33% | 13/2 → 6/3 |

**Outs on the bases** (300 games, tags on batted balls; MLB: Retrosheet 2024, 2,429 games, `analysis/retrosheet/outs_on_bases.py`), runners out in 100 games:

| At | Outfielder had it first: before → after | MLB | Infielder had it first: before → after | MLB |
| --- | ---: | ---: | ---: | ---: |
| second | 8.3 → 6.7 | 10.7 | 5.0 → 4.7 | 4.5 |
| third | 5.0 → 5.0 | 5.7 | 9.7 → 9.0 | 5.7 |
| home | 8.3 → 6.3 | 7.3 | 2.3 → 0.3 | 9.3 |

MLB's numbers hold some forced runners too.

**Open.** Almost nobody is put out at home on a ball to an infielder. MLB has 9 in 100 games, most of them runners who broke from third on contact. That gap was there before (#910, #490).
