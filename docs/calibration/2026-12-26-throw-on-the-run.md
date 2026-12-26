# The throw on the run (2026-12-26)

**In short.** An infielder who has no time to get set now lets the ball go while he runs, as real infielders do. Before, he braked first. From his bare hand the ball leaves low. The batter is out about as often as before.

## 1. What real infielders do

On a slow ball there is no time to stop. "Run through the ball and make a throw on the run": he fields it as his left foot comes down and throws off the right one ([BVSA, "Technique for Slow Rollers"](https://bvacademy.com/bvsa-teaches-technique-for-slow-rollers/)). Four bare-hand plays on MLB video take 0.43 to 0.55 s from the pickup to the release.

Coaches call it a risk. It is a play for a man who has no other ([Stack, "Slow Rolling Ground Balls Made Routine"](https://www.stack.com/a/routine-ground-balls-made-simple)).

## 2. What the game did

The man's target became the spot where braking stops him, as soon as he had the ball. Then he stepped toward his throw. So he took the ball at a run, braked as hard as he can, and threw almost from a stand.

## 3. The change

`Sim::throws_on_the_run` (`live/on_the_run.rs`): an infielder who took a batted ball at 3 m/s or more, and who by his own read has no time for a set throw, runs straight on at the same speed until he lets the ball go. After it he slows down over a few strides. He keeps the bare-hand pickup's limit of 3 m/s [E].

He does this only when he runs in or toward his base (within 60° of the way to home or to it [E]). A man who runs away from his base has to stop first, as before.

A ball in his bare hand he lets go low: 0.62 of his height, with a spread from throw to throw (§4).

Not changed: how soon he can let go, and how much speed and aim a hurried throw loses. Those are fitted to MLB throws, and most of the close ones were made on the run.

## 4. How high he lets it go

**From the glove: as other throws.** In 2024 third basemen who charged 10 to 14 m threw to first from 1.67 m (middle of 126 throws; lowest tenth 1.25 m), and from 1.71 m on the 40 closest plays (Savant's First Base Receiving and Outs Above Average). Those data do not say who used his bare hand or was still running.

**From the bare hand on the run: low.** Read off MLB video against the man's own height, to about 0.1 m: Bregman 1.4 m, Arenado 1.15 m, Paredes 1.05 m, Arcia 0.95 m. He throws from the bend in which he took the ball. Four plays are few, so the value is an estimate.

## 5. What it does in games

`examples/on_the_run_probe.rs`, 200 games with average fielders (seeds 2000 to 2199), before and after. Each row holds throws to first by an infielder who picked the ball up at 3 m/s or more; speeds and times are middle values.

| | Throws | Speed at the release, m/s | Pickup to release, s | Batter out |
|---|---|---|---|---|
| All | 2,404 → 2,435 | 2.6 → 3.0 | .90 → .90 | .901 → .899 |
| Hurried | 678 → 728 | 2.6 → 3.8 | .67 → .67 | .801 → .790 |
| With time to get set | 1,726 → 1,707 | 2.6 → 2.8 | .93 → .93 | .941 → .945 |
| Ball in the bare hand | 39 → 43 | 1.7 → 3.3 | .72 → .58 | .923 → .860 |

Of the hurried throws after the change, 318 of 728 are made without braking (4 of 10 by shortstops, 6 of 10 by third basemen). The other men run away from their base or across it, and still stop first. The rows for hurried throws and the bare hand hold other plays after the change than before it, because more men decide to throw early; the change in outs there is within chance (standard error .015 and .05).
