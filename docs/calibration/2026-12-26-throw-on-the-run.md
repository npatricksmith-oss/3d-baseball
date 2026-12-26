# The throw on the run (2026-12-26)

**In short.** RESULT

## 1. What real infielders do

On a slow ball there is no time to stop. "Run through the ball and make a throw on the run": he fields it as his left foot comes down and throws off the right one ([BVSA, "Technique for Slow Rollers"](https://bvacademy.com/bvsa-teaches-technique-for-slow-rollers/)). Four bare-hand plays on MLB video take 0.43 to 0.55 s from the pickup to the release.

Coaches call it a risk. It is a play for a man who has no other ([Stack, "Slow Rolling Ground Balls Made Routine"](https://www.stack.com/a/routine-ground-balls-made-simple)).

## 2. What the game did

The man's target became the spot where braking stops him, as soon as he had the ball. Then he stepped toward his throw. So he took the ball at a run, braked as hard as he can, and threw almost from a stand.

## 3. The change

`Sim::throws_on_the_run` (`live/on_the_run.rs`): an infielder who took a batted ball at 3 m/s or more, and who by his own read has no time for a set throw, runs straight on at the same speed until he lets the ball go. After it he slows down over a few strides. He keeps the bare-hand pickup's limit of 3 m/s [E].

A man who runs away from his base faster than he can stop in one exchange (`PLANT_FREE_MPS`, 3.2 m/s) still has to stop first.

Not changed: how soon he can let go, and how much speed and aim a hurried throw loses. Those are fitted to MLB throws, and most of the close ones were made on the run.

## 4. How high he lets it go

Not lower than other throws, on average. In 2024 third basemen who charged 10 to 14 m threw to first from 1.67 m (middle of 126 throws; lowest tenth 1.25 m), and from 1.71 m on the 40 closest plays (Savant's First Base Receiving and Outs Above Average). A hand at the belt, as in a drill film, is in the lowest tenth.

## 5. What it does in games

TABLE
