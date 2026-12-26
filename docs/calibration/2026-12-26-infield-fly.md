# The infield fly (2026-12-26, #352, #261)

**Result.** The umpires now call an infield fly. With runners on first and second and fewer than two out, a high fair fly that an infielder can catch without a hard run puts the batter out, caught or not, and the runners do not have to go. The game calls one about 0.13 times a game; major-league scorers marked 0.09 a game in 2010–2012, and the pop-ups infielders caught in 2023–2024 make about 0.12.

Before, the game had no such rule. A dropped pop-up with two men on was a force at every base. The viewer could draw the signal (PR #610) but no play ever had the ruling.

## 1. The rule

A fair fly, not a line drive or a bunt, that an infielder can catch "with ordinary effort", with first and second (or all three) occupied and fewer than two out. The batter is out when the ball is fair, also when nobody catches it; the force is off; the ball stays alive. Sources: Official Baseball Rules, Definitions of Terms ("Infield Fly") and 5.09(a)(5); [MLB's glossary on ordinary effort](https://www.mlb.com/glossary/rules/ordinary-effort). The putout on an uncaught one goes to the man who could have made the catch, with no assist: 9.09(b)(1), quoted in [our extract](../research/obr-2026-steals-pickoffs-extracts.md). The engine's part is [rules-spec §5.9](../rules-spec.md#59-infield-fly-s-obr-definitions-infield-fly-509a5).

## 2. How often MLB calls it, and on what

Retrosheet event files carry the scorer's mark `/IF`. `analysis/retrosheet/infield_flies.py` counts the flies with the bases and outs that allow the call. The 2010, 2011 and 2012 files (7,289 games) use the mark; the 2023 and 2024 files (4,859 games) have none.

| 2010–2012, first and second occupied, fewer than two out | Marked | Share |
| --- | --- | --- |
| Pop-ups (scorer's code P) an infielder caught | 618 of 645 | 96% |
| Flies (code F) an infielder caught | 0 of 200 | 0% |
| All an infielder caught in the air, liners left out | 618 of 845 | 73% |

- There are 677 marks in all, 0.093 a game.
- Infielders caught 586 such pop-ups in 2023–2024, 0.121 a game.
- Nearly every pop-up is marked, at any depth. No high ball coded F is. Either the call was not made, or the scorer writes the mark only with the code P; the files cannot tell which. So the true share of the calls is between 73% and 100% of the balls infielders catch.

## 3. How the game judges it

The umpires judge once, at the top of the flight. The rule book tells them to call it at once when it is apparent. No measurement of the moment was found.

- The ball left the bat at 25° or more, the scorers' line between a liner and a fly.
- It is coming down in fair ground. (An umpire who sees it near the line says "infield fly, if fair". Here the call waits for the ball: one that rolls foul is only a foul.)
- The best placed of the six infielders can be under it by covering the ground left at **4.5 m/s** or less, on average. That is the game's meaning of ordinary effort. An average man runs at about 8 m/s at full speed.

The limit is an estimate [E]. It parts the balls the game's infielders catch from those its outfielders take (§4).

## 4. What it does in games

`examples/infield_fly_probe.rs`, 440 games (seeds 0–439), with PR #867 and PR #871:

| Fair, hit at 25° or more, with first and second occupied and fewer than two out | Balls | Called |
| --- | --- | --- |
| Caught by an infielder | 67 | 56 (84%) |
| Caught by an outfielder | 257 | 1 |
| Not caught | 80 | 0 |

- The middle call comes 2.6 s after contact (1.9 to 2.9 s for four calls in five) and about 3 s before the catch; the shortest warning was 1.45 s.
- All 57 were caught. The 11 that infielders caught without a call were mostly lower flies (30° to 60°) that a man had to run for. The one an outfielder caught was a 6.9 s fly that an infielder could also have had: the rule asks only that.
- Before PR #867 and PR #871 (easy flies) the same count was 66 calls, 0.15 a game, on 77 balls.
- Infielders catch such balls more often than in MLB (0.15 a game; MLB 0.116 in 2010–2012, pop-ups and flies together). That is the game's number of pop-ups, not this rule.

**The runners** (the question in #352). By the time of the call they are already on their way back, because they read the high fly as a catch. In the test that makes the infielders drop the ball, both are within about 1 m of their bags at 2.6 s after contact and stay there when it falls. The batter jogs toward first and stops. Only he is out. Before the change the same drop made a force at third and second.

**The standard run** is in the [ledger](../metrics-ledger.md). Every number is the same to its last printed digit in both sets of 300 games. The rule changes a result only when the ball is not caught.

## 5. Not built

- An umpire who misses the call, or makes it late.
- A runner who is hit by an infield fly while he stands on his base (he is safe then), with the other interference rules (#407).
- Caught foul tips, which #261 also names. The viewer draws the signal, but the game makes no foul tip that is caught. It changes how often batters strike out, so it stays with #353.
