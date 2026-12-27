# Behind the ball: a job for the free middle infielder (2026-12-26, #160, #698)

**Result.** On a ground ball to the first baseman, the shortstop covers second and the pitcher covers first. The second baseman had no job and stood still. That is Nathan's saved play #698. The same happened to one middle infielder on balls back to the pitcher, on pop-ups and on some flies. Now he runs to the line of the ball, behind the man who fields it.

Time that a middle infielder has no job while a batted ball is loose, 60 games from seed 0:

| | Before | After |
| --- | --- | --- |
| All balls | 1,154.5 s | 37.4 s |
| Ground balls that an infielder fields (times it happens) | 588 | 20 |

## 1. What was left of #160

Issue #160 is from 2026-11. Later work on singles gave most men a job when the ball goes through ([cutoff-home](2026-11-21-cutoff-home-jobs.md), [liner singles](2026-11-21-liner-single-jobs.md)). The balls that an infielder fields, and the balls in the air, were still open. No pull request had them.

## 2. Where he goes: the sources

- Second baseman, ball to the first baseman: he "backs up the first baseman and is prepared to cover first if the first baseman cannot come back" ([Coach Sarain](http://coachsarain.com/defense)).
- The same in MLB: Dustin Pedroia made an out on a ball that got away from Mike Napoli. "Just going to back up… All the guys take pride in being in the right spot. I do it a million times." ([MLB.com, 2013](https://www.mlb.com/news/boston-red-sox-second-baseman-dustin-pedroia-makes-pair-of-stellar-defensive-plays-in-win-over-seattle-mariners/c-124516576)).
- Ball to the pitcher: "The player who does not cover the throw backs up the play" ([Coach Sarain](http://coachsarain.com/defense)).
- In general, each man has the ball, a base, or a backup, in that order ([Little League handout](https://cdn4.sportngin.com/attachments/document/0122/2260/Little_League_Baseball_-_Defensive_Responsibilities.pdf)).

These are coaching texts and one MLB play. None of them measures a distance.

## 3. The rule (`live/behind_ball.rs`)

It is only for a second baseman or a shortstop with no other job, and only on a ball off the bat. He uses his own read of the ball and what he sees and hears of the others.

| Ball | Where he goes |
| --- | --- |
| Ground ball to an infielder | On the ball's line, where he meets it if nobody touches it, at least 5 m behind the man |
| Ground ball to the pitcher or the catcher | The same line, but 5 m beyond second base, out of the way of a throw to second |
| Pop-up over the infield | 5 m short of it, on his own side, and never inside the bases |
| Ball to the outfield | Out toward it, 3 m beside the line of the throw to second, until he has a job there |

When somebody has the ball, he pulls up without hurry. The 5 m behind a man is the distance the game already used for a man who leaves a pop-up (`PEEL_BACKUP_M`). The other two distances (5 m beyond second, 3 m beside the throw) are estimates with no source.

## 4. Checks

Both standard runs, 300 games each, before and after:

| | Seeds 0–299 | Seeds 1000–1299 |
| --- | --- | --- |
| Runs a team-game | 4.73 → 4.65 | 4.65 → 4.63 |
| Hits on ground balls | .257 → .251 | .249 → .244 |
| Hits on line drives | .680 → .683 | .671 → .672 |
| Hits on fly balls | .109 → .107 | .112 → .110 |

Hits on ground balls go down a little in both sets. A man behind the ball can do that, but the change is small and can also be chance. MLB is near .24.

- Second base with nobody on his way to it when somebody gets the ball: 9 balls before, 11 after, in 60 games. That is about the same.
- Paths, 40 games: on ground balls to first, he runs 3 to 13 m and is 4 to 18 m behind the first baseman's spot. He turned back on 13 of 145.
- On balls back to the pitcher his spot often moves, when he sees that another man will field it (more than 3 m on 69 of 119).
- Five plays seen in the viewer from above: two grounders to first, one to the pitcher, one pop-up, one fly.

## 5. Still open

- On a ground ball to third the shortstop covers third or second by the tables. Two coaching texts have him behind the third baseman and the second baseman on second.

Probe: `examples/idle_middle_probe.rs -- [games] [first seed] [list]`.
