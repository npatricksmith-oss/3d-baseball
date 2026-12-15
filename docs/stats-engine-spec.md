# Statistics Engine Specification

**Last updated:** 2026-12-15
**Status:** Core built 2026-12-15 on branch `claude/stats-engine` (not merged). Build state: section 11.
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
| A season score (runs above replacement), awards, career lines, record book, Hall of Fame | `bb_league::honors` | Stays (section 8.4 says what should change later) |
| Leaders in six statistics in `league status` | `bb_cli::league_lab` | Stays; the new viewers are `sim-cli stats` |

The engine adds: full lines for every batter, pitcher and fielder; splits; three levels; rate and advanced statistics with constants made from the league itself; wins above replacement; a cache in the save; a query for each screen; and a first use in the clubs' valuations.

### 1.2 Four rules

1. **Every statistic is a pure function of the event logs** (D9, PLAN §4.3). Nothing counts during a game. A league with the engine plays the same games as a league without it.
2. **Counters are whole numbers and only add.** A season is the sum of its games in any order, so thread timing and merge order cannot change a number (PLAN §4.2). Rates and advanced numbers are computed when asked for and never stored.
3. **The league never invents a result** (league-spec §1.3). A game not played has no statistics; a prospect has none.
4. **Statistics are public; grades are not.** Every club sees every box score. What a club does with the numbers depends on how well its scouts know the player (section 8).

### 1.3 Where the code is

| Part | Module |
| :--- | :--- |
| Stat lines (the counters), storage of a line | `bb_stats::line` |
| One game's lines and its share of the run environment, from a log | `bb_stats::game` |
| Rates, advanced statistics, league constants, wins above replacement | `bb_stats::rates` |
| A league's books by season, level, club and split; the queries; the evidence for valuations | `bb_league::statbook` |
| The cache tables in the save | `bb_league::statstore` |
| The viewers | `bb_cli::stats_lab` (`sim-cli stats`) |

---

## 2. What is counted

A line is a list of counters. **A new counter goes at the end** and a reader gives a missing counter 0, so an older stored line still reads (the rule of data-formats §8).

### 2.1 Batting (`BatLine`) [S: OBR 9.02(a)]

| Group | Counters |
| :--- | :--- |
| Playing time | games, games started, plate appearances, at-bats |
| Results | runs, hits, doubles, triples, home runs, runs batted in, walks, intentional walks, strikeouts, hit by pitch, sacrifice flies, sacrifice hits, grounded into a double play, reached on a fielder's choice |
| Baserunning | stolen bases, caught stealing |
| Plate discipline | pitches seen, swings, swings that missed, pitches in the zone, swings in the zone, swings out of the zone (chases), called strikes |
| Batted balls | balls put in play; ground balls, line drives, fly balls, pop-ups; hard-hit balls; the sum of exit speeds |

- Hits, sacrifice flies and RBI are the scorer's rulings (rules-spec §10). The identity `PA = AB + BB + HBP + SF + SH` holds for every line (rules-spec §11, I2).
- A ball put in play is a fair ball or a foul that was caught. Types by launch angle [S: MLB Statcast glossary]: ground ball under 10°, line drive 10° to 25°, fly ball 25° to 50°, pop-up over 50°. Hard-hit: exit speed 95 mph or more [S: Statcast].
- Double play [C]: at least two outs on the play, none a fly out, at least one a force (rules-spec §10.4).
- Caught stealing: a runner tagged out on a pitch that was not put in play. Pickoffs are not built in the game.

### 2.2 Pitching (`PitLine`) [S: OBR 9.02(c)]

| Group | Counters |
| :--- | :--- |
| Games | games, starts, complete games, shutouts, wins, losses, saves, holds, games finished, quality starts |
| Work | outs (innings is outs / 3), batters faced, at-bats against |
| Results against | hits, doubles, triples, home runs, runs, earned runs, walks, intentional walks, strikeouts, hit batters, sacrifice flies and hits, double plays, stolen bases and caught stealing |
| Pitches | pitches, strikes, swings, misses, in the zone, swings in the zone, chases, called strikes |
| Batted balls | as for batters |
| Fastball | four-seam fastballs and sinkers thrown, and the sum of their release speeds |

