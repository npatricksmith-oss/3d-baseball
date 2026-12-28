# Statistics Engine Specification

**Last updated:** 2026-12-24
**Status:** Core built 2026-12-15 on branch `claude/stats-engine` (not merged). Fixes from two reviews (Antigravity Neon, Codex Astra) made the same day: section 10.1. Build state: section 11.
**Parent:** [PLAN.md](../PLAN.md) §4.3, §9, §11 (D9) · **Siblings:** [league-spec.md](league-spec.md), [rules-spec.md](rules-spec.md) §10 and §11, [data-formats.md](data-formats.md) §4

This is the single source for baseball statistics in the game: what is counted, how the rate and advanced numbers are made, where they are kept, how the screens ask for them, and how they feed the clubs' decisions. Readers are the AI agents who build it and Nathan, who decides. Tags follow the repo: **[S]** sourced (a published definition or method), **[E]** estimate (a named, configurable number), **[C]** choice the owner may revisit.

Nathan's ask (2026-12-14): "a baseball statistic engine. Current game, current season, historical, an in game viewer, in season viewer, overall league viewer etc. everything you need to have baseball statistics. Stats will influence free agency market, what teams are willing to pay players, and managers decisions."

---

## 1. Scope and rules

### 1.1 What was there, and what this adds

| Was there | Where | This engine |
| :--- | :--- | :--- |
| The official scorer: hit, out, fielder's choice, sacrifice fly, RBI for each plate appearance, from the event log | `bb_stats::scorer`, `bb_stats::box_score` | Uses its rulings as they are. Changes nothing in it |
| Season lines (13 batting, 12 pitching, 3 fielding numbers), sums of box scores | `bb_league::season` (`BatStat`, `PitchStat`, `FieldStat`) | Stays; the awards and playing time read it. The engine's totals are tested equal to it |
| A season score (runs above replacement), awards, career lines, record book, Hall of Fame | `bb_league::honors` | Stays; the score is this engine's wins above replacement since 2026-12-24 (section 8.4) |
| Leaders in six statistics in `league status` | `bb_cli::league_lab` | Stays; the new viewers are `sim-cli stats` |

The engine adds: full lines for every batter, pitcher and fielder; splits; three levels; rate and advanced statistics with constants made from the league itself; wins above replacement; a cache in the save; a query for each screen; and a first use in the clubs' valuations.

### 1.2 Four rules

1. **Every statistic is a pure function of the event logs** (D9, PLAN §4.3). Nothing counts during a game. A league with the engine plays the same games as a league without it.
2. **Counters are whole numbers and only add.** A season is the sum of its games in any order, so thread timing and merge order cannot change a number (PLAN §4.2). Rates and advanced numbers are computed when asked for and never stored.
3. **The league never invents a result** (league-spec §1.3). A game not played has no statistics; a prospect has none.
4. **Statistics are public; grades are not.** Every club sees every box score. What a club does with the numbers depends on how well its scouts know the player (section 8).

### 1.3 What the engine changes in a league, and what it does not

- **Games do not change.** The engine only reads event logs. The same seed gives the same pitches, the same logs, the same game digests and the same season results as before the engine. Both reviews checked this.
- **Offseason choices do change, by design.** Nathan asked for statistics to influence free agency, pay and decisions (2026-12-14). From the first offseason on, re-signings, free-agent offers, asking prices and cut-downs read the season's statistics (section 8.2). So the same seed gives different rosters after the first winter than it did before the engine, and from then on different seasons. There is no switch to turn this off. With the fog off statistics add nothing (section 8.2) and the offseason is the same as before.

### 1.4 Where the code is

| Part | Module |
| :--- | :--- |
| Stat lines (the counters), storage of a line | `bb_stats::line` |
| One game's lines and its share of the run environment, from a log | `bb_stats::game` |
| Rates, advanced statistics, league constants, wins above replacement | `bb_stats::rates` |
| What each pitch did: speed, spin, movement | `bb_stats::tracking` |
| Hitting, on-base and scoreless streaks | `bb_stats::streak` |
| Game logs, streaks and pitches of a season, read from its logs when asked for | `bb_league::gamelog` |
| A league's books by season, level, club and split; the queries; the evidence for valuations | `bb_league::statbook` |
| The cache tables in the save | `bb_league::statstore` |
| The viewers | `bb_cli::stats_lab` (`sim-cli stats`); the League Hub (`threejs/league-stats.js`, answered by `three_league browse`) |

---

## 2. What is counted

A line is a list of counters. **A new counter goes at the end** and a reader gives a missing counter 0, so an older stored line still reads (the rule of data-formats §8).

### 2.1 Batting (`BatLine`) [S: OBR 9.02(a)]

| Group | Counters |
| :--- | :--- |
| Playing time | games, games started, plate appearances, at-bats |
| Results | runs, hits, doubles, triples, home runs, runs batted in, walks, intentional walks, strikeouts, hit by pitch, sacrifice flies, sacrifice hits, grounded into a double play, reached on a fielder's choice |
| Baserunning | stolen bases, caught stealing, picked off; chances for an extra base on a hit, extra bases taken, outs on the bases |
| Plate discipline | pitches seen, swings, swings that missed, pitches in the zone, swings in the zone, swings out of the zone (chases), called strikes |
| Batted balls | balls put in play; ground balls, line drives, fly balls, pop-ups; hard-hit balls; the sum of exit speeds |

