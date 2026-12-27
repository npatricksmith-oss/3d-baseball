# Backing up a hit, then the throw (2026-12-26, #939)

**Result.** On a hit to the outfield, the men without the ball now do what coaches teach. Before, the center fielder ran behind the man with the ball and stayed there for the rest of the play. The first baseman stood at first while the batter ran to second. With nobody on, few throws to second had a man behind them. In 100 games:

| | Before | After |
| --- | --- | --- |
| Outfielder's throw to second with a man behind it, nobody on | 11% of 158 | 71% of 153 |
| The same, runner on first | 32% of 139 | 62% of 138 |
| The same, runner on second or third | 31% of 224 | 33% of 225 |
| Outfielder's throw to the cutoff man with a man behind it | 81% of 793 | 79% of 791 |

"A man behind it" means that a fielder stands 4 to 45 m past the receiver and no more than 4 m beside the line of the throw, as the ball gets there.

## 1. The sources

Nathan gave the first three.

1. [Pro Baseball Insider, Outfield backing up plays](https://probaseballinsider.com/baseball-instruction/outfield/outfield-backing-up-plays/) (Doug Bernier, major-league infielder)
2. [Baseball Instincts, Defensive alignment with a runner on first](https://baseballinstincts.com/blog/defensive-alignment-and-backup-strategy-with-runners-on-first/)
3. [Baseball Instincts, Who is the cutoff man](https://baseballinstincts.com/blog/who-is-the-cutoff-man-base-hit-outfield)
4. [Defensive Situations and Strategies](https://cdn2.sportngin.com/attachments/document/0098/4522/Defensive_Situations_and_Strategies.pdf), all nine men on singles, doubles and bunts
5. [Baseball cutoff and backup responsibilities: pitchers](https://tshq.bluesombrero.com/portals/21346/docs/baseball%20cut%20offs.pdf), 15 plays
6. [Georgia Elite Baseball Academy, Defensive Playbook](https://media.hometeamsonline.com/photos/baseball/GEORGIAELITEBASEBALL1/Ga_Elite_Baseball_Academy_-_Defensive_Playbook__Revised_02_22_2020.pdf)
7. [Australian Baseball Federation, National Playbook](https://surfersbaseball.com/wp-content/uploads/2023/11/ABF-National-Playbook.pdf)
8. [New Diamond Sports, Single to right with a runner on first](https://www.newdiamondsports.com/baseball-softball-situations/single-to-right-runner-on-first)

These are coaching texts. Sources 6 to 8 were read only in the parts about a single to right. None of them measures where major leaguers stand.

## 2. What was compared, man by man

| Man | What the sources say | Our game before | Now |
| --- | --- | --- | --- |
| Pitcher, single, nobody on | Behind second (3, 4, 5) | Behind third | **Behind second** |
| Pitcher, extra-base hit, nobody on | Behind third (4, 5) | Behind third | Same |
| Pitcher, runner on first / on second | Behind third / behind home (4, 5) | Same as the sources | Same |
| First baseman, batter goes for second | Goes with him (3, 4) | Stood at first | **Goes behind second** |
| First baseman, single | Stays at first for a wide turn (4, 6, 7, 8) | Same as the sources | Same |
| Center fielder, hit to a corner | Behind the corner man, then toward second (1) | Behind him, and stayed | **Comes in after the pickup** |
| Corner men, hit to center | Both behind him, then in (1, 4) | One behind him, one ran at the mound | **Both, then in** |
| Left fielder, ball to right, play at third | Behind third (1, 4, 6, 7, 8) | Ran for the line behind second | **Behind third** |
| Right fielder, ball to left | Behind second (1, 4, 5) | Same as the sources | Same, a little deeper |
| Second baseman, shortstop, third baseman | Cutoff and bases | Same as the sources | Same; their idle time is #926 |
| Catcher, nobody on | Home (3, 4 twice); behind first (4 once, 7) | Behind first | Same: the sources do not agree |

**The cutoff man did not change.** On a single to right with a runner on first, source 3 has the second baseman. Sources 2, 4, 6, 7 and 8 have the shortstop, as our game does.

**Nathan's ruling (2026-12-26).** On a single with nobody on, the pitcher backs up second. This replaces his ruling of 2026-11-13, which had the pitcher behind third with nobody on. On a hit in the gap or down a line the pitcher still backs up third, because the batter may try for three bases.

## 3. The rules

`live/backups.rs` and `backup_job` in `live.rs`; the table is in [agent-models §5.7](../agent-models.md). Two points:

- **Behind the man with the ball.** He goes to where he meets the ball if it gets by, by his own read. He cannot be straight behind the other man in time: on a single to right the center fielder has about 50 m to go and 3.7 s, and is still some 30 m to the side at the pickup.
- **After the pickup.** Each man starts in when he has seen it, at his own reaction time. When no runner is left on the bases, nobody hurries in.

Not sourced: 8 m past the man who fields it (as before), 8 m to the side of the line behind a center fielder, 8 m short of second for the first baseman when the pitcher is behind the bag.

## 4. Checks

Both standard runs, 300 games each. Both versions have PRs #912, #919, #926 and the steals change (#886).

| | Seeds 0–299 | Seeds 1000–1299 |
| --- | --- | --- |
| Runs a team-game | 4.65 → 4.67 | 4.57 → 4.59 |
| Hits on ground balls | .248 → .249 | .245 → .245 |
| Hits on line drives | .676 → .677 | .672 → .667 |
| Hits on fly balls | .104 → .103 | .111 → .112 |

The scores do not move, and that is expected: only about 36 throws in 100 games get away for more than half a second.

## 5. Still open

- With a runner on second or third, two of three throws to second still have nobody behind them. The pitcher is at home, the first baseman is the cutoff man or holds first, and the far outfielder has 60 m to run. Measured again on 2026-12-27: a man can stop two of three, and the rest is mostly as the guides have it ([note](2026-12-27-throws-to-second.md)).
- The sources have two men behind third on some plays and warn against it on others (1). We put the left fielder on the infield side and the pitcher in foul ground.

Probe: `examples/backup_probe.rs -- [games] [first seed] [list]`.
