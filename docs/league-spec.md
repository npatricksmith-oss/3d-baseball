# League Specification (`bb_league`)

**Updated 2026-12-31.** The active front office is the [Three.js League Hub](threejs-launcher.md#try-a-scheduled-game). Rust handles league rules, games and persistence. Unreal work is paused. See [build state](#121-build-state) for coverage and limits.

**Parent:** [PLAN.md](../PLAN.md) §1, §3.1, §4, §11, §14 (M7), §15 · **Siblings:** [data-formats.md](data-formats.md), [agent-models.md](agent-models.md), [calibration-targets.md](calibration-targets.md)

This is the single source for the league layer, the crate `bb_league`. It replaces the two earlier league designs. Readers are the AI agents who build it and Nathan, who decides. Where this file and PLAN.md disagree, PLAN.md wins. Tags follow the repo: **[E]** estimate (a named, configurable parameter), **[C]** choice the owner may revisit. Every number is a starting value to tune unless tied to a decision L1 to L28.

---

## 1. Status and scope

### 1.1 Owner decisions (2026-12-12, binding)

1. **L1.** 30 teams: two leagues of 15, each with 3 divisions of 5. MLB-style interleague play.
2. **L2.** 162-game regular season.
3. **L3.** MLB's mix of 2-, 3- and 4-game series: 52 division, 64 same-league, 46 interleague games, with a fixed natural interleague rival.
4. **L4.** Playoffs: 8 teams, 3 division winners and 1 wild card per league. Best of 5, 7, 7.
5. **L5.** Nathan is manager and GM of one club, with an auto (assistant GM) switch per front-office job. No firing.
6. **L6.** An equal $100M hard cap on all contracts, big league and farm. No revenue ledger.
7. **L7.** Cutting a player: half of what he is still owed stays on the cap, over the remaining years. He enters the free-agent pool.
8. **L8.** Rookie contract: 3 years at the minimum salary, starting at his first big-league arrival (guard: L22).
9. **L9.** Potential is a blueprint fixed at creation, no rolls after. Development once, at season's end. Playing time moves young players along it.
10. **L10.** Fog: measurables exact, skills and potential as ranges, fixed per-team error, a league option to turn fog off.
11. **L11.** Trades, version 1: players only, with Shop Player, "What would it take?" and rejection reasons. Retention and picks later; picks only after a greedy-trader test passes.
12. **L12.** One farm club per team, 20 players, 60 real physics games (D3). Nathan can watch or manage them.
13. **L13.** Free agents have a few personality preferences.
14. **L14.** Awards per league. No All-Star game in version 1.
15. **L15.** MLB cities with invented nicknames.
16. **L16.** Starting rosters: automatic snake draft after a bootstrap of about 20 virtual classes.
17. **L17.** Keep all play-by-play for now; revisit when one game's log size is measured.
18. **L18.** Front-office screens: text and CLI first, Unreal after the rules are proven.
19. **L19.** Later: Training Focus (deterministic, auto by default) and staff departments paid from the cap.
20. **L20.** Build starts with the player generator alone, tested against the playability envelope.
21. **L21.** A way to save the league state (section 9).
22. **L22.** Rookie-clock guard: if he has not debuted, his 3 years start by themselves when he begins his 4th season in the organization.
23. **L23.** A player sent down cannot be recalled for 10 league days.
24. **L24.** No forced retirement by age: players retire only by the decline rules of section 5.4.
25. **L25.** Minimum salary $0.5M. No re-sign discount: a player asks his own club the same as the market (the Loyal trait still applies).
26. **L26.** A live managed game resumes at the last completed pitch.
27. **L27.** The tuning defaults of section 13 item 4 stand (trade deadline at game 121, undrafted prospects discarded, re-sign as one turn, playing-time floor 60%, full farm development credit). The cut-and-re-sign bar is added only if the all-CPU test shows abuse.
28. **L28.** (2026-12-14) Each of the 29 CPU clubs has a general manager with his own personality, so the clubs do not all build the same way. Examples from Nathan: spends aggressively; builds with young players; builds with veterans; likes pitchers; likes fast players; likes home-run hitters; cheapskate (section 7.3).

### 1.2 Version 1 and later

Version 1 is everything in sections 2 to 9, awards, and text/CLI screens. L18 records the original client choice. Later work includes Training Focus and staff departments (L19), salary retention, injuries (D18) and an All-Star game. Draft-pick trades (L11) are built (#325).

**PLAN update.** Decisions L1 to L28 are recorded in PLAN §1 as D27, which points here, and PLAN §11 and M7 point at this document. (`StanceStyle` is D23, Swing v3; that reference stays.)

### 1.3 Four rules that shape everything

1. **One of everything inside each club:** one farm club, one draft, one contract type, one money number.
2. **The league never invents a result.** Stats come from fully simulated games (D3, D9). Random numbers are drawn only at creation, for a scout's fixed error, and for exact ties (D1).
3. **The 29 CPU teams run the same auto logic Nathan can switch on**, under the same cap, rules and fog.
4. **Each CPU club's general manager has his own personality (L28).** The 29 clubs share one rule set and one code path (rule 3), but each GM weighs players, money and age in his own way (section 7.3), so the clubs decide independently and build different teams.

---

## 2. League structure and calendar

### 2.1 Teams and parks

1. 30 teams, two leagues of 15, three divisions of 5 each (L1). Universal DH (D10). Team count, season length and farm length are settings, so tests can run a small league (for example 8 teams, 40 games).
2. MLB cities, invented nicknames, all editable (L15). League names are placeholders.

**Liberty League.** East: Boston Lanterns, New York Skyliners, Toronto Northmen, Baltimore Stevedores, Tampa Pelicans. Central: Chicago Smokestacks, Cleveland Ironmen, Detroit Foundry, Kansas City Cattlemen, Minneapolis Loons. West: Anaheim Sunbirds, Houston Wildcatters, Dallas Wranglers, Seattle Foghorns, Oakland Redwoods.

**Frontier League.** East: Atlanta Peachtrees, Miami Flamingos, New York Empires, Philadelphia Bellringers, Washington Marshals. Central: Chicago Gales, Cincinnati Rivermen, Milwaukee Dairymen, Pittsburgh Forge, St. Louis Gateways. West: Arizona Scorpions, Denver Summit, Los Angeles Sunsets, San Diego Sailors, San Francisco Fogcutters.

**Fixed interleague rivals** pair one Liberty team with one Frontier team by shared or nearest city (New York-New York, Chicago-Chicago, Anaheim-Los Angeles, Oakland-San Francisco, Baltimore-Washington, and so on; 15 pairs, stored as data and editable).

3. **Parks (PLAN §11).** Each home club selects a permanent [park](park-visuals.md#30-parks) by ID for its major and farm games. The league uses the same 30 parks for each new save. Fence distances, wall heights, foul ground and elevation affect play through the physics. Surface settings stay the same. Each new game’s `GameConfig` records the park name and ID. Older games without a park name replay at Cedar Hollow with the recorded weather.
4. **Park test.** 1,000 average-player games per park. Parks differ by more than the noise. The run factors are shown next to MLB's for information only (Nathan, 2026-12-26: the band of 0.85 to 1.20 is removed). From 2023 to 2025 MLB's parks went from 0.83 (Seattle) to 1.25 (Denver) ([Baseball Savant](https://baseballsavant.mlb.com/leaderboard/statcast-park-factors?type=year&year=2025&batSide=&stat=index_wOBA&condition=All&rolling=3)).

### 2.2 The 162-game schedule (L2, L3)

Every team plays 52 series:

| Opponents | Games | Series |
| :--- | :--- | :--- |
| 4 division rivals | 52 | 3+3+3+4 each (13 games) |
| 10 other same-league clubs | 64 | 6 clubs x 3+3, 4 clubs x 3+4 |
| 15 other-league clubs | 46 | 14 clubs x 3, the rival 2+2 |

Check: 42 three-game, 8 four-game and 2 two-game series is 126 + 32 + 4 = 162 games. Every club is played.

**Home games, 81 each:** division 26 (7 home against two rivals, 6 against two), six-game clubs 18, seven-game clubs 14, interleague 23 (7 three-game series plus one two-game). Orientations come from an Euler tour of each opponent graph (every vertex has even degree). Each season everything reverses and the four seven-game clubs rotate. Rivals stay fixed.

**Build method (built 2026-12-14, `bb_league::schedule`).** The season is 52 rounds. In each round every team is in one series: a perfect matching of 30 teams. A league has 15 teams, so each round needs an odd number of interleague series. The 52 rounds are:

| Rounds | In each league | Interleague series in the round |
| :--- | :--- | :--- |
| 20 division rounds | each division plays two series and one club is left over | 3: the left-over clubs of a division play the left-over clubs of the division that holds their rivals |
| 30 league rounds | two divisions play each other, club against club; the third is free | 5: the two free divisions play each other |
| 2 rival rounds | none | 15: every club plays its rival, two games |

A club is left over in four division rounds (it meets the four clubs of its rival's division that are not its rival) and its division is free in ten league rounds (it meets the ten clubs of the other two divisions): 14 interleague series, plus the rival twice. Five division rounds and six league rounds hold all 120 four-game series and are four days long; in them a three-game series has an off day at the end. The other 39 rounds are three days and the rival rounds two: 165 days of play. Twenty league-wide off days go between rounds, evenly, so the season is **185 days and every club has 23 off days**. The module header has the full design.

- **Rivals must keep divisions together [C, build rule]:** the rivals of one division must all be in one division of the other league (any one). The data of section 2.1 does this. Rivals can be edited inside that rule; the generator refuses other pairings.
- **Order of rounds:** drawn from `ScheduleBuild` so that no two clubs meet in rounds next to each other and no club has more than four series in a row at home or away [C]. Three in a row was tried and no order was found in 20,000 attempts for some seeds.
- **Small leagues** (2.1 item 1) play a repeated round robin of three-game series (`small_season`).

1. The generator is deterministic: stream `ScheduleBuild` plus an attempt number, first valid attempt wins.
2. **The validator is the specification.** Valid means: 162 games and 81 home per team; exact counts per opponent group; never two games in a day; at most 13 days in a row [E]; 22 to 24 off days [E]; an odd interleague count in every round; balanced home and away per group. *Added in the build [C]:* the series lengths of each pair (3+3+3+4, 3+3, 3+4, 3, 2+2) with half hosted by each club; two seven-game clubs in each other division; one series for every club in every round; no two clubs in rounds next to each other; at most four series in a row at home or away.
3. Tests: 20 seeds pass (the most attempts a seed needed was 35); one seed gives the same schedule hash everywhere. The schedule is stored once made and never recomputed. `sim-cli league schedule --seed N --club K` prints one.

### 2.3 Season phases

1. **Preseason.** Set the 26-man roster, lineup, rotation and orders. No spring games.
2. **Regular season.** Each league day Nathan manages his game or uses Sim Today, Sim to Next Series, or Sim to a date. Other games run headless in parallel (PLAN §4.2). Trade deadline: league day 138 of about 185 (game 121) [E].
3. **Playoffs** (section 2.4).
4. **Offseason, six steps in order.** When Nathan makes the choices himself, each of his choices is saved when he makes it, and the whole winter is saved in one transaction at the end (section 12.1, B9):
   1. **O1** in this order: apply development (L9; ages go up), decide awards.
   2. **O2** retirements.
   3. **O3** re-sign: contracts ending this season expire (section 6.5).
   4. **O4** draft, 5 rounds (section 5.1).
   5. **O5** free agency, 5 rounds (section 6.6).
   6. **O6** cut down to roster limits; cap check. During O4 and O5 the contract limit is 51 (46 plus the 5 draftees) [E]; O6 enforces 46 and the 26/20 split. The cap holds at every moment.

**One league day:** CPU GMs and Nathan's auto jobs do roster work; the day's games run; results and load merge at the day barrier; the day commits in one transaction (section 9.5).

### 2.4 Playoffs, tiebreaks, awards

1. **Playoffs (L4).** Per league: division winners are seeds 1 to 3 by record, the best other team is seed 4. Division Series, best of 5 (1 v 4, 2 v 3); League Championship, best of 7; Championship, best of 7. No byes. One game a day, one off day between rounds, home field 2-2-1 and 2-2-1-1-1 [E]. About 33 games [E].
2. **Tiebreaks.** Head-to-head, then run difference, then a keyed draw (`TieBreak`, section 4.6). No tiebreak games. The draw orders a list (standings, draft order) and decides no game event, so it does not touch D1.
3. **Awards (L14),** per league: MVP, Pitcher of the Year, Rookie of the Year, Gold Gloves by position, each a formula on run value from the logs (written at build step B8). A history page keeps champions, awards, records, transactions and a Hall of Fame.

---

## 3. Rosters and the farm

### 3.1 Roster rules

1. **Active: exactly 26 on game days. Farm: up to 20.** At most 46 contracts per club (51 during O4 and O5, section 2.3), 1,380 rostered league-wide.
2. **Role shape.** A club's 46 are 23 pitchers and 23 hitters by generated role at full strength. The rules that must hold: at least 21 of each role among the 46; 11 to 15 of each role on the active 26; at least 8 of each role on the farm (so it can field a game). The 46-contract limit never bends. If a club breaks the shape it must trade or cut to fix it; it may sign a minimum-salary free agent only into a free contract slot. Trades and cuts that would break the shape are refused (section 7.4).
3. Moves between active and farm are free and instant, with one rule: **a player sent down cannot be recalled for 10 league days** [E]. The return day is stored on his roster row.
4. **No position eligibility.** Anyone plays anywhere (shifts are allowed, D16); physics shows the cost. D17 applies to relievers as in any game. No injured list until D18.
5. Each club and farm club keeps two batting orders, one against right-handed starters and one against left-handed starters. They share eight fielders, one DH and the rotation. The opposing starter's throwing hand after rest checks selects the order when the game is set up. A pitching change leaves the order in place. The manager follows these standing orders in played and simulated games, including the playoffs. See §3.4 for the lineup and §3.3 for pitcher use.

### 3.2 Farm league (L12)

1. One farm club per team: a separate 30-club league with its own standings and stats, and no playoffs.
2. **60 games per club**, 20 three-game series against 20 different clubs, 900 games a year. Thirty is even, so each farm round is a perfect matching and nobody sits idle.
3. **Build method.** The circle method splits the 30 clubs into 29 rounds in which every pair meets once. A seeded permutation (`ScheduleBuild`, with the season) picks 20 of them. Home sites come from an Euler tour of the 20-opponent graph (every vertex has even degree 20), giving 10 home and 10 away series. Farm round `r` (0 to 19) starts on league day `floor(r x 185 / 20)` [E] and lasts 3 days. **Validator:** 60 games and 30 home per club; 20 distinct opponents; every round a perfect matching; one game per club per day. Same-seed hash test as for the big-league schedule.
4. Farm games are full-physics games (D3) through the same `bb_game` call. Nathan may watch or manage any. Farm length is a setting, so 60 can be cut if measured speed requires it.

### 3.3 Fatigue across days

1. Each player has one `load` record shared across levels, so a pitcher called up carries his fatigue.
2. It holds pitches in each of the last 5 days, consecutive days pitched, recent catcher innings and sprint load, and a running physical-load total for D18. Each game receives it at first pitch and returns it updated; between days the league's overnight recovery step applies each player's `Recovery` attribute. No dice.
3. At 162 games [E]: a 5-man rotation gets 4 or 5 days' rest and about 32 starts each; relievers can work six straight days; a backup catcher starts 35 to 45 games. Farm starters work in a 5-man rotation (about 12 starts each in 60 games); a farm regular bats about 240 times.
4. **Built 2026-12-15 for pitchers** (`League::arm_load`, agent-models §2.5). The record is derived, not stored: each game's log gives every pitcher's outing (day, pitches, effort from each pitch's release speed against his `ArmSpeed`), kept in `League::arms` in day order. On the morning of a game day his load is the season's outings less each night's recovery (`Recovery` grade), his pitches on each of the last five days and his days in a row. A reload rebuilds it from the stored logs, so it needs no table and no schema change. The season starts rested. Not yet: catchers' innings, sprint load and the D18 total in the save (the game keeps `ArmLoad::total_effort`).
5. **Emergency relief (2026-12-16).** A farm club with eight pitchers has only three regular relievers after setting aside its five starters. At either level, the other four starters can pitch in relief if they are outside today's lineup. The manager keeps them out of his planned bullpen. In extra innings, at fatigue 1.2 or at 120 pitches, he can use a tired reliever, then a spare starter once every regular reliever has pitched. The manager keeps the last spare for an open spot on the mound or a pitch limit (120 pitches, or 100 for a reliever about to start another inning). A spare can cover several innings under the long reliever's rules. His work counts toward his next start just like any other outing. See [manager decisions](agent-models.md) and the [two-season check](calibration/2026-12-15-league-long-test.md).
6. **Days off for regular hitters (2026-12-26, #964, `bb_league::rest`, [note](calibration/2026-12-26-days-off.md)).** On the morning of a regular-season game each of a computer club's nine has a chance of a day off: 6 to 16% by his place in the batting order, for a catcher 10 to 34%, more in a day game after a night game. The chances are those of healthy MLB regulars. Three men at most rest in one game. A man from the bench of the same part of the field plays for him and bats last. **Nathan's club rests nobody by itself**, because its orders are his. Nobody rests in the playoffs, in a practice game or on the farm. The standing orders do not change. The save's `meta` key `days_off` holds the last day played and Nathan's club on that day, so that its games can be built again. A last day from before this rule is built again without days off.

### 3.4 Auto switches (L5)

Nathan's auto (assistant GM) switch is separate for each of these seven front-office jobs: (1) lineup and standing orders, (2) call-ups and send-downs, (3) the re-sign step, (4) the draft, (5) free agency, (6) trades (answering and proposing), (7) roster cleanup and farm fill (O6). Each runs the same code as the CPU GMs (section 7.2). Whether he manages or sims each game is a separate daily choice. The settings are stored in `league_config` (9.3 item 15).

**Jobs 3, 5 and 7, the winter (2026-12-25, #327).** Each has its own switch (`Office::auto_contracts`, `auto_signings`, `auto_cuts`; all off at first), beside the older ones for jobs 1, 2, 4 and 6. A job that Nathan gave away is done by the code of the CPU GMs, and `League::winter` stops only at his own steps. With all three given away he gets the club of the plain offseason. *Build rule [C]:* the first step always waits for him, also when the contracts are his assistant's job. It shows whom the assistant keeps, and going on closes the trades, the draft board and the switches for this winter. If it did not wait, he could look at the draft and then change his board. When he starts the next season without his own off-season, his front office does all three jobs, as before.

**Job 1, lineups (2026-12-17; scouted 2026-12-22).** Pick the best player by Value at each field position and the best remaining bat for DH. Fill a missing position with the best remaining hitter by Value. On a short farm roster a spare pitcher can bat. Rank those nine twice by projected batting runs, highest first, with lower player ID breaking ties. Use batting grades, the side the hitter takes against that arm, and his batting results against that hand at this level ([stats-engine-spec §8.3](stats-engine-spec.md#83-manager-decisions)). When scouting fog is on, automatic lineups, the active 26, farm lineups, and split re-ranking read each club's scouting view (`Lens`) instead of true ratings. A new league starts on grades and hands. A trade or a move between levels rebuilds the affected clubs from this season's splits. The offseason uses the year just played.

Swapping two starting hitters changes only the batting order for the specified pitching hand. A bench replacement takes the outgoing player's place in each order. Exchanging field positions, including DH, leaves both batting orders intact. The rotation is shared. Orders stand until edited or rebuilt.

---

## 4. Player generation

Truth is stored in physical units (m/s, mrad, s, cm, rpm, kg). A grade is a display (agent-models §1.2). The generator is built and tested first, alone (L20).

### 4.1 The recipe, in order

1. **Position first.** Role shares [E]: pitchers 50% (30% starters, 20% relievers); hitters 50%: catchers 8.5%, shortstops 6.5%, second and third basemen 6.5% each, center and right fielders 6.5% each, first basemen and left fielders 4.5% each. These match the 23 pitchers and 23 hitters of each club (section 5.6) and keep the catcher supply (about 130 catchers league-wide). Position sets averages (for example measured `ArmStrength` by position, agent-models §10). It is a label and a set of means, not a rule on the field.
2. **Age and origin.** A draftee is 18 to 22; origin picks the name pool (data-formats §2.4).
3. **Hands.** Reuse data-formats §2.4 step 4 (`THROWS_LEFT` by position, batting side from throwing hand).
4. **Body.** Height and mass drawn together around position norms. Taller: more extension, bigger zone (D11). More mass: more `BatSpeed` and `ArmSpeed`, less `Speed` and `Agility`. Correlation about 0.4 [E], so compact sluggers and lanky runners still occur.
5. **Six talent families**, each a linked normal draw:
   1. Power: `BatSpeed`, `ArmSpeed`, `ArmStrength`, `SpinCapacity`.
   2. Quickness: `Speed`, `Acceleration`, `Agility`, `QuickHands`.
   3. Fine control: `Command`, `BatControl`, `Timing`, `Adjustability`, `Hands`, `ArmAccuracy`, `Transfer`, `Blocking`, `DeliveryTime`.
   4. Seeing: `Vision`, `SpinRecognition`, `Reaction`, `Anticipation`.
   5. Baseball mind: `Discipline`, `PitchCraft`, `ReadSkill`, `JumpRead`, `BaserunningIQ`, `FieldingIQ`, `Composure`, `Adaptation`.
   6. Durability: `Stamina` (pitchers only), `Recovery`, and the hidden `tissue_tolerance` (D18, made now, unused).

   Each attribute is `z = 0.5 x family draw + 0.87 x own draw` [E] (within-family correlation about 0.25). The two family draws, Power and Fine control, correlate at -0.25 [E] (about -0.06 between single attributes): raw power tends to come with less precision. `Height`, `Mass`, `Extension` and `ArmSlot` come from the body step. Value = position mean + `sigma_pop x z` + archetype nudge, using agent-models §10. Draws are truncated at 3 standard steps by rejection (data-formats §2.4 step 5).
6. **Archetype.** About half lean to a type (slugger, contact hitter, burner, glove man, power arm, command lefty, sinkerballer) by half a grade step.
7. **Arsenal and stance.** Everyone has a fastball suited to his arm slot. Starters get 3 to 5 pitches, relievers 2 or 3. No two-way players. `StanceStyle` (D23) comes from frame and archetype.
8. **Traits (L13).** 0 to 2 of Winner, Loyal, Starter (section 6.6): 35% none, 45% one, 20% two [E].
9. **Names and number** from the pools, unique league-wide, enough for 1,550 live players and 20 or more classes. *Shirt numbers since 2026-12-27 (`shirts.rs`):* each player asks for a number that real men of his position wear, counted on MLB's 26-man rosters of 10 August 2022 to 2026 (`analysis/league/jersey_numbers.py`). Tables: pitchers, catchers, corner infielders, middle infielders, outfielders. If a teammate has it, he gets the nearest free one. Nobody wears 42. The player's stored byte is still the even draw from 1 to 99, so old saves read as before; a league from before this gets the new numbers once, before its next game or offseason (`Save::give_real_numbers`). The last day played still replays with the old ones, and a managed game that waits keeps them until it is over.

### 4.2 The potential blueprint (L9)

At creation the generator also builds the career. For every attribute it stores:

1. His **peak value** (the draw above).
2. A **gap** `G` below peak at age 18. Mean gaps in grade points (10 is one standard step): body 15, skill 20, mind 22 [E], each scaled by a per-attribute draw `k` of 0.6 to 1.4 [E]. A draftee older than 18 has already closed part of it (section 5.3).
3. Two whole-player timing traits: **Bloom** (peaks up to 2 years early or late) and **Longevity** (declines faster or slower).

Nothing is rolled after this. "Potential" on screen is a scout's reading of the peak values. Busts and late bloomers have honest causes: a scout's misreading, an early peak, years on a bench, or loud tools hiding a weak quiet skill.

### 4.3 Anchors and calibration

1. **Grade 50 is fixed** to agent-models §10 means and sigmas and never re-centered. A 60 means the same value in year 1 and year 30, so drift shows. The generator replaces the interim `BatSpeed` draw of data-formats §2.4 step 5 for league games, using the same anchors.
2. **`Discipline` above 50 is capped at honest** (settled in B0, 2026-12-14, as recommended): a batter at grade 50 or above judges the zone honestly (`c_D` 1, `b_D` 0) and gains nothing more; below 50 he blurs and leans to "strike" (agent-models §10). The league's mapping to the game (`bb_league::game_spec`) and Value apply the cap. Without it a high grade leaned to "ball", which broke "more is never worse".
3. **Anchors still missing.** Agent-models §10 has no row for `Recovery` or `tissue_tolerance`, and `Stamina` only for starters (95, sigma 12) and relievers (30, sigma 6), which the generator uses by role. B0 adds rows for the other two, with grade-50 values from the B1 fatigue model; until then they are drawn at sigma 10 grade points around a placeholder mean.
4. **A hard swing costs contact, and contact skills show in part** (2026-12-26, issue #909, [note](calibration/2026-12-26-hitters-apart.md)). The mapping to the game takes 0.7 of the §10 step of the contact skills, and 0.4 of a grade from the swing's skills for each grade of `BatSpeed` above 50. Without it one man could have everything, and 36 men hit 40 home runs in a season (MLB 4 to 7).
5. **Playability envelope (PLAN §13.1).** A varied league will move runs, strikeouts and walks. Tuning happens only through these distributions.

### 4.4 B0 exit gate

1. Distributions, position averages and family correlations match agent-models §10 and calibration-targets.
2. A 30-team population plays 1,000 games inside the Tier B envelope (runs, K%, BB%, HR%, fastball and exit speed).
3. "More is never worse" (PLAN §13.2) holds with varied players, and the same seed gives the same players byte for byte.

### 4.5 Identity and ids

`PlayerId` (u32) is assigned in creation order and never reused (data-formats §2.1). True attributes and the blueprint are separate rows from the `player` row.

**Game ids (proposal to append to data-formats §2.1).** `GameId = season x 100000 + n`: regular-season big league `n` 1 to 9,999 in schedule order, playoffs 10,000 to 10,999, farm 50,000 to 59,999.

### 4.6 Random streams (fits data-formats §2.3)

The key is `(game_seed u64, play_index u32, agent_id u16, purpose u16, sub_index u32)`. The league reuses the Philox generator and layout:

1. `game_seed` = `derive(league_seed, 0x4C454147)`, a stream seed that cannot equal a game seed. `season_seed = derive(league_seed, season)` and `game_seed = derive(season_seed, game_id)` (PLAN §4.2).
2. `play_index` is the subject (a `PlayerId`, `TeamId`, season or virtual year). `agent_id` is a facet (an attribute index, a `TeamId`, 0xFFFF for the public view, or a round). `sub_index` is the draw number.
3. **`ScoutError` key:** `play_index` = `PlayerId`, `agent_id` = `TeamId` (0xFFFF is the public view), `sub_index` = attribute index. `derive(parent, child)` is the existing `bb_math` function that PLAN §4.2 uses for seeds; the league adds only the child values shown here.
4. New purposes, **256 to 511 reserved for the league**, append-only, never reused (data-formats §2.3, §8): `PlayerFrame` 256 (role, age, origin, hands, body); `PlayerAbilities` 257; `PlayerBlueprint` 258 (gaps, Bloom, Longevity); `PlayerIdentity` 259 (names, number, traits, arsenal, stance); `ScoutError` 260; `ScheduleBuild` 261; `ParkCreate` 262; `TieBreak` 263; `Bootstrap` 264; `CpuTieBreak` 265; `GmPersonality` 266 (L28: `play_index` = TeamId); `Chronicle` 267 ([league-history](league-history.md)); `ManagerStyle` 268 (§7.3 item 5); `DayOff` 269 (§3.3 item 6: the subject is the PlayerId, `play_index` is the league day).

There is no stream for development, retirement, injury or morale (D1). **No RNG state is ever saved**; the generator is counter-based.

---

## 5. Careers

### 5.1 Amateur pool and draft

1. One draft each offseason (O4). The class is made then: about 270 players aged 18 to 22 (age in the season about to be played), all origins together.
2. **5 rounds, 150 picks.** Order is the reverse of the record across both leagues: non-playoff clubs worst to best, then the 4 first-round playoff losers, the 2 League Championship losers, the Championship loser, the champion. Same order every round [E].
3. A pick signs automatically on the rookie deal (section 6.3) and joins the farm. If a club lacks cap room for the minimum salary, it cannot pick.
4. **Prospects have no stats** (D3). Nathan sees exact measurables (fastball, bat speed, sprint speed, arm; L10) and ranges for everything else.
5. **Undrafted prospects are discarded** [C]. The free-agent pool is fed by cut players and unsigned veterans. Flow check: 1,380 players with careers near 9 years means about 150 leave a year, the size of the draft.

### 5.2 Development (L9)

Run **once a year at O1**, shown as a report ("ArmSpeed +2, Command +4"). Nothing changes during the season.

1. **The formula (closed form, no randomness).** For one attribute, with age `x` in the season just played, family constants from section 5.3, and the player's `Bloom` `b` (years, -2 to 2):
   1. Climb progress `r(x) = clamp((x - b - 18) / (A - 18), 0, 1)`.
   2. Scheduled gain from `x` to `x + 1`: `up = G x (r(x+1) - r(x))`.
   3. Scheduled loss: `down = d_f(x + 1 - b) x Lon`, where `d_f` is the family's yearly decline in grade points (section 5.3) and `Lon` is his `Longevity` (0.7 to 1.3).
   4. New value (grade points) = old value + `up` x `m` - `down`. The multiplier `m` is `0.6 + 0.4 x share` [E] for ages 25 and under, and 1 above. A regular (share 1) gets all of `up`; one who mostly sat gets 60%. The shortfall is never made up, so his real peak ends lower. Decline ignores playing time.
   5. Grade points convert to physical units with the attribute's anchor (agent-models §1.2: `sigma_pop / 10` per point for "more is better" values, `rho^(-points/10)` for noise and time values). A draftee's value at age `a0` is `P - G x (1 - r(a0)) - down` accumulated to `a0`, so the first stored value is exact.
   6. **The club** (2026-12-28, #966). The multiplier `m` is also multiplied by `1 + CLUB_SPREAD x level / 2`, where `level` (-2 to 2) says how well the club he played for develops young players and `CLUB_SPREAD` is 0.15 [E]. The same number of clubs is at each level. The levels are drawn once from the league's seed (`develop::teaching`, stream `ClubTeaching`). Nathan's club and a free agent have level 0. The Front office shows each club's level. A player who spends his young years at a good club can end above his blueprint's peak, and at a bad club below it; the blueprint itself does not change. A league from before this change has level 0 for all clubs. Why and how large: [note](calibration/2026-12-26-clubs-apart.md#9-some-clubs-teach-better-than-others).
2. **Share** (0 to 1) adds the two levels, each measured against that level's club games:
   1. Hitter: plate appearances over 2 per club game (324 big league, 120 farm).
   2. Pitcher, starts: over one per 7 club games (23 big league, 8.6 farm).
   3. Pitcher, relief appearances: over one per 4 club games (40 and 15). The two are added: a club holds 14 pitchers made as starters and has 10 rotation places, so four of them work in relief.
3. **The report** (2026-12-24, #188). Each winter's report is kept in the save: the club each player played for, his share and each change in hundredths of a grade point (`League::development`; table `development`, one row for each finished season, with its own seal). The first off-season makes the table, so the save version is unchanged and an older save has no report of its past winters. The Hub shows My club's own players on the My club page, in whole points. It shows the changes, never the grades or the potential.
4. Counts come from event logs (PLAN §4.3). **Training Focus (L19, later):** one focus per young player (command, power, discipline, defense, a new pitch) shifts a fixed share of the year's `up`. No randomness.

### 5.3 Aging families

Constants per family [E, estimates, not sourced measurements]: `A` is the age the climb ends, `H` the years held, then the yearly decline `d_f` in grade points. These groups are separate from the generation families of section 4.1.

1. **Body** (`Speed`, `Acceleration`, `Agility`, `ArmSpeed`, `ArmStrength`, `SpinCapacity`, `BatSpeed`, `QuickHands`, `Stamina`, `Recovery`): gap about 15 at 18; `A` 25 (foot speed earlier, bat speed later), `H` 3; then `d` = 1 to age 31, 2 to 35, 3 after. For a pitcher about a quarter mph a year, then a half.
2. **Skill** (`Command`, `BatControl`, `Timing`, `Adjustability`, `ArmAccuracy`, `Hands`, `Transfer`, `Blocking`, `DeliveryTime`): gap about 20; `A` 27, `H` 4; then `d` = 1.
3. **Mind** (`Discipline`, `PitchCraft`, `ReadSkill`, `Anticipation`, `JumpRead`, `BaserunningIQ`, `FieldingIQ`, `Composure`, `Adaptation`): gap about 22; `A` 31; no decline.
4. **Seeing** (`Vision`, `SpinRecognition`, `Reaction`): gap about 15; `A` 26, `H` 5; then `d` = 1.
5. Not aged: `Height`, `Mass`, `Extension`, `ArmSlot`, hands, `tissue_tolerance`.

### 5.4 Retirement

No retirement roll. A player retires if (1) he is unsigned for a full season; or (2) he is 35 or older, his contract ends, and his Value is below a typical farm player's [E]. There is no age limit (L24). **A retirement voids any contract years left, with no dead money** [C]; the cap room returns at once. A drafted player who has not debuted holds an unclocked deal that renews each season at the minimum until his debut (section 6.3).

### 5.5 Staying level over decades

New classes come from fixed physical targets. A long unattended run must keep league fastball speed, bat speed, sprint speed, runs, K% and BB% flat; if not, adjust class averages (PLAN §13.2).

### 5.6 Bootstrap and the startup draft (L16)

The starting league is the year after a history nobody watched, built with the same career code.

1. Generate **40** virtual classes of about 270 (10,800 blueprints). Each class's top 150 by public Value turn pro. *Build change, 2026-12-14 (L16 said about 20; owner to confirm):* with 20 classes the pool of 1,530 fills only in year 10, so the first ten classes never competed for a place and the league started with too many players aged 31 to 34. With 40 classes every live player has faced a full pool, and the age profile is smooth (most players 23 to 29). The cost is about 0.1 s.
   - *Build change, 2026-12-25 (#315, #319):* the **last 12** of the 40 years are real offseasons. The pool of item 2 is drafted to clubs (item 4), and `offseason::turn_over` runs their winters with general managers and money, with no games. Hitters in a lineup of the club or of its farm club, and all pitchers, have a full share. Before this change the league started with players of 28.3 years, and the clubs' own rule brought them to about 26.5. Now it starts at 26.7. The startup of 30 clubs takes about 1 s. The two clubs of a practice game that belongs to no league leave the 12 winters out, because no season follows; their players and games stay the same. See the [note](calibration/2026-12-25-league-startup-ages.md).
   - *Build change, 2026-12-26 (#966):* **the clubs of the last winter are the clubs of Season 1**, with their contracts. Until then item 4 drafted all players again just before Season 1, and that made the clubs nearly equal: they needed three or four seasons to come apart. In each of the 12 winters the weakest club picks first, and the general managers see players through the league's scouting fog. So a new league has good and bad clubs, and Nathan's club can be either. No rule holds a strong club back. In the first full season the clubs were farther apart on paper, but not in wins (spread .054, MLB .071 to .080). See the [note](calibration/2026-12-26-clubs-apart.md#6-a-full-season).
   - *Build rule [C], 2026-12-14:* every "best by Value" in this section is taken **within each role**, in the club shape of item 4 (the top 150 of a class, the 1,380 with full playing time, the pool of 1,530). The first Value weights do not put pitchers and hitters on one scale, and a plain "best by Value" filled the pool with pitchers (1,170 of 1,530). The snake draft picks by Value above the replacement level of the role. B5's fitted Value can remove this rule.
2. Each virtual year, every pro ages once with the normal code, with assumed share 1.0 if his Value rank is in the top 1,380, else 0.6 [E]. Apply the retirement rules and cap the pool at the best 1,530 [E].
3. After the last winter each club keeps its 46 players, and the others form the free-agent pool. (Only if there are no winters, or a winter cannot be done, the draft of item 4 makes the clubs of Season 1.)
4. **Snake draft**, before the 12 winters: 46 rounds of 30. Each club's shape is 23 pitchers and 23 hitters: 4 catchers, 2 first basemen, 3 second basemen, 3 third basemen, 3 shortstops, 2 left fielders, 3 center fielders and 3 right fielders. Each pick is the best Value available at a position still needed. When scouting fog is on, each club drafts from its own scouting view (with pre-club exposure and public replacement levels); leftover free agents are ordered on the public view. Nathan's club is drafted the same way (a human startup draft is a later option). *Build rule [C], 2026-12-25:* when few players of a role are left, only the clubs that still need them to field a side can take them.
5. **Contracts:** each player keeps the contract that the winters gave him, so payrolls differ (about $41M to $99M). Without winters: salary by rank price (section 6.7), length staggered from 1 to the player's maximum. The three youngest virtual classes hold rookie deals: those on the opening-day active 26 start their clock, those on the farm have an unstarted clock.
6. Each club's active 26 are its best by Value within the shape (using its scouting view when fog is on). All start with **blank career stats**, since no game was played (D3). Every club must be cap-legal.

---

## 6. Money and contracts

### 6.1 The hard cap (L6)

1. **$100M per club.** No move may exceed it. The cap counts all 46 contracts plus dead money.
2. No revenue, cash, salary floor or luxury tax. Under an equal cap revenue cannot change what a club may spend, and a revenue fund snowballs.
3. **No proration.** A contract year counts in full against whoever holds the player; a mid-season trade moves the whole year.
4. A full organization at the minimum costs $23M [E]. Later (L19): staff departments ($0, $3M or $6M each [E]) paid from the same cap.

### 6.2 One contract type

1. Flat salary, 1 to 5 years, fully guaranteed. No options, bonuses, no-trade clauses or arbitration.
2. Minimum $0.5M, maximum $20M [E].
3. **Maximum length by age:** under 30, 5 years; 30 to 32, 4; 33 and over, 2 [E].

### 6.3 Rookie deals (L8)

1. A drafted player signs automatically at the minimum salary.
2. **His 3 contract years start at his big-league debut:** the first game day he is on the active 26 **of a club that plays a big-league game that day** (a club's off day and a farm game do not count; a playoff game does; issue #23, item 6). The debut season is year 1 in full, whatever the date. Years 2 and 3 follow.
3. Before debut he is paid the minimum and no clock runs (`clock_start_season` on the contract is empty). The unclocked deal is one year long and renews at the minimum each season until he debuts. If he is cut before debut, dead money is half of that one year. After year 3 he goes to O3, then the market.
4. **Guard (L22):** if he has not debuted, his clock starts by itself at the start of his 4th season in the organization (counting his draft season as season 1), whether or not he is on the active 26.

### 6.4 Cutting a player (L7)

1. Any club may cut any player at any time. He enters the free-agent pool.
2. **Half of what he is still owed stays on the cap**, charged in each year it was owed. Owed means every contract year not yet finished, the current one included. A mid-season cut halves the current-year charge and leaves 50% of each later year.
3. Dead money is stored by year (`dead_money`). A club could cut an overpaid veteran and re-sign him at a lower ask; the bar against it is added only if the all-CPU test shows abuse (L27).

### 6.5 Re-sign step (O3)

1. Each club sees its own expiring players. Each asks his own club the same as the market (no re-sign discount, L25); a Loyal player asks 10% less.
2. One turn each: yes or no, at his ask and a length up to his maximum. A "no" sends him to the pool, where his old club competes like any other.
3. The assistant does it when the switch is on (L5).

### 6.6 Free agency (O5) and traits (L13)

1. About 150 to 200 players reach the market each winter. Each shows an ask and a maximum length.
2. **Five rounds.** Every club may offer. At the end of a round, players are resolved in order of public Value rank. A player takes the acceptable offer with the most total money (salary x years). Ties go to the higher salary, then his trait preference, then `TieBreak`. An offer is acceptable if it meets his ask for that club. An offer from a club that no longer has cap room or a contract slot is void.
3. A player unsigned at a round's end lowers his ask 10% [E].
4. After round 5, unsigned players stay in the pool. Any club can sign one at his last ask, with no bidding. One unsigned for a full season retires. A player a trade cuts during the season has not been unsigned for a full season: he stays in the pool, takes part in free agency that winter, and retires only if he is still unsigned a whole season later (issue #23, item 4; `League::pool_since`).
6. **Traits** (fixed at creation; each changes the club-specific ask by 10% [E]):
   1. **Winner:** 10% less from a club that won 55% or more last season, 10% more from one at 45% or less.
   2. **Loyal:** 10% less from his own club.
   3. **Starter:** 10% less where no player at his position has a higher Value, 10% more where one does.
7. Traits change prices only, never the physics (D1).

### 6.7 Rank-based asking prices

1. A player's ask comes from his **rank** by Value on a **public scouting view**, the same for every club (`ScoutError` with team 0xFFFF). Salaries cannot inflate and the scale survives changes to the sim.
2. Starting bands [E]: ranks 1 to 30 $15M; 31 to 150 from $10M down to $5M; 151 to 375 from $4M to $2M; 376 to 780 from $1.5M to $0.5M; below that the minimum. **Within a band the ask falls linearly with rank**, rounded to $0.1M.
3. **The scale must be calibrated.** The earlier draft bands (top 30 at $18M and so on) summed to about $3.9B for 1,380 players against a league cap total of $3.0B. The shipped scale comes from a test: asks for the 1,380 rostered players sum to about 90% of the cap total (about $2.7B) [E]; the bands above do. The curve is versioned and reviewed after the first 50-season run.

---

## 7. Trades and CPU GMs

### 7.1 One Value number

1. **Value is fitted from the sim's own results.** Nobody can know in advance what a point of bat speed is worth against a point of vision. The weights are measured: 3,124 games of three leagues, run value against the exact grades the players had ([the note](calibration/2026-12-25-value-weights.md)). They were measured again on 2026-12-26, after fast fielders stopped gaining too much ([#801](calibration/2026-12-26-fielders-speed.md)), and again the same day, after a hard swing began to cost contact ([#909](calibration/2026-12-26-hitters-apart.md)). A hitter has a bat, legs and a glove **at his position**: the same skill counts more at shortstop than at first base. An attribute the sim ignores gets no weight, so a dead attribute earns no salary.
   - *Build rule [C], 2026-12-25 (#317):* the weights are **not** refit in each league at O1, as this section first said. A fit to one league predicts another league no better than the fit to all of them, and the game is the same in every league. They are measured again when a change to the game changes what a skill is worth.
   - *Build rule [C], 2026-12-25 (#317):* a hitter's runs count 0.44 in his Value (0.30 before #909 and 0.40 before #976, which brought hitters closer together). In plain runs our hitters differ about three times more than our pitchers, and no pitcher would be among the 375 best paid. With this scale the pitchers keep about the part of all asking prices that they had (about a third).
   - The two clubs of a practice game still go by the first weights (`ValueModel::practice`), because a saved play opens its game again from its seed.
2. Value includes a position adjustment (a hitting shortstop beats a hitting first baseman). Park fit is later.
3. Weights are league-wide facts, the same for every club. A GM applies them to a player only through a scouting view.
4. **Trade worth** = projected Value over remaining years, in dollars, minus salary, using public aging curves (never the player's own blueprint). A bad contract has negative worth.

### 7.2 Fair play for CPU GMs

1. CPU GMs read **scouting views only** (section 8), as agents never get world types (PLAN §4.1). A source-scan test in the style of `exec_isolation.rs` (agent-models §1.1) fails the build if GM code names a true-attribute type.
2. Same cap, roster limits and 10-day rule; no hidden bonuses (clubs differ in how well they develop young players, section 5.2 item 1.6, but the levels are shown and Nathan's club is average). Difficulty changes only trade margin and scouting quality (`bb_league::scout::Difficulty`: `Easy` 0.5x, `Normal` 1.0x, `Hard` 1.5x scouting half-widths via `FogConfig::for_difficulty` / `Difficulty::fog` / `FogConfig::scaled`). Nathan's seven auto switches (section 3.4) run the same code.

### 7.3 Modes and daily work

1. At the start of free agency and at the deadline each CPU club picks a mode from its roster's Value against its league: **Contender** (70% now, 30% future), **Balanced** (50 and 50) or **Rebuilder** (25 and 75) [E].
2. **Daily:** keep 5 starters, 7 or 8 relievers and 2 catchers, and on the bench a spare infielder and a spare outfielder (2026-12-26, for the days off of §3.3 item 6); promote a farm player who clearly beats the big-leaguer; keep prospects under 22 down unless plainly better; obey the 10-day rule.
3. **Free agency:** offer when Value covers the ask, weakest positions first, from round 1. **Draft:** best available on the club's board. The board ranks each prospect by what he is worth over his rookie deal, as a trade does (2026-12-27, #967; see §12.1, B6, *Draft picks in trades*). A role that is short in the league raises that worth, so the draft fills it.
4. **GM personality (L28).** Each CPU club gets one personality at league creation (stream `GmPersonality`, section 4.6), stored in `gm_state` and shown on the club page. A personality is a small set of fixed multipliers [E] on the one shared GM logic; it changes what a GM likes and how he spends, never the rules, the cap, or what he can see (section 7.2). Starting set, from Nathan's list:
   1. **Big spender:** uses up to the full cap and offers above a player's ask to win him.
   2. **Cheapskate:** keeps payroll near 80% of the cap [E] and offers only at the ask.
   3. **Youth builder:** counts future Value more (as a Rebuilder does), and plays prospects sooner.
   4. **Veteran builder:** counts this season's Value more and discounts players under 25.
   5. **Pitching first:** adds 15% [E] to his worth for pitchers.
   6. **Speed first:** adds 15% [E] to his worth for hitters with top sprint speed.
   7. **Power first:** adds 15% [E] to his worth for hitters with top bat speed.
   8. **Balanced:** no lean.
   Nathan's assistant GM (the auto switches) uses Balanced unless he picks another. The all-CPU and greedy-trader tests of section 7.6 run with personalities on.
5. **Field managers (2026-12-24, #198).** Each club also has a manager with one of seven styles (agent-models §7), drawn at league creation (stream `ManagerStyle`, every style with the same chance), shown under Front office, Managers. Nathan can give his club another one at any time (`Save::hire_manager`; `meta` key `played_by_<club>` keeps the one who managed the last day, so that its game can be built again; `meta` key `managed` says that the last day had managers, and a last day from before them is built again without them). He is no part of what a general manager weighs. Farm clubs use the common calls.
   **Who they are (2026-12-26, #776, `bb_league::skipper`, [note](calibration/2026-12-26-manager-changes.md)).** Each manager has a name, an age, a style and a record of wins and losses. Each winter a club can lose its manager, with a chance from its record and his years there, fitted to the big leagues from 1998 to 2018. The next one is, 68% of the time, the free manager with the best record, and else a new man of any style. Nobody waits for a club longer than five seasons, or looks for one from the age of 68 [E]. **Nathan's club never changes its manager by itself.** He hires a style (the best free manager of it, or a new man) or one free manager by name. The Managers screen shows every man and those without a club, and the news tells the winter's changes. Saved in the tables `skipper` and `skipper_change`; a save from before them gets its managers from the league's seed, with the seasons played so far on their records (its key `league_config` `manager_<club>` still gives the style that Nathan chose). In a league with a history, the managers of its last year are those of Season 1.

### 7.4 Trades in version 1 (L11)

1. Players and picks of the next draft, up to 3 per side. No cash or retention. Afterward both clubs must be under the cap and at no more than 46 contracts. Rookie clocks travel with the player.
2. Open from preseason to the deadline, and from the end of the playoffs to the next preseason.
3. Three aids on a two-column screen:
   1. A **verdict** from the other GM: No, Close (within 10% of acceptable) or Yes, with a one-sentence reason.
   2. **"What would it take?"**: the smallest addition from your tradable players that makes it Yes, or "nothing you own would do it".
   3. **"Shop Player"**: 2 to 4 real offers for one player from the other 29 clubs.
4. **Rejection reasons**, a short fixed list: not enough value, no cap room, no roster spot or role shape (section 3.1), already deep at that position, would take on a bad contract, outside the window, already answered this week.
5. **Picks of the next draft are tradable** (L11; built 2026-12-25, #325, after the greedy-trader test of section 7.6 passed with picks). Picks of later drafts are not. See §12.1, B6, *Draft picks in trades*.
6. CPU clubs trade with each other, each weighing at most 3 ideas a week [E]. One offer a week to Nathan at most (a switch turns it off). (Both built; see §12.1, B6.)

### 7.5 Anti-exploit rules

1. **10% margin.** The CPU accepts only if it gets at least 10% more value than it gives, so a round trip loses.
2. **Steep value.** One star is worth more than three good players. Each incoming player is judged against the worst player he would displace, so a player no better than the backup adds nothing. Bad contracts have negative worth (section 7.1).
3. **Position need:** +15% for a glaring hole, -40% for a redundant player [E].
4. **Fog pricing.** When buying, the CPU prices a player at the low end of its scouting range, so Nathan cannot dump prospects he suspects are weak.
5. **Repeat asks.** The answer to a given offer on a given day is fixed.

### 7.6 Required tests

1. **All-CPU league, 50 seasons:** a level talent pool, steady legal payrolls. The best club's win rate over 10 seasons is shown next to MLB's for information only (Nathan, 2026-12-25: the .580 limit is removed).
2. **Greedy-trader bot, 10 seasons,** trying every trade and free-agent loophole. Fail if its trade surplus (in true value) is positive in most seasons. Its win rate is shown for information only (Nathan, 2026-12-26: the limit of .040 above the league for three seasons is removed, because luck alone can pass it). Run again with fog on, and once more with picks enabled before picks may be added.

---

## 8. Scouting fog (L10)

**What a radar gun or stopwatch measures, Nathan sees exactly. What lives in a player's hands and head, he sees through scouts.**

1. **Exact (L10):** `ArmSpeed`, `SpinCapacity`, `BatSpeed`, `Speed`, `ArmStrength`, `Extension`, `Height`, `Mass`. This holds for draft prospects too: no measuring error.
2. **Ranges:** every other attribute shows a grade with a range, such as "55 (50-60)". Half-widths [E]: prospect 10, farm player 7, big-leaguer with a full season 4, veteran of 3 or more seasons 3. Your own organization is 40% sharper. Width narrows as plate appearances or innings accumulate. It never widens.
3. **Potential** is always a range: about 15 either side at 18, closing to 3 at his peak age.
4. **The range never lies.** Center = true value + `u` x half-width, with `u` fixed in [-0.9, 0.9] by `ScoutError`, keyed by (team, player, attribute). The truth stays inside, and the center slides smoothly toward it.
5. **Fixed error.** Asking again, reloading or waiting gives the same guess. Only more playing time or a development step changes a report.
6. The public view (team 0xFFFF, typical big-league width) sets asking prices.
7. **Fog off** (a league option): `u` and width are zero for everyone, CPU GMs included.
8. Reports are **derived** from the true record, the keyed error and exposure (section 9.2).

---

## 9. Saving league state (L21)

### 9.1 Principles

1. **One SQLite file per league save** (PLAN §3.1, `rusqlite`, SQLite bundled [Proposed]), extension `.bbl`, `application_id` 0x42424C47, `user_version` mirroring the schema version.
2. **Every change is a committed transaction**, so the file is always current.
3. **Truth is stored; what follows from truth is derived** (stats and standings from event logs, PLAN §4.3).
4. **Reloading never changes a result** (section 9.8).

### 9.2 Stored and derived

**Stored (the truth):**
1. League config, seeds and option flags; the version stamps `ProducerInfo` carries (`rules_version`, `scorer_version`, `physics_params_hash`; data-formats §3, §8); and the **learned belief tables**, one blob and hash per season (`belief_table`). Each game's `ProducerInfo.belief_tables_hash` names the table it used.
2. Teams, divisions, parks, identities, rivals; players with true current attributes, blueprints and each season's end values.
3. Contracts, dead money, every transaction (append-only, dated); roster slots, standing orders, recall-eligible days.
4. The schedule, both levels; game results and **every game's event log**, one compressed blob each (L17); each player's `load` record.
5. Work in progress (draft class and board, free-agent offers, trade offers), CPU GM state (mode, weekly counters, pending offers to Nathan), and Nathan's settings (team, auto switches, filters, fog).
6. The current phase and position, at most one live-game checkpoint, and the chain of daily digests.

**Derived and rebuilt:** box scores, stats and leaderboards (`bb_stats` from the logs, cached in `cache_*`); standings; scouting reports (section 8); public ranks and asking prices; news text. Any `cache_*` table may be deleted; the integrity test deletes them, rebuilds from logs and requires an exact match.

### 9.3 Proposed tables

No table holds a wall-clock value or a build stamp except `meta`, `schema_migrations` and `save_log`, which are outside every digest.

1. `meta`, `schema_migrations`: schema version and build stamps; migrations applied.
2. `league_config`, `league_state`: seed, counts, options, fog; season, phase, day, offseason step, round.
3. `conference`, `division`, `team`, `park`: structure, identities, one `ParkSpec` per team.
4. `player`, `player_blueprint`: identity, hands, body, traits; peaks, gaps, Bloom, Longevity, `tissue_tolerance`.
5. `player_attr`, `player_attr_year`: current true attributes; values at each season's end.
6. `player_load`: fatigue state and cumulative physical load.
7. `contract`, `dead_money`: salary, years, rookie clock; cap charges from cuts.
8. `roster_slot`, `team_orders`: active, farm or pool, recall day (for a pool player, the league day he entered the pool in this season, NULL if he has been there since before opening day); lineups, rotation, roles.
9. `transaction`: append-only log of every move.
10. `trade_offer`, `trade_item`, `draft_class`, `draft_pick`, `fa_offer`: work in progress and history.
11. `schedule_series`, `schedule_game`: the fixed schedule, both levels.
12. `game_result`, `game_log`: score and digest; the compressed event-log container.
13. `live_game`: at most one row, the live checkpoint. `day_commit`: day, digest, chain digest.
14. `gm_state`, `value_model`: CPU GM mode and counters; fitted Value weights by season.
15. `award`, `hall_of_fame`: history. There is no `news` or `human_settings` table: news is worked out from the league, the launcher keeps how far Nathan has read it (`news.json` beside the leagues), his team is in `meta`, and his switches are in `league_config`.
16. `belief_table`: blob and hash per season. `cache_*`: rebuildable stats, standings, scouting views. `save_log`: wall-clock record of saves.

### 9.4 When saving happens

1. **Each front-office action** (call-up, signing, cut, trade, pick, offer) is its own transaction and commits at once. A crash never loses a decision.
2. **Each league-day barrier** commits the whole day (section 9.5). **Each phase change** (end of an offseason step, of the regular season, of a playoff round) commits with the new `league_state`.
3. **Live game:** a checkpoint at every decision point, that is before every pitch (section 9.7).
4. **Manual Save** forces a full WAL checkpoint and stamps `save_log`.
5. **Save as** writes a new `.bbl` through SQLite's online backup, with a new league id and a recorded parent. Save slots are files in the league's folder.
6. **Restore points.** At the start of each offseason and each regular season the league writes a copy into `backups/` with **SQLite's online backup API** (never a plain file copy of an open file), named by season and phase, keeping the last 3 [E]. That is the only undo. Each copy is a complete save; their disk cost is in section 9.11. *Built 2026-12-24 (#313, module `restore`):*
   - The points are `backups/<name of the save>/season-N-start.bbl` and `season-N-end.bbl`, beside the save. The start is written when the offseason is committed (season 1: before its first day), the end after the last playoff game and before any choice of the winter.
   - Going back never writes over a league. It copies the point to a new save: **Go back in a league** in the League Hub, or `league restore --file F --point season-2-start --to New.bbl`. `league restore --file F` lists the points.
   - A copy that fails does not fail the day or the offseason, which is committed already. The client shows why (`Save::restore_fault`), and the next write from the same point tries again.
   - A program can stop after the day or the offseason is committed and before the copy is made. Then the copy is made when the league is opened, before any new change (#830). A league with no points yet gets its first one when it plays on.
   - A half-written copy never has a point's name: it is written as `new.part` and then renamed.

### 9.5 Atomicity

1. **A day either commits fully or not at all.** Read state at day start, run every game in memory, then write in one `BEGIN IMMEDIATE` transaction: logs, results, load rows, the day's roster moves, the digest, the new `league_state`.
2. `journal_mode=WAL`, `synchronous=FULL`, `foreign_keys=ON`. A crash before commit leaves the previous day intact; the lost day re-runs identically.
3. If Nathan is managing a game, the day waits for it; other games are not committed early (re-running them is cheap, section 10.3). Multi-row actions (a trade, a signing that voids offers) are one transaction each.
4. Single writer: `locking_mode=EXCLUSIVE`. A second program gets a clear "save in use" error.

### 9.6 Loading and resuming

`open` checks the application id, schema version and `PRAGMA quick_check`, then reads `league_state`. A save resumes **at the last committed point**: the next league day, offseason step, draft pick, free-agency round or playoff game. Each draft pick is a transaction, so quitting mid-draft resumes at the next pick.

### 9.7 Resuming a live managed game

**Decision (L26): resume at the last completed pitch.** Nathan quits in the sixth inning, even mid-plate-appearance, and returns to the same decision point. Resuming at the day barrier would throw away his decisions. `bb_game_save` works only at a decision point (data-formats §6.4, §7.1), and the sim stops at one before every play.

*Built 2026-12-24 (#313) without a `SaveState` blob: the game follows from the league that morning and the orders, and playing it again takes a few seconds.*

1. **Stored.** The single `live_game` row holds the game id, the club, the ordered command log, the completed play count, the digest of the log so far, the score and inning to show, and the name of the window that plays it. It is rewritten at every decision point, in its own small transaction.
2. **Resume.** Play the game again from pitch 1 with the stored commands, check the digest, continue from the next pitch.
3. **If the build changed** and the digest differs, say so and offer to restart the game and drop the commands. Never resume silently on a mismatch.
4. **The day's other games** were not committed, so they re-run with identical results: each depends only on day-start state and its own seed.
5. **Finish** plays the game again as part of its day, so its result comes from the day's own state, and commits the day. The commands stay in `game_orders` for the replay. **Abandon** deletes the row; the day starts clean.
6. **While a game waits,** the save refuses every other change of the league (`SaveError::GameInProgress`). A trade or a new lineup would make it another game.

### 9.8 Determinism check (required test)

League state is a function of the seed and the owner's actions, with no wall-clock, thread-order or hash-order input (PLAN §4.2).

1. **Digest chain.** `digest_day = BLAKE3(digest_prev || canonical bytes of the day's game digests, load rows, transactions and phase change)`, in the style of data-formats §4.4, with fixed table order and sorted rows. It finds the first day that differs. A full-state digest hashes every table except `meta`, `schema_migrations`, `live_game`, `save_log` and `cache_*`. It includes `belief_table` (data-formats §7.1 refers to learned tables by hash).
2. **`save_reload_equivalence`.** Run league A through the end of season 3. Run league B with the same seed and actions, but at each cut point close the program, reopen the file and continue: a mid-season day barrier, mid-draft, free-agency round 3, playoff game 3, and the middle of a managed live game, once between games and once **inside a plate appearance** (after pitch 2 of a three-pitch at-bat). Day digests and the full-state digest must match exactly.
3. **Crash test.** A fault hook kills the process at random points inside commits. After reopening, state equals an earlier commit (a day barrier, a front-office transaction or a live-game checkpoint), and continuing reaches the clean run's final digest. *Built 2026-12-24 (#313): `bb_league/tests/crash.rs`.* A child process plays a small league with lineup changes, a managed game, the playoffs and an offseason. The system kills it at the write that goes past a chosen file size (`ulimit -f`), so a kill can land in a commit, a clean-up of the write-ahead log or a restore point. One kill always comes after the offseason is committed and before its restore point (#830). After each kill the file must verify, and hold the last state that the child reported or the next one; the last state and all three restore points must equal the clean run's. This is a killed process, not a power cut: `synchronous=FULL` is the protection there, and it is not tested.
4. **Cache test.** Delete all `cache_*` tables, rebuild, compare.
5. **Migration test.** One fixture per old schema version opens, migrates and passes integrity checks (it need not match older digests).

### 9.9 Versions and migrations

1. `meta.schema_version` versions the SQLite layout, separate from the FlatBuffers `schema_major.minor` of the blobs (data-formats §8) and from the behavior stamps.
2. Migrations go forward only, in ordered steps, each in its own transaction and recorded in `schema_migrations`. Before migrating, copy the file to `<name>.pre-v<N>.bbl`. A save newer than the build is refused with a clear message.
   - Version 2 (2026-12-17) keeps the version 1 bytes in both `team_orders` columns when the orders match. Otherwise nine player IDs for vs left follow the uniform numbers. An old order serves for both hands, preserving manual choices. Spectators see the corrected pitching lines and career scores in memory without changing the file. The first writable open makes a backup. In one transaction it checks the committed history against the schedule, logs and day chain before any repair, rejects incomplete games, rebuilds statistics from the logs, corrects finished seasons' pitching lines and scores, seals the career records and updates both version stamps and the migration record. A correction to a career record changes the full-state digest. The game logs and day chain stay intact.
3. Stored logs keep their own format version (data-formats §8). A save from a different sim build usually opens, but determinism against the original run is not promised (D9, data-formats §7.1).

### 9.10 Backups and export

1. **Backup:** close the program and copy the `.bbl`, or use Save as. Copying an open file misses the WAL.
2. **Verify:** `league verify --file <file>` opens the save read-only. It reports damage before any repair and says “needs migration” for a clean version 1 save. It runs `integrity_check` and `foreign_key_check`, checks logs against footer digests and the digest chain, and compares rebuilt caches. When version 1 rows differ from current scoring, verification also replays the original run-charge rule. A matching old checksum alone cannot excuse a changed player row. It also checks the books from the tables alone: every club player has a contract, no one else has one, and each club's payroll with dead money is under the cap in every season. Every commit (a day, a trade, a roster move, an offseason) first checks the stored seals and writes nothing if a sealed table was changed outside the program (issue #23, item 11). The fog's numbers are stored in `league_config` (`fog_*`, item 7), and trades made before a save is created are written with it (item 10).
3. **Export:** `league export --season N --table batting|pitching|games|transactions|players` writes CSV, and Parquet where the analysis feature is on (PLAN §3.1). `league export-log --game-id G` writes one `.bbev` file (data-formats §4.1). Export never alters a save. *Built 2026-12-24 (#313, module `export`):*
   - Without `--season` it is the season in progress; `--out FILE` writes a new file, else the table is printed. `export-log` also takes `--out`.
   - `batting` and `pitching` have one row for each player, club and level (regular season, playoffs, farm league), with every counter and every statistic of the Stats screen. `ip` is a decimal number (5 innings and 2 outs is 5.667); `outs` is exact. Rates such as `k%` are percentages.
   - `players` has the season's players with club, level and contract; the save keeps rosters and contracts for the present season only, so for a finished season it names the clubs each man played for. True ratings are never written (section 8).
   - `transactions` has what the save keeps: trades with their cuts and signings, and who joined or left the league. From 2026-12-25 (#317) also each signing, release, renewal and draft pick of the season, with the money. A save from before this has them from its next move.
   - No Parquet: no crate has the analysis feature yet. A spreadsheet, DuckDB or pandas reads the CSV.

### 9.11 Expected size [E] (L17)

1. A log is about 300 bytes a pitch, 100 KB a game (data-formats §4.1). About 3,363 games a year (section 10.3) is about 340 MB raw. Each game is zstd-compressed as one blob, at about 2:1 to 3:1: **110 to 170 MB per season**. Everything else is about 5 MB.
2. A save grows about 150 MB a season: about 3 GB after 20 seasons and 7 GB after 50. That is the price of "keep everything".
3. **Restore points** (section 9.4) are full copies, so three of them add three times the current file size: about 9 GB at 3 GB. They can be set lower (`restore::KEEP`). **Not measured at full size.** At build step B2 one full season is saved and the real size recorded, and Nathan then decides retention (section 13, item 2). Dropping a log later keeps `game_result` and cached season lines, but that season is flagged `logs_pruned` and cannot be rebuilt from logs.

### 9.12 How clients open saves

1. Only `bb_league` links `rusqlite`. The table layout is private. Neither Unreal nor any tool reads the file directly.
2. The planned full `bb_ffi` interface includes these league calls: open, close, save, save-as, status, query (a FlatBuffers view), command (a FlatBuffers action), start-game, finish-game, export, verify. **Anything slow is a job,** shaped like `bb_game_advance` and `bb_job_poll` (PLAN §3.4, data-formats §6.4): `advance` (to a stop condition), `export` and `verify` return a job to poll and take, so the client never blocks its thread. **Cancel takes effect only at a day barrier:** the day in progress commits first, or, if it cannot finish, is dropped uncommitted. The proposed league.fbs schema would use identifier `BBLG` and the shared version pair (data-formats §3, §8). The read-only B9 client currently uses versioned JSON on a worker (section 12.1).
3. The CLI calls the same Rust functions `bb_ffi` wraps: one league service, one code path. Errors are codes a client can show: not a league file, newer schema, in use, damaged, needs migration.

---

## 10. Interaction with the sim and guardrails

### 10.1 What the league must not break

1. **D1:** no development, retirement, morale, form or injury rolls. Off-field choices change who plays, how rested he is, how he develops and what Nathan sees, never the physics of a play.
2. **D3, D9:** a game not simulated has no stats (prospects and the startup history have none); no quick-sim; stats come from event logs.
3. **D12:** with every job on auto, the league is a list of games to manage or sim.
4. **D18:** `tissue_tolerance` and cumulative physical load (`PhysicalLoad` events, data-formats §4.3) are stored from the first save, so injuries later need no schema change.
5. **Truth and belief:** scouted views go to screens and GMs; true values stay inside `bb_league` and the game.

### 10.2 What `bb_league` needs from `bb_game` and `bb_ffi`

1. **A full player spec in `GameConfig`.** Today only `BatSpeed` is drawn and the rest sit at grade 50 (data-formats §2.4). Each roster entry gains the whole generated player: abilities, arsenal, `ArmSlot`, `Extension`, height, mass, hands, `StanceStyle` (D23) and incoming load. The seed-only draw stays for games without a league.
2. **26-man rosters with substitutions.** Data-formats §2.4 still describes a nine-player roster. League games need the roster slots of §2.1 (0 to 39), the bench, bullpen and substitution commands (§6.3), which are M6 work (PLAN §14). B1 depends on them.
3. **A load state out** per roster entry, plus `PhysicalLoad` totals; **the park**; and **standing orders** (`TeamOrders`) per side for the AI manager.
4. **A headless run call:** one full game, no timeline, thread-safe, returning the log container and a summary (the timeline recorder stays a no-op, data-formats §5.5).
5. **Belief tables per league**, rebuilt each offseason (PLAN §8.5, §11); each season's table and hash go in `belief_table` (section 9.2).
6. **`bb_stats` season lines** (plate appearances, starts, appearances, run value, plays above average) and **sensitivity output as data** for the first Value weights.
7. **`bb_ffi` league calls** of section 9.12.

### 10.3 Games per year and compute budget

1. Games per year: 2,430 big league, 900 farm, about 33 playoff: about **3,363** [E].
2. At the planned 200 ms per game on one core (PLAN §13.4) [E, not yet measured with full fielding and AI managers]: about 673 core-seconds, **about 42 s on 16 threads, 84 s on 8**. At 400 ms everything doubles and day-by-day play is still fine.
3. One league day, at most 15 big-league plus 15 farm games, is about 6 core-seconds: 0.4 s on 16 threads, 0.75 s on 8. An average calendar day has about 18 games (3,363 over about 185 days).
4. A 20-season full-size run is about 67,000 games (about 14 minutes on 16 threads [E]); 50 seasons about 168,000 (about 35 minutes [E]). Routine checks use a small league.
5. Games run in parallel by league day (PLAN §4.2), each seeded `derive(season_seed, game_id)`, so thread timing cannot change a result. Measure real ms per game and bytes per log at build step B1.

---

## 11. Front-office UI (L18)

Prove league rules in Rust. The active front office and in-game management screens run in Three.js. The Unreal screens from the first pass of L18 are historical.

Run `sim-cli league --help` for the current [league commands](../sim/crates/bb_cli/src/league_lab.rs). The launcher uses the [Three.js league bridge](../sim/crates/bb_league/examples/three_league.rs).

**Screens, in the order they are needed:** Hub (date, record, cap room, today's opponent and starters, Play and Sim buttons, alerts); roster and lineup; standings; [stats](media/league-screens/README.md#what-the-stats-screens-show) (batting, pitching, fielding, advanced batting and pitching, clubs) and leaderboards, including physical ones; player card (ratings, contract, traits, seasons, career totals and splits); schedule; farm; contracts and cap; trade (verdict, What would it take, Shop Player); draft board; re-sign and free agency; news filtered to your club, division, league; history and Hall of Fame; settings (auto switches, fog, save, save as).

With 780 big-leaguers nobody learns names, so the screens do the remembering: ranked shortlists, filters, Shop Player, news limited to your club.

---

## 12. Build order

Build steps are named B0 to B9 so they do not collide with decisions L1 to L28. Each step is tested from the command line. From B2 on, **every step's season test also runs a save-and-reload variant**, so everything built later is exercised through saving. All sit inside PLAN M7.

1. **B0: Player generator.** Section 4, blueprints, aging, the bootstrap and snake draft. *Test:* section 4.4. Settles `Discipline` above 50.
2. **B1: First bare season.** Teams and parks, schedule generator and validator, bootstrap rosters, automatic lineups, load hand-off, parallel day runner, standings, leaderboards, 8-team playoffs, a CLI. No money, moves or farm. *Test:* validator on 20 seeds; a season plays; two runs from one seed match; ms per game and bytes per log measured.
3. **B2: Save and load.** The schema of section 9.3, day and phase commits, digest chain, live-game checkpoint, migrations, restore points, verify. *Test:* `save_reload_equivalence` (including the cut inside a plate appearance), crash and cache tests (section 9.8). Real save size recorded.
4. **B3: Many seasons.** Year-end development, playing-time rule, aging, retirement, yearly class and auto draft. *Test:* 20 small and 50 full-size seasons with level league averages, with reload.
5. **B4: The farm.** 20-man farms, the 60-game farm league, call-ups, the 10-day rule, watch and manage farm games. *Test:* times within budget; benched prospects grow measurably less.
6. **B5: Value, contracts, free agency.** Fitted Value, rank prices and scale test, cap, rookie deals, cuts, re-sign, free agency with traits, CPU roster logic and modes. *Test:* 50 seasons, every club legal, payroll steady.
7. **B6: Trades.** CPU trade logic, the three aids, rejection reasons, CPU-to-CPU deals. *Test:* the greedy-trader bot gains nothing.
8. **B7: Scouting fog,** after trades so trade logic is proven on true values first. *Test:* truth always inside the range; reload changes nothing; the bot re-passes with fog on.
9. **B8: Finish.** Awards, history, Hall of Fame, news. *Exit condition for adding draft-pick trades (L11):* the greedy-trader test passes with picks enabled. Later items of L19 as Nathan decides.
10. **B9. Front-office screens.** L18 started with Unreal. The [League Hub](threejs-launcher.md#try-a-scheduled-game) is the current interface.

### 12.1 Build state

*Updated 2026-12-15. B0 through B8 merged in PR #26. B9 first pass in PR #27.*

**B0, built.** Crate `bb_league`:

| Part | Module | State |
| :--- | :--- | :--- |
| Attributes, fixed grade scale | `attr` | 36 attributes in physical units; anchors of agent-models §10 |
| Random streams | `stream`, `bb_math::rng` | purposes 256 to 267; `derive(parent, child)` |
| Generator (section 4.1) | `generate`, `names` | body, abilities with family links, archetype, traits, arsenal, unique names |
| Blueprint and development (4.2, 5.2, 5.3) | `player`, `develop` | peak, gap at 18, bloom, longevity; year-end step with playing-time share |
| Value (7.1) | `value` | weights measured 2026-12-26; `Discipline` counts to 50 only |
| Startup history and snake draft (5.6) | `bootstrap` | 40 classes, by-role selection (see 5.6) |
| Two clubs for an exhibition, with their true ratings shown | `exhibition` | a seed gives the same two clubs; every ability shown varies from man to man |
| League player to game player (10.2 item 1) | `game_spec`, `bb_game::spec` | a game takes given players and a DH; a grade-50 league player is the game's average player at his position; a faster man gains less in his first steps than at full speed, as in MLB ([note](calibration/2026-12-26-fielders-speed.md)) |
| Automatic lineup (3.4 job 1) | `lineup` | best of each role by Value, DH, order by bat, five starters in turn |
| The hundred years before Season 1 | `chronicle` | optional and made up; it changes no player, result or statistic. See [league-history](league-history.md) |
| CLI | `sim-cli league startup`, `gate`, `more` | the startup report and the two play tests of 4.4 |

**B1, built in part.**

| Part | Module | State |
| :--- | :--- | :--- |
| Clubs, divisions, rivals (2.1) | `teams` | the 30 clubs of 2.1 as data; small test leagues |
| Schedule and validator (2.2) | `schedule` | 162 games by construction; 20 seeds pass; `small_season` for test leagues |
| Automatic lineup, rotation, active 26 (3.1, 3.4) | `lineup` | one rule for every club; the farm is the other 20 |
| Day runner (2.3) | `season`, `runner` | a day's games in parallel, merged in game-id order; stats from the logs |
| Standings and tiebreaks (2.4) | `season` | head-to-head, run difference, keyed draw |
| Playoffs (2.4, L4) | `season` | one day at a time; 2-2-1 and 2-2-1-1-1 |
| CLI | `sim-cli league schedule`, `season` | a schedule; a season with standings, leaders and playoffs |

The club parks arrived after B1. The [matched test](calibration/2026-12-20-club-parks.md) covered 1,000 games at each club and 1,000 at the reference field. Physical leaderboards remain open. *The load hand-off and the 26-man game were built with M6 on 2026-12-15: see B4.*

**B2, built in part.**

| Part | Module | State |
| :--- | :--- | :--- |
| The save file (9.1 to 9.6) | `save` | one SQLite file; schema version 1; one transaction for each league day and one for the offseason; rows keyed by season, old seasons stay; open checks and resumes at the last committed day |
| Stored and derived (9.2) | `save`, `codec` | stored: seed, clubs, each player's truth, rosters, lineups, schedule, results, compressed logs, playoff series. Rebuilt on open from results and logs: records, head-to-head, season lines |
| Digest chain and full-state digest (9.8 item 1) | `save` | per day; day 0 of a season is the digest of its players; `verify` recomputes the chain, checks every log against its digest and the current players against day 0 |
| `save_reload_equivalence` (9.8 item 2) | `save` tests | passes for the cut points that exist: a mid-season day and a playoff game day; a managed game, also inside a plate appearance (`three_league` tests) |
| Resuming a managed game (9.7) | `live_game` | the orders, kept after each pitch; the tables `live_game` and `game_orders` are made with the first managed game, so older saves need no migration |
| Copy and manual save (9.4) | `save` | SQLite online backup; WAL checkpoint |
| Restore points (9.4 item 6) | `restore` | the start and the end of each season, the last three; a new league from a point in the Hub and on the command line |
| Crash test (9.8 item 3) | `tests/crash.rs` | a process killed in the middle of its writes, again and again |
| Export (9.10 item 3) | `export` | five tables as CSV and one game's log |
| CLI | `sim-cli league new`, `advance`, `status`, `verify`, `restore`, `export`, `export-log` | |

Not built in B2: tables for things that do not exist yet (load, belief tables). The full list of transactions was built 2026-12-25 (B5, *The list of moves*).

**B3, built in part.**

| Part | Module | State |
| :--- | :--- | :--- |
| Offseason (2.3 item 4) | `offseason` | O1 development with the playing-time share; O2 retirement; O4 draft (a class of 9 a club, 5 rounds, the order of 5.1); O6 cut-down to 46 with at least 21 pitchers and 21 hitters (3.1). No rolls |
| A club's worth of a player | `offseason::worth`, `develop::public_projection` | half his Value now, half his Value at 27 on the public aging curve [E]; one rule for every club |
| Many seasons | `season`, `offseason` | `League::offseason` makes the next schedule, lineups and active 26; finished seasons are kept in `history` |
| Save | `save` | `Save::offseason` commits the offseason in one transaction; a player who left keeps his rows and is marked |
| CLI | `sim-cli league season --seasons N`, `advance --seasons N` | |

Interim rules of B3 [C], each until the step that replaces it:

1. **Playing time** (changed by B4). A hitter's share is real: his plate appearances at the two levels (5.2 item 2). A pitcher's share is real since 2026-12-24 (#188): his starts and relief appearances at the two levels. Before that every rostered pitcher grew with a full share. In a played season of 12 clubs and 60 games (seed 5) rotation pitchers had a mean share of 1.00, bullpen pitchers 0.96 and farm bullpen pitchers 1.00, so few pitchers lose growth. With bullpen pitchers at a share of only 0.5 the 50-offseason test still shows no trend: mean fastball 42.1 to 42.4 m/s from year 5 to year 50 (42.2 to 42.4 with every pitcher at 1). A free agent's share is 0.
2. **No money** (B5). O3 and O5 do not exist. A club that is short after retirements signs the best cut players into its free places. "His contract ends" in 5.4 is ignored: a player of 35 or more below a typical farm player of his role retires.
3. **One GM** (B5, B6, L28). Every club uses the same worth on true attributes. Modes, personalities and the fog come later.
4. **One commit.** The six offseason steps are saved as one transaction, not six. This stays (2026-12-25, #314): the winter is a function of the finished season, its seed and Nathan's choices, so a stopped winter needs only the choices (B9).

B3 tests and results (2026-12-14):

- *50 offseasons of the full-size league, players only (no games).* Every club stays at 46 with a lineup. 150 players enter each year and about 150 leave (144 to 166 in the years printed, every fifth year). From year 10 to year 50 there is no trend (the test compares years 10 to 30 with years 31 to 50 and holds every year in a band): in the years printed the mean fastball is 42.3 to 42.4 m/s (94.7 to 94.9 mph), bat speed 32.2 to 32.4 m/s, sprint speed 8.03 to 8.06 m/s, mean age 26.7 to 27.3. The rostered players were one year younger than at startup (28.3 fell to 27.2 in the first 10 years), because the startup history kept players by Value now and the clubs keep them by worth, which counts the future. *Closed 2026-12-25 (#315):* the last years of the history are real offseasons (5.6 item 1).
- *Two seasons of a 4-club league with games*, and the same from a save file that is closed and opened after the offseason: the league in the file equals the league in memory and plays the same next day.
- *Five seasons of an 8-club, 20-game league from a save file* (`league new`, `advance --seasons 5`, `verify`; seed 3): 470 games on 166 days and four offseasons; `verify` finds no fault. Runs a team a game by season: 3.39, 3.79, 3.56, 3.38, 3.41 (80 games a season, so the movement is sample noise). Logs: 160 kB a game raw, 58 kB stored (2.8 to 1); the file is 28.6 MB. At that size the 2,430 big-league games add about 140 MB a season, and the 3,363 games a year of 9.11 (with the farm league) about 195 MB: above 9.11's 110 to 170 MB, because a log is 160 kB, not 100 kB.

Built since: the awards (#326), the ages at startup (#315) and Nathan's own last cuts (B9). Twenty short seasons with games ran on 2026-12-25 ([note](calibration/2026-12-25-league-startup-ages.md)). Not built in B3: 50 full seasons with games (#320, #327).

**B4, built in part.**

| Part | Module | State |
| :--- | :--- | :--- |
| Farm schedule and validator (3.2 items 2, 3) | `farm` | 20 three-game series a club from the circle rounds; home sites from an Euler tour; 20 seeds and 2 seasons pass. A short test season plays the series that fit |
| Farm clubs and games (3.2 items 1, 4) | `farm`, `season` | a farm club is the club's players off its active 26; automatic lineup and five-man rotation; farm games run in the day's batch through the same game call; own records and stats. Game ids follow 4.5 (farm `n` 50,000 to 59,999) |
| Short farm clubs (3.1 items 2, 4) | `lineup` | a farm club with eight hitters uses the best bat of its spare pitchers; a club with fewer than five starters fills its rotation with other pitchers |
| Playing time (5.2 item 2) | `offseason::shares` | the two levels added, for hitters and (since 2026-12-24) pitchers |
| Who is active (3.4 job 2) | `lineup::auto_active` | [C] places that do not play (bench, bullpen) go to players older than 25 first, so a young player who would sit plays on the farm |
| Call-ups and send-downs (3.1 items 1 to 3) | `farm` (`League::swap_levels`), `save` | a swap keeps 26 active; 11 to 15 of each kind active, 8 of each on the farm; a player sent down stays down 10 league days; the move is written to the save when made |

B4 results (2026-12-14): with real playing time for hitters the 50-offseason test still shows no trend. Hitters who sit grow less: in the years printed mean bat speed is 32.1 to 32.4 m/s and sprint speed 8.01 to 8.04 m/s (with every hitter at a full share: 32.2 to 32.4 and 8.03 to 8.06).

**Built with M6 (2026-12-15).** Every league game, big-league and farm, uses the club's players at that level: the hitters outside the lineup are the bench, the pitchers outside the rotation the bullpen (`Lineup::team_spec_full`). Bullpen roles come from automatic standing orders [C]: the best reliever by Value closes, the next two set up, the one with the most `Stamina` of the rest is the long man, the others pitch the middle innings. The other available starters are emergency reserves (§3.3). Each pitcher brings his load (3.3 item 4). Every pitcher who pitched gets his own season line (the box score's, with the scorer's win and loss), so relievers now get playing time and appearances.

**Set by hand (2026-12-24, #289).** `Save::set_pitching` stores a rotation of five and one role for every other active pitcher, with exactly one closer. `Lineup::roles` is empty while the roles are automatic. `Save::call_up` makes the same move as `swap_levels` and keeps the manager's orders: a man of the same kind takes the place of the man sent down, and only a place that nobody can fill comes from the automatic orders. `Save::set_automatic` returns to the automatic orders. A trade or a new season still does too. In a save the roles follow the order against left-handers in `team_orders`, only when they are set, so other saves keep their bytes. Before the first change after a game day, the orders and the active roster that played are kept in `meta` (`played_<club>`, outside the seals, like `my_club`), and `Save::restore_played` puts them back to replay that day.

**The daily job (2026-12-25, #316; `moves`).** Each morning of the regular season, after the weekly trades and before the games, every general manager may call up farm players (7.3 item 2). Nobody moves in the playoffs.

- He sees his own scouts' view of his players (section 8) and what their big-league results add to it (stats-engine-spec 8.2). He does not see true ratings.
- *A hole.* A roster with fewer than five starters, fewer than two catchers, or a staff that is not 12 or 13 pitchers is filled first, with the move that leaves the best side.
- *A better player.* He compares the active 26 with and without the move: the nine that the automatic lineup would choose, each at the place he would play; the DH's bat; the rotation; the bullpen; and half of the Value of the bench [E]. The gain must be 4 Value runs a season [C] (`GmConfig::call_up_gain`; measured below).
- *Prospects.* A player under 22 must bring twice that, but not for a Youth builder. A player of 25 or younger who would not be in the nine or the rotation stays down, where he plays and grows (as in `auto_active`), unless he fills a hole.
- Nathan's club is left alone, unless he gives the job to his assistant (`Office::auto_moves`, 3.4 job 2; off at first). The assistant keeps the orders that Nathan set.
- Every call-up, a person's or the computer's, is a row of `roster_move` and a part of the digest of the day it counts from. A save from before this has no such table until its first call-up, and still passes `verify`.

Measured (2026-12-25) in five leagues of 30 clubs, each for one season with made-up daily results in place of games (each man's true Value, luck, and the part of his play that grades do not show). Four of them used the Value weights of 2026-12-25 (7.1). With a gain of 4, a club makes 1.3 to 2.1 moves a season, most of them on opening day, where they correct the simple choice of `auto_active`. Of all moves, 75 to 89% make the club truly better, and the club's players are worth 11 to 16 Value runs a season more at the end. Nobody was called up three times. A gain of 3 gives more moves and the same total; 6 gives fewer and a little less. There are far fewer moves than in MLB because nobody is hurt (no injuries yet). A morning takes about 25 ms for 30 clubs.

Not built in B4: alignment in the standing orders (the game has no shifts yet, #295), watching or managing a farm game (B9), the measured time of a season with farm games.

**B5, built in part.**

Modules `money` (the rule book), `gm` (the general managers) and the money steps of `offseason`. Save tables `contract`, `dead_money`, `pool_ask`, `gm_state`.

1. **Money rules (section 6).** Money is counted in units of $10,000, so a salary in $0.1M steps and half of it are exact. `Books` holds every rostered player's contract, each club's dead money by season and each free agent's present ask. A cut leaves half of each contract season from the present one on (6.4). A contract that paid its last season ends at O3; an unclocked rookie deal renews at the least salary.
2. **Rookie clock (6.3, L22).** A rookie on an active 26 on a game day starts his three years that day (the day runner does it, and the save stores it with the day). The clock starts by itself at the start of his fourth season.
3. **Asks by rank (6.7).** The bands of 6.7 item 2 are built as written. The scale test passes: the asks of ranks 1 to 1,380 sum to 91% of the cap total. A league of another size keeps each band's share of the league.
   - *Build rule [C]:* the rank is by **Value above the replacement level of the player's role**, not by plain Value, for the reason of 5.6 item 1 (the first Value weights do not put pitchers and hitters on one scale).
4. **Startup contracts (5.6 item 5).** Salary by rank price, length drawn from 1 to the player's maximum, rookie deals for the three youngest classes (clocked for those on the opening-day 26). With 30 clubs (seed 11) the payrolls are $82.6M to $91.4M, so every club is legal. *Build rule [C]:* a club over the cap would have its veterans' salaries scaled down; no club needed it.
5. **The cap can never break.** A club may add a contract only if its cap holds in each season of the contract **with every free place filled at the least salary** (46 places; 51 in a season whose draft is still to come). *Build rules [C]:* each general manager also keeps $1.5M free and never signs a pitcher or a hitter beyond the 25 the role shape allows, because the cut-down can force a club to cut drafted players of one kind and sign others.
6. **General managers (7.3, L28).** One logic for all clubs. Mode: the best third of each league by roster Value are Contenders, the worst third Rebuilders (picked at O3, and again before the deadline: see *Moves inside the season*). Personality: one of the eight of 7.3 item 4, drawn at league creation with equal chance, saved in `gm_state`. The numbers are those of 7.3 [E].
   - A player's **worth in his club** is part his Value now and part his Value at 27 on the public aging curve (70/50/25% now by mode; a Youth builder 15 points less now, a Veteran builder 15 more). It decides who makes the club and who is cut.
   - A **contract's worth** is the market price of the Value the public curve gives the player in each contract season. A one-season contract is worth the player's own ask. A longer one weighs the first season by the mode's "now" share. So a young player gets long offers and an old player short ones, and a Rebuilder pays most for the young.
   - Need (7.5 item 3): +15% for a player who would be the club's best at his role, -40% for one who would not make its places at that role.
7. **Offseason with money (2.3).** O3: each club says yes or no to each of its players whose contract ended, at his ask of his own club. O4: a drafted player signs a rookie deal. O5: five rounds; a club offers to the players worth their ask to it, most surplus first, at most one of a role a round, and only what it can pay if all say yes; players are resolved in order of rank and take the most total money, then the higher salary, then the club their traits like, then a draw. O6: cuts make dead money; a club with a free place signs from the pool at the player's last ask for one season. A retired player's contract ends with no dead money (open item 7).
8. **Traits (6.6 item 6)** change the ask a club sees, as written. Winner uses the club's record in the season just played.

B5 results (2026-12-14):

- 50 offseasons of 30 clubs with no games (the B3 test, now with money): **every club is under the cap and holds 46 contracts in every year.** About 300 contracts end a year; clubs re-sign 230 to 310 and 60 to 100 players go to the market; 40 to 55 sign in the five rounds. In the five winters looked at (every tenth), no player in the top 375 by rank stayed unsigned, and at most 12 of the top 780. About 120 players are unsigned at the end of a winter; most are marginal players near 28 years old.
- Payroll is steady: the median club is at $71M to $78M, the highest at $97M to $99M, the lowest at $37M to $53M (Cheapskates and Rebuilders). Dead money is $32M to $42M a year in the whole league (a little over 1% of the cap total). Cuts are 70 to 100 a year; 23 to 35 of them are players drafted that winter (five winters looked at).
- The league level did not move: fastball 42.2 to 42.4 m/s, bat speed 32.1 to 32.4 m/s, sprint 8.00 to 8.03 m/s.
- Three seasons of an 8-club, 20-game league from a save (seed 3): 499 games, two offseasons, the save verifies. Payrolls for season 3: $54.7M to $97.1M.

**B5, player ages: closed 2026-12-25 (#319).** The rostered players became about 1.5 years younger than at startup (26.4 to 27.1 against 28.3). With real offseasons at the end of the history (5.6 item 1) the league starts at 26.7, and the mean of years 10 to 50 is 26.5 (seed 12, 30 clubs, no games; [note](calibration/2026-12-25-league-startup-ages.md)).

**B5, moves inside the season (2026-12-25, #317; `signing`, `gm`, `season`).**

*Signings.* Once a week in the regular season, after the trades and before the daily call-ups, each computer club can sign one free agent (6.6 item 4). The club with the worst record chooses first. No club signs in the playoffs.

- The general manager sees his scouts' view and the results, as for a call-up. He looks at the best three free agents of each role [E] (`GmConfig::sign_look`). The new man takes an active place of his kind.
- He signs a man who fills a hole in the staff (the holes of the daily job, B4), or who makes the club at least 2 Value runs better in what is left of the season [C] (`sign_gain`; measured below). So a signing in the last weeks must gain much more a season.
- The club must release one man. It releases the one worth the least to it, among the farm players and the man who loses his place. The dead money can be at most $1M [E] (`sign_dead`). Each role keeps its least number of men. A club does not give up a man of higher worth than the new one, but to fill a hole.
- Nathan's club signs only whom he signs.

*The plan before the deadline (7.3 item 1).* On the first weekly turn after 60% of the season [E] (`plan_share`), each computer general manager chooses again if he is a Contender, Balanced or a Rebuilder. *Build rule [C]:* the club's record counts as much as the part of the season that is played; the roster's Value counts for the rest. The choice comes before that week's trades, so some trade weeks are left. In a short season where this turn would come after the deadline, there is no new choice.

*The list of moves (`ledger`).* The save table `ledger` has each signing, release, renewal, player let go and draft pick of the season, with its day, club, money and years. Day 0 is the winter before the season. The table is made with its first row, `verify` reads all of it, and the rows of a day are in the digest of that day. The Hub shows the list under History, and `league export` writes it in `transactions`. Trades and call-ups keep their own tables.

Measured (2026-12-25) in leagues of 30 clubs, each for one season of 162 games with made-up daily results, as for the daily job (B4).

| Gain asked for (Value runs) | Signings in the league in a season | Make the club truly better |
|---|---|---|
| 4 | 17 | 98% |
| 3 | 20 | 97% |
| **2** | **22** | **97%** |
| 1 | 27 | 86% |

(Mean of eight seasons without trades.) With a gain of 1 the clubs start to sign men on their scouting errors. With a gain of 2, about three quarters of the signings come on opening day, where they correct what the winter left, and most of the others in the second week. Nobody is hurt yet, so few places open later. The new choice of plan changes the plan of about 20 of the 30 clubs in a first season, because every club starts it Balanced. In four seasons it gave 20 trades in place of 18. The clubs that became Contenders ended at .538 to .570 and the Rebuilders at .449 to .464.

Not built in B5: the source-scan test of 7.2 came with the fog (B7); the 50-season test with games is one test with that of B6 and stays in #320. Nathan's own re-sign and free-agent turns were built 2026-12-24 (B9), and the daily call-ups 2026-12-25 (B4).

**B6, built in part.**

Module `trade`. Save table `trade`.

1. **Rules (7.4 item 1).** At most three players a side (since 2026-12-25 also draft picks, see below). After the trade each club has at most 46 contracts, can still fill the role shape (at least 21 pitchers and 21 hitters), and is under the cap in every season of the contracts it takes, with each free place filled at the least salary. Contracts and rookie clocks go with the players.
   - *Build rule [C]:* a club that gets more players than it sends cuts down to 46 at once (half the contract stays as dead money, 6.4). A club that sends more than it gets signs a free agent at once, at his present ask, for the season. Without this rule no two-for-one trade is legal, because every club holds 46 contracts.
2. **A player's worth in a trade (7.1 item 4).** The market price of his Value in each season his contract still runs (public aging curve), less his salary. The present season counts for the share of it still to play. A bad contract has negative worth.
3. **How a club judges a trade (7.5).**
   - *Displacement (7.5 item 2).* A club's roster is worth the talent in its places. The places of its 26 count in full, the rest of its role shape counts one half, a player beyond the shape counts nothing, and every contract's cost counts. Talent and cost are counted above the least salary. So a player who comes in is worth what he adds over the player he pushes out.
   - *The 10% margin (7.5 item 1).* A club says yes only when its roster gets at least 10% more than it loses. What it gets must also be 10% more than the own worth of the players it sends (worth with no roster round them), so a club does not give a surplus player away. A round trip loses (tested).
   - *Need (7.5 item 3).* A player who fills a glaring hole counts 15% more. A club has a glaring hole at a role when it has fewer players of a regular's price there than regulars.
   - *Repeat asks (7.5 item 5).* The answer depends only on the league's state. The same offer on the same day gets the same answer.
4. **The three aids (7.4 item 3).** The verdict (Yes, Close, No) with one sentence; "What would it take?" (the player of yours worth the least to you that makes it a yes, or none); "Shop Player" (up to four real offers, each one a trade the other club says yes to).
5. **Rejection reasons (7.4 item 4).** Not enough value, no cap room, no roster place, role shape, already deep at that position, bad contract, outside the window.
6. **CPU clubs trade with each other (7.4 item 6).** Once a week from before opening day to the deadline (day 138 of 185, the same share in a small league). A club weighs at most three ideas: the players it can best do without. A club makes at most one trade a week. The trade must be a yes for both clubs. *Time (2026-12-26, #648):* a week of these trades takes 0.4 to 0.5 s in a 30-club league on one core (8 to 10 s before), and the trades are the same as before. The clubs keep their prices from one club's turn to the next, and after a trade they read again only the men who moved. A club looks at the worth of an offer first and at the rules last. Measure it with the ignored test `trade::tests::trade_week_times`.
7. **Save.** A trade is one transaction: the two rosters, the lineups, the contracts, the dead money and one row in `trade`. Trades are in the full-state digest and the league digest. `Save::trade` makes a trade by hand (for Nathan's screen later): it is made only if the club offered to (`offer.b`) answers Yes with full care, so a trade by hand cannot force a trade that club refuses (issue #23, item 3). A trade rebuilds a club's active 26 from players who stay on the club and are eligible: a player sent down stays down ten league days after a trade too, and keeps those days when traded (item 5).

B6 build rules [C], for the owner to confirm:

- **The -40% for a redundant player (7.5 item 3) is not applied on top.** Displacement already gives a player with no place almost nothing.
- **A club's mode and its general manager's liking count at half strength in a trade** (`lean`). A general manager's liking is applied to a player's worth (talent less contract), not to his talent before cost.
- **A limit on what need, mode and liking can cost a club.** The true worth a club gets (every season counted the same, nobody's liking) must be no more than 10% below the true worth it sends. So no trade costs a CPU club more than a tenth of what it sends.
- **A cut is not a gain of a trade.** The cut of a bad contract can help a club (half of the contract goes away), but the club can make that cut with no trade, so a trade gets no credit for it.
- **The places that count in full** are the 26: 5 starters, 8 relievers, 2 catchers, 1 at first base, third base and left field, 2 at the other positions.

B6 results (2026-12-14):

- **The greedy trader (7.6 item 2), without games.** He is one club. Each week he asks each other club for the trade that gains him the most true worth: every one-for-one trade, and every two-for-one trade for one of that club's ten best players. In a 30-club league (seed 7, eight weeks before opening day) **no club said yes to a trade that gained him anything.** In a 12-club league (seed 7, three weeks) he made 2 trades and gained $0.8M of worth on $34.0M of worth received (2.4%). The limit above keeps his gain under 10% of what he receives in any trade.
- The stronger trader found two faults, now corrected. (a) A club counted the gain of its own cut as a gain of the trade: he sent two bad contracts for one good player and gained $13.6M in 22 trades. (b) A club that likes pitchers and had a hole gave a $12.6M player for $9.3M of worth.
- **CPU clubs make few trades.** 30 clubs, eight weeks before opening day: 3 trades (2 in week one, 1 in week two, then none). Each one helped both clubs: the rosters gained $10.9M of true worth in all and no roster lost worth. Each trade was a swap of two players paid about their worth, where each club got a player for a place it had not filled.
- Three seasons of an 8-club, 30-game league from a save (seed 3): 762 games with the farm league, two offseasons, the save verifies. One trade in the third season.
- Tests: 4 trade tests and one save test (trades are saved, reloaded, and the reloaded league plays the same next day). All 59 league tests pass.

- **After #966 (2026-12-26)** clubs start a league with different needs. With his own scouts the trader still gains nothing before Season 1, and over ten seasons he loses $0.7M a season. Without scouting mistakes (not a choice in the Hub) he gains $3.7M of worth before Season 1. See the [note](calibration/2026-12-26-clubs-apart.md#5-a-greedy-trader-still-gains-nothing).

**B6 open (owner), closed 2026-12-25 (#322; see *Draft picks in trades* below):** CPU clubs trade seldom. The cause is the safe rules: both clubs must gain 10% in their own view, and neither may lose much true worth. More trades need looser rules (a larger share of mode and liking, or a larger limit), and then a greedy trader gains more.

**B6, the last parts (2026-12-25, #320).** Code in `bb_league::trade`.

- **Trades after the playoffs (7.4 item 2).** The window opens again when the champion is known. The computer clubs then do one more weekly job.
  - *Build rules [C]:* the window closes with the first step of the winter (the contracts that ended), and opens again before opening day. A trade then counts from the next season: a player whose contract is over cannot be traded, and the cap is checked from the next season on. No club releases or signs a player to make the trade fit, because the winter does that.
  - The year that is over stays with the club a player played for: his playing time, his awards and his growth report. The replay of the last playoff game keeps the clubs that played it.
- **One offer a week to Nathan (7.4 item 6).** On the day of the weekly trades, at most one club offers him one player for one of his. He sees it on the Hub and answers in Front office, Trades. The offer stands for a week, while both players are still there. The switch is under Scouting, Assistant and difficulty: his front office trades for him (as before, and no offers come), he trades and gets offers, or he trades and wants none.
  - *Build rules [C]:* the club must gain by its own reading, with the small care of the weekly trades (0.05, `TradeConfig::owner_offer_care`). His own assistant must say yes or close. The player offered is worth at least $1M to his own scouts (`owner_offer_worth`), because without this nearly every offer is one spare player for another. Of all such trades he gets the one that is best for him by his scouts' reports. The same offer does not come twice in a season.
  - The save table `trade_offer` keeps each offer and his answer. As with `ledger`, it is made with its first row, and `verify` reads it.
- **The greedy trader over ten seasons (7.6 item 2), with made-up results** (each game's result is drawn from the true strength of the clubs, so a season takes seconds): four 12-club leagues, 120 games, ten seasons each. Each week he makes every trade with a "yes" that he believes in, takes each weekly offer he believes in, signs the best free agents, and bids for bargains in the winter.
  - **With the scouting of his own club he passes the test.** His trades gained true worth in 13 of 40 seasons and lost $2.0M a season on average. His win rate was .462. He was above .540 in 5 of 40 seasons; the same club without a trader was above it in 10 of 40, so a few such seasons are luck in 120 games.
  - A trader who knows every true grade gained in 36 of 40 seasons, $3.0M a season, nearly all from the weekly offers. His win rate was .525, against .504 for the same club without a trader. Nobody can play this way in the Hub, because it never shows a true grade.
  - With the fog off for everybody (not a choice in the Hub) he gained true worth in every season, because then each trade he makes is a sure gain, but it did not win games: his win rate was .445. By its letter, the rule fails here.
- **Fifty seasons of computer clubs (7.6 item 1), with made-up results:** two 12-club leagues, 162 games. Every payroll was legal in every season. The median payroll went from about $81M in the first ten seasons to $74M in the last ten. The talent of the active rosters was level (the first and the last ten seasons differ by 3% or less).
  - **A 30-club league,** the size that the Hub makes (162 games, seed 31), did the same: legal payrolls in every season, a level talent, and 21 to 31 trades a season on average in each ten years.
  - **The best club's record, for information only.** The best ten-season win rates were .594 and .628 with 12 clubs and .625 with 30. In the 30-club league some club was above .580 in 22 of the 41 ten-season windows, at most 11 in a row (the Yankees had 12 in a row). Real baseball is the same: from 1976 to 2025 some MLB club was above .580 in 21 of the 41 windows (Braves, Yankees, Dodgers, Astros), and the best is the Dodgers' .621 (2016 to 2025; computed from the [MLB Stats API standings](https://statsapi.mlb.com/api/v1/standings?leagueId=103,104&season=2025&standingsTypes=regularSeason)). Nathan removed the limit of .580 on 2026-12-25, because MLB clubs pass it too. No rule, price or computer club ever used it: it was only a check in this section and in 7.6.
  - **Strong clubs fade as they do in MLB** (2026-12-25; four 30-club leagues, seeds 31 to 34, 12 or 13 seasons each, 162 games, made-up results; MLB is 1976 to 2025 from the same standings). The table follows the best fifth of the clubs of each season. No rule was tuned for this. The clubs are pulled back by the rules that are there for other reasons: one equal cap (6.1), the draft in reverse order of the record (5.1), contracts that end, and age. One rule helps a strong club a little: a player with the Winner trait asks 10% less of it (6.6).

    | Win rate of the best fifth | That season | 1 year later | 3 years later | 5 years later | 10 years later |
    | :--- | :--- | :--- | :--- | :--- | :--- |
    | Our league | .595 | .553 | .528 | .506 | .496 |
    | MLB | .597 | .546 | .524 | .510 | .511 |

    The table needs each club's record of each season, which `all_cpu_seasons` does not print; a temporary print was used. The trader, payroll and talent tests of 7.6 do not look for one club that stays on top. The best club's record and this table do.
  - To measure again: the ignored tests `trade::tests::greedy_seasons` and `all_cpu_seasons`; the environment sets seeds, clubs, games and seasons.
- **The greedy trader over ten seasons with real games** (one league, 8 clubs, 14 games, seed 21): he gained true worth in 3 of 10 seasons and lost $1.0M a season on average. His win rate was .464. He passes.
- **Fifty seasons of computer clubs with real games** (8 clubs, 10 games a season, seed 47; 3,885 games with the farm league and the playoffs). `verify` finds no fault. Every payroll was under the cap: the highest was $98.4M, and the median went from $79M in the first ten seasons to $75M in the last ten. The players' mean age stayed between 26.4 and 27.3, the mean top fastball between 42.2 and 42.4 m/s, and runs a team a game were 3.58 in the first ten seasons and 3.66 in the last ten. So the talent is level. The best ten-season win rate was .640, but ten seasons are only 100 games here, so luck alone moves it by about .050. The runs with 162 games above show better how long a club stays strong.
- Not built: the reason "already answered this week" (7.4 item 4). The answer to an offer does not change during a day, so he gains nothing by asking again.

**Draft picks in trades (2026-12-25, #325, L11).** Code in `bb_league::picks` and `bb_league::trade`.

- **What can be traded.** A pick is a club's turn in one of the five rounds of the next draft, the one after this season. A side can give up to three things: players, picks or both. The club that holds a pick makes it, at the turn of the club that it came from. *Build rule [C]:* a club holds at most ten picks for one draft, and must have the cap room for a least salary for each drafted player.
- **What is saved.** Nothing new. The picks are in the trade's row (`p3-0` is the first-round pick of club 3), and who holds a pick follows from the trades of the season. Old saves open as before, and a trade of players only has the same digest as before.
- **What a pick is worth.** The draft class is known during the season (5.1), so a pick is worth a prospect, over the seasons of his rookie deal. Each club reads the prospects through its own scouts, toward the high end of the range for a pick that it gives and toward the low end for a pick that it gets, with the care that it has for players (7.5 item 4). Before the season ends nobody knows the order, so a pick counts as the mean of 64 made-up final orders (`gm::final_orders`), from the clubs' strength and record (`pick_reach` 0.35 of the clubs, each way [E]).
  - *Build change, 2026-12-27 (#967):* **the draft boards use this worth too.** Before, a board ranked a prospect by his Value above the last man of his role in his own class. The two lists were far apart: in the 30-club league of seed 2026 the best 30 prospects were worth $23.2M each in trades, and the first 30 on the board $8.8M. So a pick had a wrong price, and stars were left for the late rounds. Also, each weak club counted on the first pick for itself; now the clubs together expect each turn once. With scouting off a pick now costs exactly what its club loses with it. See the [note](calibration/2026-12-27-draft-by-worth.md).
  - *Build rule [C]:* in a trade with Nathan's club, **a pick that a club gives** counts as the best prospect who can still be left at that turn, when the clubs before it choose by the public view (`pick_ask`). **A pick that it gets** counts as if every club had its reports: at turn 20 it expects its number 20. Two computer clubs count both picks in this second way.
  - Measured in twelve 30-club leagues (`trade::tests::measure_picks`), the prospects of the public list have this true worth: turns 1 to 10 are worth $28.1M, 11 to 20 $15.5M, 21 to 30 $9.4M, 31 to 40 $5.7M, 51 to 60 $3.0M, 91 to 100 $0.9M. The public view gives nearly the same numbers.
  - *Rejected:* one public price for each turn. The greedy trader then bought cheap late picks, and drafted good players that the public list has too low.
  - *Rejected:* the best prospect who can still be left, also for a pick that a club gets. It then counted one such player for each pick, and paid too much for late picks.
- **A club that pays with a pick is more careful** (`TradeConfig::pick_care` 0.15, *build rule [C]*) about the players that it gets. The player that a club wants for a pick is the one whom its scouts overrate the most. In a trade of two players both clubs make that mistake, and it evens out. The mistake does not go away: in two 30-club leagues, three seasons each, clubs gave $113M of picks for $67M of players (true worth) in 19 trades. One bad trade made $15M of the difference. In all it is $0.3M a club and season. With the same care for the pick itself, computer clubs made nearly no pick trades.
- **Which clubs offer picks.** A club that wants to win now also weighs its best pick each week. Every club can offer a pick for a player of another club. Computer clubs do not trade a pick for a pick.
- **The greedy trader with picks (7.6 item 2), with made-up results.** Eight 12-club leagues, 36 games, eight seasons each, with the scouting of his own club. **He passes.** He gained true worth in 28 of 64 seasons, lost $0.4M a season on average, and won .496. In the same leagues before picks he gained in 26 of 64 seasons, lost $0.9M a season, and won .468.
  - He was above .540 in 21 seasons (15 before picks). In 36 games that is mostly luck.
  - How the test counts a pick: he drafts the best player on his own board at his turn, after the other clubs took theirs from their own boards.
- **Fifty seasons of computer clubs with picks (7.6 item 1, #327), with made-up results:** four 12-club leagues, 162 games, seeds 51 to 54. Every payroll was legal in every season (the highest was $100M). The median payroll went from $81M in the first ten seasons to $75M in the last ten. The talent of the active rosters was 11.0 in the first ten seasons, 9.6 in the next twenty, then 10.0 and 10.4: it falls once, after the startup draft, and does not fall on. The clubs made 7 trades a season, 2 of them with a pick. The best ten-season win rates were .606 to .620 (information only).
- **The number of trades (#322).** 30 clubs, 162 games, three seasons with made-up results. Seed 7: 11, 22 and 26 trades. Seed 8: 3, 18 and 35. Up to six a season have a pick. Before picks the same leagues had 11, 17 and 22, and 2, 16 and 21. Most of the change of #322 thus came with #316, #317 and #320. The first season stays low, because the startup draft has just given each club the players that it likes. Every payroll was legal.
- On the screens: the trade form, Shop a player, the weekly offer, the news, the newspapers, the list of moves, the CSV table and the line with Nathan's draft turns all name the picks. The older Unreal Hub shows players only.

**B7, built in part.**

Module `scout`. Save table `exposure`; league option `fog` in `league_config`.

1. **Reports (section 8).** A club's reading of a grade is a center and a half-width. The measured attributes of item 1 are exact. The half-widths are those of item 2 (10, 7, 4, 3), and a club's own organization is 40% sharper. The center is the truth plus a fixed error of at most 90% of the half-width (stream `ScoutError`, keyed by club, player and attribute), so the truth is always inside the range. Potential is a range for every attribute, measured ones included: 15 points at 18, 3 at the attribute's public peak age. The public view (club 0xFFFF) has the big-league width for every player.
2. **Playing time.** The range narrows with a player's plate appearances or outs against a full season's (3.1 plate appearances or 3 outs for each game of his club's schedule), at each level. Seasons before the present one are stored (`exposure`, in thousandths of a full season); the present season is counted from the stats. A report is never stored.
   - *Build rule [C]:* the players of a new league have no stats. Each has one professional season for each season since his draft class: the first is a full farm season, and on an opening-day active 26 each season after the second is a full big-league season.
3. **General managers read reports only (7.2 item 1).** `gm` and `trade` get a player only as a `View` from a `Lens`. A test scans their source and fails if either names a type or a field that holds a true attribute. The asking prices come from the public view (6.7 item 1). Re-sign, free agency and the cut-down use the club's own reports. **Each club has its own draft board** (its scouts' reading of each prospect, half-width 10).
4. **Fog off (item 7)** is set when the league is made (`League::with_fog`) and saved. Every reading is then the truth, for every club.
5. **Fog pricing in trades (7.5 item 4).** A club prices a player it would get at the low end of its range.
   - *Build rule [C], not in the spec:* **a club also prices a player of its own at the high end of its range.** The truth is inside every range, so a club then never gets less true worth than its own prices say. With the buying half alone, a trader with his own club's scouting gained in all four test leagues ($0.4M to $4.3M in three weeks). The cause: he can ask for every trade, and each "yes" shows him where a club reads its own player too low.
   - *Build rule, not in the spec; the owner's choice of 2026-12-23 (part of #322):* **between two CPU clubs in their weekly trades (7.4 item 6), each club uses 0.05 of this care** (`TradeConfig::cpu_offer_care`, `cpu_answer_care`): it prices a player it would get 5% of the way down its range, and a player of its own 5% of the way up. (The first build had one quarter; 2026-12-14 lowered it to 0.15; 2026-12-23 lowered it to 0.05 after #323 switched the startup draft to club scouting views.) Full care on both sides stops every trade between CPU clubs (see the results). The care is there against a trader who asks for every trade and takes the "yes" answers that scouting errors give him. A CPU club does not do that: it weighs three ideas a week. Every offer from outside the weekly job (Nathan's offers, "What would it take?", "Shop Player") is answered with full care, as before, so the greedy-trader results below do not change.
6. **Command:** `sim-cli league scout --file F [--team N] --of M` prints a club's reports.

B7 results (2026-12-14):

- Tests: the truth is inside every range, for 5 views of every player; a report is fixed (same question, same answer; two clubs differ); more playing time narrows the range and moves the center toward the truth; **a reload changes no report**; the general managers' source names no true attribute. All 64 league tests pass. The 50-offseason test of B5 now runs with the fog on and passes: every club is under the cap with 46 contracts in every year.
- **The greedy trader with the fog on (7.6 item 2), without games,** in four 12-club leagues, three weeks each. With his own club's scouting he lost in all four ($0.3M to $11.8M). A trader who knows the truth made 2 trades in the four leagues and gained $1.0M in all.
- **With full care on both sides, CPU clubs make no trade with each other.** (Measured again on 2026-12-27, with the drafts before #967: 3 trades in the first week of 6 leagues, against 27 with 0.05 of the care.) 30 clubs, seed 7, three weeks before opening day (in this table the trader gets the same pricing as the CPU clubs):

| A club prices a player it buys / a player of its own | CPU trades | Trader with his own scouting | Trader who knows the truth |
|---|---|---|---|
| at the center / at the center (no fog pricing) | 36 | +$119.2M | +$233.6M |
| a quarter down / at the center | 16 | +$36.6M | +$89.0M |
| halfway down / at the center | 3 | -$15.7M | +$33.8M |
| at the low end / at the center (the spec) | 0 | -$13.0M | +$5.8M |
| at the low end / at the high end (built) | 0 | -$1.2M | $0 |

  With no fog pricing the clubs trade on their scouts' errors: 36 trades in three weeks, and 7 clubs lose true worth. In four 12-club leagues the halfway rule let the trader with his own scouting gain in three ($3.9M, $25.0M, $4.9M; one loss of $11.1M).

- Three seasons of an 8-club, 30-game league from a save with the fog on (seed 3), with full care between CPU clubs: 765 games with the farm league, two offseasons, the save verifies. No trade in any of the three seasons. Payrolls for season 3: $60.7M to $95.3M.
- **Care between CPU clubs (the build rule of item 5), without games.** Three 30-club leagues (seeds 7, 8, 9), 12 weeks before opening day. The trader is not in this table: his offers get full care in every row.

| Care of the club that offers / that answers | CPU trades (seeds 7, 8, 9) | When they stop | Sides that gained true worth |
|---|---|---|---|
| full / full | 0 (seed 7; seed 8 in one week) | | |
| half / half | 0 (seed 7) | | |
| a quarter / a quarter (first build) | 4, 8, 1 | after 1 to 3 weeks | 15 of 26 |
| 0.15 / 0.15 (built; the owner's choice) | 19, 36, 30 | after 5 to 8 weeks | 101 of 170 |
| none / a third | 19, 34, 10 | after 3 to 7 weeks | 80 of 126 |
| none / none | about 12 a week (seed 7) | they do not stop | |

  With no care the clubs trade on their scouting errors and never stop. With a quarter the count is near the count with the fog off (3 trades in 30 clubs, B6). With a quarter of the care the worst loss of a trade side is $3.5M to $4.0M of true worth, and the clubs' true roster worth goes up in all ($3M to $14M a league). With 0.15 the worst loss is $3.4M to $9.3M, about 6 in 10 trade sides gain true worth, and the clubs' true roster worth goes up by $37M to $74M a league.
- **With games, a quarter of the care** (seed 3, 8 clubs, 30 games, three seasons from a save): 4 trades in season 1, none in seasons 2 and 3; 766 games; the save verifies.
- **A 30-club league with games, a quarter of the care** (seed 5, 30 games a club, four seasons from a save): 9, 3, 3 and 3 trades in seasons 1 to 4; 3,650 games; the save verifies. The season is short (34 league days, so few trade weeks before the deadline); a 162-game season has about five times as many trade weeks and is not measured yet.
- **The same 30-club league with games, 0.15 of the care (as built now)** (seed 5, 30 games a club, three seasons from a save): 32, 7 and 8 trades in seasons 1 to 3, and 4 more before the first day of season 4; 2,771 games; the save verifies. So the clubs trade about three times as often as with a quarter. One trade to know: the Most Valuable Player of season 3 (a .384 average in a 30-game season) was traded before season 4. Clubs trade on their scouts' reports of a player's abilities, not on one short season.

**B7, owner's choice 2026-12-14 (decision card):** "Look for a better rule first" for trades between CPU clubs with the fog on. The result is the build rule of item 5 (less care between CPU clubs). **Owner's choice 2026-12-14 (second card):** "Make CPU clubs trade more": the care between CPU clubs is 0.15, not a quarter.

Built 2026-12-22 (#323): the automatic lineup, the active 26, farm lineups, split re-ranking, and the startup snake draft now read each club's scouting view when fog is on (matching truth exactly when fog is off), and `bb_league::scout::Difficulty` presets (`Easy` 0.5x, `Normal` 1.0x, `Hard` 1.5x) scale scouting half-widths while persisting in existing `league_config` `fog_*` keys. **Follow-up for owner:** because each club now drafts the players its own scouts happened to rate highest (winner's curse), preseason CPU trades at the 2026-12-14 `0.15` care default fell from 19–36 to 1 on seed 7 and 0 on seed 8; on seed 8, `0.05` care gives 5 trades (`[3, 1, 1, 0]`, +$33.1M true roster worth, 7 of 10 sides gained, stops by week 4) and `0.0` gives 11 (`[4, 3, 2, 2]`, +$42.0M). See the 2026-12-23 follow-up ruling below. Still outside this change: bullpen role assignment inside `Lineup::team_spec_full` still reads true Value and `Stamina`. A relief pitcher got no playing time until the game had a bullpen (built with M6 on 2026-12-15; relievers now pitch, so their ranges narrow with play). B9 shows both scouting ranges even when estimated potential falls below the present grade.

**B7 follow-up, owner's choice 2026-12-23 (part of #322):** `TradeConfig::cpu_offer_care` and `cpu_answer_care` are lowered from `0.15` to `0.05` (human offers, "What would it take?", and "Shop Player" stay at full care `1.0`). Measured on `origin/main` after #323 using the real `bb_league` trading floor, scouting fog, and offseasons with stepped daily PA/outs playing time (validated against real `play_day()` games on 6 clubs × 18 games, matching `fog_half` to 0.001 grade points: `4.918 → 4.791` vs `4.918 → 4.792`, 0 trades in both):

| Care (`cpu_offer_care` / `cpu_answer_care`) | 30 clubs × 162 games (seeds 7 & 8, S1–S2) | Sides gaining true worth | Worst loss | Net league worth / season | 30 clubs × 30 games (seed 5, S1–S3 + S4 day 1) |
|---|---:|---:|---:|---:|---|
| `0.15` (previous default) | 1.8 / season (S7: `2, 2`; S8: `1, 2`) | 9 / 14 (64%) | -$5.4M | +$7.5M | `0, 1, 1 (+2)` |
| `0.10` | 2.5 / season (S7: `2, 4`; S8: `2, 2`) | 13 / 20 (65%) | -$6.6M | +$13.9M | `1, 1, 2 (+2)` |
| `0.07` (seed 8 only) | 2.0 / season (`2, 2`) | 7 / 8 (88%) | -$1.0M | +$16.8M | — |
| `0.05` (built now) | 4.5 / season (S7: `6, 7`; S8: `5, 0`) | 22 / 36 (61%) | -$7.0M | +$16.0M | `5, 4, 7 (+2)` |
| `0.00` (no care, seed 7 only) | 33.0 / season (`40, 26`, does not stop) | 79 / 132 (60%) | -$13.7M | +$51.6M | `11, 8, 11 (+6)` |

In `measure_trades` across seeds 7 and 8 (4 preseason weeks), the greedy human trader made `0` trades and gained `+$0.00M` at `0.15`, `0.10`, `0.07`, and `0.05` (both knowing the truth and using his own scouting). Pushing care below `0.05` causes clubs to churn on scouting noise, so reaching MLB-like volume (~15–25 trades/season) stayed open in #322. The changes of #316, #317 and #320 (daily call-ups, new plans in midseason, trades after the playoffs) then reached it.

**B8, built in part.**

Module `honors`. Save tables `career_line`, `award`, `hall_of_fame` (sealed). Command `sim-cli league history --file F [--team N]`.

1. **A season's score (2.4 item 3): the wins above replacement of the Stats screen, counted in runs** ([stats-engine-spec §3.4](stats-engine-spec.md#34-wins-above-replacement)). Owner, 2026-12-24 (#330): the awards and the Stats screen use FanGraphs' published numbers for position and spare player, so they agree about who was best.
   - *A hitter:* batting, stolen-base and range runs above average, the runs of the positions he played (shortstop +7.5, first base -12.5 and so on for a full season), and the replacement level for his plate appearances.
   - *A pitcher:* the league's runs for his outs and the replacement level, less the runs he allowed.
   - *A man who bats and pitches* gets both.
   - *A fielder:* a **play** is a ball in play (fair, or caught foul) that he was the first to handle and on which a runner was put out. His runs are the range runs of stats-engine-spec §3.3.
   - The first formula (until 2026-12-24) used its own run values, 20 runs for 600 plate appearances, a replacement pitcher a quarter worse than the league, the average hitter of each position, 0.75 runs a play and fielding in part. A season that was finished then keeps its scores and awards. The two scales are close, so careers still add up.
2. **Awards (L14), in each league,** decided at O1 of the offseason: Most Valuable Player (best score), Pitcher of the Year (best pitcher), Rookie of the Year (best score of a player with less than a quarter of a full big-league season before this one), and a Gold Glove at each of the nine positions (most range runs at that position of a player with half of his club's games in the field **at that position**; a pitcher, one tenth). The position is the one played in the game logs, not the role the player was generated with, and the average a fielder is compared with is that of his position (issue #23, item 8). A play that ends an inning counts for the side in the field.
3. **Career lines.** Each finished big-league season of each player is kept (batting, pitching and fielding numbers, his club at the end, his score). A reload does not read old logs for them.
4. **Record book:** the best single seasons and careers (home runs, hits, runs batted in, batting average, wins, strikeouts, runs allowed per nine innings, score). A rate record needs a full season of playing time.
5. **Hall of Fame.** A player who leaves the league goes in if his career score is at least the bar: 500 runs for 162-game seasons, in proportion for a shorter season. Owner, 2026-12-24: keep it. The 500 was a guess. Checked 2026-12-25 (#327): with 500, a club has 1.7 future members at a time and 8.9% of the players with ten seasons go in. The real Hall of Fame has 1.5 (1969 to 1992) and 7.1%. So 500 stays ([hall-of-fame note](calibration/2026-12-25-hall-of-fame.md)). The names of all players who left stay in the save.
6. **News** is derived, not stored (9.2): the last season's champion, awards and new Hall of Fame members, and this season's trades; for all clubs or for one club (section 11).

B8 results (2026-12-14, with the first formula):

- Two seasons of an 8-club, 40-game league from a save (seed 4): 688 games, the save verifies, and the history pages come back the same after a reload. Each season has the three awards and nine Gold Gloves. The Most Valuable Player of both seasons is the same left fielder (20 home runs, then a .367 average; +32.9 runs each season). The Pitchers of the Year have +23.3 and +22.0 runs.
- **Fielding plays are part skill and part luck.** For the 52 regular fielders of both seasons, the plays above the average of the position repeat from one season to the next with a correlation of 0.41 (about 1,000 balls in play a season each). The best fielding runs at a position in a 40-game season are +5 to +18.
- **A catcher's Gold Glove has almost no data:** a catcher is the first to handle about 6 balls for an out in 40 games (runners almost never steal in the game today). It waits for the catcher's other work in the logs.
- No Hall of Fame member yet: the bar for a 40-game season is 123 runs, and the best career after two seasons is 65.8.
- Three seasons of a 30-club, 30-game league from a save (seed 5; one league of 30 clubs, the shape of every league that does not play 162 games): 2,771 games, the save verifies, twelve awards each season. Most Valuable Players +26.9, +32.0 and +27.4 runs; Pitchers of the Year +22.8, +23.3 and +22.4. The best fielding runs at a position in 30 games are +2 to +23 (very noisy in a season this short). A league of two leagues with games is not played yet (a 162-game season is about 20 minutes); the awards of two leagues are tested without games.
- Tests: the score formula (hitters, pitchers and fielders each sum to their credit); the fielding lines of a real game; the awards and career lines after a season with games; the Hall of Fame bar; the history after a reload; a changed award row is found by `verify`; the `league history` text; each of two leagues has its own twelve awards, for players of its own clubs.

**B8, the last parts (2026-12-25, #325).**

- **Awards for the farm league.** Each league has a Farm Player and a Farm Pitcher of the Year, by the same score as the other awards, from the farm games of its clubs' farm teams. They are decided with the other awards. They do not count for the Hall of Fame. A season that was finished before has none.
- **New news.** The News tab shows how many items Nathan has not read, and each of them is marked "New" until he leaves the screen. The launcher keeps this in `news.json` beside the leagues, so that a save does not change when he reads. A copy of a league starts with everything new.
- The table `human_settings` is not needed: see 9.3 item 15.
- Draft-pick trades: see B6.

**B9, first read-only pass (2026-12-15).** [Opening the screens, screenshots and data flow](media/league-screens/README.md).

- Run `client/league.sh` for a sample or pass `-BbLeague` and `-BbScreen` to the client. The Hub shows the next league day, starters, record, cap room and recent finals. Completed games open a log-derived box score.
- Browse the active 26, lineup, rotation, farm, standings, season stats, leaders, player reports, schedule, contracts, free agents, awards, champions, records, Hall of Fame and club or league news. The viewer's club stays fixed for scouting. The client displays measured grades and scouting ranges, even for a fog-off research save.
- The C++ UMG widget loads a version 1 JSON snapshot through `bb_ffi` on a worker. The reader holds a read-only transaction for later box scores. The read-only loader skips repairs to the stats cache added in PR #28. Current lines still come from the game logs. The snapshot includes advanced player and club lines for the regular season, farm and playoffs. A separate request loads player seasons, career totals and current big-league splits. A spectator reads checked past seasons or rebuilds them in memory.
- Checked with seed 4, ten clubs, 24 games per club, through day 8 of season 2. The save verifies with 336 games. Boston is 3–5 with $6.00M free. The 21 screenshots include the previous season's awards.
- Still open are Play and Sim, editing lineups and rosters, trades, the draft board, re-signing and signing players, division news, settings and saving. The schedule includes completed playoff games and the next games in open series. Later rounds depend on who advances.

**B9, scouting in the Three.js League Hub (2026-12-24, #291).**

- The Scouting screen, the player cards and the Roster read My club's scouting view, always with the fog on. The true grades never leave the simulator.
- *Build rule:* **Overall** is the mean of the skills in the Value model (7.1), each with its Value weight, on the 20 to 80 scale. The skills of the glove count by the player's position (2026-12-25, #317). Potential is the same mean at the player's peak. It is left out when no skill can still grow.
- Nathan's draft board (15 prospects at most) and the scouts' list come from the same function that the off-season draft uses, so the list on the screen is the order in which the club would pick.
- The assistant's switches here are the draft, trades, call-ups, the automatic lineups and staff, and (2026-12-25, #327) the three jobs of the winter: contracts that ended, free agents and the last cuts (3.4).

**B9, the front office in the Three.js League Hub (2026-12-24, #292).** Module `bb_league::signing`, `WinterPlan` and `League::winter` in `offseason`, the screens in `threejs/front-office.js`.

- The Front office screen has every club's contracts, cap room for five seasons, general manager's personality and mode, the three trade aids of 7.4 (shop a player, what would it take, the reason of a refusal), and the pool of free agents. The other general managers answer through the same code as for each other.
- **Nathan's own O3 and O5 (3.4 jobs 3 and 5).** The winter is a function of the finished season and its seed, so it is not stored half done. `League::winter` runs it from the start as far as Nathan's `WinterPlan` goes, and stops at his next choice: the contracts that ended, then each round of free agency, then the last cuts. A choice that was made keeps its result, because the rerun draws the same numbers. The plan is in the sealed `league_config` table and goes away with the winter. Once it has begun, the draft board and the assistant's switches are locked. A step that Nathan leaves out goes to his general manager.
- *Build rules, for the owner to confirm:* he re-signs a player at the ask and chooses only the seasons; he must be able to pay for all the offers of a round; he keeps the same $1.5M cushion as the general managers, so the cut-down can always fill the club. **The last cuts (O6), 2026-12-25 (#314):** Nathan chooses which players to release, and the screen shows whom his front office would release. He keeps at most 46. He may release a pitcher or a hitter only while at least 21 of that kind stay. A cut is refused if the cap then has no room for the open places at the lowest salary. His front office fills the open places, and never with a player he released. If he leaves the step out, it makes the cuts and spares the players he signed this winter while it can.
- **Signing in the season (6.6 item 4)** is built for Nathan's club: a free agent signs at his last ask for the rest of the season, and one player is cut in his place. The computer clubs sign too, once a week (2026-12-25, #317; see B5).
- A trade now keeps the lineups that played the last day (`Save::keep_played`), so the replay of that day is right after it.
- The parts left in #327 were built on 2026-12-25: the switches of the three winter jobs (3.4). The News tab already filters by division, league and club.

**Review of B0 to B4, corrected 2026-12-14** (GitHub issues #8 and #11). The save layout changed in place again: a `.bbl` file made before this does not open.

1. **A failed write changes nothing.** Each write of `Save` (a league day, the offseason, a call-up, a trade) is done on a copy of the league. The copy replaces the league only after the file has the commit. After a failure the caller holds the league that the file holds, and the same call can be made again. `League::play_day`, `play_playoff_day`, `advance_day` and `offseason` work the same way without a save: a refused step leaves the league as it was.
2. **`verify` checks the whole file.** The day digest now covers every field of a result row (clubs, runs, innings, starters, playoff mark, log digest and length). A new table `seal` holds one digest for each table that is not in the day chain (clubs, players, rosters, lineups, contracts, schedule, playoff series, trades and others), and one digest for each finished season. `verify` also plays the stored results against the schedule, the series and each log (the log's header carries the game id), counts series wins, checks the playoff stage and the champion, and compares the day pointer with the commit history. `open` refuses a file with a player without attributes, a game without a log, a bad playoff game list or a roster that names a missing player; it does not panic.
3. **Game ids follow 4.5:** `season x 100000 + n`, regular season 1 to 9,999, playoffs from 10,000, farm from 50,000. The id is in the header of each game log. A league with more games than a band holds is refused.
4. **Attribute limits.** A value never leaves its physical limits at any age (`PitchCraft` and `Composure` 0 to 1; no measure below 0). *Build rule, confirmed by the owner 2026-12-14 (card "Smaller gap" in the review thread):* the gap at 18 of a generated player is at most the room between his peak and the limit, so a low peak does not make a value below the limit. This changed the generated players (the pinned class digest is new).
5. **Schedule (2.2).** *Owner ruling 2026-12-14 12:00 UTC:* a club does **not** keep one slot of the plan for the life of the league (the first correction did that, and the seven-game clubs then came back every five seasons). *Built in its place:* two sets of slots. The **venue slots** are drawn once from the league seed and give only who hosts: the host of an interleague pair's one series, and the four-game host of a division pair. They reverse each season, so the real clubs change park each year for the life of the league. The **plan slots** (who meets whom in which round, and so who has seven games with whom) are drawn again for each cycle of five seasons (seasons 1 to 5, 6 to 10, and so on), with the order in which the cycle uses the five rotation steps. In a cycle each pair of one league and different divisions has seven games in exactly two seasons, with the four-game series once in each park. The next cycle gives a club other seven-game clubs in another order. The two series of a seven-game pair are not reversed by season parity. *Limits to know:* the two seven-game seasons of a pair can be any two of a cycle, so across two cycles a pair can have seven games up to four seasons in a row, or six games up to six seasons in a row. A yearly reversal of parks repeats every two seasons by its nature. Tested: ten seasons of seed 1 as generated (the 210 interleague pairs that are not rivals change park each year, also from season 5 to 6; the 60 division pairs go 7, 6, 7, 6; each of the 150 league pairs has seven games in two seasons of each cycle); and 60 seasons of three leagues (no two cycles the same, no season with the seven-game pairs of five years before, every pair seven games in 24 seasons of 60; one club met 42 to 49 different sets of four seven-game clubs).
6. **Farm schedule validator.** It builds the expected game list from the series and compares game for game (id, day, site, series), and checks each club's totals. A game moved to a day after the season is found.
7. **Offseason O6.** Clubs short of pitchers or hitters sign first, before any club fills a free place. *Build rule, confirmed by the owner 2026-12-14 12:00 UTC ("3. Yes"; this is an exception to "undrafted prospects discarded" in L27):* if the pool of free agents cannot fill a club, the club signs undrafted players of the year's class on rookie contracts. If that is not enough, the offseason is refused (`OffError::Roster`) and the league is unchanged. Each club is checked at both levels (46 players, 21 of each kind, an active 26, a farm side).
8. **Incomplete games.** A game that the engine did not finish (a level score at the inning limit) is not merged: the day is refused (`DayError::Incomplete`) and nobody gets a win or a loss.
9. **Club count.** A league of more than 30 clubs is refused (there are 30 club identities).
10. **Farm lineups are stored** in the save and read back; a reload no longer rebuilds them. A call-up after the season is over is refused.
11. **CLI.** `advance --days 0` plays nothing and runs no offseason; the time for each game counts the farm games; a playoff series reads "beat" only after a clinch, else "lead" or "are level"; a lineup with no DH prints.
12. **Small items.** Clippy warnings of `bb_league` and `league_lab.rs` are gone. A save cannot make the program keep names without limit (48 bytes each, 4,096 names not in the name pools). `Save::open` opens read-write only and never makes a file.

Tests added for these: a failed write done again (day, offseason, call-up, trade), each changed field of a result, each sealed table, playoff rows and missing rows, the ten-day rule through a reload, the yearly schedule rules for the real clubs, the farm validator, attribute limits at every age, a game with no winner, a league too large, two clubs for 45 offseasons (the reviewer's case), a retirement spike, a refused offseason, `--days 0`, and the series text.

**B0 exit gate (section 4.4):** results in [docs/calibration/2026-12-14-league-b0-gate.md](calibration/2026-12-14-league-b0-gate.md).

**Not built, and what waits for it.**

1. **Updated after M6.** League games now use substitutions, the bench, the bullpen and pitcher fatigue (§3.3).
2. **Attributes the game cannot use yet:** `Blocking`, `JumpRead`, `BaserunningIQ`, `FieldingIQ`, `PitchCraft`, `Composure`, `Adaptation`, `TissueTolerance`, mass, and a penalty for a position a player does not know.
3. **Updated 2026-12-19.** The home club selects one of [30 parks](park-visuals.md#30-parks) alongside `GameSpec`. The catalogue is fixed across leagues. The surface is unchanged. [Measured factors](calibration/2026-12-17-park-factors.md) are diagnostic. Rate statistics still use 1.0.
4. **Measured cost of a game:** about 1.5 s on one core of the cloud machine after the speed work of 2026-12-14 (3.0 s before; [note](calibration/2026-12-14-game-speed.md)), against the 200 ms planned in 10.3. A 2,430-game season is about 15 minutes on 4 cores, about 20 with the 900 farm games. The many-season tests of B3 to B6 still need a faster game or a small league.

---

## 13. Open items

Not settled by Nathan's decisions. Recommendations are mine.

1. *(Settled: L22.)*
2. **Log retention (L17).** (A) One file, keep everything; (B) drop logs older than N seasons, keeping box scores and season lines; (C) logs in a sibling file. **Recommend A until the first measured season (B2),** then A or C.
3. *(Settled in B1, 2026-12-14: option A works. The 2-3-4 mix is built by construction and the order of rounds by retry; section 2.2.)*
4. *(Settled: L27.)*
5. *(Settled: L26.)*
6. *(Settled in B0, 2026-12-14: the cap, section 4.3 item 2.)*
7. **Rules both designs added that Nathan has not ruled on:** voiding a retiree's contract with no dead money, and the role-shape limits (section 3.1). The 10-day wait (L23), age retirement (L24, removed), the re-sign discount (L25, removed) and the cut-and-re-sign bar (L27) are settled.
8. *(Awards and the Hall of Fame bar settled 2026-12-24, #326 and #330.)* **The trait set and all names** are placeholders.