- **Runs are charged to the pitcher who put the runner on base** [S: OBR 9.16]. The exception for a fielder's choice (9.16(g)) waits for relief pitchers.
- **Earned runs equal runs** until the scorer rules errors (rules-spec §10.2, backlog A17). The counter is separate so the stored format does not change then.
- **Win and loss** [S: OBR 9.17]: the pitchers of record when the lead was taken for good. The five-inning rule for a starter, **saves and holds** wait for relief pitchers (PLAN M6); with one pitcher a side the rule gives the same pitcher as before. Quality start: 6 innings or more and 3 earned runs or fewer.

### 2.3 Fielding (`FldLine`, one for each position played)

| Counters |
| :--- |
| games, starts, outs in the field (innings), balls in play while in the field, plays made, catches in flight; for a catcher, stolen bases against and runners caught; balls in play and plays made in each of 20 batted-ball buckets |

- **What the log gives.** It names who handled each ball in play first. It does not name who made a putout or an assist (`RunnerOut.putout` is in the schema but not written), and the scorer does not rule errors. So there are **no putouts, assists, errors or fielding percentage yet**. They need the game to write the putout and the assists and the scorer to rule errors; both change every game's digest, so they are a separate job.
- **A play** is a ball in play, home runs over the fence left out, that the fielder was the first to handle and on which a runner was put out. The side in the field is the side of the pitcher who threw the pitch, so a play that ends a half-inning is counted for the right side, and a line is by the position actually played (the two fielding faults of GitHub issue 23, items 2 and 8, do not exist here).
- **Buckets** for range: 4 types by launch angle times 5 bands of spray angle across fair territory. A caught foul counts in the band next to its line.

### 2.4 What the game does not produce yet

Errors, wild pitches, passed balls, balks, pickoffs, sacrifice bunts, intentional walks and relief pitching are not in the game. Their counters exist or are reserved and read 0.

---

## 3. Rates and advanced statistics

Computed from a line and the league's constants (section 4). `PF` is the park factor of the player's home park; every game is in the reference park today (league-spec §12.1), so `PF` is 1 everywhere, and the formulas already take it.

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
| OPS+ | 100 x (OBP / lgOBP + SLG / lgSLG - 1) / PF | [S: Baseball-Reference] |
| wOBA | (wBB x (BB - IBB) + wHBP x HBP + w1B x 1B + w2B x 2B + w3B x 3B + wHR x HR) / (AB + BB - IBB + SF + HBP) | [S: Tango, "The Book"; FanGraphs library] |
| wRAA | (wOBA - lgwOBA) / wOBA scale x PA | [S: FanGraphs] |
| wRC | wRAA + lgR/PA x PA | [S: FanGraphs] |
| wRC+ | 100 x (wRAA / PA + lgR/PA + (lgR/PA - PF x lgR/PA)) / (lgR/PA) | [S: FanGraphs] |
| Stolen-base runs | SB x runSB + CS x runCS - league rate x (1B + BB - IBB + HBP) | [S: FanGraphs, wSB] |
| Exit speed, hard-hit %, chase %, whiff % | from the batted-ball and pitch counters | [S: Statcast definitions] |

### 3.2 Pitching

| Statistic | Formula | Source |
| :--- | :--- | :--- |
| ERA, RA9 | 9 x ER / IP, 9 x R / IP | [S: OBR 9.21] |
| WHIP | (BB + H) / IP | |
| K/9, BB/9, HR/9 | 9 x each / IP | |
| FIP | (13 HR + 3 (BB + HBP) - 2 K) / IP + FIP constant | [S: Tango; FanGraphs library] |
| ERA+ | 100 x lgERA x PF / ERA | [S: Baseball-Reference] |
| Average against, BABIP against | as for batters, from the results against | |
| Fastball speed | mean release speed of four-seam fastballs and sinkers | |

### 3.3 Fielding

**Range runs** (a DRS-style number, from who handled each ball first): for each bucket, the plays a fielder made less the plays the league's average fielder at his position made on the same number of balls in that bucket, times the runs a play is worth (section 4). A whole position sums to zero in a season. Measured before this engine (league-spec §12.1 B8): plays above average repeat from season to season with a correlation of 0.41, so one season of range runs is part luck.

A club's **defensive efficiency** is the share of balls in play, home runs aside, that its fielders turned into outs.

### 3.4 Wins above replacement

**A position player** [S: the FanGraphs frame]:

