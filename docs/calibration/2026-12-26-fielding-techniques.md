# How real fielders take a ball on the ground (2026-12-26)

**In short.** Nathan asked for the techniques that real fielders use, such as funneling. We compared what major-league coaches teach with what the game did. Our fielders took a ground ball under their own body, on any hop, and a ball that got by the glove went through them. Now they meet it in front of them, the hop in between is the hard one, their body stops a ball, infielders use the bare hand on slow rollers, and outfielders with time in hand come in under control. Runs and hits stay the same.

## 1. What coaches teach, and what the game did

| Technique | Source | The game before | Now |
| --- | --- | --- | --- |
| Meet the ball out in front, then funnel it to the chest | [Perry Hill's infield manual](https://goldglovedefense.com/wp-content/uploads/2020/04/Perry-Hills-Infield-System-Training-Manual.pdf) | Under his body (middle value 0 m in front) | About 0.4 m in front |
| Short hop or long hop, never in between | [Bernier](https://probaseballinsider.com/baseball-instruction/how-to-field-a-ground-ball/), [White Rock Baseball](https://wrssba.com/coaches/skills-and-drills/infield-ground-ball-mechanics/) | The short hop was the hardest | The hop in between is the hardest |
| Body behind the ball | Perry Hill; [Well Coached Baseball](https://wellcoachedbaseball.com/outfielding/2017/8/26/fielding-groundballs) | A missed ball went through him | It hits him and drops |
| Backhand | [Bernier](https://probaseballinsider.com/fielding-backhanded-plays/) | Same reach on both sides | No change (§3) |
| Bare hand on a slow roller | [Sports Info Solutions](https://www.sportsinfosolutions.com/2026/01/13/how-good-is-nolan-arenado-defensively-right-now/), [Dugout Edge](https://www.dugoutedge.com/coaching-handbook/mechanics/fielding-ground-balls) | Never | When the glove is too slow |
| Outfielder: safe with nobody going, else charge | [Well Coached Baseball](https://wellcoachedbaseball.com/outfielding/2017/8/26/fielding-groundballs), [USA Baseball](https://usabdevelops.com/page/5015/blog/17839/movement-and-mechanics-for-outfielders) | Always as fast as he could | By the time in hand |

The rules are in [agent-models §5.4](../agent-models.md) ("The hop", "Where he meets it", "The pickup"). The code is in `live/hop.rs` and `live/pickup.rs`.

## 2. Tried and left out: picking the hop

A man could pick his hop with his feet (a later or an earlier spot) or with his hands (0.35 to 0.75 m in front). We built both.

- **Feet.** The plan looked good a second before the ball came, but the chance to miss at the take did not change (14.2% and 14.1% a hop). Each bounce on rough ground moves the next one, and after the last bounce there is no time for a big step.
- **Hands.** In 100 games infielders missed 41 of 247 balls on a hop with the choice and 43 of 245 without it. In one step of the game (1/60 s) the ball comes 0.3 m closer, so he has only one or two places to choose from.

## 3. The backhand

Savant's infield plays of 2024 (`visuals/oaa-data`, all 30 clubs) show how far each man had to go and what came of it.

| Distance to the side | SS, glove side | SS, backhand | 3B, glove side | 3B, backhand |
| --- | --- | --- | --- | --- |
| 12 to 18 ft, hits | .136 | .144 | .371 | .387 |
| 18 to 24 ft, hits | .283 | .312 | .470 | .436 |
| 12 to 18 ft, errors | 2.2% | 3.2% | 1.8% | 2.9% |
| 18 to 24 ft, errors | 1.8% | 3.0% | 2.0% | 2.4% |

Infielders get as far to both sides. They make about 1.4 times as many errors on the backhand. Our infielders missed 3.8% of the balls on that side and 2.6% on the other (100 games), about the same ratio, so nothing was added.

## 4. The bare hand

It comes up about 0.4 times a game for the infielders of both clubs, and about 4 in 10 are not held. Sports Info Solutions: third basemen got an out on 38% of these tries from 2013 to 2019, and Arenado, who does it most, makes about 20 a season.

MLB third basemen who come in 9 to 12 m give up a hit on about .34 of the balls (2024), ours on .13, with more errors (.09 against .02). This is about 0.15 balls a team and game, and it is not closed here.

## 5. After a catch on the run

In MLB replays an outfielder who catches a fly on the run goes on for a second or more (seen by the thread on outfield catches). Ours braked as hard as they could, at once. Now, with nobody on base, he slows down at 2.5 m/s² (`EASE_MPS2`, the [no-hurry note](2026-12-26-no-hurry.md)) and throws the ball in once he is under 3.2 m/s (`PLANT_FREE_MPS`). With a runner on he stops and throws as before. No result of a game changes: the 300 games from seed 0 give the same numbers to the last digit.

## 6. Games

Average players, 300 games from seed 0 [300 from seed 1000], on top of [PR 915](2026-12-26-club-errors.md):

| | Before | Now | MLB |
| --- | --- | --- | --- |
| Runs a team and game | 4.72 [4.58] | 4.63 [4.59] | 4.4 to 4.6 |
| Ground balls that are hits | .249 [.243] | .252 [.248] | .24 |
| Line drives that are hits | .688 [.664] | .688 [.674] | .68 |
| Reached on a ball in play | 31.6% [30.7%] | 31.8% [30.9%] | |
| Strikeouts | 20.9% [20.5%] | 20.9% [20.6%] | |
| Walks | 12.2% [12.5%] | 12.3% [12.4%] | |

Together with the [backups on hits](2026-12-26-backups-on-hits.md), on top of the second shared run (`8f87e71a`): runs 4.58 → 4.53 [4.65 → 4.70], ground balls that are hits .243 → .243 [.237 → .244], reached on a ball in play 31.3% → 31.1% [30.7% → 30.9%].

## 7. Open

- Middle infielders do not fake a play to slow a runner.
- In 63 games no outfielder took a ball higher than 0.37 m in a dive. In one real clip (Trout) the ball is at about 0.6 m. This needs more film before anything changes.
- The bounce decides at 1/60 s where a throw to first is taken, so a stretched first baseman takes it 1.43 to 2.03 m from the bag.

## 8. To repeat it

```
cargo run --release -p bb_game --example hop_probe -- 0 100
cargo run --release -p bb_game --example gb_hit_probe -- 0 60
```

Tests: `live/tests/pickup_tests.rs`.
