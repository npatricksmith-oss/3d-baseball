# Throws to second with a runner on second or third (2026-12-27)

**Result.** The gap was smaller than we thought. The [note on backups](2026-12-26-backups-on-hits.md) said that two of three of these throws have nobody behind them. That count missed the third baseman or first baseman who stands near the line on his own bag, and men who run into it. When we count who can really stop the ball, it is 65% of the throws, against about 75% in the other cases. Most of the rest cannot be better: the guides give every man a more important place, or the man they name cannot get there in time. Two faults were real, and they are corrected.

## 1. What the guides say

Runner on second, first and second, or bases loaded:

| Hit to | Who is behind second | Where the others are |
| --- | --- | --- |
| Left | Right fielder (1, 2); center fielder after he has backed up the left fielder (2, 3) | Pitcher home, third baseman cutoff man, shortstop third, first baseman first |
| Center | Nobody (1, 2, 3) | Pitcher home, first baseman cutoff man, both corner men behind the center fielder (1, 2) or behind third and first (3) |
| Right | Left fielder "to help out third or second base" (1); left fielder on throws from the right side (4); center fielder (3); nobody (2, 5) | Pitcher home, first baseman cutoff man, left fielder first of all behind third (all) |

1. [Defensive Situations and Strategies](https://cdn2.sportngin.com/attachments/document/0098/4522/Defensive_Situations_and_Strategies.pdf)
2. [Australian Baseball Federation, National Playbook](https://surfersbaseball.com/wp-content/uploads/2023/11/ABF-National-Playbook.pdf), pages 11 to 13
3. [Georgia Elite Baseball Academy, Defensive Playbook](https://media.hometeamsonline.com/photos/baseball/GEORGIAELITEBASEBALL1/Ga_Elite_Baseball_Academy_-_Defensive_Playbook__Revised_02_22_2020.pdf), pages 12 to 14
4. [Wilton Little League, Coaching manual](https://www.wiltonlittleleague.org/coaching-resources/coaching-manual/17277)
5. [Pecan Shelf, Single to right with a runner on second](https://www.pecanshelf.com/defense/situations/single-right-runner-on-2nd)

These are coaching texts, not measurements of major leaguers.

## 2. Why nobody is there

The throw gets to second 5.5 to 7.5 s after contact. The right fielder on a ball to left runs 45 m at full speed in that time, and is then still about 9 m beside the line. The left fielder on a ball to right is about 15 m beside it. Our men already go at full speed, so an earlier job does not help.

## 3. What changed

- **The left fielder leaves third** (`left_fielder_leaves_third`). On a ball to right he comes in behind third. When the throw goes to second, he runs the shortest way into its line, which goes on past second to third (guides 1 and 4).
- **A man near a loose ball looks again** (`near_men_look_again`). Each man decided one time, when the throw got by. If he thought that the man at the base would have it, he stayed out, also when the ball then rolled past him. Example: seed 47, play 68. The ball rolled 2 m past the shortstop while he ran to cover second, and the second baseman ran after it from behind. It was loose for 4.1 s; now the shortstop takes it after 1.8 s. The rule is for a ball that has been handled once, not for the batted ball. A man within 12 m who is not on another base looks every 0.2 s, and goes when he has it 0.3 s sooner than the men who are going. These three numbers are estimates [E].

## 4. Measured

400 games (seeds 0–199 and 1000–1199), `examples/backup_probe.rs`. "Can stop it": he gets to the line of the throw before the ball does, if the ball goes on at 0.7 of its speed [E].

| Throws to second that a man can stop | Before | After |
| --- | --- | --- |
| Runner on second or third, all | 65% of 789 | 67% of 791 |
| — hit to left | 54% | 54% |
| — hit to center | 73% | 73% |
| — hit to right | 68% | 71% |
| Runner on first | 76% of 589 | 76% of 589 |
| Nobody on | 75% of 699 | 75% of 699 |

Twelve throws that got away changed. Nine were picked up sooner, by 0.02 to 2.3 s. One took 0.01 s longer. One no longer got away, and one new one did.

Both standard runs, 300 games each, on PR 985 (`ef9ea937`):

| | Seeds 0–299 | Seeds 1000–1299 |
| --- | --- | --- |
| Runs a team-game | 4.80 → 4.81 | 4.83 → 4.83 |
| Hits on ground balls | .246 → .247 | .242 → .242 |
| Hits on line drives | .678 → .677 | .684 → .685 |
| Hits on fly balls | .113 → .114 | .093 → .093 |

## 5. Still open

A man who drops a ball or runs over it while it lies on the ground can need 2 to 3 s to get it (seed 29, play 291: the first baseman runs over a ball that lies still, and the shortstop then comes from 8 m away). This is about how a man slows down for a ball that lies still, not about backups.
