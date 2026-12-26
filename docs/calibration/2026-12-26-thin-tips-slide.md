# Thin tips slide off the bat (2026-12-26, #166, #167)

**In short.** When our bat only clipped the ball, it gripped the ball too much. The ball lost about 10 mph too much, and too many of these tips stayed fair or were soft. In MLB the high fouls leave the bat at a median of 76 mph; ours left at 67 mph. With less friction ours leave at 77 mph. There are 11% more fouls in a game, and strikeouts are nearer to MLB. Most of the missing fouls are still missing. The second fault, balls that go too far to the opposite field (#167), is measured again here, but it is **not** fixed: the correction alone gives too few runs and too few fouls.

## 1. What was already done

- #166: our batters foul off 39% of the balls they touch, MLB batters 52%. The notes of [2026-12-01](2026-12-01-plate-discipline-remeasure.md) tried timing, the swing's turn and the collision's direction. None had looked at how *fast* the fouls leave.
- #167: the notes of [2026-11-14](2026-11-14-collision-targets.md) and [2026-12-13](2026-12-13-grounders-and-pull.md) found all balls about 10° too far to the opposite field. No merged PR had fixed it.

## 2. The speed of fouls shows the friction

A pitch that is only clipped keeps most of its speed if the bat slides past it. If the bat grips it, the ball gives up speed to spin. So the speed of the high fouls measures the friction.

Fouls with a launch angle of 50° and more, exit speed in mph (twelve 2025 dates of Statcast, 2,092 fouls, of which 1,735 with a full competitive swing; `analysis/statcast/glancing_foul_speed.py`; sim: `foul_diag 9000 mu=…`):

| | slowest 10% | 25% | middle | 75% | fastest 10% |
| --- | --- | --- | --- | --- | --- |
| MLB | 65 | 71 | 76 | 82 | 86 |
| Sim, friction 0.50 (before) | 54 | 60 | 67 | 77 | 84 |
| Sim, 0.28 | 62 | 69 | 73 | 78 | 84 |
| Sim, 0.25 | 63 | 70 | 75 | 80 | 84 |
| **Sim, 0.22 (built)** | 65 | 72 | 77 | 81 | 85 |
| Sim, 0.18 | 68 | 75 | 80 | 84 | 87 |

## 3. What the sources say

- Nobody has measured the friction of a ball on a bat at game speed.
- [Cross and Nathan 2006](https://arxiv.org/abs/physics/0605040) found at least 0.50, but the ball moved at only 4 m/s. They say that one must be careful at game speed.
- [Kensrud, Nathan and Smith 2017](https://arxiv.org/abs/1610.03464) found at least 0.15 with a bat at 63 to 88 mph. They *assume* 0.50 in their model and say that their results do not depend on it.

The new value is 0.22 (`BatBallParams::mu`, physics-spec §8.2.2). It is fitted to the speed of the fouls, not to their number. Square contact does not change: the ball starts to slide only when the bat meets it more than about 48° round the barrel.

One weak point: the fit depends a little on the direction fault of #167. With the bat turned as in §5, 0.17 fits best. Fit it again when #167 is fixed.

## 4. What it does in games

300 games on each seed set, 0 [1000], both versions with main `89162d26`:

| | Before | Now | MLB |
| --- | --- | --- | --- |
| Fouls per game | 30.3 [30.2] | 33.7 [33.4] | |
| Runs per team-game | 4.66 [4.49] | 4.66 [4.75] | about 4.4 |
| Strikeouts, % | 19.6 [19.4] | 20.6 [20.2] | about 22 |
| Walks, % | 11.6 [12.0] | 12.1 [12.3] | about 8.5 |
| Home runs per PA, % | 2.38 [2.34] | 2.43 [2.35] | about 3 |
| Pop-ups, % of balls in play | 9.3 [8.9] | 7.8 [7.8] | 9 |
| Line drives, % of balls in play | 18.0 [17.9] | 18.4 [18.9] | 22 |
| Ground-ball hits | .243 [.235] | .250 [.248] | .242 |

Fouls, strikeouts and line drives are nearer to MLB. Walks, pop-ups and ground-ball hits are a little farther away. Walks rise because more fouls give longer plate appearances. In the plate-appearance lab the foul share goes from 38.8% to 39.6% of contact (MLB 52%), so #166 is **not** closed.

The typical spin that fielders and runners expect of a batted ball (`SPIN_BACK_RPM`, `SPIN_REST_RPM`) was fitted again, because a tip that slides spins less.

## 5. Balls too far to the opposite field: measured again, not fixed

The best-hit balls show where the bat points at contact. In MLB they go 15° more to the pull side than the direction of the swing that Statcast reports (right-handed batters 14°, left-handed 17°; standard error under 1°; `square_contact_direction.py`). In the sim they go 6° to the *opposite* side. So the bat must be about 12° farther round at contact than Statcast's number says (12° and not 20°, because turning the swing also changes which balls are hit well).

A trial turned the bat by 12° (`foul_diag dir=12`; full games, 300 each, seed 0 [1000], on `0b659c33`):

| | Main then | Turned 12° | Turned 12°, friction 0.18 | Friction 0.18 alone | MLB |
| --- | --- | --- | --- | --- | --- |
| Runs per team-game | 4.65 [4.50] | 2.91 [3.08] | 3.21 [3.23] | 4.80 [4.75] | about 4.4 |
| Strikeouts, % | 19.6 [19.4] | 16.2 [16.3] | 18.4 [18.3] | 20.9 [21.0] | about 22 |
| Home runs per PA, % | 2.37 [2.35] | 1.55 [1.51] | 1.66 [1.66] | 2.53 [2.36] | about 3 |
| Fouls per game | 30.3 [30.2] | 17.7 [17.7] | 23.2 [24.0] | 34.7 [35.0] | |
| Ground balls, % of balls in play | 54.4 [54.7] | 47.6 [46.6] | 48.2 [48.0] | 54.7 [53.9] | 44 |
| Pop-ups, % of balls in play | 9.3 [8.9] | 16.9 [17.1] | 12.6 [12.0] | 7.0 [7.1] | 9 |

The turn puts ground balls right, but the high balls that MLB batters foul off come into fair ground, and nothing sends the low balls foul on the pull side. What is missing is sideways spread. At the same launch angle and contact depth, MLB's fair balls spread 14 to 25° sideways, ours 7 to 12°. These did **not** supply it:

- more error in the bat's direction (6 and 12°): more misses, no more fouls;
- less error in the bat's height, a sharper eye, or more timing error: the foul share stays within 2 points.

So the turn is not in the game. It must go in together with the cause of the spread.

## 6. Tests

`a_ball_that_only_clips_the_bat_keeps_most_of_the_pitch_speed` (exit speed inside Statcast's middle 80%; with the old friction it is under 65 mph). The laboratory tests A7 to A10a pass without a change.