`WAR = (batting + baserunning + fielding + positional + league + replacement runs) / runs per win`

| Part | Value |
| :--- | :--- |
| Batting | wRAA |
| Baserunning | stolen-base runs (taking extra bases on hits is section 11) |
| Fielding | range runs at each position he played |
| Positional | runs for 1,458 innings at a position [S: FanGraphs library, "Positional Adjustment"]: C +12.5, 1B -12.5, 2B +2.5, 3B +2.5, SS +7.5, LF -7.5, CF +2.5, RF -7.5, DH -17.5; in proportion to his innings there. A game he batted in without fielding is a game at designated hitter |
| League | the same runs for each plate appearance for everybody, so that the league's hitters sum to zero before the replacement part [S: FanGraphs] |
| Replacement | replacement runs per plate appearance (section 4) x PA |

**A pitcher** [S: the Baseball-Reference frame, without its defense and park terms]: `WAR = ((league runs per out + replacement runs per out) x outs - runs allowed) / runs per win`. The same from FIP in place of runs is also given (`fwar`) [S: the FanGraphs frame].

In a season the hitters' wins sum to their replacement level and so do the pitchers' (tested).

---

## 4. League constants, from the league itself

For each season and level the constants are computed from that league's totals and its **run environment**, which is counted from the logs:

- for each of the 24 base-out states: the plate appearances that began in it and the runs that scored from then to the end of the half-inning;
- for each event (out at the plate, walk, hit batter, single, double, triple, home run, stolen base, caught stealing): how many, the runs that scored on them, and the base-out state before and after.

A half-inning that ended on a walk-off is left out (it was cut short). A steal on the pitch that ends a plate appearance is counted with that plate appearance [C].

