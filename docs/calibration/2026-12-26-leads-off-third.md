# How far a runner walks off third base

**In short.** Our runner on third stood too near the bag and shuffled in a crouch, as at first base.
On big-league film he stands farther off, in foul ground, and walks toward home while the pitcher
delivers. Now ours does that too (#486).

## What was measured

Baseball Savant publishes leads off first and second, and none off third. So the lead was measured
on film: 17 clips of 2024 in which a man on third scored on a wild pitch or a passed ball. The list
comes from the game pages of the [MLB Stats API](https://statsapi.mlb.com/) (`/api/v1/game/{id}/content`).
Each clip has a replay from behind home plate that starts before the pitch.

One camera was fitted for each clip to things of known place: the bags, the front corners of the
batter's boxes, the rubber and points on the foul lines. Then the shoes were put on the ground. A
check on the bag itself came out within 1 to 2 ft.

| Distance off third, middle of the two shoes | Film | Men | Before | Now |
|:---|---:|---:|---:|---:|
| Pitcher's first move | 11.5 ft (7.5 to 14.7) | 9 | 6.9 ft | 11.8 ft |
| 0.4 s before the release | 12.5 ft | 15 | | |
| Release | 14.4 ft (8.5 to 19.9) | 17 | 8.8 ft | 13.7 ft |
| 0.4 s after it, the pitch arrives | 15.8 ft | 15 | 12.2 ft | 15.7 ft |

He is 1 to 4 ft in foul ground, so that a batted ball that hits him is a foul ball. Of the last ten
men, eight walked upright with their hands low or on their thighs, and two shuffled in a crouch. All
got into a stance as the pitch arrived.

**Limit.** All these men went home on the pitch. Men with a short lead can be missing from the film.

## What the game does now

- `PRIMARY_LEAD_M` off third is 3.6 m (2.1 m before).
- He walks at 1.5 m/s (`WALK_OFF_THIRD_MPS`). Before, he shuffled at 3.0 m/s.
- A pitcher judges a lead against the usual lead at that base. Without that, the longer usual lead
  made pitchers throw to third nearly three times as often as before.
- The viewer draws the walk: he starts tall and half turned to home, crosses his feet, and lands in a
  crouch as the pitch arrives (`threejs/gait.js`).

The start of his run home hardly changes: he is nearer to home, but slower, when the ball is hit.
With a lead of 3.5 m, runners on third scored on 1 to 4 in 100 fewer ground balls, and outs at home
stayed the same within chance (`third_on_grounders`).

The film is a reference only. It is not in the game or in this repository.
