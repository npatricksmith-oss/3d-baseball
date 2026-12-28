# How far clubs are apart (2026-12-26, #966)

**In short.** Clubs in a new league were nearly equal: in Season 1 their winning percentages spread by .054 (MLB .071 to .089). The cause is the draft that gave out all players just before Season 1. It undid what 12 winters of trades, signings and drafts had made. Now the draft comes before those winters, and Season 1 starts with the clubs that the winters leave. A new league has strong and weak clubs from the first day, about as far apart as in its later seasons. No rule holds a strong club back. In a full season the winning percentages still spread by only .049 to .054 (sections 6 and 8). So since 2026-12-28 some clubs in a new league develop young players better than others (section 9). That promises a spread of about .062. The goal is .063: MLB's clubs, if all had the same money (section 8).

## 1. The gap

The season of 2026-12-26 (league seed 2026, [note](2026-12-26-hitters-apart.md#5-a-full-season)) against MLB's standings ([MLB Stats API](https://statsapi.mlb.com/api/v1/standings?leagueId=103,104&season=2025)):

| Spread between the 30 clubs | Our Season 1 | MLB 2021 | 2022 | 2023 | 2024 | 2025 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Winning percentage | .054 | .088 | .089 | .080 | .076 | .071 |

The runs scored less the runs allowed spread by 0.45 a game between our clubs, and by 0.73 to 0.88 in MLB. Luck alone gives .039 of winning percentage in 162 games. So in our league most of the spread was luck.

## 2. The cause

A club's strength is the `Value` of the men it puts on the field, in runs a game. In the season above it explains the clubs' real run difference well (slope 1.19, correlation .67).

| Spread of strength (old code, three leagues) | Season 1 | 2 | 3 | 4 to 7 |
| --- | ---: | ---: | ---: | ---: |
| Runs a game | 0.27 | 0.37 | 0.44 | about 0.47 |

So the clubs come apart by themselves in about four winters. A new league had made that way already: its history ends with 12 winters of real general managers. But then all 1,380 players were drafted again, the best man for each club in turn, and the clubs were level.

## 3. The change

In `bb_league::bootstrap` ([league-spec](../league-spec.md) §5.6):

- The snake draft comes first, then the 12 winters. The clubs, contracts and free agents of the last winter are those of Season 1.
- In those winters the weakest club picks first in the draft of young players. (Before, the order was random, because there were no records.)
- The general managers see players as the league's scouts do, with their mistakes. Two clubs that judge a man differently is one of the things that sets clubs apart.

| Spread of strength at the start | Runs a game |
| --- | ---: |
| Before | 0.27 |
| Now, if clubs knew each player exactly | 0.41 |
| **Now, with the scouts' mistakes** (24 leagues) | **0.43 to 0.45** |
| Now, 6 winters in place of 12 | 0.42 |
| Now, 20 winters | 0.46 |

So 12 winters are enough. Payrolls now go from about $41M to $99M in place of nearly equal ones.

## 4. What it means for a player of the game

- **The club you take can be good or bad.** Before, all 30 were nearly equal.
- Saved leagues do not change. Only a new league starts this way.
- The two clubs of a practice game have no history and stay as they were.

## 5. A greedy trader still gains nothing

Clubs that need different things say yes to more trades. So the test of the greedy trader ([league-spec](../league-spec.md) §7.6 item 2) was run again: one club takes every trade that it believes in.

| The trader | Before | Now |
| --- | --- | --- |
| Before Season 1, with his own scouts (4 leagues, 3 weeks) | gains nothing | gains nothing |
| Before Season 1, he sees every true skill (4 leagues) | +$1.0M in all | +$1.1M in all |
| Ten seasons, his own scouts, 120 games (4 leagues, made-up results) | gains in 13 of 40 seasons, -$2.0M a season | gains in 17 of 40 seasons, -$0.7M a season |
| Before Season 1, nobody makes scouting mistakes (4 leagues) | +$0.6M a league | +$3.7M a league |

He passes in every league that the Hub can make. The last row is a league without scouting mistakes, which the Hub does not offer. There the trader gains more, about 5% of the worth that he trades for, and never more than 10% of a trade.

## 6. A full season

One season of 30 clubs was played with this change and the [days off](2026-12-26-days-off.md) (#964): league seed 2026, 2,430 games. The build is `8ff47896`, a trial build that is not in main: this change with the third shared run (`9423fbd0`, in main with PR #983). It has no other part of PR #985, and it lacks the last small repairs of this change (which man a club signs first, and how a watched game is built again).

| | Before (`27507d0d`) | Now | MLB 2023–2025 |
| --- | ---: | ---: | ---: |
| **Spread of winning percentage** | .054 | **.054** | .071–.080 |
| The same without luck (luck alone: .039) | .037 | .036 | .059–.070 |
| Best and worst club | 95 and 57 wins | 98 and 61 wins | |
| Spread of runs scored less runs allowed, a game | 0.45 | 0.51 | 0.73–0.88 (2021–2025) |
| The same without luck | 0.31 | 0.39 | |
| Spread of strength on paper, runs a game | 0.33 | 0.41 (start) to 0.48 (end) | |
| Men with 700 plate appearances | 107 | 28 | 7–11 |
| Most plate appearances | 774 | 737 | 732–753 |
| Qualified hitters | 254 | 220 | 129–145 |
| Men with 40 home runs | 11 | 7 | 4–7 |
| Most home runs | 58 | 50 | 54–60 |
| Runs a club and game | 4.37 | 4.32 | 4.40 (recent) |
| Strikeouts, % | 24.3 | 24.1 | 22.5 (recent) |

MLB's plate appearances are from the [MLB Stats API](https://statsapi.mlb.com/api/v1/stats?stats=season&group=hitting&season=2025&sportId=1&limit=2000&playerPool=ALL).

- **The clubs' results are not farther apart.** On paper they are, and their run differences spread a little more. Their winning percentages do not. One season with 30 clubs gives the spread only to about ± .007, so a small gain can hide in it, but MLB's spread is still well above ours.
- **The estimate of .068 made before this season was too high.** It took each run of strength on paper as 1.2 runs on the field, as in the season before. In this season it gave 0.78 ± 0.18.
- **We first thought that the glove was the cause.** (Section 7 shows that it is not the main one.) One run of `Value` in the glove and legs saved 1.02 ± 0.25 runs in the season before and 0.70 ± 0.27 now. That difference alone can be chance. But a direct test points the same way. The same 3,034 batted balls were played with infielders ten grade points worse, then ten better (`fielder_skill_replay`). Good `Hands` gave 7.8 ± 1.4 more outs a season on the old build and -0.4 ± 0.8 now, good `ArmAccuracy` 4.3 ± 1.0 and 2.0 ± 0.7. PR #915 made fielders' errors more alike on purpose, as in MLB. `Value` still counts these skills at the old worth, so clubs pay for strength that they do not get. #976 measures the worth again.
- **If the worth is corrected,** and each run on paper gives 1.2 runs again, this spread of strength would give .065 to .07, the low end of MLB's. That is an estimate. Only a new season after #976 can show it. Section 7 makes it less likely.
- **The days off work.** The men who play most now play as much as MLB's. Too many men still qualify, because our league has no injuries (league-spec D18).

## 7. Do better clubs win as much as the paper says?

**Yes.** So the clubs are still too near each other on paper, and the games are not the cause.

The example `paper_strength` played 3,500 games on main `9e0bd266` (league seed 2026, no park, every pitcher rested), 500 of each kind. First between the three strongest, three middle and three weakest clubs:

| Clubs | Runs a game on paper | Real | Won | Promised |
| --- | ---: | ---: | ---: | ---: |
| Strong against weak | 1.50 | 1.26 ± 0.18 | .632 ± .022 | .657 |
| Strong against middle | 0.69 | 0.99 ± 0.18 | .610 ± .022 | .573 |
| Middle against weak | 0.80 | 0.50 ± 0.16 | .562 ± .022 | .584 |
| **All three** | **1.00** | **0.92 ± 0.10** | **.601 ± .013** | **.605** |

The share of 0.78 ± 0.18 in the season above was thus partly chance.

Then between two copies of one club, where one has the best regulars of the league at one task and the other the worst (the pitchers also in the leagues of seeds 2027 and 2028, 1,340 games each):

| Task | Runs a game on paper | Real | Share |
| --- | ---: | ---: | ---: |
| At the plate | 2.39 | 2.62 ± 0.17 | 1.09 ± 0.07 |
| **In the field** | 2.64 | 1.59 ± 0.17 | **0.60 ± 0.06** |
| Starters | 0.63 | 0.31 ± 0.10 | 0.50 ± 0.17 |
| True relievers | 0.13 | 0.11 ± 0.11 | 0.86 ± 0.83 |

- **The glove counts too much** in `Value`. #976 measures it again.
- **Correction, 2026-12-27: the share of 0.60 for the glove is too low.** The paper value of these fielders had their legs in it, but in the games only their hands and arms were exchanged. The legs went with the bat, so its share of 1.09 can be a little too high. The example `paper_strength` now exchanges the legs with the glove. The two shares were not measured again.
- **Pitchers are not clear.** In the full season of section 6 one run on paper gave 1.01 ± 0.14 runs for the 292 men with the role starter, and 0.79 ± 0.23 for the 100 relievers (60 outs or more). The best 20 starters against the worst 20 give less here.
- **True relievers change little,** because they pitch only about 4.7 outs of a club's game. Men with the role starter pitch the other 5.9 outs of a bullpen.

**What is different in MLB.** The standings of 2021 to 2025 ([MLB Stats API](https://statsapi.mlb.com/api/v1/standings?leagueId=103,104&season=2025)) against our season of section 6, in runs a game between the 30 clubs:

| Spread between clubs | Ours | MLB |
| --- | ---: | ---: |
| Runs scored | 0.39 | 0.45 |
| Runs allowed | 0.39 | 0.52 |
| Link between the two (correlation) | +.14 | -.44 |
| Difference | 0.51 | 0.82 |

In MLB a club that scores much also allows little: one club is good at everything and another at nothing. In our league the two have nearly no link. With no link MLB's difference would spread by 0.69. A likely reason is money: our clubs have an equal cap (ruling L6), and MLB's payrolls are far apart. This is not tested.

## 8. The goal with equal money

**The goal is a spread of .063 in winning percentage, not MLB's .071.** Every club here has the same $100M cap, and that stays (owner's ruling, 2026-12-27). MLB clubs do not have that. So the right comparison is MLB without the part that money explains.

The 19 seasons from 1998 to 2016, 30 clubs each ([Lahman database](https://github.com/cbwinslow/baseballdatabank), `Teams.csv` and `Salaries.csv`; its salaries end in 2016), with a straight line from payroll to results in each season:

| Spread between the 30 clubs | MLB | MLB with equal payrolls | Single seasons |
| --- | ---: | ---: | ---: |
| Winning percentage | .071 | **.063** | .049 to .080 |
| Runs scored less runs allowed, a game | 0.66 | **0.59** | 0.48 to 0.70 |

- Payroll explains about 20% of the differences in winning percentage. An analysis of 1976 to 2015 found about the same, [0.19](https://community.fangraphs.com/does-payroll-matter-part-i/).
- The clubs of 2021 to 2025 are farther apart (.071 to .089). We have no payrolls for them. With the same 20% they would be at about .064 to .080.
- **A correction of section 7:** the link between runs scored and runs allowed of -.44 belongs to 2021 to 2025 only. From 1998 to 2016 it is -.03 on average. So our league, where good hitting and good pitching have no link, is like most MLB seasons, and nothing is missing there.

**How far apart our clubs start now** (main `e8a8117c`, with the new worths of #976, on paper, in runs a game):

| With made-up results, 12 leagues | Season 1 | 2 | 3 | 4 | 5 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Spread of strength on paper, runs a game | 0.40 | 0.42 | 0.47 | 0.49 | 0.48 |
| Spread of winning percentage that it promises | .054 | .055 | .058 | .059 | .059 |

For the second line: from MLB's clubs, one run a game is worth .099 of winning percentage, section 7 gave 0.92 real runs for one on paper, and the luck of 162 games adds .039.

**A full season on `e8a8117c`** (league seed 2026, before the change of section 9) gave .049: the best club won 97 games (.599), the worst 67 (.414). Runs scored less runs allowed spread by 0.48 a game. One season shows the spread only to about ±.007, so .049 agrees with .054. The two seasons before gave .054 each. All of it is below the goal.

## 9. Some clubs teach better than others

Four causes that could set clubs apart, each tried on the start of a league (8 to 24 leagues each):

| | Spread of strength, runs a game |
| --- | ---: |
| As in section 8 | 0.40 |
| 6, 20 or 30 winters of history in place of 12 | 0.41, 0.39, 0.42 |
| Twenty weeks of trades before Season 1 | 0.39 |
| Good and bad scouts: their mistakes 50% smaller or larger | 0.41 |
| **Good and bad teachers: young players climb up to 20% more or less** | **0.46** |

Only the last one does something. So each club now has a level from -2 to 2 for how well it develops its young players, with the same number of clubs at each level ([league-spec](../league-spec.md) §5.2 item 1.6). At a club of level 2 a player's yearly climb is 15% larger, at level -2 it is 15% smaller. Decline is the same everywhere.

- **The size, 15%, is fitted to the goal of section 8 [E].** We found no published measurement of how much MLB clubs differ in this.
- The levels are drawn from the league's seed and never change. The winters before Season 1 use them too.
- The owner's club is always average. So he gets no gift and no handicap.
- The levels are not hidden: **Front office**, **General managers** shows them.
- Only new leagues have them. In a saved league from before 2026-12-28 all clubs stay average.
- To turn it off for new leagues, set `develop::CLUB_SPREAD` to 0. A saved league keeps its own number (`dev_club_spread` in `league_config`).

| With made-up results, 12 leagues | Season 1 | 2 | 3 | 4 | 5 | 6 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Spread of strength on paper, runs a game | 0.46 | 0.48 | 0.50 | 0.53 | 0.55 | 0.54 |
| Spread of winning percentage that it promises | .057 | .059 | .060 | .062 | .064 | .063 |

A first size of 23% was too much: it promised .062 in Season 1, but .070 and more from Season 3 on.

**Not done:** no full season was played with the levels. The promise rests on section 7, where 1,500 real games agreed with the paper.

## 10. How to repeat

The test `bootstrap::tests::the_winters_set_the_clubs_apart` compares six leagues with and without the winters.

```
cd sim
cargo run --release -p bb_cli --bin sim-cli -- league new --seed 2026 --file season.bbl
cargo run --release -p bb_cli --bin sim-cli -- league advance --seasons 1 --file season.bbl
cargo run --release -p bb_league --example paper_strength -- 2026 3500 games.csv
python3 ../analysis/league/paper_strength.py games.csv
python3 ../analysis/league/payroll_spread.py Teams.csv Salaries.csv
```
