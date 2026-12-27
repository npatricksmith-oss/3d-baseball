# How a fielder chooses his throw: from a soft toss to a full throw (2026-12-27)

**Result.** A fielder now chooses how hard and in what way he throws from the play in front of him. A toss has a range of speeds, softer with time in hand and firmer when the runner is near. A full throw uses his whole arm. The recording gives the viewer the choice as one number, his share of a full throw.

## 1. What MLB's infielders do

Savant publishes the speed of each tracked throw. We took ground balls of a sample of 800 games of 2024 in which the thrower has an assist on an out, and joined them with the play-by-play (`analysis/statcast/tosses.py`). The length is from the place where he took the ball to the bag. It is corrected for the error of the published hit spots ([note](2026-12-26-on-his-way-to-first.md), section 2). A throw under 45 mph counts as a toss.

| Throw | Throws | Tosses | Toss speed, 10th / 50th / 90th percentile | Arm and toss speed |
| --- | --- | --- | --- | --- |
| First baseman to first | 464 | 90% | 27 / 31 / 38 mph | r = -0.06 |
| Second baseman to second | 301 | 45% | 26 / 31 / 38 | -0.06 |
| Shortstop to second | 466 | 50% | 27 / 32 / 38 | +0.04 |

- **The arm does not set the speed of a toss.** Men with strong arms toss as softly as men with weak arms. On full throws the arm does count (r = 0.17 to 0.40, by position).
- **The first baseman tosses from every length.** From 8 to 20 m the middle throw is 30 to 34 mph.
- **Middle infielders toss the near ones and throw the far ones.** The share of tosses falls slowly with length, so it is a choice and not a fixed limit (table in section 3).
- The speed of the batted ball does not move the toss speed or the share.

Limit: a man can walk nearer to the bag before he lets the ball go, so the true throws can be shorter than the tables say.

## 2. What was wrong

- The first baseman threw at about 63 mph from 12 m to a pitcher on the run. The curve he used comes from second basemen, third basemen and shortstops, and only from throws of 45 mph and up.
- A toss was a race: he tossed only from 12 m or less, and only when the toss got there before a hard throw. MLB's man with time in hand does not make it a race.
- Every toss had one speed, 34 mph.

## 3. The change

`Sim::flip_feed` picks the toss, `Sim::throw_to` the overhand throw.

1. **How softly.** Each man has a pace for this play: 14.3 m/s (32 mph), with a spread of 10% (`FLIP_MPS`, `FLIP_SPREAD`), the same for every arm. If a toss at that pace does not beat the runner by the usual margin (`SAFE_MARGIN_S`), he tosses it firmer, up to 19 m/s (`FIRM_FLIP_MPS`, 42 mph). If that is not in time either, he throws overhand.
2. **Toss or throw.** From up to 20 m (`LONG_TOSS_MAX_M`) the first baseman tosses to the man covering first whenever a toss is in time. A feed to second is tossed when it is in time and gets there no more than about 0.15 s later than his hard throw (`TOSS_EDGE_S`, spread 0.09 s [E, fitted to the shares below]). To the other bases the limit stays 12 m.
3. **Easy overhand.** The pitcher and the first baseman with time in hand throw to first with only the arm they need, from 60% (`EASY_TO_FIRST` [E]) up to all of it.
4. **Hand height.** A toss leaves the hand at 0.7 m (`FLIP_RELEASE_Z`), read from three MLB tosses on film (0.65 to 0.7 m).
5. **For the viewer.** Each catch that ends in a throw has `throw` ("flip", "easy", "full") and `effort`, his release speed as a share of his own full throw, 0 to 1. `effort` carries the range. `throw` only says whether the hand comes from below, and "easy" is an overhand throw under 80%.

Tosses under 45 mph, game (200 games, seed 1000) and MLB:

| Throw | Game | MLB |
| --- | --- | --- |
| First baseman to first, 10th / 50th / 90th percentile | 30 / 33 / 37 mph | 27 / 31 / 38 |
| Second baseman to second | 28 / 33 / 40 | 26 / 31 / 38 |
| Shortstop to second | 30 / 35 / 42 | 27 / 32 / 38 |
| Shortstop, share tossed from 8 to 10 m | 67% | 100% |
| 10 to 12 m | 50% | 81% |
| 12 to 14 m | 57% | 57% |
| 14 to 16 m | 59% | 29% |
| Second baseman, 8 to 10 m | 100% | 89% |
| 10 to 12 m | 94% | 65% |
| 12 to 14 m | 81% | 61% |

The game has 9 to 47 throws in each row of lengths, so one row can be wrong by 10 to 20 points.

The pitcher who takes the first baseman's toss does his part as before. In 80 games all 79 such plays gave a touch of first with the ball. The first baseman holds the ball 1.0 s (before 1.45 s), and the ball is in the air 0.88 s (before 0.47 s; on MLB film 0.45 to 0.95 s).

## 4. Results

2 x 300 games, seed 0 [1000], before and after:

| | Before | After | MLB |
| --- | --- | --- | --- |
| Runs per team and game | 4.80 [4.83] | 4.73 [4.76] | 4.4 |
| Balls in play that reach base | 31.6% [31.3] | 31.7% [31.5] | |
| Ground balls that are hits | .246 [.242] | .242 [.239] | .24 |
| Ground balls with two outs or more | 6.5% [6.0] | 6.1% [5.6] | |
| Double plays per chance (runner on first, fewer than two out; 220 games each, `dp_probe`) | 11.2% [10.3] | 10.3% [9.4] | 9.8% |

Double plays go down because the ball gets to second a little later, and the man at the bag starts his throw later. MLB's men toss the feed on double plays too: of the shortstops' feeds from 10 to 12 m, 94% are tosses when the double play is made and 67% when it is not.

## 5. Not done

- **The second baseman tosses too many long feeds**, and the shortstop too few short ones. Their share falls with length more slowly than MLB's.
- **The first baseman goes to the bag himself too often.** On 3,593 of MLB's own ground balls with the bases empty, MLB's man gave the ball up on 46% of all plays and ours on 19%.
- **Infielders with no play** still carry the ball in (owner's ruling Q79). MLB's throw it softly (middle 37 mph). See #701.
- **The pitcher times his run to first** by a set overhand throw, not by the toss.
- Throws on pickoffs and steals have no `throw` and `effort` yet.
