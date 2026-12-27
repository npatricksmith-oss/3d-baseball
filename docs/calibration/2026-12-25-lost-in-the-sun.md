# Fielders lose a fly ball in the sun (2026-12-25, #148)

**In short.** Our fielders never lost sight of a ball. In MLB, outfielders catch about 5 points fewer of the balls that come within 5° of a clear sun than of other balls just as hard. Now a league game has a start time and a sky, the sun stands where it does over that park at that minute, and its glare can hide the ball. On the same MLB balls the game's fielders lose about as many as MLB's in all, a little fewer than they should very near the sun. Games with no start time do not change.

## 1. The issue, in three parts

[#148](https://github.com/npatricksmith-oss/3d-baseball/issues/148) names three gaps of November.

| Part | Now |
| --- | --- |
| No lost ball | Built here |
| Too few or too many catches against Statcast's chance of a catch | Done in #141 ([note](2026-12-25-catch-chance-gate.md)) |
| A man who called the ball in time gave way to a later one | It was the read of the ball, not the call ([note](2026-11-15-tracking-read.md)); the tracking read replaced it |

## 2. What the sun does in MLB

**The data.** 137,650 outfield balls of 2021 to 2025, each with Savant's estimate of the chance of a catch ([Outs Above Average](https://baseballsavant.mlb.com/leaderboard/outs_above_average)). MLB's game feed gives the time of each at-bat and the weather, and its venue list gives where each park is and the way it faces. From them comes the angle between the sun and the ball as the outfielder saw it. `analysis/statcast/lost_in_sun.py` does all of it. The angle is good to about 2°, because his run and the flight are a simple model.

Balls launched at 20° or more, catches less the estimate, in points:

| Nearest to the sun | Clear sky: balls | Clear sky | Cloudy |
| --- | --- | --- | --- |
| 0–3° | 1,151 | −3.9 ± 0.5 | −2.7 ± 0.9 |
| 3–5° | 927 | −5.4 ± 0.5 | −1.7 ± 0.9 |
| 5–7° | 1,015 | −2.6 ± 0.5 | −1.2 ± 0.9 |
| 7–10° | 1,817 | −2.4 ± 0.4 | −1.8 ± 0.7 |
| 10–15° | 3,488 | −1.6 ± 0.3 | +0.1 ± 0.5 |
| 15–20° | 3,724 | −0.5 ± 0.3 | +0.3 ± 0.5 |
| 30–90° | 25,761 | −0.3 ± 0.1 | +0.1 ± 0.2 |

- **A low sun does no harm.** Within 10° of a sun lower than 10°, the difference is +1.2 ± 0.7 (0–5° up) and −0.8 ± 0.8 (5–10°). The stands hide it.
- **No loss at twilight or under the lights.** Easy balls (0.95 and over): day −0.2, twilight 0.0, night +0.2. So nothing was built for the lights or the twilight sky.
- **Infielders too.** On 24,732 pop-ups, 3.9% fell for a hit within 3° of a clear sun, against 0.9% far from it. The game uses the same rule for all nine men, but this was not fitted or checked.
- **How many.** Clear-sky losses near the sun come to about 55 balls a season, a rough count.

## 3. How the ball is lost

Sunlight scatters in the eye and lays a veil of light over what is near the sun. The veil is 10·E/θ² cd/m² for E lux at the eye, θ degrees from the sun (the Stiles–Holladay law, 1° to 30°, [CIE 146:2002](https://cie.co.at/publications/cie-collection-glare-2002)). At 5° it is about 40,000 cd/m², against 7,000 to 8,000 for a [clear sky](https://en.wikipedia.org/wiki/Orders_of_magnitude_(luminance)), so the ball's contrast falls to a sixth. How much contrast a man needs for a disc of that size is known from Blackwell's 1946 tests ([Crumey 2014](https://arxiv.org/pdf/1405.4209), Eqs. 24 to 42).

One number is fitted: a fielder on the run needs 13 times the contrast of the laboratory (`FIELD_FACTOR`). It stands for all that is not modelled: a small moving ball, sunglasses, a hand or a glove held up, a step to the side. The ball's own contrast, 0.5, is an estimate, and only its ratio to that factor matters.

While he has lost the ball he gets no looks. He goes on by what he last saw. When it comes to him before he has seen it again for long enough, his glove goes to where he believes it is. All of it: agent-models §5.1, "Lost in the sun".

**Tried:** factors of 4, 10 and 16 lost about a third, three quarters and 1.4 times MLB's number.

## 4. The same balls in the game

10,016 MLB balls (sun over 10° up, clear sky, within 20° of the sun), played by the game's fielders with the sun and without (`of_chance_replay`):

| Nearest to the sun | Balls | MLB less the estimate | Game: with the sun less without |
| --- | --- | --- | --- |
| 0–3° | 919 | −4.1 ± 0.5 | −2.8 |
| 3–5° | 757 | −5.8 ± 0.5 | −3.4 |
| 5–7° | 821 | −2.7 ± 0.5 | −2.3 |
| 7–10° | 1,498 | −2.0 ± 0.4 | −2.7 |
| 10–15° | 2,895 | −1.3 ± 0.3 | −1.2 |
| 15–20° | 3,126 | −0.4 ± 0.3 | −0.3 |

In all the game loses 154 of them. MLB lost about 152 more than it loses far from the sun (0.3 points). On the easiest balls within 5° (0.99 and over) the game loses 3.0 points and MLB 3.7. The game loses too few of the hard balls there: 3.4 points on those under 0.99, MLB 9.4.

## 5. In games

- **The standard run has no sun**, so it does not change: all 600 games are the same as on main.
- **750 games of the league's parks, days and weather** (`sun_games`): 275 start by day, and in 386 the sun is out at the first pitch, summer evenings included. Each of the 386 was played with its sun and without.

| 386 games | With the sun | Without |
| --- | --- | --- |
| Balls caught in the air | 6,233 | 6,246 |
| Called lost in the sun | 7 | |
| Runs | 3,798 | 3,810 |

So a club loses a ball in the sun about once a season, and runs do not change by more than chance. Seven is a small count; at MLB's rate of section 2 it would be about 17 in 750 games, close to the 13 catches fewer. A play has the name only if the same play without the sun is a catch.

## 6. Not built, and leads

- Under cloud MLB still loses about half as many; the game loses none.
- No park in the game has a roof, so its sun shines in Toronto, Houston and the others with one.
- Runners and coaches never lose the ball.
- In the viewer the man who lost it does not show it (arms out, looking for it). The play's text says "lost in the sun".
- The first pitch times, the day-game shares and the clear-day share come from MLB's 2022 to 2025 schedules and weather reports. A pitch every 32 s comes from a 2 h 36 min game ([AP, 2024](https://wtop.com/news/2024/10/mlb-average-game-time-drops-to-236-the-lowest-since-1984)) and an estimate of 292 pitches.
