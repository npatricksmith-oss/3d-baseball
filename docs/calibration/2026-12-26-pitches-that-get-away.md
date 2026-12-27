# Pitches that get away from the catcher

**In short.** Until now our catchers held every pitch, so no runner ever moved up on a wild pitch or a
passed ball (#491). Now a pitch in the dirt can kick off the catcher or go by him, he runs it down, and
the runners read it. Our pitchers also throw a very bad pitch now and then, as real ones do. In a
team's game we now have 0.23 wild pitches and passed balls. The big leagues have 0.34. Walks fall from
12.6 to 11.0% of plate appearances (big leagues 8.2%), and runs stay at 4.7.

## What was counted

- **Big leagues.** 952 games of 2024 from the play-by-play of the MLB Stats API
  (`https://statsapi.mlb.com/api/v1/game/<game id>/playByPlay`): 276,050 tracked pitches, of which
  72,596 were not hit and had men on. Script `analysis/statcast/pitches_that_get_away.py`.
- **Our catcher on those same pitches.** `loose_pitch_fit` flies the 72,596 real pitches to our catcher
  and asks our runners if they go.
- **Our games.** `loose_pitches` and `dirt_pitches` (examples of `bb_game`), and the standard games.

## 1. When a runner moves up

| The pitch | How often somebody moves up in the big leagues |
|:---|---:|
| In the air, near the middle | 0.1% |
| In the air, 2 to 3 ft to the side | 2.3% |
| Bounces at the plate | 5.3% |
| Bounces 2 to 4 ft in front of it | 13% in the middle, 25% at 2 to 3 ft to the side |
| Bounces more than 4 ft in front of it | 22% in the middle, 46% at 2 to 3 ft to the side |

The farther in front it bounces, the less he can know about the hop. That is the one idea in our
catcher (`bb_game::loose_pitch`):

- He kneels behind the ball and covers 1.1 m to each side, 1.3 m high. A ball outside that goes by him.
- The hop differs from the one he expects by 17 cm for each metre between the bounce and his body.
  Within 14 cm he takes it clean or smothers it. Otherwise it kicks off him with about 12% of its speed.
- In the air he reaches 1.15 m to the side and 1.9 m up, and drops 3 in 1,000 near the middle.
- He is up 0.35 s after a ball that kicks off him, and has turned 0.6 s after one that goes by him.
  Then he runs to it. The ball flies, bounces and rolls by the same physics as a batted ball.

A runner on his secondary lead sees the ball come loose and goes 0.3 s later, if he expects to be there
0.4 s before the tag. His guess has an error of 0.2 s. These are the ways he reads other balls. The
0.4 s was set so that runners are seldom out, as in the big leagues (3% of those who go).

On the real pitches somebody moves up on 602 in our game, and on 630 in the big leagues:

| Men on | Big leagues | Ours |
|:---|---:|---:|
| First only | 288 | 264 |
| Second only | 118 | 136 |
| First and second | 103 | 108 |
| First and third | 49 | 57 |
| Third only | 24 | 11 |
| Second and third | 28 | 14 |
| Bases loaded | 24 | 11 |

Our man on third is too careful: he goes on 66 pitches, the big leaguer on 108. The pitcher who covers
home is the reason to look at next.

**What the scorer says.** A pitch in the air near the middle, from the knees to the chest, is a passed
ball. Scorers called 54 of 64 such pitches passed balls, and 27 of 570 of the others. So all others
are wild pitches (rule 9.13, [scoring rules](../scoring-rules-obr-2026.md)).

## 2. The bad pitch

One spread for all misses gives too few very bad pitches:

| Share of all pitches | Big leagues | Before | Now |
|:---|---:|---:|---:|
| Would cross below the ground | 1.05% | 0.1% | 0.25% |
| Above 4.5 ft | 1.12% | 0.26% | 0.43% |
| More than 2 ft to the side | 1.87% | 0.30% | 0.61% |
| In the strike zone | 47.8% | 50.7% | 51.4% |

Now one pitch in ten gets away from the pitcher and misses by 2.5 times as much, and the others miss by
0.81 times as much (`motor::MISFIRE_SHARE`). His misses together are as large as before. We tried
one in ten with three times the miss, 7 in 100 with 3.2 times and 15 in 100 with twice. They gave the
same picture with more walks or more hit batters. We also tried to add the bad pitches without making
the others better: walks rose to 15.5% and runs to 5.8, so we did not keep that.

We still throw a quarter of the big leagues' pitches below the ground. That is why we have fewer wild
pitches. Pitchers bury breaking balls on purpose with two strikes, and ours aim higher. That belongs to
the choice of targets, and it is open.

## 3. Whole games

Two sets of 300 games, before and after:

| | Before | After | Big leagues |
|:---|---:|---:|---:|
| Runs in a team's game | 4.76, 4.70 | 4.78, 4.65 | 4.39 |
| Walks | 12.6%, 12.6% | 11.0%, 10.9% | 8.2% |
| Strikeouts | 20.4%, 20.1% | 20.0%, 19.8% | 22.6% |
| Hit batters | 0.7%, 0.8% | 1.2%, 1.4% | 1.1% |
| Home runs | 2.63%, 2.55% | 2.70%, 2.52% | 3.0% |

In 100 more games a team had 0.175 wild pitches and 0.055 passed balls in a game (big leagues 0.295 and
0.043). Runners went from first to second 0.17 times (0.23), from second to third 0.08 (0.14) and home
0.045 (0.06).

## 4. What you see

The drawing follows clips of 2024 from MLB's game highlights, and three checkers compared the two. The
catcher drops to one knee behind the ball with the other leg stretched out, stays down until he sees
where it went, starts low and runs round the hitter. With a man on third the pitcher runs in and stops
in front of the plate, and the catcher throws to him or goes back for his own tag. That tag takes
0.55 s, as after any throw (Q86). The hitter backs out of the box. The umpire stays down longer.

Still different from the clips: the hitter does not wave to the runners, and the pitcher steps back to the
rubber after his pitch before he runs in.

## 5. Open points

- **Walks are still high:** 11.0%, big leagues 8.2%.
- **Wild pitches are at two thirds of the big leagues.** Our pitchers do not bury breaking balls on
  purpose (section 2).
- Nothing was adjusted only to reach these two numbers. Both belong to where pitchers aim.
- **The man on third** goes too seldom (section 1).
- The catcher's `Blocking` rating changes nothing yet.
