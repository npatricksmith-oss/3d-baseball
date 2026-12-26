# The first baseman and a ball near his bag (2026-12-26, follow-up of #159)

**Result.** When a ground ball comes down the line, the first baseman can now let it come to the bag, step on first and throw to second for the tag. On MLB's own ground balls he gets both outs this way 21 times instead of 14. MLB's men did it 47 times. Two faults were found on the way: he could throw 0.02 s after his foot touched the bag, and Savant's published hit spots are wrong on the right side of the field.

## 1. Where he stands

With a runner held on first, Savant's fielder positioning (2024) and the game agree within 0.1 m: about 2 m from the bag toward second and 0.4 to 0.7 m toward home. This is not the cause.

## 2. The published hit spots are turned toward the right-field line

Savant's search page gives a hit spot for each ball (`hc_x`, `hc_y`). Its Outs Above Average file gives the tracked place where the fielder met the ball, to a 15 ft square. We compared the two for 18,145 outs by infielders, 2024 (`analysis/statcast/hit_spot_check.py`). The match uses month, fielder, side, speed and result, not direction.

| Published direction | Tracked direction | Published depth | Tracked depth |
| --- | --- | --- | --- |
| 44.6° right | 38.0° | 108 ft | 112 ft |
| 34.6° right | 27.4° | 118 ft | 126 ft |
| 25.4° right | 17.3° | 125 ft | 139 ft |
| 5.2° right | 2.6° | 134 ft | 144 ft |
| 24.7° left | 22.9° | 109 ft | 127 ft |
| 35.0° left | 33.5° | 99 ft | 113 ft |

The tracked file is the correct one: its start spots agree with Savant's positioning page, and for men who did not move the start and the meeting place are the same. The published spots also put about 7% of fair ground balls outside the foul lines.

**What this changes.** Numbers in earlier notes that use `hc_x` for ground balls to the right are too near the line. The share of ground balls pulled 20° or more:

| Batter | Published spots | Tracked spots | Game |
| --- | --- | --- | --- |
| Left-handed | 62% | 48% | 30% |
| Right-handed | 50% | 48% | 32% |

So the direction gap (#167) is real, but for left-handed batters it is about half as large as it looked.

## 3. The same balls, our fielders

`mlb_bip_replay` plays MLB's own ground balls (a runner on first only, fewer than two out, 2,188 balls, tracked directions) with the game's fielders.

- **Who takes the ball agrees.** From 35° to 40° the first baseman takes 166 balls, MLB's men 164. (With the published directions it looked like 284 against 116.)
- **He took 435 balls, MLB's men 507.** What came of them:

| | MLB | Before | Now |
| --- | --- | --- | --- |
| second, then first: two outs | 20% | 30% | 28% |
| **first, then second: two outs** | **9%** | **3%** | **5%** |
| one out at second | 30% | 29% | 29% |
| one out at first | 29% | 26% | 26% |

- **Near the bag the choice differs.** For balls taken in the 15 ft square at the bag, MLB's men took first themselves in 81 of 138 plays and threw to second in 44. Ours took first in 24 of 155 and threw to second in 108. Now it is 34 and 95 of 152.

## 4. What was wrong

1. **He planned each ball for a throw to second only** (`throw_bases`). So he met a ball down the line 3 m in front of the bag, moving away from it.
2. **The rule "never take a ball after it has passed you"** kept him from the bag, because he stands 0.7 m in front of it. The rule is for a ball at his body. This one goes 2 m beside him.
3. **He could throw 0.02 s after the touch.** A moment with no play to see cleared the time that he still owed for his step and throw.

## 5. What changed

- `live/bag_first.rs`: for each place where he can take the ball he also works out "take it, touch first, throw to second for the tag". He counts his run to the bag, the hurried exchange, the step off the bag, the flight and the tag, against a typical runner. He compares it with "second first", with the worth of each out that he uses when he holds the ball (agent-models §5.6). This is only for the first baseman, a runner forced from first only, and fewer than two out.
- `carry_touch` stays until he lets the ball go. From the touch to the throw is now 0.49 s in the middle (23 plays). On video it is about 0.45 s ([first note](2026-12-26-first-then-second.md)).

## 6. In games

`first_then_second`, 300 games (seeds 0–299), on the third shared run (`71543504`): two outs with first base first 3 of 149 balls before, 4 of 150 now. In our own games almost no ball comes to the bag: 3% of ground balls go within 5° of the right-field line or past it (#167). So the play waits for the direction of the batted balls.

Standard run, seeds 0 [1000], 300 games each:

| | Before | Now |
| --- | --- | --- |
| Runs per team-game | 4.76 [4.70] | 4.78 [4.71] |
| K | 20.4% [20.1%] | 20.4% [20.1%] |
| BB | 12.6% [12.6%] | 12.6% [12.6%] |
| HR/PA | 2.63% [2.55%] | 2.64% [2.59%] |
| Reached on balls in play | 31.2% [30.5%] | 31.2% [30.5%] |
| Ground-ball hits (MLB .242) | .242 [.236] | .242 [.235] |
| Ground balls with 2 or more outs | 6.5% [6.2%] | 6.5% [6.2%] |

No rules warnings.

## 7. Tried and not kept

- **Slower to the ball.** All our infielders take a ground ball about 2 to 2.5 m nearer home than MLB's men, at each ball speed (second basemen, 97 mph and more: 40.6 m from home against 43.0 m). Three trials (a lower speed at the take, more time in hand on a double-play ball, the deepest take that still beats the runner) moved him 0.5 m at most and changed no double plays. This is a fault of its own for all infielders. It is open.

## 8. Open

- MLB's men take the sure out at first on slow balls near the bag (34 of 47 below 80 mph, ours 4 of 38). In our game the throw to second gets the lead runner on about 9 of 10 of them, so his choice is right for our game.
- He expects the second out from "second first" on about 95% of hard balls near the bag, and gets it on about 74%.
- The direction gap, #167: too few balls come near the line.
