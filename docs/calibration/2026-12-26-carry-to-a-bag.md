# A fielder who runs to a base with the ball finishes the play (2026-12-26, #151, #362)

**Result.** An infielder who sets off to touch a base himself now touches it. Before, about once in 7 games he stopped a step or two short and threw, sometimes across the diamond. In 152 games this happened 22 times; it now happens 3 times, each time because a clearly better play opened.

Nathan's saved play (seed 5593, play 56): "Third baseman should have either tried to tag the runner out or immediately thrown to 2nd base. Instead he ran part way to the base looking for a force out. But then threw to first base instead."

## 1. What was wrong

He weighs running to the base against each throw, again at every tick while he holds the ball (agent-models §5.6). Two things made him change his mind late.

**He thought that he would be there sooner than he was.** His estimate had him run through the base at full speed. In the game he slowed down to stop on it. From the moment that he set off, in 80 games (seeds 0–79):

| Way to the base | Runs | Typically later than he thought | Now |
| --- | --- | --- | --- |
| 1.5–3 m | 22 | 0.06 s | 0.00 s |
| 3–5 m | 36 | 0.15 s | 0.00 s |
| 5–8 m | 91 | 0.22 s | 0.00 s |
| more than 8 m | 71 | 0.26 s | 0.00 s |

So the out that he set off for looked less sure with each step.

**Nothing kept him to his choice.** Two outs that are both all but sure count as the same play only within 0.02 of an out. In seed 6 play 200 the third baseman ran 7 m. With 3 m to go his chance at third was 0.98 and at first 0.99, and he threw to first.

## 2. The change

- **One rule for his run and his estimate of it** (`holder::carry_step`, `Sim::carry_run`). His estimate steps the run that he will make.
- **He slows onto the base, or he runs across it.** With time in hand he slows down onto it. He runs across it at full speed when that is worth clearly more (`NEAR_TIE_VALUE`): the runner is close, or there is a second out to throw for. How fast he moves at the base sets how soon he can throw from there, as before.
- **He finishes a run that he started** unless another play is worth 0.1 of an out more (`KEEP_CARRY_VALUE` [E, unsourced]) or the out at the base is lost.

A man who carries the ball to a base to tag a runner still slows down onto it.

## 3. What it does in games

`examples/carry_change_probe.rs`, seeds 0–151. A change of mind is a man who sets off to a base with the ball, does not touch it or tag a runner, and then throws.

| | Before | After |
| --- | --- | --- |
| Runs to a base with the ball | 761 | 749 |
| Changes of mind | 22 | 3 |

The 3 that are left are first basemen who set off to first and then throw to second or home, because the chance on the lead runner grew by much more than 0.1 of an out after they set off.

Runs stay where they were (4.65 → 4.66 [4.50 → 4.49] a team-game; [ledger](../metrics-ledger.md)).

## 4. The other plays of these issues

- **#151, play 52** ("Fielders appear to stop too quickly as they converge on a fly ball") is still true. In 40 games, 3,200 times a man with no part in the catch ran at 4 m/s or more, and then stopped in 0.7 to 0.8 s. That is the hardest that a man can brake. He has seconds in hand. This gets its own change.
- **#150** is done: a fielder slows down before a wall, jumps there and catches the ball over it (agent-models §5.3), and the viewer shows him lean back, feel for the wall and go into it (#253, PR #872).
