# The other runners play a rundown (2026-12-24, #134)

**In short.** While the fielders ran down one runner, the other runners stood still. Now they watch the rundown, and take a base when they believe that they can. The batter also rounds first when the play is at third or home. The new rules work on a play set up for them. In 600 full games they do not change one play yet, because the games have almost no long rundowns (§6).

## 1. The issue

#134 is what was left after the rundown was built (2026-12-06, [note](2026-12-06-rundown.md)):

| Part | State |
| --- | --- |
| Other runners never advance in a rundown | **Built here** (§4) |
| Review point P3-4: the longer tag at home counted for tags out on the base line | **Fixed here** (§4) |
| Review point P3-5: the man who takes a throw moves only toward where the runner started | Left. It only makes the fielders throw a little less often |

## 2. How often it happens in the major leagues

`analysis/retrosheet/rundown_trailing.py` counts batted balls on which a fielder has the ball twice before a runner is put out. That is the sign of a rundown. The data are the [Retrosheet](https://www.retrosheet.org/game.htm) event files for 2022 to 2024 (7,289 games, 103 such outs), from the [Chadwick copy](https://github.com/chadwickbureau/retrosheet). The information used here was obtained free of charge from and is copyrighted by Retrosheet (www.retrosheet.org).

The most common one is the runner from third, put out at home, with none or one out (44). The other runners then finish here:

| Runner | Stays, or stops at the next base he had to take | Takes one more | Takes two more | Put out |
| --- | --- | --- | --- | --- |
| Batter (first / second / third) | 16 | 21 | 2 | 5 |
| From first (first / second / third) | 6 | 8 | 11 | 0 |
| From second (second / third) | 5 | 6 | | 0 |

So the batter gets past first in about half of them. A rundown in which everybody is safe is not marked in these files, so it is not counted.

## 3. What the rules and coaches say

The rule book uses this play as an example: the runner from second goes to third while the runner ahead is in a rundown between third and home (OBR 5.09(b)(9), comment, quoted by [MLB.com](https://www.mlb.com/news/umpires-dont-rule-double-play-in-odd-rundown/c-271132152)). No coaching text was found that says when the other runners must go. So the game uses its usual rule: a runner goes when he believes, with some caution, that he beats the ball.

## 4. The change

Code: `live/rundown_behind.rs`, and small changes in `live.rs`, `live/rounding.rs` and `live/overthrow.rs`. Rules: [agent-models §6.4](../agent-models.md).

- **The look.** A runner behind a rundown looks at it 0.25 s after it begins, and again at each throw and catch.
- **The runner ahead.** If the ball beats the runner ahead to both bases, the others take him to be out. His base is then free for them. Before, they saw him come back toward it and gave it up.
- **The ball.** The fielders cannot throw behind the rundown until it ends. So the others count the time until it ends, and then a throw. If a play on them is worth more to the fielders, they expect a throw at once.
- **The batter.** He rounds first, and does not run through the bag, when the play goes to third or home and the ball cannot come back before him.
- **The man with the ball.** He could leave a runner that he was about to tag, and throw behind the batter. With a throw of the rundown in his glove, he now tags the runner he can catch.
- **The tag (P3-4).** The tag at home takes longer because the catcher sweeps at a runner who slides in. In a rundown this now counts only within 2.74 m of the plate.

## 5. What it does

**On a play set up for this** (runner from third caught 10 m from home, batter on his way to first): the batter used to stop at first. Now he finishes on second, and the fielders tag the runner from third. This is the most common major league play in §2. If the batter already stands on first when a short rundown begins, he stays. He does not have the time.

**In full games:** nothing changes yet. `examples/rundown_probe.rs` (`BB_RUNDOWN_LIST=1`) lists where each runner starts and ends on every batted ball. On main `0326e8c` and on the branch, the two lists for 600 games (48,882 batted balls, seeds 0–299 and 1000003000–1000003299) are the same. In both, 217 rundowns begin. The trace gives an end for 138 of them: two in three end within 1 s, and only three last 2 s or more.

## 6. Open

- **There are almost no long rundowns in the games.** The major leagues have about 8 rundown outs in 600 games. The simulated games have none. So the new rules seldom have a play to work on. The main cause is before the rundown: with none or one out, a runner on third who is not forced is put out on 11% of infield grounders in the major leagues, and on 3% in the game. In the game he goes only when he is almost sure. That is part of [#490](https://github.com/npatricksmith-oss/3d-baseball/issues/490), the contact play from third.
- A runner who stands on first or second waits on the bag. He does not move with the play before the rundown begins, so he often starts too late.
- Fake throws, and a runner who stops to draw a throw, are not built.

## 7. With the runner on second (#132)

PR #785 merged while this was in work. There, a runner counts the out at first when he weighs staying. The two rules now work together: while a runner ahead is as good as out in a rundown, the ball is busy with him, and the others do not count on an out at first.