- Hits, fielder's choices, sacrifice flies and RBI are the scorer's rulings (rules-spec §10). The identity `PA = AB + BB + HBP + SF + SH` holds for every line (rules-spec §11, I2).
- A ball put in play is a fair ball or a foul that was caught. Types by launch angle [S: MLB Statcast glossary]: ground ball under 10°, line drive 10° to 25°, fly ball 25° to 50°, pop-up over 50°. Hard-hit: exit speed 95 mph or more [S: Statcast].
- Grounded into a double play: **the official scorer's ruling**, the same one that takes the batter's RBI away [S: OBR 9.04(b)(1)]: at least two outs on a ball that was not caught in flight, at least one a force, and every out either a force or a tag on a previously forced runner going one base or returning to the starting base (a reverse-force double play). A tag on an extra-base attempt leaves the RBI intact. A charged muff at first that costs the second out takes away the RBI without adding a double play (9.04(b)(2)). The engine reads `PlayRuling.ground_double_play`; it has no test of its own.
- A tag on a runner trying to steal counts as caught stealing. A tag on a throw behind a returning runner counts as a pickoff.
- **Extra bases** *(built 2026-12-26, #874)*, as Baseball-Reference counts them [S: [Baserunning/Misc](https://www.baseball-reference.com/leagues/majors/2024-baserunning-batting.shtml)]. A chance: a runner on first or second when a single is hit, or on first when a double is hit. Taken: he gets further than the hit carries him (to third, home, and home). When the winning run scores, the men behind it have no chance.
- **Outs on the bases** [S: the same table]: a runner put out on a ball in play, by neither a force nor the out that the batter makes himself. He was thrown out on a hit or after a caught fly, doubled off, or tagged on a ground ball that did not force him. The batter counts when he is out after he was safe at first, by a hit, an error or a fielder's choice. A tag that finishes a ground-ball double play does not count, and steals and pickoffs have their own counters. We counted Retrosheet's 2024 plays by this rule: 1,280 outs, and 58 more on balls in the dirt, which the game does not have. Baseball-Reference shows 1,302.

#### When the batter reaches on a fielder's choice

With a runner on first, the shortstop fields a grounder and throws to second. The runner is forced out. If the batter beats the relay, his line gets one at-bat, one FC and no hit. If the relay gets him, it is a double play. If the force ends the inning before he arrives, the caption calls the force and the scorer records no reach.

The batter also gets a choice when an infielder retires a preceding runner going one base or returning. If the first attempt on another runner fails, even when someone is tagged out later, the scorer asks whether an ordinary play at first would have retired the batter. A close call favors the hitter. Taking second on the throw after a single still counts as a single. A recorded error that let the batter reach, an award for a wild throw and an unresolved play each stay separate from FC. See the [2026 Official Baseball Rules](scoring-rules-obr-2026.md) for the definition and Rules 9.05, 9.06 and 9.12, and [rules-spec §10](rules-spec.md) for the game's 0.15-second margin.

The rules also use “fielder's choice” to account for extra bases on a throw and advances while the defense plays on someone else or ignores the runner. Those advances do not add a choice to the batter's line. Under the Rule 9.06 comment, a runner from first put out at third limits the batter to a single. A runner out at home limits him to a double. The same limits apply when an error saves the runner from the out.

The live rules write `PaResult::BattedBall` as `Unknown` for the scorer to decide. Since version 4, the scorer also checks recorded choices and hits. If an older log lacks touch times, a safe advance from home supports a recorded choice even when everyone was safe. If the log shows the third out came before the batter reached first, he gets neither a hit nor a choice. A stored double becomes a single if the batter took second on the throw or on an error.

In scorer version 5, when another runner makes the third out before the batter reaches first, the box score counts the batter once as left on base (OBR 9.02(g)). The team and half-inning totals agree whether the saved play says `Unknown`, `Single` or `FieldersChoice`. With four at-bats, no runs and three outs, that leaves one runner on base (OBR 9.03(c)). A batter still on his way to first when the winning run scores also counts once. Both rules apply even when the log omits `ScorerEvidence` or lists no runners, including in schema 0.2.

Scorer version 7 counts only outs made before the error when deciding whether an error cost the defense the third out. With one out and the bases loaded, a force at third makes two outs. If the second baseman then drops the throw that would have completed the force at second, the run counts but the batter gets no RBI. The defense gets credit for only one out on the play. Conversely, with one out and a runner scoring from third, a throwing error at first would have cost the defense only the second out. If the batter is then tagged trying for second, the RBI stands (OBR 9.04(a)(3)).

Scorer version 8 checks whether the defense had already made a force out when the first baseman dropped a relay that would have completed a double play (OBR 9.04(b)(2)). The batter gets no RBI even if he is later tagged trying for second. A force made only after the drop does not take away the RBI.

Scorer version 9 checks the time of each out or the last matching throw or carry. Advances can be logged together after the play and an out may appear before an earlier error. With only a reached-on-error result, the scorer counts an out on someone else toward the reconstructed third out only if there is evidence it came first.

When the batter reaches first after a force and gets tagged trying for second, the caption calls both outs and the safe arrival. Both box scores, batting lines, the game lab and captions use that ruling. The old estimate remains for comparisons in `scorer_audit`.

### 2.2 Pitching (`PitLine`) [S: OBR 9.02(c)]

| Group | Counters |
| :--- | :--- |
| Games | games, starts, complete games, shutouts, wins, losses, saves, holds, games finished, quality starts |
| Work | outs (innings is outs / 3), batters faced, at-bats against |
| Results against | hits, doubles, triples, home runs, runs, earned runs, walks, intentional walks, strikeouts, hit batters, sacrifice flies and hits, double plays, stolen bases, caught stealing and pickoffs |
| Pitches | pitches, strikes, swings, misses, in the zone, swings in the zone, chases, called strikes |
| Batted balls | as for batters |
| Fastball | four-seam fastballs and sinkers thrown, and the sum of their release speeds |

- **Pitchers keep responsibility in order** [S: OBR 9.16(g)]. On a choice, the remaining runners move up past all the retired runners and the batter takes the last place. Suppose the starter walks one batter and a reliever walks two more. After forces at home and third, the starter is responsible for the runner now on second and the reliever for the batter on first. A runner thrown out taking an extra base on a hit does not transfer that responsibility. A run charged to a pitcher who has left the game (an inherited runner) goes in his total, home or away and month only, never in a split by batter's side or situation: those belong to the next pitcher's plate appearance. A relief pitcher's identity comes from the log's `Substitution` events (built with M6, 2026-12-15).
- **Earned runs** leave out the runs that would not have scored without errors (OBR 9.16, rules-spec §10.6). Games from before 2026-12-25 name no errors on balls in play, so there earned runs are nearly all the runs.
  - The scorer now rules throwing errors on pickoffs and steal attempts. Runs awarded directly on these errors are unearned in both totals and splits. Full inning reconstruction remains open (rules-spec §10.6).
- **Win and loss** [S: OBR 9.17]: the pitchers of record when the lead was taken for good. The five-inning rule for a starter, saves and holds follow the scorer's one shared rule (`bb_stats::awards`), built with M6 on 2026-12-15. Quality start: 6 innings or more and 3 earned runs or fewer.

### 2.3 Fielding (`FldLine`, one for each position played)

| Counters |
| :--- |
| games, starts, outs in the field (innings), balls in play while in the field, plays made, catches in flight; putouts, assists and errors, stolen bases against and runners caught for a catcher, balls in play and plays made in each of 20 batted-ball buckets |

- **Putouts, assists and errors** *(every play since 2026-12-25)*: the log names who made each out and who helped, and the scorer rules errors from its misplays (rules-spec §10.2–10.3). Games from before that have them on steals and pickoffs alone. A season of such games shows no figure for these columns: `Constants::credited` is true only when at least 999 of each 1,000 outs of the season have a putout (`rates::CREDITED_SHARE`). Not every out: the games of 27 and 28 December 2026 named nobody for a bunt that went foul for the third strike, a few outs a season, and those seasons keep their figures.
- **A play** is a ball in play, home runs over the fence left out, that the fielder was the first to handle and on which a runner was put out. The side in the field is the side of the pitcher who threw the pitch, so a play that ends a half-inning is counted for the right side, and a line is by the position actually played (the two fielding faults of GitHub issue 23, items 2 and 8, do not exist here).
- **Buckets** for range: 4 types by launch angle times 5 bands of spray angle across fair territory. A caught foul counts in the band next to its line.

### 2.4 What the game does not produce yet

Wild pitches, passed balls, balks and sacrifice bunts remain open.

---

## 3. Rates and advanced statistics

Computed from a line and the league's constants (section 4). `PF` is the player's park factor from section 4.1.

### 3.1 Batting

| Statistic | Formula | Source |
| :--- | :--- | :--- |
| AVG | H / AB | [S: OBR 9.21] |
| OBP | (H + BB + HBP) / (AB + BB + HBP + SF) | [S: OBR 9.21] |
| SLG | total bases / AB | [S: OBR 9.21] |
| OPS | OBP + SLG | |
| ISO | SLG - AVG | |
| BABIP | (H - HR) / (AB - K - HR + SF) | [S: FanGraphs library] |
| K%, BB% | K / PA, BB / PA | |
| OPS+ | 100 x ((OBP / lgOBP + SLG / lgSLG) / PF - 1) | [S: Baseball-Reference: 100 x (OBP / *lgOBP + SLG / *lgSLG - 1) with the league's OBP and SLG adjusted to the park]; one park factor for both is [E] |
| wOBA | (wBB x (BB - IBB) + wHBP x HBP + w1B x 1B + w2B x 2B + w3B x 3B + wHR x HR) / (AB + BB - IBB + SF + HBP) | [S: Tango, "The Book"; FanGraphs library] |
| wRAA | (wOBA - lgwOBA) / wOBA scale x PA | [S: FanGraphs] |
| wRC | wRAA + lgR/PA x PA | [S: FanGraphs] |
| wRC+ | 100 x (wRAA / PA + lgR/PA + (lgR/PA - PF x lgR/PA)) / (lgR/PA) | [S: FanGraphs] |
| Extra-base runs | (taken x runXB + outs on the bases x runOOB) - league rate x chances. The league rate makes the league's sum zero | [D], in the form of wSB |
| Extra bases taken, % | taken / chances | [S: Baseball-Reference, XBT%] |
| Stolen-base runs | SB x runSB + CS x runCS - league rate x (1B + BB - IBB + HBP) | [S: FanGraphs, wSB] |
| Exit speed, hard-hit %, chase %, whiff % | from the batted-ball and pitch counters | [S: Statcast definitions] |

### 3.2 Pitching

| Statistic | Formula | Source |
| :--- | :--- | :--- |
| ERA, RA9 | 9 x ER / IP, 9 x R / IP | [S: OBR 9.21] |
| WHIP | (BB + H) / IP | |
| K/9, BB/9, HR/9 | 9 x each / IP | |
| FIP | (13 HR + 3 (BB - IBB + HBP) - 2 K) / IP + FIP constant | [S: Tango (intentional walks left out); FanGraphs library] |
| ERA+ | 100 x lgERA x PF / ERA | [S: Baseball-Reference] |
| Average against, BABIP against | as for batters, from the results against | |
| Fastball speed | mean release speed of four-seam fastballs and sinkers | |

**The edges.**

- *Innings and no earned run:* ERA is 0.00 and ERA+ is infinite (printed `inf`); he ranks first in ERA+, not last.
- *No innings (he got nobody out):* a rate per inning is infinite if he gave anything up (ERA `inf` with runs in, as Baseball-Reference shows it) and ranks last where low is best. If he gave up nothing the rate counts, he has no such rate and is left out of that table. His wins above replacement are still a finite number (the runs he gave up).
- Innings are printed in thirds everywhere, as a box score does: 22 outs is `7.1`.

### 3.3 Fielding

**Range runs** (a DRS-style number, from who handled each ball first): for each bucket, the plays a fielder made less the plays the league's average fielder at his position made on the same number of balls in that bucket, times the runs a play is worth (section 4). A whole position sums to zero in a season. Measured before this engine (league-spec §12.1 B8): plays above average repeat from season to season with a correlation of 0.41, so one season of range runs is part luck.

A club's **defensive efficiency** is the share of balls in play, home runs aside, that its fielders turned into outs.

### 3.4 Wins above replacement

**A position player** [S: the FanGraphs frame]:

`WAR = (batting + baserunning + fielding + positional + league + replacement runs) / runs per win`

| Part | Value |
| :--- | :--- |
| Batting | wRAA + (lgR/PA - PF x lgR/PA) x PA [S: [FanGraphs](https://library.fangraphs.com/war/war-position-players/)] |
| Baserunning | stolen-base runs + extra-base runs |
| Fielding | range runs at each position he played |
| Positional | runs for 1,458 innings at a position [S: FanGraphs library, "Positional Adjustment"]: C +12.5, 1B -12.5, 2B +2.5, 3B +2.5, SS +7.5, LF -7.5, CF +2.5, RF -7.5, DH -17.5; in proportion to his innings there. A game he batted in without fielding is a game at designated hitter |
| League | the same runs for each plate appearance for everybody, so that the league's hitters sum to zero before the replacement part [S: FanGraphs] |
| Replacement | replacement runs per plate appearance (section 4) x PA |

**A pitcher** [S: the Baseball-Reference frame, without its defense term]: `WAR = ((PF x league runs per out + replacement runs per out) x outs - runs allowed) / runs per win`. The same from FIP in place of runs is also given (`fwar`) [S: the FanGraphs frame].

In a season the hitters' wins sum to their replacement level and so do the pitchers' (tested).

### 3.5 Pitch movement

**Movement** is what the spin did to the ball: where the pitch passed the front of the plate, less where the same release with no spin would have passed [S: [MLB, "Induced Vertical Break"](https://www.mlb.com/glossary/statcast/induced-vertical-break)]. `rise` is up. `run` is toward the pitcher's throwing-arm side.

The log holds the release and not the movement, so both flights are flown again from the release, through the air of the park in the log. The gust of one pitch is not in the log. On one league game (252 pitches, 2026-12-24) the pitch flown again crossed the plate 2 mm from the logged crossing on average, and 8 mm at most. A pitch type is the one the pitcher threw, not a guess from its flight.

### 3.6 Streaks

A streak belongs to one season at one level.

| Streak | Goes on | Ends | Left as it was |
| :--- | :--- | :--- | :--- |
| Hitting [S: OBR 9.23(b)] | a hit | an at-bat or a sacrifice fly with no hit | every plate appearance was a walk, a hit batter or a sacrifice bunt |
| On base | a hit, a walk or a hit batter | none of them | no plate appearance |
| Scoreless [C] | an appearance with no run charged to the pitcher | a run, earned or not | |

The scoreless streak counts appearances, not innings.

---

## 4. League constants, from the league itself

For each season and level the constants are computed from that league's totals and its **run environment**, which is counted from the logs:

- for each of the 24 base-out states: the plate appearances that began in it and the runs that scored from then to the end of the half-inning;
- for each event (out at the plate, walk, hit batter, single, double, triple, home run, stolen base, caught stealing, extra base taken, out on the bases): how many, the runs that scored on them, and the base-out state before and after.

A half-inning that ended on a walk-off is left out **whole, from both tables** (it was cut short): the events are counted when their half ends, so the run expectancy and the run values are made from the same plate appearances (tested: events equal visits in every game). A steal on the pitch that ends a plate appearance is counted with that plate appearance [C]. A double steal is two stolen bases on one change of state, so each is worth half of it.

| Constant | How it is made | Source |
| :--- | :--- | :--- |
| Run expectancy of a state | runs after it / visits | [S: Tango, RE24] |
| Run value of an event | (runs on the event + run expectancy after - run expectancy before) / events | [S: Tango, linear weights] |
| wOBA weights | run value of the event less the run value of an out, times the scale | [S: FanGraphs] |
| wOBA scale | league OBP / unscaled league wOBA, so that league wOBA equals league OBP | [S: FanGraphs] |
| FIP constant | league ERA - (13 HR + 3 (BB - IBB + HBP) - 2 K) / IP | [S: FanGraphs] |
| Runs per win | 9 x (league runs / league innings) x 1.5 + 3 | [S: Tango's rule, as FanGraphs uses it] |
| Run value of an extra base, and of an out on the bases | the state he made, against the state if he had stopped at the last base that was his without a risk. No value when another man held that base, or for an extra base on a play that ended the inning | [D] |
| Runs a fielding play is worth | the mean run value of a hit that stays in the park less the run value of an out | [D] |
| Replacement level | 1,000 wins above replacement for 2,430 games, 57% to position players; a game has 76 plate appearances and 54 outs. So 0.00309 wins a plate appearance and 0.00328 wins an out, times runs per win | [S: FanGraphs library, "Replacement Level"]; 76 is [E] |

**Small leagues.** A test league has few triples and few visits to some states. Each state's run expectancy counts the league's visits against 50 visits [E] of the MLB table for 2010 to 2015 [S: Tango], scaled to the league's own scoring; each event's run value counts the league's events against 100 events [E] of the MLB value [S: "The Book"], scaled the same way. A full season outweighs both. A league that has played but not scored a run yet has no level of its own, so the MLB table is used unscaled (not scaled to zero).

---

### 4.1 Park factors *(built 2026-12-26, #874)*

Each [club's park](park-visuals.md#30-parks) changes the scoring. A park factor is the size of that change, measured from the league's own games: the runs of both sides in a club's home games against its road games. The same hitters and pitchers are in both, so the difference is the park and luck. The method is [FanGraphs'](https://library.fangraphs.com/park-factors-5-year-regressed) [S]:

| Step | Formula |
| :--- | :--- |
| As played | H x T / ((T - 1) x R + H). H and R: scoring at home and on the road. T: the clubs |
| Best estimate | pulled toward 1 by n / (n + 2/3) for n seasons of 162 games, up to five. This is .60, .75, .82, .86 and .88 [E]. FanGraphs uses .6, .7, .8, .9 and .9 |
| `PF` of a club's men | half of it, because half of their games are at home: (estimate + 1) / 2 |

- Scoring is counted for each **out**, not for each game: the home side does not bat in the ninth when it leads [D].
- `PF` is set so that the league's mean, by innings, is exactly 1. The league's sums stay as they were (tested).
- A player with two clubs has their factors by his plate appearances or batters faced for each. In his home split he has the whole park, and in his road split none.
- The playoffs use the regular season's factors. The farm league has its own: its games are in the same parks, but it has its own runs.
- A factor for home runs is made the same way. It is shown for each club and used in no formula.
- The scoring at home and on the road is counted with the season (`Book.grounds`). An old save gets it from its logs.
- **What reads it:** OPS+, wRC+, ERA+, WAR, the awards, and the results that a club holds against its scouts (section 8.2). A batting order and a manager's game decisions do not.

---

## 5. Levels and splits

| Level | Games |
| :--- | :--- |
| Live game | `bb_game::Game::log_through` and `bb_stats::game::game_book` show outs, bases and every line through the requested pitch. Once the game ends, requesting the final pitch count also shows any later throws to a base. A game-ending pickoff appears in the box score without adding a pitch. |
| Game | a finished game's box score with every player's line |
| Season | three levels kept apart: regular season, playoffs, farm league. Each player has a line with each club he played for |
| Career | his seasons, by level. Everything measured against a league is made **season by season, each against its own league**: wins above replacement add up; wRC+ is the sum of his park-free runs created over the sum of the league's runs for his plate appearances; OPS+ is against the league OBP and SLG of his seasons weighed by his plate appearances [S: Baseball-Reference]; FIP uses his seasons' constants weighed by his outs; ERA+ is against his seasons' league ERA weighed by his outs. A career line is shown for a player with more than one season |
| League | totals, rates and constants for a season and level; every club's totals |

**Splits** of a batter's and a pitcher's line:

| Split | Counted |
| :--- | :--- |
| Home, away | by game |
| Month | by game: April to October, league day 1 taken as April 1 [C, a label only] |
| Against left-handers, against right-handers | by plate appearance: the pitcher's arm for a batter; the batter's side for a pitcher (a switch hitter bats from the other side) |
| Bases empty, men on, scoring position, scoring position with two out, bases loaded | by the state when the plate appearance began |
| Late and close | seventh inning or later with the batting side tied, ahead by one, or the tying run at least on deck [S: MLB glossary] |

Games, runs scored, steals and decisions do not belong to one plate appearance: they are in the total, the home and away splits and the month only. Fielding lines have no splits.

A pitcher's splits have their **outs** (an out counts in the splits of the plate appearance it was made in, an out on the bases too) and the **runs** that scored in those plate appearances off him, so a split has its innings, ERA and WHIP. Bases empty plus men on is the total, and so are the two sides of the plate (tested).

A player with more than one club in a season has a row for each club and one for the season, marked `2TM`, `3TM` and so on.

---

## 6. Storage and update

### 6.1 In memory

`League.book` holds the season in progress (totals and splits, three levels) and every finished season (totals only). A game's lines are added when the game is put in the books (`League::merge`), the same call that fills the league's existing season lines, so the two can never see different games. The history is shared between copies of a league, because every league day is played on a copy.

### 6.2 In the save

Statistics and current-season per-game derived facts follow from the logs, so by league-spec §9.2 they are **caches**. Five tables:

| Table | Row | Content |
| :--- | :--- | :--- |
| `cache_stat_line` | season, level, player, club | his batting and pitching totals and splits and his fielding lines: a version byte, then sections (a tag, a split or a position, the counters as variable-length whole numbers) |
| `cache_stat_env` | season, level | games counted, the run environment, each club's games, and each club's scoring at home and on the road |
| `cache_stat_sum` | season, level | a checksum (BLAKE3) of the scorer version and that season's rows in the two tables above |
| `cache_game_derived` | season, game | current season only (cleared on offseason): weather, pitcher arm-load outings and award fielding lines |
| `cache_season_sum` | season | current season only: game count and a checksum (BLAKE3) over the season's day-0 player digest, every `game_result.digest` and every `cache_game_derived` row |

The writer omits trailing pickoff, baserunning and fielding counters when all the
added counters in that section are zero. Missing counters read as zero. This keeps
older rows byte-for-byte identical when verifying a save against its logs.

1. **Written with each league day**, in the day's transaction: the rows of the players who played that day, the day's derived game rows and the checksums (league-spec §9.5).
2. **Opening a save trusts no cached number it has not checked.** This runs before anything can read the statistics, so a stale or damaged cache cannot reach a valuation or a screen:
   - *The season in progress* checks every `game_result` row and confirms every `game_log` row exists via its primary-key index. On layout 2 saves, when `cache_stat_*` (for all three levels, with splits) and `cache_game_derived` / `cache_season_sum` all exist, match their game counts and BLAKE3 checksums (including the current scorer version, day-0 player digest and every `game_result.digest`), and decode cleanly, the season loads directly from the caches without decompressing `game_log`. Otherwise, it is **made again from its logs in parallel**, and a normal open writes the rebuilt caches (a spectator leaves the file untouched).
   - *A finished season* is used from the cache only if it counts the games the save has, its rows are exactly the rows its checksum was made from, and they read. A change of scorer version invalidates the old checksum. When that happens, or if rows or checksums are missing or damaged, the season is **made again from its logs in parallel**. A normal open writes the rebuilt cache. A spectator sees the new totals without changing the file.
   - Rows that belong to nothing (a season the league has not played, a level that does not exist, or derived rows of finished seasons) are removed.
3. **Checked by `league verify`** (league-spec §9.8 item 4): every season's statistics — and, when present, the current season's derived game cache — are made again from the stored logs and compared with the stored rows, row for row. Each row that differs is named (changed, missing or not in the logs; the first five). Rows for a season with no games or for a level that does not exist are faults too, and so is a wrong checksum. Saves written before `cache_game_derived` existed have neither derived table and continue to pass verification.
4. **Outside every digest and seal.** The tables are not in the full-state digest or the day chain, so they cannot change the league's identity, and they can be deleted: the next open makes them again from the logs.

**What the checksum does and does not do.** It is kept in the file beside the rows, as every seal of the save is. It finds damage, deleted or swapped rows and edited numbers without reading a season's logs again (reading them takes about as long as playing back that season). Someone who edits a row and also works out the new checksum is not found on open; `league verify` finds that, because it reads the logs. The logs themselves are under the save's seal.

### 6.3 Save version: what changed

**Compatibility.** The three cache tables can be rebuilt from the logs and are outside the save digest. Layout 2 adds the second batting order (league-spec §9.9). Scorer version 2 changes inherited-runner charges. On migration, the record book and player pages both use the pitching totals rebuilt from each finished big-league regular season's logs, across all clubs. A run reassigned between pitchers moves the loss when it decided the game and adjusts each pitcher's season score by one run. Historical awards stay as issued. The sealed career lines contribute to the save digest.

`league verify` reads the original file without upgrading it or repairing the cache. For layout 1 it replays the logs with the original scoring rules and checks the player lines, run environment and original checksum together. A double that now counts as a single can change all three. A mismatch against the original rules is a fault. A clean layout 1 save gets a “needs migration” message even when the new scorer gives identical totals.

Layout 2 saves written by scorer version 2 used a different checksum. When that checksum matches the stored rows, verification replays the original batting rules with version 2 pitcher charges and checks every row and the run environment against the logs. An intact cache passes verification. A spectator sees current statistics in memory, and the next writable open refreshes the cache without changing the save layout.

Scorer version 10 gives the current chase rule its own cache version. A swing with no recorded plate crossing counts as a chase for the batter and pitcher. Earlier books required a recorded crossing outside the zone. Verification uses the earlier rule for the original layout 1 and 2 books and scorer 7 and 8 caches. Scorer 9 wrote saves under both rules, so each season and level must match one complete set of totals, splits, run environment and checksum. Opening an older save rebuilds its statistics under the current rule.

Scorer version 12 counts extra bases, outs on the bases and the scoring by park (#874). Verification makes a scorer 11 cache again without them.

**If logs are ever dropped** (league-spec §13 item 2, option B), these rows become the only record of those seasons. They must then be sealed like `career_line`.

### 6.4 Size [measured]

An 8-club league, one season of 24 games and 12 days of the next (296 games with farm and playoffs): `cache_stat_line` holds 511 rows and 287 kB (563 bytes a row, the largest 750); `cache_stat_env` 5 rows and 2.7 kB. The file is 18.9 MB, almost all of it logs. A full season of 30 clubs is about 1,000 rows today (nine batters and five starters a club at two levels, and the playoffs), so about 1 MB [E]; with 26-man games about twice that.

---

## 7. Viewers and queries

Text and CLI first (league-spec L18). Each viewer prints what one query returns. The [Unreal league screens](media/league-screens/README.md#what-the-stats-screens-show) use versioned JSON through `bb_ffi`. Stats shows advanced batting, pitching and club totals from the snapshot. The Seasons and Splits tabs share a `bb_league_player` request for the player’s season lines, career totals by level and current regular-season splits.

| Screen | Query (`bb_league::statbook`, `statstore`) | Command |
| :--- | :--- | :--- |
| In-game: score, state, every line so far | `bb_stats::game::game_book(log so far)` | `sim-cli stats box --seed N --plays K` |
| Box score of a game | `Save::game_log`, then `game_book` and `box_score` | `sim-cli stats box --file F --game ID [--season S]` |
| List of games, for their ids | `Save::game_rows` | `sim-cli stats games --file F [--team T]` |
| Season leaders | `League::stat_leaders(season, level, key, top, everyone)` | `sim-cli stats leaders --file F [--stat hr,avg,era] [--level big\|post\|farm] [--season S] [--all]` |
| Club statistics | `League::stat_teams(season, level)` | `sim-cli stats team --file F` |
| League overview: totals, rates, constants, recent MLB beside them | `League::stat_overview(season, level)` | `sim-cli stats league --file F` |
| Player career page: each season and level, career totals, splits | `League::stat_player(id)`; a finished season's splits from `Save::stat_book` | `sim-cli stats player --file F --name TEXT \| --id N [--season S]` |
| How results move valuations (section 8.2) | `League::stat_evidence`, `stat_model` | `sim-cli stats value --file F` |
| A manager's platoon card (section 8.3) | `League::stat_platoon(id)` | shown on the player page |

- `sim-cli stats leaders --stat list` prints every statistic's key (63 today).
- A rate leader needs a qualifying season [S: OBR 9.22]: 3.1 plate appearances or one inning pitched for each game of his club.
- A retired player keeps his page. His age comes from his alumnus birth year (`class_season - draft_age`), loaded from the existing `player` table without changing any sealed format; if an alumnus record lacks a birth year, the age column shows `-`.

### 7.1 The League Hub's Stats screen

The launcher keeps one `three_league browse` process open on the save, so only the first question waits for the league to load. It closes the process before every write and starts a new one when the save has changed. The answers are JSON lines: `stats` (every table of a season and level), `logs` (streaks and pitches, from every game's log) and `player` (seasons, career, and one season's splits, games, streaks and pitches).

- **Tables:** batting, advanced batting, pitching, advanced pitching, fielding, clubs, pitch movement, streaks, measurements, the league beside recent MLB, and the leaders. Each sorts by any column, filters by season, level, club and position, and exports to CSV as sorted.
- **Measurements** are the ones league-spec §8 shows exactly: sprint speed, arm strength, bat speed, fastball speed, extension, height and weight. They are the player's own, not an average of his plays. No hidden skill leaves the simulator (tested).
- **Fielding** has putouts, assists, errors and fielding percentage. A season with games from before the log had them shows a dash, and the screen says why (section 2.3).

---

## 8. How statistics feed decisions

### 8.1 Principles

1. A club's general manager reads players only through his scouts (league-spec §7.2, §8). Statistics are public, so reading them breaks no rule; the source-scan test of `gm` and `trade` still passes.
2. **Results are evidence, weighed against what the club already knows.** A club that knows a player exactly learns nothing from his batting average. A club whose scouts are unsure learns something, more with a larger sample.
3. No decision rolls dice (D1). A statistic changes what a club thinks a player is worth, never what the player does.

### 8.2 Free agency and salaries (built, a first conservative use)

At the start of each offseason the league makes the winter's Value model from the season's books (`League::close_stat_season`). Every step in which a general manager prices a player through a scouting view then uses it: the public ranking that sets asking prices (league-spec §6.7), the mode pick, the re-sign step, the five free-agent rounds and each club's cut-down.

**Step 1: what the results say.** For each player with big-league play in the last three seasons:

1. *Played:* a hitter's batting, baserunning and range runs above average, in his own parks, for each plate appearance; a pitcher's runs kept off the board for each out, half by runs allowed and half by FIP. For a catcher, the steals against him count too (2026-12-25). The season just played counts 5, the one before 4, the one before that 3 for a hitter; 3, 2, 1 for a pitcher [S: Tango's Marcel weights]. Each is taken against the average of the player's role. Turned into Value runs a season, this is what his results stand for. It comes from the box scores alone; no club's scouts are in it.
2. *Two league-wide numbers* that every club shares: the average Value of each role (on the public view, by playing time), and the runs a Value run was worth on the field in this league (a fitted slope: one for hitters, one for starters, one for relievers; held between 0.5 and 4 times the expected `1 / 650 PA` or `1 / 600 outs` [E]; a full season measured 3.0, 1.1 and 3.7).
3. *Noise* = the variance of the played number from the size of the sample alone: the variance of one plate appearance's run value in this league (0.09 runs squared in the test league, about 0.18 at MLB's run values) over the sample. For a hitter, the luck in his range runs is added (`rates::range_luck`; 2026-12-24, #329).

**Step 2: each club holds the results against its own reading.**

`promised = what this club's own reading of his grades says he should have done`
`difference = played - promised` (in Value runs a season)
`unknown = variance of this club's reading + model_sd^2`
`weight = share x unknown / (share^2 x unknown + noise)` (reduces to `unknown / (unknown + noise)` when `share` is 1)
`Value used = this club's Value from grades + weight x difference`, at most 6 runs either way [E].

`unknown` has two parts. The second, `model_sd`, is what even exact grades leave out (below). The first is the variance of the club's own reading of his Value. It comes from the fog's own rule (league-spec §8 item 4): each skill grade's center is the truth plus an even error of up to 0.9 of the half-width, so the first part is `sum over the Value weights of (weight / 10 x half-width x 0.9)^2 / 3`. A measured attribute has no error and adds nothing.

**Why the club's own reading and not the public one** (review fix, 2026-12-15). The first build took the difference once, against the public view, and every club added its weight times that. But a club's error and the public view's error are separate draws. Adding the public view's difference put the public view's error into the club's number: on average that made a club's reading worse than ignoring statistics, and when the club and the public view were wrong in opposite directions it moved the club away from both the results and the truth. Now a club that reads a player too low and sees results above its reading moves up, toward the results, and never past them. The result is the textbook blend of two independent measurements: the club's error shrinks from `unknown` to `unknown x noise / (unknown + noise)`. Tested (section 10): with results exactly as the true grades give, every club's error on every player shrinks; with results as noisy as the formula assumes, the clubs' mean squared error goes down, and under the first build's rule it went up.

The table `sim-cli stats value` shows the difference against the public view, which is the one that sets asking prices.

| Who looks | What happens |
| :--- | :--- |
| The public view (half-width 4) | sets the asking price. A full season gets a weight of about 49% for a regular hitter, 25% for a starter and 18% for a reliever (middle values) |
| Another club's scouts | their own half-width: wider for a rookie, narrower for a veteran |
| His own club | ranges 40% narrower, so the reading's part of `unknown` is about a third; the `model_sd` part is the same |
| **Fog off** | every reading is the truth, and only `model_sd` is left: about 44%, 23% and 16% |

**`model_sd`, measured (2026-12-24, #329; hitters again 2026-12-25, #317, 2026-12-26, #801, and 2026-12-27, #976).** How far a player's results truly differ from what exact grades promise: 3.0 Value runs a season for a hitter, 6.5 for a starter and 2.5 for a reliever. The hitter's number was 8.5 until the Value weights counted fielding by position, 4.5 until a fast fielder stopped gaining too much, and 4.0 until good hands and a good aim did ([the note](calibration/2026-12-25-value-weights.md)). Before, it was 0, so results only helped a club to see through its scouts' errors, and a full season got 2% to 11%. The numbers come from seasons played again with the same players and other luck. After a season, results move a regular hitter's asking price by about $1M on average (it was $1.7M). Method, errors and limits: [the results-and-pay note](calibration/2026-12-24-results-and-pay.md). Measure it again when the Value weights are measured again (section 8.4).

**What does not read statistics yet:** trade and roster decisions (they use the grades alone), the draft board (a prospect has no results), the order in which free places are filled from the pool after the cut-down (grades alone), retirement, and the choice of starters and DH. The asking-price scale itself does not move: prices are by rank, so the sum of all asks is the same (tested).

### 8.3 Manager decisions

**Batting order (built 2026-12-17).** Each hand gets a projection in runs per 650 plate appearances (the regular's season in §8.2). Start with the model's batting runs. Add half the measured 8.73-run opposite-side advantage when the batter faces the other hand and subtract half against his own hand. A switch hitter takes the opposite side against either hand. See [the measurement](metrics-ledger.md#2026-12-17-batting-orders-against-left--and-right-handed-starters).

For each hand use the batter's plate appearances against that hand at this level. Let `p = PA / (PA + 1500)`. The score is `(1 − p) × starting estimate + 650 × (regressed wOBA − league wOBA) / wOBA scale`. The regressed figure already includes the factor `p`, just like the platoon card. With no sample use the starting estimate alone. Read batting lines even for a pitcher filling in at DH. The automatic orders use the current season when a roster changes and the just-finished season when setting up next year. See [league-spec §3.4](league-spec.md#34-auto-switches-l5).

Other proposed uses of the statistics follow.

| Decision | What it reads | Formula |
| :--- | :--- | :--- |
| Pinch hitter | `League::stat_platoon`: wOBA against left- and right-handers, each pulled toward the league's by `PA / (PA + 1,500)` [S: "The Book" ch. 6 gives about 1,000 PA for a left-handed hitter and 2,200 for a right-handed one; one number here, E] | start or send up the hitter whose counted wOBA against today's pitcher is higher by more than a set margin [E] |
| Pulling a starter | his pitches in the game, his results the third time through the order, his swing-and-miss rate in his last 20 pitches against his own season rate | pull when two of three pass their limits [E]; needs fatigue (M6) |
| Bullpen roles | counted FIP and strikeout rate against each side | best reliever to the highest-leverage innings; leverage from the run expectancy table of section 4 |
| Steal sign | the runner's stolen bases and caught stealing; the catcher's caught-stealing rate; the break-even rate from the league's run values, `-runCS / (runSB - runCS)` | send when the counted success rate is above break-even |
| Intentional walk, infield in | the run expectancy table | by expected runs |

The proposal for these other decisions follows the fog rule of 8.2: the manager blends the counted statistic with his own scouts' reading by `unknown / (unknown + noise)`.

### 8.4 Awards and the Value weights (built)

1. **Awards** (`honors`) *(built 2026-12-24, #330)*: a season's score is WAR of section 3.4 times the runs a win costs, and a Gold Glove goes by the range runs of section 3.3. The most valuable player is the leader of the Stats screen in his league. Tested: the winners of a played season are the leaders of the player pages.
2. **The Value weights** (league-spec §7.1) *(measured 2026-12-25, #317)* come from a fit of this engine's run values (`wRAA`, stolen-base runs, range runs, steals against a catcher) to the players' exact grades: [the note](calibration/2026-12-25-value-weights.md).

---

## 9. Sanity check against MLB [measured 2026-12-15 and 2026-12-26]

**A full season (2026-12-26, #874).** Thirty clubs, 2,430 games, seed 2026, scorer 12. The method, the sources, the leaders and the parks are in [the full-season note](calibration/2026-12-26-full-season.md).

| | The league | MLB 2023–2025 |
| :--- | ---: | ---: |
| Runs a team a game | 4.98 | 4.39–4.62 |
| AVG / SLG | .249 / .434 | .243–.248 / .399–.414 |
| K% / BB% | 21.8 / 8.4 | 22.2–22.7 / 8.2–8.6 |
| Home runs a team a game | 1.41 | 1.12–1.21 |
| ERA / WHIP | 4.38 / 1.34 | 4.07–4.33 / 1.27–1.31 |
| Extra bases taken | 44.8% | 42.2% (2024–2025) |
| Outs on the bases a team a game | 0.18 | 0.27 (2024–2025) |
| Errors a club, 162 games | 169 | 84 |

The constants: runs per win 10.5, FIP constant 3.11, wOBA scale 1.18. The gaps have issues: errors (#908), hitters too far apart (#909), outs on the bases (#910).

**The first, small check (2026-12-15), kept as history.** The game has changed since.

`sim-cli stats league` prints the league beside recent MLB (calibration-targets B1 to B3, [R] reference values, an orientation and never a target; ERA 4.05 is 92% of 4.4 runs [E]).

An 8-club league, 24 games each, seed 3, season 1 (96 regular-season games, 7,190 plate appearances; 96 farm games):

| | Regular season | Farm league | Recent MLB |
| :--- | :--- | :--- | :--- |
| Runs a team a game | 3.46 | 3.08 | 4.4 |
| AVG | .224 | .206 | .243 |
| OBP | .285 | .295 | .312 |
| SLG | .373 | .313 | .400 |
| K% | 23.1 | 24.6 | 22.5 |
| BB% | 7.7 | 10.5 | 8.3 |
| BABIP | .261 | .261 | .291 |
| Home runs a team a game | 1.26 | 0.73 | 1.1 |
| ERA (equals runs allowed, no errors yet) | 3.40 | 3.06 | 4.05 |
| WHIP | 1.15 | 1.18 | about 1.3 |
| Balls in play made outs | .739 | .739 | about .70 |

- The league scores about a run a game less than MLB: too few hits on balls in play (BABIP .261 against .291) with a normal strikeout and walk rate. This is the known gap of the game itself (TASKS: B0 gate, runs 3.37 against the 3.5 floor), not a fault of the statistics. Every run is earned, so ERA reads low against MLB's by the same amount plus MLB's unearned runs.
- The constants follow the league: runs per win 8.1 (MLB about 9.7), FIP constant 2.51 (MLB about 3.1), wOBA scale 1.56 (MLB about 1.2; it is higher because league OBP is low against the run values).
- Leaders in 24 games: batting average .340, 9 home runs, ERA 0.80 in 45 innings, best WAR 1.6 for a hitter and 2.0 for a pitcher. Over 162 games those rates of WAR would be 10 or more, which is small-sample spread, not a scale error: the league's hitters sum to exactly their replacement level (tested).
- The run expectancy table is not yet smooth in 96 games (bases loaded with nobody out reads 1.65, second and third 1.67). A full season has 25 times the visits.

---

### 9.1 Fielder's choices (2026-12-17)

In `sim/`, run `cargo test -p bb_stats --test fielders_choice -- --nocapture`. The test uses 300 games with the default rosters, seeds 0–299. It checks the scorer against the batter and team box scores and the game lab. The bands allow for different mixes of balls in play. They guard against large regressions and are not MLB targets.

| Sample | Choices | Per team per game | Per 100 plate appearances | Share of ground balls |
| :--- | ---: | ---: | ---: | ---: |
| Old lab estimate | 431 | 0.718 | 1.90 | 425 / 8,105 (5.24%) |
| Old official scorer | 490 | 0.817 | 2.16 | 484 / 8,105 (5.97%) |
| Updated scorer and lab | 490 | 0.817 | 2.16 | 484 / 8,105 (5.97%) |
| MLB 2023, supplied comparison | — | ≈0.89 | ≈2.3 | Not supplied |

The simulation had 22,718 plate appearances. Of the 490 choices, 422 were forces, eight were tags and 60 were unsuccessful attempts. The old lab missed those 60 and counted one single as a choice (seed 40, play 20). The timeline already used the official scorer for most plays. The new captions lead with the force on those 422 plays. That leaves 68 captions using the phrase “fielder's choice” (0.11 per team per game), while the batting lines count all 490. The simulation is a little below the supplied MLB rate. The scoring change leaves the fielders' decisions alone.

The only hit values that changed were four doubles scored as singles under the Rule 9.06 comment (seed/play 91/272, 106/159, 132/151 and 248/212). In each, the runner from first was tagged out at third. The batter reached second on the play. Other examples to check are 2/39 (force at second), 1/153 (unsuccessful play at second with an ordinary out available at first), 5/263 (runner from second tagged at third) and 20/205 (bases awarded for a throw out of play).

**MLB comparison.** Rocky supplied rounded rates from Retrosheet's 2023 event files (2,430 games, 184,104 plate appearances). In that count, forces averaged 0.74 per team per game (1.95% of trips to the plate). Other choices averaged 0.145 (0.38%). The game averaged 0.703 (1.86%) and 0.113 (0.30%) respectively. The totals above combine both kinds. The simulation uses launch angles below 10° as an estimate of grounders.

**Separate comparison from commit `508ad8c1`.** That audit reports a count across all 30 [Retrosheet 2023 regular-season event files](https://github.com/chadwickbureau/retrosheet/tree/96130713c01dcd970e8aa9acf8d9e204ca199c8c/seasons/2023) using the same 2,430 games and 184,104 plate appearances. A recorded batter advance (`B-`) on a force (`/FO`, 3,594) or another choice (`FC`, 695) gives 4,289 plays, close to Rocky’s rounded estimate. Grounders here use the G and BG play codes.

| Which 2023 plays count | Per team per game | Per 100 plate appearances | Share of ground balls |
| :--- | ---: | ---: | ---: |
| All those recorded advances | 0.883 | 2.33 | 4,235 / 53,501 (7.92%) |
| Exclude errors, sacrifices, double and triple plays and batter outs | 0.805 | 2.12 | 3,859 / 53,501 (7.21%) |
| Also exclude the final play of every half-inning | 0.527 | 1.39 | 2,511 / 53,501 (4.69%) |

That audit rates its confidence high in the counts and moderate in the comparison. For instance, 1,337 of the recorded force advances ended a half-inning. The record can show a move to first without saying whether the batter got there before the third out. Removing every last play also loses real choices, including walk-offs. An error elsewhere on a play can leave a valid choice intact. These estimates show how much the counting convention matters. They cannot tell us by themselves whether the defense goes after the lead runner too often.

The information used here was obtained free of charge from and is copyrighted by Retrosheet. Interested parties may contact Retrosheet at [www.retrosheet.org](https://www.retrosheet.org).

## 10. Tests

| Test | Where | What it holds |
| :--- | :--- | :--- |
| Counting statistics equal the official scorer | `bb_stats/tests/game_book.rs` | 3 fixture logs and 60 fresh games: every batter's PA, AB, R, H, 2B, 3B, HR, RBI, BB, K, HBP, SF; team totals; pitch counts; outs; pitchers face exactly the other side's batters; the runners the reader tracks equal the scorer's evidence on every ball in play; the splits of one kind add up, a pitcher's outs and runs too; events equal visits (a walk-off half is out of both) |
| A game in progress | same file | the log after every 25 pitches reads; lines only grow; no decision before the end |
| Who made each out | same file; `bb_game/tests/scorer_evidence.rs` | a side's putouts equal its outs; an assist once for each man; the catcher has the strikeouts; the box score and the engine charge the same errors |
| Errors and earned runs by rule | `bb_stats/tests/errors.rs`, `bb_stats::earned` tests | hand-made misplays under OBR 9.12 and 9.05; hand-made innings under 9.16 |
| Extra bases and outs on the bases | `bb_stats/tests/running.rs` | hand-made plays: each kind of chance, a man who is held up by the runner ahead, the winning run, outs on hits and after flies, forces, and the run value of each |
| Park factors | `bb_league::parks` tests | the published formula by hand; the same line is worth less in a hitters' park; the league's sums do not move; every game counts once at home and once on the road; the counts store and read back |
| Rates by hand | `bb_stats::rates` tests | AVG, OBP, SLG, OPS, ISO, BABIP, wOBA, wRAA, wRC+, OPS+ (in a neutral park and with a park factor, to the number), stolen-base runs, ERA, WHIP, K/9, FIP (with intentional walks), ERA+, both pitcher WAR, range runs and a hitter's WAR against numbers worked in the comments |
| Edges | same | a scoreless pitcher's ERA+ is above every other; a pitcher with no innings has infinite rates that sort last, ERA+ 0 and a finite WAR; a league with no run yet keeps the MLB start values |
| GIDP is the scorer's | `bb_stats/tests/scorer_rules.rs` | force and reverse-force double plays are GIDP; a second out on an unforced runner is not |
| Constants | same | league wOBA equals league OBP, league wRAA is zero, league FIP equals league ERA, an event's run value is runs plus the change in run expectancy |
| A season equals the league's books | `bb_league::statbook` tests | at both levels the engine's totals equal the league's existing season lines; home plus away and the months add up; clubs add up to the league; each position's range runs and the league's batting runs are zero; WAR sums to the replacement level |
| Determinism | same | the same seed gives the same books and the same stored bytes; another seed does not; an offseason that reads the statistics gives the same league digest twice |
| Save round trip | `bb_league::statstore` test | a league played from a file and reopened in mid-season, after the offseason and in season 2 equals the league played in memory; `verify` is clean; a swapped row, a changed game count and an extra row are each found and named; the cache is in no digest; with the tables dropped the next open makes them again |
| A wrong cache is caught on open | same test | all rows of a finished season deleted; a third deleted; two rows swapped; one counter edited; an unreadable row and a missing checksum; the season in progress changed; rows for a season and a level that do not exist. Each time `verify` reports it, and after the next open the league's statistics and its winter Value model equal the league played in memory, the cache is whole and `verify` is clean |
| Results never make a club's reading worse | `bb_league::statbook` test | section 8.2: every club and the public view, every player; exact results shrink every error, also when club and public err on opposite sides; noisy results lower the mean squared error; the first build's rule raised it |
| Careers and traded players | `bb_league::statbook` test | three clubs in a season (`3TM`, a row each and one for the season, each stored row reads back); career OPS+, wRC+, FIP and ERA+ over two seasons in two different leagues by hand, and not the last season's constants; a retired player shows age when `birth_year` is set and none when missing |
| Pitch movement | `bb_stats::tracking` tests | the long step finds the game's crossing; backspin lifts; a mirrored pitch moves the other way |
| Games add up to the season | `bb_league::gamelog` tests | every batter's and pitcher's games equal his season line, also his pitches, swings and misses; the same answer on any number of threads |
| The Hub's answers | `three_league` example tests, `threejs/league-stats.test.js` | the tables agree with each other; a player's games and splits add up to his season; only public measurements; a retired player's age; leaders, ties and playing time |
| Valuation | `bb_league::statbook` test | the weight and each view's own difference and adjustment by hand; own club 0.36 of another's variance; a starter's public variance by hand; no results, no change; the market's order moves and the sum of asks does not; the cap; fog off, only `model_sd` counts, and nothing when it is 0 |
| Viewers | `bb_cli::stats_lab` test | each viewer's text has the league's numbers; innings in thirds; a one-season traded player has `2TM` and no career row; a box score finished and in progress |

All 84 league tests from before this engine pass unchanged. The whole workspace (`cargo test --release --workspace`, 2026-12-15): 816 tests pass, none fail, 5 are ignored (all from before), after the review fixes of section 10.1. New with this engine: 22 tests (13 in `bb_stats`, 8 in `bb_league`, 1 in `bb_cli`); the review fixes added 4 of them and widened 5 others. The sample league of section 9 was measured again after the fixes: its numbers did not change.

### 10.1 Review fixes (2026-12-15)

Two independent reviews (Antigravity Neon, Codex Astra) said "not OK to merge". Every finding was checked against the code first. All but one were real.

| Finding | Outcome |
| :--- | :--- |
| Clubs added the public view's difference to their own reading (Neon P1) | Fixed: section 8.2 step 2 |
| Opening a save accepted a stale or damaged cache (Astra P1) | Fixed: section 6.2 item 2 |
| Offseason decisions differ from before the engine (Astra P1) | Intended (Nathan's ask). No switch. Said plainly in section 1.3 |
| GIDP disagreed with the scorer (both) | Fixed: the scorer's ruling is used (section 2.1) |
| ERA+ 0 for a 0.00 ERA; a pitcher with no innings ranked first (both) | Fixed: section 3.2, the edges |
| OPS+ park factor (Neon) | Fixed: section 3.1. With every park factor 1 today no printed number changed |
| Pitching splits had runs and no outs (Astra) | Fixed: section 5 |
| Walk-off left only the last plate appearance out of the event counts (Astra); a steal in a walk-off half (Neon) | Fixed: the whole half is left out of both tables (section 4) |
| Career OPS+, wRC+, ERA+, FIP used the last season's constants (Astra) | Fixed: section 5 |
| `verify` missed rows for seasons or levels that do not exist, and gave a count and no names (both) | Fixed: section 6.2 item 3 |
| An inherited runner's run went into the first pitcher's splits by the reliever's plate appearance (Neon) | Fixed: total only (section 2.2). Dormant until relief pitchers exist |
| A second pitcher has no player id (Neon) | Fixed with M6 (2026-12-15): the stats engine follows `Substitution` events, so a reliever has his own line |
| Innings in tenths; `2TM` for three clubs; duplicate career row; retired age 0; start values zeroed with no run; FIP and intentional walks; a double steal counted once (P3) | Fixed. A retired player's age shows `-` (his birth year is not kept: section 11 item 12) |
| Missing tests: traded player; club against public | Added (section 10). The traded-player test uses books made by hand; a trade played through a real save is section 11 item 13 |
| No multi-season before-and-after record of the offseason (Astra) | Deferred: section 11 item 13 |

Not a bug, in part: Neon's note that FIP "does not subtract intentional walks" is a choice between two published forms (FanGraphs' library formula uses all walks; Tango's leaves intentional walks out). Tango's is now used, as wOBA already did. The game had no intentional walks then, so no number changed. Since 2026-12-22 a person can order one in a practice game, which is not saved.

---

## 11. Build state and what is left

**Built (2026-12-15):** sections 2 to 7, 8.2, the platoon query of 8.3, the tests of section 10.

**Left, in a sensible order:**

1. **Putouts, assists, errors**, fielding percentage and unearned runs *(built 2026-12-25, issue #331; [note](calibration/2026-12-25-putouts-assists-errors.md))*.
2. **Relief pitching** (built with M6, 2026-12-15): a relief pitcher now has his own line from the log's `Substitution` events; saves, holds, inherited runners and the five-inning rule are counted. Since 2026-12-17 the season book follows the box score on fielder's choices (OBR 9.16(g)). Older cached lines are rebuilt from the logs.
3. **Statistics in trades and in-season moves** *(built: both use `League::stat_model`)*.
4. **Manager use** (8.3), with M6.
5. **Park factors** *(built 2026-12-26, issue #874, section 4.1)*.
6. **More baserunning** *(built 2026-12-26, issue #874)*: extra bases taken on hits and outs on the bases (sections 2.1 and 3.1). Not counted: advances on fly balls and on ground balls.
7. **Catcher defense:** stolen-base runs from the counters that exist; framing does not apply (the umpire is exact, D11).
8. **Physical leaderboards** (league-spec B1 left): exit speed and fastball speed are in; pitch movement is in *(2026-12-24, section 3.5)*. Sprint speed and arm strength are shown as the player's own measurements (section 7.1); the speeds he reached in games need more of the log read.
9. **A player's game log** and streaks *(built 2026-12-24)*: read from the logs on demand, never stored.
10. **CSV export** (league-spec §9.10) *(built 2026-12-24)*: every table of the League Hub.
11. **The Value weights** from these run values *(built 2026-12-25, section 8.4)*.
12. **A retired player's age** on his page *(built)*: `Alumnus` now keeps an optional `birth_year` (`class_season - draft_age`), populated on retirement and on save load from the existing sealed `player` table columns (no schema or seal change). Older records without a birth year stay `None` and show `-`.
13. **Two more tests** *(built)*: `statstore::tests::a_mid_season_traded_player_through_save_and_verify` trades active hitters who have already batted in a saved league, verifies both clubs' rows and `2TM` through reload, cache rebuild, offseason and `verify`; `statbook::tests::multi_offseason_stats_repeatability_and_sensitivity` checks a fixed-seed three-offseason record (rosters, payrolls, dead money, free agents, digests) for repeatability, seed dependence, alumni birth years, and sensitivity to statistics.
14. **The weight when the league's fit is weak** *(built)*: `ValueModel::stat_weight` uses `share x unknown / (share^2 x unknown + noise)` (reducing to `unknown / (unknown + noise)` when `share` is 1, and returning 0 when `unknown` is 0 or the denominator is 0).

---

## 12. Open items for the owner

1. *(Settled 2026-12-24, #329: measured, `model_sd` 8.5, 6.5 and 2.5; section 8.2.)*
2. **The cap** of 6 Value runs on what results can add or take [E]. *(Settled 2026-12-25, #317: with the measured Value weights a wider cap predicts no better, so it stays.)*
3. *(Settled 2026-12-24, #330: FanGraphs' positional adjustments, for the Stats screen and the awards.)*
4. *(Settled 2026-12-24, #330: FanGraphs' replacement level, 1,000 wins for 2,430 games, for both.)*
5. **Months** are a label on league days from April 1. A real calendar is a league-spec choice.
