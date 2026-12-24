# Staying at second costs the out at first (2026-12-24, #132)

**In short.** A runner on second stayed too often on infield ground balls. When he weighed "stay", he counted the batter as safe at first. On an infield ground ball the batter is nearly always out there, so staying looked much better to him than it is. Now he counts that out. He reaches third on 57% of these balls, up from 46% (MLB 64%). Most of the gain is on balls to the shortstop. Balls to the pitcher are still far from MLB, and on balls to the third baseman he now goes a little too often (§6).

## 1. The issue, and what was already done

[#132](https://github.com/npatricksmith-oss/3d-baseball/issues/132) is from 6 December: the runner on second held on 27–37% of balls to the first and second basemen (MLB 1–3%), and went on 5% of the pitcher's throws to first (MLB 49%). [The right-side note](2026-12-07-right-side-grounders.md) corrected most of the first part. What was left on main `1f3eb9d3` is the "before" column of §4: balls to the first baseman match MLB, balls to the second baseman are held 15% of the time, and balls to the pitcher and the shortstop are far off.

## 2. What MLB runners do

Baseball Savant, ground balls of the 2024 regular season, only second occupied, 0–1 out, no bunts, errors or hits; 1,856 plays (`analysis/statcast/infield_grounder_runners.py`). The first fielder is Savant's.

| First fielder | Plays | To third | Stays | Out at third |
| --- | --- | --- | --- | --- |
| Pitcher | 142 | 54% | 34% | 13% |
| First baseman | 314 | 98% | 2% | 1% |
| Second baseman | 530 | 97% | 3% | 0% |
| Third baseman | 379 | 18% | 80% | 2% |
| Shortstop | 491 | 46% | 44% | 10% |
| All | 1,856 | 64% | 32% | 4% |

- **To the pitcher** the runner goes on soft balls (59–61% under 70 mph, 70% on balls beaten straight down, below −50°) and on about a third of balls at 70 to 100 mph.
- **To the shortstop** he goes on 56–62% of balls under 80 mph and 29% at 100 mph or more.

Coaches teach the same thing. With only second occupied: go on balls to the right side, on high hops over the pitcher and on slow balls to the shortstop, and do not go on hard balls to the shortstop, third baseman or pitcher ([base-running notes](https://s3.amazonaws.com/assets.ngin.com/attachments/document/0011/2202/Base-runners_on_Base_Tidbits.pdf)). On a ball to the left side he may go when it is thrown across the infield ([Roberts, *Baserunning*](https://coachesinsider.com/baseball/baserunning-runner-on-second-base-no-outs-or-one-out)).

## 3. The cause and the change

The runner compares three things by the run table: safe at third, out at third, and staying. All three had the batter on first. With one out:

| | He pictured | What happens on a routine ball in front of him |
| --- | --- | --- |
| He stays | Runners on first and second, one out: 0.94 runs | Batter out at first, runner on second, two out: 0.33 |
| Safe at third | Runners on first and third, one out: 1.19 | The same |
| Out at third | Runner on first, two out: 0.23 | The same |
| How sure he must be, before his caution | 74% | 10% |

With none out it is 76% and 13%. Now he counts the out at first when he expects it, by the chance he sees, with the rule he already used to guess the defense's play. If the throw goes to first even when he goes (a ball behind him, or one already on its way there), the batter is out in all three. The model is in agent-models §6.3, "What staying is worth". No new number was added, and his caution is unchanged.

Four tests hold it: `live/tests/out_at_first_tests.rs`.

## 4. What it does

`examples/caught_probe.rs`, 600 games (seeds 0–299 and 1000003000–1000003299), `1f3eb9d3` against this change; the same kind of play as in §2.

| First fielder | To third | Stays | Out at third | MLB to third |
| --- | --- | --- | --- | --- |
| Pitcher | 6% → 13% | 89% → 83% | 4% → 4% | 54% |
| First baseman | 98% → 98% | 2% → 2% | 0% → 0% | 98% |
| Second baseman | 84% → 83% | 15% → 17% | 1% → 0% | 97% |
| Third baseman | 14% → 27% | 85% → 67% | 1% → 6% | 18% |
| Shortstop | 30% → 61% | 69% → 38% | 1% → 1% | 46% |
| **All** | 46% → 57% | 53% → 41% | 1% → 2% | 64% |

Counting everyone who goes, safe or out: on balls to the shortstop 31% → 62% (MLB 56%), to the third baseman 15% → 33% (MLB 20%), to the pitcher 11% → 17% (MLB 66%), on all 47% → 59% (MLB 68%).

A runner on third hardly changes: he scores 60% → 60%, stays 38% → 37% and is out at home 3% → 2% of the time (all bases, 0–1 out).

Other running, before is main `5398a0ca`, both with PR #778 (`extra_base_rates`, 600 games):

| | Before | After |
| --- | --- | --- |
| First to third on a single | 28.2% (575 of 2,037) | 28.2% (577 of 2,043) |
| Second to home on a single | 56.0% (670 of 1,196) | 56.1% (660 of 1,176) |
| First to home on a double | 43.2% (256 of 593) | 43.1% (255 of 592) |

Two issues that might have had the same cause do not: #781 (runners from second hold too often on singles) is about balls that go through to the outfield, where no out at first is on, and #769 (lead runners out at second) is about forced runners, who do not weigh staying.

## 5. Tried, and left out

- **A second look when the ball gets by the infielder he stayed for.** 300 games: no change in any share.
- **Holding his ground off second**, as far as he can get back from, instead of going back to the bag. 300 games: no change either.

## 6. Open

- **Balls to the third baseman and the shortstop.** He goes on 33% of balls to the third baseman (MLB 20%), and is out on 8 of those 142 in 600 games (MLB 2%). On balls to the shortstop he is out only 1% of the time (MLB 10%), so the throw to third there is made too seldom or too late.
- **Hard balls back to the pitcher.** MLB runners leave on the throw to first. In the sim the first baseman's throw on to third beats him by about 0.3 s or more, and he has gone back toward the bag by then. In MLB 2024 a first baseman hardly ever makes that throw ([right-side note §3](2026-12-07-right-side-grounders.md)).
- **Balls up the middle.** At his first look he often thinks that the pitcher will field a ball that the second baseman then gets. That is why he still stays on 17% of balls to the second baseman.
- **More balls to the pitcher than in MLB:** 16% of these plays against 8%.
- **The double play behind him** is not counted, with runners on first and third.