| Constant | How it is made | Source |
| :--- | :--- | :--- |
| Run expectancy of a state | runs after it / visits | [S: Tango, RE24] |
| Run value of an event | (runs on the event + run expectancy after - run expectancy before) / events | [S: Tango, linear weights] |
| wOBA weights | run value of the event less the run value of an out, times the scale | [S: FanGraphs] |
| wOBA scale | league OBP / unscaled league wOBA, so that league wOBA equals league OBP | [S: FanGraphs] |
| FIP constant | league ERA - (13 HR + 3 (BB + HBP) - 2 K) / IP | [S: FanGraphs] |
| Runs per win | 9 x (league runs / league innings) x 1.5 + 3 | [S: Tango's rule, as FanGraphs uses it] |
| Runs a fielding play is worth | the mean run value of a hit that stays in the park less the run value of an out | [D] |
| Replacement level | 1,000 wins above replacement for 2,430 games, 57% to position players; a game has 76 plate appearances and 54 outs. So 0.00309 wins a plate appearance and 0.00328 wins an out, times runs per win | [S: FanGraphs library, "Replacement Level"]; 76 is [E] |

**Small leagues.** A test league has few triples and few visits to some states. Each state's run expectancy counts the league's visits against 50 visits [E] of the MLB table for 2010 to 2015 [S: Tango], scaled to the league's own scoring; each event's run value counts the league's events against 100 events [E] of the MLB value [S: "The Book"], scaled the same way. A full season outweighs both.

---

## 5. Levels and splits

| Level | Games |
| :--- | :--- |
| Live game | the game in progress: its log so far reads like a finished one (`bb_game::Game::log_through`, then `bb_stats::game::game_book`). Outs, bases and every line are current to the last pitch |
| Game | a finished game's box score with every player's line |
| Season | three levels kept apart: regular season, playoffs, farm league. Each player has a line with each club he played for |
| Career | his seasons, by level. Wins above replacement add season by season, each against its own league |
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

---

## 6. Storage and update

### 6.1 In memory

`League.book` holds the season in progress (totals and splits, three levels) and every finished season (totals only). A game's lines are added when the game is put in the books (`League::merge`), the same call that fills the league's existing season lines, so the two can never see different games. The history is shared between copies of a league, because every league day is played on a copy.

### 6.2 In the save

Statistics follow from the logs, so by league-spec §9.2 they are a **cache**. Two tables:

| Table | Row | Content |
| :--- | :--- | :--- |
| `cache_stat_line` | season, level, player, club | his batting and pitching totals and splits and his fielding lines: a version byte, then sections (a tag, a split or a position, the counters as variable-length whole numbers) |
| `cache_stat_env` | season, level | games counted, the run environment, each club's games |

1. **Written with each league day**, in the day's transaction: the rows of the players who played that day (league-spec §9.5).
2. **Read when a save is opened.** Finished seasons' totals come from the cache. The season in progress is made again from its logs, as the league's own season lines are.
3. **Checked by `league verify`** (league-spec §9.8 item 4): every season's statistics are made again from the stored logs and compared with the stored rows, row for row. A changed row is named.
4. **Outside every digest and seal.** The tables are not in the full-state digest or the day chain, so they cannot change the league's identity, and they can be deleted: the next open makes them again from the logs.

### 6.3 Save version: what changed

**The save's layout version stays 1.** The two tables are made if they are not there, when a save is opened or its next day is committed. A save made before this engine opens and gets its statistics from its logs on first open (tested by dropping the tables). This follows league-spec §9.2 ("any `cache_*` table may be deleted"); nothing a digest covers has changed. The event-log format, the schemas and the scorer version are unchanged.

**If logs are ever dropped** (league-spec §13 item 2, option B), these rows become the only record of those seasons. They must then be sealed like `career_line`.

### 6.4 Size [measured]

An 8-club league, one season of 24 games and 12 days of the next (296 games with farm and playoffs): `cache_stat_line` holds 511 rows and 287 kB (563 bytes a row, the largest 750); `cache_stat_env` 5 rows and 2.7 kB. The file is 18.9 MB, almost all of it logs. A full season of 30 clubs is about 1,000 rows today (nine batters and five starters a club at two levels, and the playoffs), so about 1 MB [E]; with 26-man games about twice that.

---

## 7. Viewers and queries

Text and CLI first (league-spec L18). Each viewer prints what one query returns. The Unreal screens (league-spec B9) ask the same queries through `bb_ffi` (league-spec §9.12: a FlatBuffers view for each; not built).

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

- `sim-cli stats leaders --stat list` prints every statistic's key (56 today).
- A rate leader needs a qualifying season [S: OBR 9.22]: 3.1 plate appearances or one inning pitched for each game of his club.
- A retired player keeps his page.

---

## 8. How statistics feed decisions

### 8.1 Principles

1. A club's general manager reads players only through his scouts (league-spec §7.2, §8). Statistics are public, so reading them breaks no rule; the source-scan test of `gm` and `trade` still passes.
2. **Results are evidence, weighed against what the club already knows.** A club that knows a player exactly learns nothing from his batting average. A club whose scouts are unsure learns something, more with a larger sample.
3. No decision rolls dice (D1). A statistic changes what a club thinks a player is worth, never what the player does.

### 8.2 Free agency and salaries (built, a first conservative use)

At the start of each offseason the league makes the winter's Value model from the season's books (`League::close_stat_season`). Every step in which a general manager prices a player through a scouting view then uses it: the public ranking that sets asking prices (league-spec §6.7), the mode pick, the re-sign step, the five free-agent rounds and each club's cut-down.

**Step 1: what the results say.** For each player with big-league play in the last three seasons:

1. *Played:* a hitter's batting, stolen-base and range runs above average for each plate appearance; a pitcher's runs kept off the board for each out, half by runs allowed and half by FIP. The season just played counts 5, the one before 4, the one before that 3 for a hitter; 3, 2, 1 for a pitcher [S: Tango's Marcel weights]. Each is taken against the average of the player's role.
2. *Promised:* his Value on the public scouting view against the average of his role, times the runs a Value run was worth on the field in this league (a fitted slope: one for hitters, one for starters, one for relievers; held between 0.5 and 2 times the expected `1 / 650 PA` or `1 / 600 outs` [E]).
3. *Difference* = (played - promised), in Value runs a season. *Noise* = the variance of that number from the size of the sample alone: the variance of one plate appearance's run value in this league (0.09 runs squared in the test league, about 0.18 at MLB's run values) over the sample.

**Step 2: how far a club goes by it.**

`weight = unknown / (unknown + noise)`, `Value used = Value from grades + weight x difference`, at most 6 runs either way [E].

`unknown` is the variance of the club's own reading of his Value. It comes from the fog's own rule (league-spec §8 item 4): each skill grade's center is the truth plus an even error of up to 0.9 of the half-width, so `unknown = sum over the Value weights of (weight / 10 x half-width x 0.9)^2 / 3`. A measured attribute has no error and adds nothing.

| Who looks | What happens |
| :--- | :--- |
| The public view (half-width 4) | sets the asking price. For a hitter `unknown` is about 2.8 runs squared (1.7 runs), so a full season of 650 plate appearances gets a weight of about 2% to 5% (by the fitted slope) |
| Another club's scouts | their own half-width: wider for a rookie, narrower for a veteran |
| His own club | ranges 40% narrower, so about a third of the weight |
| **Fog off** | every reading is the truth: `unknown` is 0 and results add nothing |

Measured in an 8-club league after a 24-game season and 12 days of the next (seed 3; `sim-cli stats value`): samples of about 150 plate appearances get weights of 2% to 3%, and the largest public adjustments are 0.7 runs of Value up and down. That is small because a short season is mostly noise and the public view is fairly sharp. It grows with the sample: three full seasons give a hitter a weight of 6% or more.

**Why so small, and the knob.** The formula above takes the Value weights as right, so the only thing results can teach is the scouts' error. The Value weights are a first guess (league-spec §7.1), so results probably say more than that. `EvidenceConfig::model_sd` [E] is how far a player's results can truly differ from what exact grades promise; it is 0 now. At 3 runs a full season's weight is 9% to 17%, and results would count with the fog off too. It should be set from a measured full season (section 12 item 1), not guessed.

**What does not read statistics yet:** trades and every in-season move (they use the first weights), the draft board (a prospect has no results), the order in which free places are filled from the pool after the cut-down (grades alone), retirement, and the automatic lineup. The asking-price scale itself does not move: prices are by rank, so the sum of all asks is the same (tested).

### 8.3 Manager decisions (designed; one query built, nothing uses it)

The game has no substitutions, bench or bullpen yet (PLAN M6), and the automatic lineup is set once a season from grades. So there is nothing safe to switch on today. The interface for the AI manager and for Nathan's screens:

| Decision | What it reads | Formula |
| :--- | :--- | :--- |
| Platoon, pinch hitter | `League::stat_platoon`: wOBA against left- and right-handers, each pulled toward the league's by `PA / (PA + 1,500)` [S: "The Book" ch. 6 gives about 1,000 PA for a left-handed hitter and 2,200 for a right-handed one; one number here, E] | start or send up the hitter whose counted wOBA against today's pitcher is higher by more than a set margin [E] |
| Batting order | counted OBP and SLG of the season and the two before (5/4/3) blended with the scouts' reading of the bat by the weight of 8.2 | best OBP first and second, best SLG third to fifth [C] |
| Pulling a starter | his pitches in the game, his results the third time through the order, his swing-and-miss rate in his last 20 pitches against his own season rate | pull when two of three pass their limits [E]; needs fatigue (M6) |
| Bullpen roles | counted FIP and strikeout rate against each side | best reliever to the highest-leverage innings; leverage from the run expectancy table of section 4 |
| Steal sign | the runner's stolen bases and caught stealing; the catcher's caught-stealing rate; the break-even rate from the league's run values, `-runCS / (runSB - runCS)` | send when the counted success rate is above break-even |
| Intentional walk, infield in | the run expectancy table | by expected runs |

Each is read through the fog in the same way as 8.2: the manager blends the counted statistic with his scouts' reading by `unknown / (unknown + noise)`.

### 8.4 Awards and the yearly Value refit (designed)

1. **Awards** (`honors`) keep their own score. They should use WAR of section 3.4 and the fielding lines of this engine once the league bug-fix job (issue 23) is merged; the two are close in form, and this engine's fielding lines do not have the two faults that job is fixing.
2. **The O1 refit of the Value weights** (league-spec §7.1) regresses run value on attributes. `wRAA`, range runs and pitcher runs of this engine are that run value; the slope of 8.2 step 1 is a one-number version of the same fit.

---

## 9. Sanity check against MLB [measured 2026-12-15]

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

Not measured: a 162-game season of 30 clubs (about 20 minutes here).

---

## 10. Tests

| Test | Where | What it holds |
| :--- | :--- | :--- |
| Counting statistics equal the official scorer | `bb_stats/tests/game_book.rs` | 3 fixture logs and 60 fresh games: every batter's PA, AB, R, H, 2B, 3B, HR, RBI, BB, K, HBP, SF; team totals; pitch counts; outs; pitchers face exactly the other side's batters; the runners the reader tracks equal the scorer's evidence on every ball in play; the splits of one kind add up |
| A game in progress | same file | the log after every 25 pitches reads; lines only grow; no decision before the end |
| Rates by hand | `bb_stats::rates` tests | AVG, OBP, SLG, OPS, ISO, BABIP, wOBA, wRAA, wRC+, OPS+, stolen-base runs, ERA, WHIP, K/9, FIP, ERA+, both pitcher WAR, range runs and a hitter's WAR against numbers worked in the comments |
| Constants | same | league wOBA equals league OBP, league wRAA is zero, league FIP equals league ERA, an event's run value is runs plus the change in run expectancy |
| A season equals the league's books | `bb_league::statbook` tests | at both levels the engine's totals equal the league's existing season lines; home plus away and the months add up; clubs add up to the league; each position's range runs and the league's batting runs are zero; WAR sums to the replacement level |
| Determinism | same | the same seed gives the same books and the same stored bytes; another seed does not; an offseason that reads the statistics gives the same league digest twice |
| Save round trip | `bb_league::statstore` test | a league played from a file and reopened in mid-season, after the offseason and in season 2 equals the league played in memory; `verify` is clean; a swapped row, a changed game count and an extra row are each found; the cache is in no digest; with both tables dropped the next open makes them again |
| Valuation | `bb_league::statbook` test | the weight and the adjustment by hand; own club 0.36 of another's variance; a starter's public variance by hand; no results, no change; the market's order moves and the sum of asks does not; the cap; fog off, nothing |
| Viewers | `bb_cli::stats_lab` test | each viewer's text has the league's numbers; a box score finished and in progress |

All 84 league tests from before this engine pass unchanged. The whole workspace (`cargo test --release --workspace`, 2026-12-15): 812 tests pass, none fail, 5 are ignored (all from before). New with this engine: 18 tests (11 in `bb_stats`, 6 in `bb_league`, 1 in `bb_cli`).

---

## 11. Build state and what is left

**Built (2026-12-15):** sections 2 to 7, 8.2, the platoon query of 8.3, the tests of section 10.

**Left, in a sensible order:**

1. **Putouts, assists, errors** and so fielding percentage and unearned runs: the game must write `RunnerOut.putout` and `assists`, and the scorer must rule errors (A17). Changes every game digest.
2. **Relief pitching** (PLAN M6): saves, holds, inherited runners, the five-inning rule, the fielder's-choice exception for charged runs. The counters are there.
3. **Statistics in trades and in-season moves** (one call each in `trade.rs` once issue 23 is merged), and awards on WAR (8.4).
4. **Manager use** (8.3), with M6.
5. **Park factors** when clubs have parks (league-spec §2.1 item 3): one number for each club and season from home and road scoring; the formulas take it already.
6. **More baserunning:** extra bases taken on hits and outs made on the bases, from `RunnerAdvanced` and the scorer's touches.
7. **Catcher defense:** stolen-base runs from the counters that exist; framing does not apply (the umpire is exact, D11).
8. **Physical leaderboards** (league-spec B1 left): exit speed and fastball speed are in; sprint speed, arm strength and pitch movement need more of the log read.
9. **A player's game log** (his line in each game) and streaks: stored per game, or read from logs on demand.
10. **`bb_ffi` views** for the Unreal screens (B9) and CSV export (league-spec §9.10).
11. **The O1 refit** of the Value weights from these run values (8.4).

---

## 12. Open items for the owner

1. **How much should results count?** `model_sd` is 0: results only help a club see through the fog, a few percent of weight. Recommend measuring one full season (how much of the spread of results the grades do not explain) and setting it from that.
2. **The cap** of 6 Value runs on what results can add or take [E].
3. **Positional adjustments** are FanGraphs' MLB numbers. The league could compute its own from how its positions hit; awards today compare a hitter with his own position instead.
4. **Replacement level** is MLB's share (1,000 wins for 2,430 games). The awards use 20 runs for 600 plate appearances and a pitcher a quarter worse than the league (league-spec §13 item 8). One of the two should win.
5. **Months** are a label on league days from April 1. A real calendar is a league-spec choice.
