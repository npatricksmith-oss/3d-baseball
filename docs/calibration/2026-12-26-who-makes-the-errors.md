# Who makes the errors (2026-12-26, #873)

**In short.** After #908 a club made about as many errors as an MLB club, but the wrong men made them. Pitchers and catchers threw almost no balls away, because a wild throw on a steal or a pickoff was always stopped. First basemen dropped too many good throws. Outfielders and third basemen were charged for plays that MLB's scorers call hits. Now a throw on a steal or a pickoff can get away; a fielder runs it down and the runners go on. The first baseman has a longer mitt. The scorer rules wild throws as MLB's scorers do.

## 1. Errors by position

Errors a club and 162 games. MLB: Retrosheet's event files for 2023 and 2024 (`analysis/retrosheet/errors_by_kind.py`). The game: exhibition games between clubs of differing players, from seed 200 (`exhibition_errors`). "Before" is the third shared run (800 games); "after" is this change on the fourth shared run (700 games).

| Position | Before | After | MLB |
| --- | --- | --- | --- |
| Pitcher | 2.4 | 9.5 | 10.8 |
| Catcher | 3.3 | 4.5 | 11.6 |
| First base | 10.0 | 4.9 | 7.3 |
| Second base | 10.3 | 8.3 | 9.8 |
| Third base | 21.3 | 20.5 | 16.0 |
| Shortstop | 17.2 | 15.4 | 16.8 |
| Left field | 4.7 | 3.1 | 4.2 |
| Center field | 4.8 | 4.0 | 4.1 |
| Right field | 5.0 | 2.3 | 4.7 |
| **All** | **79.0** | **72.6** | **85.3** |

| What he did | After | MLB |
| --- | --- | --- |
| Missed a batted ball | 31.0 | 35.8 |
| Did not catch a good throw | 2.7 | 4.5 |
| Threw a batted ball away | 30.8 | 29.8 |
| Threw a pickoff away | 3.6 | 4.2 |
| Threw a steal away | 4.5 | 6.0 |
| Other throws | 0 | 0.9 |
| Catcher's interference, foul fly dropped | 0 | 4.1 |

The game has no catcher's interference (MLB 3.3 a club and season) and no error on a dropped foul fly. These, and steals, are most of what the catcher still lacks. 700 games give each position a chance error of about one error a season, more for third base.

## 2. What was wrong, and what changed

1. **Throws on steals and pickoffs never got away.** Whatever the throw's error, the ball was held near the bag. Now the height error counts too, the man at the bag has the same reach, hop and jump as a first baseman (`live/bag_throw.rs`), and a throw that he cannot stop rolls on. The man who gets there first runs it down (`loose.rs`). A runner sees the ball go by, gets up and goes on when he can beat the throw; the replay shows the ball, the chase and the runners. In the count above 1.4% of pickoff throws and 5.2% of throws on steals go past everybody.
2. **The pitcher's throws were too good.** MLB's pitchers throw away 3.1% of the batted balls they field and throw; shortstops, from twice as far, 2.2%. Most of their throws are fine; a few are far off. So 7% of the pitcher's throws are now four times as wild [E, fitted to MLB's count].
3. **The first baseman's mitt.** His mitt is 12.5 to 13 in. long, a middle infielder's glove 11.25 to 11.75 in. ([sizes](https://homerunsports.com/blogs/news/choosing-the-right-glove)). The game gave all men one glove. A ball that is off the middle of his hand is now easier for him by that ratio.
4. **Catchers grabbed at bunts and slow rollers while still in the crouch.** Now they first rise, 0.45 s [E].
5. **The tag on a steal.** Real throws that vary in height made our tags late, and too many runners were safe. The time from the catch to the tag on steals was 0.164 s on average, with a spread of 0.116 s, in 178 steals of second ([Suzuki et al. 2019](https://doi.org/10.5432/jjpehss.18035)). The quickest tag on a steal is now 0.105 s, which gives that average. In 400 games with clubs of differing players, 79.0% of steals are safe (MLB about 80%), before 80.5%.
6. **Outfielders.** 224 of the 225 errors on outfielders' throws in MLB in 2023 and 2024 were for bases that runners took. The game's scorer also charged them for an out that a better throw might have made. He no longer does.
7. **Close plays at first.** See below.

## 3. What MLB's scorers call an error

Savant lists every throw to first by third basemen and shortstops that came within 8 ft of the bag, with how long the ball was there before the batter. The text of each play says how it was ruled (`analysis/statcast/throw_rulings.py`). In 2024, 913 of these throws gave no out:

| Ball before the batter | Throws | The thrower was charged |
| --- | --- | --- |
| After him, or together | 320 | 2% |
| 0.1 s | 210 | 7% |
| 0.2 s | 113 | 28% |
| 0.3 s | 76 | 45% |
| 0.4 s | 83 | 66% |
| 0.5 s or more | 111 | 67% |

The game charged every one from 0.15 s. The rule book asks the scorer for "ordinary effort" and gives no time. The game now asks for 0.30 s for an out lost by a wild throw (`THROW_MARGIN_S`); other errors keep 0.15 s. That changes no play, only the ruling: hit in place of error.

## 4. Other results

300 standard games each, on the fourth shared run (`970c6e65`), before and after:

| | Seeds 0 to 299 | Seeds 1000 to 1299 |
| --- | --- | --- |
| Runs a team-game | 4.79 → 4.74 | 4.82 → 4.71 |
| Steal attempts a game | 1.84 → 1.82 | 1.89 → 1.93 |
| Steals that are safe | 85.0% → 83.5% | 85.0% → 82.2% |
| Pickoffs a game | 0.067 → 0.060 | 0.103 → 0.080 |
| Hits on ground balls | .246 → .248 | .242 → .245 |

## 5. What is left

- **Third basemen** still throw away 12.6 batted balls a season (MLB 8.0). Their throws spread to the side as MLB's do at each length:

| Length | MLB, half within | Game | MLB, 90% within | Game |
| --- | --- | --- | --- | --- |
| 30 to 35 m | 0.48 m | 0.47 m | 1.23 m | 1.24 m |
| 35 to 38 m | 0.49 m | 0.55 m | 1.21 m | 1.24 m |
| 38 to 42 m | 0.52 m | 0.48 m | 1.33 m | 1.34 m |

  So the aim is not the cause. The cause is not known. In 400 standard games 3.4% of their throws of 38 to 42 m never came within 8 ft of the bag; Savant does not list such throws, so there is nothing to compare them with.
- **Catcher's interference** is not in the game.
- Second basemen's short throws are more exact than MLB's (half within 0.24 m, MLB 0.68 m).
